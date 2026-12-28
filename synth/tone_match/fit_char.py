"""Fit the instrument to how recordings are played, not to their long-term envelope: optimise.py's search and its
values, with character.py's table as the distance. Each recording's first `secs` seconds are turned into notes and
breath (reconstruct.py), played on the candidate horn with the effects off, and read by character.py; the distance is
the rms, over the rows below, the plain spectrum by octave (median, 10th and 90th percentile) and the recordings, of (ours - the recording's) / the row's scale, each held within 4.
The horn's level by breath is measured again for every candidate, so that a horn that plays louder or softer is still
given the recording's dynamics. The search's other costs: every second note of the horn at three breaths still speaks
on pitch (optimise.py), and the line's notes are found in our render as often as in the recording.
With steady=1 the horn is played without any note's own embouchure and must hold by itself: slurs into thirteen notes and
tongued starts at two breaths are read for falls to the lower register, jumps to the upper and mixtures (10 x the share
that fail), and the notes around the register break must be alike in brightness (0.1 for each dB a note stands apart from
its neighbours). Added after a fitted tenor fell from the upper register on slurs and needed 25 notes patched (2026-12-27).
Ours, to confirm (2026-12-27): the rows, their scales, the weights. Not a judgement of how it sounds.

usage: python fit_char.py MODEL.json WORKDIR OUT.json RECORDING [RECORDING ...] [gens=30] [pop=20] [secs=22] [low=44] [high=75] [sigma=0.15] [steady=1] [start=BEST.json]"""
import sys, os, json, time, subprocess, numpy as np, soundfile as sf, cma
from concurrent.futures import ThreadPoolExecutor
import analyse as A, match as M, optimise as O, character as C, reconstruct as R
# row: the difference that counts as one
SCALE = {"attack": 8.0, "bright late": 8.0, "start noise": 4.0, "release": 20.0, "above 3 kHz": 4.0, "odd over even": 3.0, "brighter when louder": 0.4, "air 1-4 kHz": 4.0, "air 4-10 kHz": 5.0,
         "beating 20-60 Hz": 0.02, "octave below": 5.0, "pitch flutter": 1.5, "dynamics": 4.0}
def far(ours, ref):
    d = [float(np.clip((ours[k][0] - ref[k][0]) / s, -4, 4)) if k in ours else 4.0 for k, s in SCALE.items() if k in ref]
    d.append(float(np.clip(np.log2(ours["centre"][0] / ref["centre"][0]) / 0.3, -4, 4)) if "centre" in ours else 4.0)
    for c in C.OCT:      # the plain spectrum, octave by octave: its median and both ends of its spread, 4 dB counting as one
        k = f"share at {c} Hz"; d += [float(np.clip((ours[k][i] - ref[k][i]) / 4.0, -4, 4)) for i in range(3)] if k in ours and k in ref else [4.0] * 3
    return d
S_NOTES = (46, 50, 54, 58, 60, 61, 63, 65, 67, 69, 71, 73, 75); S_FROM = (-12, -5, -2, 2, 7); S_BREATHS = (65, 127); S_EVEN = range(56, 65)
def state(x, fs, f):
    """'.' on the note, 'L' the lower register, 'm' both, 'U' the upper register, 'q' silent; and the share above 2 kHz, dB"""
    if (x ** 2).mean() < 1e-7: return "q", -60.0
    Q = np.abs(np.fft.rfft(x * np.hanning(len(x)), 1 << 16)); fr = np.fft.rfftfreq(1 << 16, 1 / fs); pk = lambda c: Q[(fr > c * 0.965) & (fr < c * 1.035)].max()
    odd = max(pk(f), pk(3 * f), pk(5 * f)); even = max(pk(2 * f), pk(4 * f)); sub = max(pk(0.5 * f), pk(1.5 * f), pk(2.5 * f)) / max(odd, even)
    return ("L" if sub > 0.7 else "m" if sub > 0.12 else "U" if odd < 0.06 * even else "."), float(10 * np.log10((Q[fr > 2000] ** 2).sum() / (Q ** 2).sum()))
def steady(mp, W, chain):
    """-> (share of slurs and starts that do not hold, weighted: the settled part counts twice; dB by which notes 57..63 stand apart from their neighbours)"""
    ev = []; t = 0.2; at = []
    for n in S_NOTES:
        for b in S_BREATHS:
            for d in S_FROM: ev += [[t, 0xB0, 2, b], [t, 0x90, n + d, 100], [t + 0.3, 0x90, n, 100], [t + 0.31, 0x80, n + d, 0], [t + 0.8, 0xB0, 2, 0], [t + 0.82, 0x80, n, 0]]; at.append((t + 0.3, n, 1)); t += 0.95
            ev += [[t, 0xB0, 2, b], [t, 0x90, n, 100], [t + 0.5, 0xB0, 2, 0], [t + 0.52, 0x80, n, 0]]; at.append((t, n, 1)); t += 0.65
    for n in S_EVEN: ev += [[t, 0xB0, 2, 100], [t, 0x90, n, 100], [t + 0.5, 0xB0, 2, 0], [t + 0.52, 0x80, n, 0]]; at.append((t, n, 0)); t += 0.65
    json.dump(ev, open(W + "/s.json", "w")); subprocess.run([M.RT + "/target/release/replay", mp, W + "/s.json", W + "/s.wav", "--chain", chain, "--dry"], check=True, capture_output=True)
    x, fs = sf.read(W + "/s.wav"); x = x.mean(1) if x.ndim > 1 else x; bad = 0; n_ = 0; br = {}
    for a, n, counts in at:
        f = 440 * 2 ** ((n - 69) / 12); s1, _ = state(x[int((a + 0.07) * fs):int((a + 0.22) * fs)], fs, f); s2, b2 = state(x[int((a + 0.25) * fs):int((a + 0.47) * fs)], fs, f)
        if counts: bad += (s1 != ".") + 2 * (s2 != "."); n_ += 3
        else: br[n] = b2 if s2 == "." else -60.0
    ns = sorted(br); apart = float(np.mean([min(12.0, abs(br[n] - 0.5 * (br[n - 1] + br[n + 1]))) for n in ns[1:-1]]))
    return bad / n_, apart
class Fit:
    def __init__(s, model, W, recordings, secs, low, high):
        s.W = W; s.recs = []; s.steady = False
        for i, p in enumerate(recordings):
            x, fs = sf.read(p); x = x.mean(1) if x.ndim > 1 else x; assert fs == 48000, "resample the recording to 48 kHz first"; q = f"{W}/rec{i}.wav"; sf.write(q, x[:int(secs * fs)], fs)
            s.recs.append(dict(path=q, ref=C.read(q), take=R.take(q, 95.0, 900.0)))
        a = A.analyse(s.recs[0]["path"]); s.job = O.Job(s.recs[0]["path"], a, model, W, secs, low, high); s.mid = int(np.median([n for r in s.recs for _, _, n in r["take"][0]]))
    def run(s, x, tag):
        m, _ = s.job.build(x); mp = f"{s.W}/c{tag}.json"; json.dump(m, open(mp, "w")); W = f"{s.W}/c{tag}"; os.makedirs(W, exist_ok=True)
        try:
            bs, L = R.curve(mp, s.mid, W, s.W + "/bare.json"); d = []; found = []
            for i, r in enumerate(s.recs):
                ev = R.events(*r["take"], bs, L); json.dump(ev, open(f"{W}/t{i}.json", "w")); M.render(mp, f"{W}/t{i}.json", s.W + "/bare.json", f"{W}/o{i}.wav"); o = C.read(f"{W}/o{i}.wav")
                d += far(o["rows"], r["ref"]["rows"]); found.append(o["notes"] / max(1, r["ref"]["notes"]))
            sc = s.job.scale(m, f"k{tag}"); st = steady(mp, W, s.W + "/bare.json") if s.steady else (0.0, 0.0)
        except Exception as e: return 99.0, dict(error=str(e)[:80])
        dist = float(np.sqrt(np.mean(np.square(d)))); f = float(np.mean(found)); cost = dist + 6 * max(0.0, 0.9 - f) + 0.15 * max(0, s.job.scale0 - sc) + 10 * st[0] + 0.1 * st[1]
        return cost, dict(dist=dist, found=f, scale=sc, unsteady=st[0], apart=st[1])
if __name__ == "__main__":
    o = dict(a.split("=", 1) for a in sys.argv[1:] if "=" in a); args = [a for a in sys.argv[1:] if "=" not in a]; model, W, outp = args[:3]; os.makedirs(W, exist_ok=True)
    gens, pop, secs = int(o.get("gens", 30)), int(o.get("pop", 20)), float(o.get("secs", 22)); F = Fit(model, W, args[3:], secs, int(o.get("low", 44)), int(o.get("high", 75)))
    space = [e for e in O.SPACE if e[1] != "b"]; nb = len(O.SPACE); x0 = O.start(O.SPACE, F.job.model)
    if o.get("steady") == "1": F.steady = True; F.job.voicing = []
    if "start" in o: xb = np.array(json.load(open(o["start"]))["x"]); cb, ib = F.run(xb, "start"); print(f"start: cost {cb:.2f} {ib}", flush=True)      # the breath's own two values stay as they are: the horn's curve stands in for them
    t = time.time(); c0, i0 = F.run(x0, "base"); print(f"{len(F.recs)} recordings, {secs:.0f} s of each; one candidate {time.time() - t:.0f} s; as built: cost {c0:.2f} {i0}", flush=True)
    es = cma.CMAEvolutionStrategy(np.clip(xb if "start" in o else x0, 0.001, 0.999), float(o.get("sigma", 0.15)), dict(bounds=[0, 1], popsize=pop, verbose=-9, seed=1)); best = (cb, xb, ib) if "start" in o and cb < c0 else (c0, x0, i0)
    with ThreadPoolExecutor(10) as ex:
        for g in range(gens):
            xs = es.ask(); rs = list(ex.map(lambda a: F.run(a[1], a[0]), enumerate(xs))); es.tell(xs, [r[0] for r in rs]); j = int(np.argmin([r[0] for r in rs]))
            if rs[j][0] < best[0]: best = (rs[j][0], np.array(xs[j]), rs[j][1])
            print(f"gen {g}: best {best[0]:.2f} {best[2]}", flush=True)
            json.dump(dict(x=list(map(float, best[1])), cost=best[0], info=best[2], factors={k: O.factor(w, lo, hi, v) for (k, w, lo, hi), v in zip(O.SPACE, best[1])}), open(outp, "w"), indent=1)
