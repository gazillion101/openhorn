"""Give single notes their own embouchure where the shared one fails (Model::note_voicing): every note of the horn is
started at six breaths; a note that does not speak on its own pitch every time is tried with other blowing pressure,
reed opening, lip damping and lip position along the reed, and gets the setting that speaks most often (the nearest
to the shared one among equals). Where no one setting serves every breath (low notes jump an octave at medium breath,
top notes drop at soft and at loud), the note gets one for soft breath (the two softest starts), one for the middle
and one for loud; the engine goes over smoothly between them (NoteEmb::at).
usage: python embouchure.py MODEL.json OUT.json LOW HIGH [WORKDIR]      (notes are sounding MIDI numbers)"""
import sys, os, json, subprocess, itertools, numpy as np, soundfile as sf
from concurrent.futures import ThreadPoolExecutor
RT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../rt"); CCS = (45, 60, 75, 90, 105, 120)
SIZE = ["--size", os.environ["OH_SIZE"]] if "OH_SIZE" in os.environ else []      # as in match.py
def on_horn(m, n): return n - (int(os.environ["OH_SIZE"]) if "OH_SIZE" in os.environ else m.get("pitch", 0))
def f0(x, fs, f):
    """Pitch by autocorrelation from two octaves... a longer period wins only if it is clearly better, so an octave drop shows."""
    x = x - x.mean(); n = len(x); best = (0, 0)
    for lag in range(int(fs / (f * 3.3)), int(fs / (f * 0.3))):
        c = float(np.dot(x[:n - lag], x[lag:]) / (np.dot(x[:n - lag], x[:n - lag]) ** .5 * np.dot(x[lag:], x[lag:]) ** .5 + 1e-12))
        if c > best[0] + 0.02: best = (c, lag)
    return (fs / best[1] if best[1] else 0), best[0]
def play(model, notes, W, tag, chain):
    """-> {note: (breaths at which it speaks on pitch, mean cents off when it does, which of the six breaths spoke)}"""
    json.dump(model, open(f"{W}/e{tag}.json", "w")); ev = []; t = 0.2; want = []
    for c in CCS:
        for n in notes: ev += [[t, 0x90, n, 100], [t, 0xB0, 2, c], [t + 0.5, 0xB0, 2, 0], [t + 0.52, 0x80, n, 0]]; want.append((t, n)); t += 0.7
    json.dump(ev, open(f"{W}/e{tag}ev.json", "w"))
    subprocess.run([RT + "/target/release/replay", f"{W}/e{tag}.json", f"{W}/e{tag}ev.json", f"{W}/e{tag}.wav", "--chain", chain, "--volume", "0.5"] + SIZE, check=True, capture_output=True)
    x, fs = sf.read(f"{W}/e{tag}.wav"); ok = {n: 0 for n in notes}; cents = {n: [] for n in notes}; each = {n: [] for n in notes}
    for t, n in want:
        f = 440 * 2 ** ((n - 69) / 12); g, c0 = f0(x[int((t + 0.25) * fs):int((t + 0.48) * fs)], fs, f)
        good = bool(g and c0 > 0.8 and abs(1200 * np.log2(g / f)) < 50); each[n].append(good)
        if good: ok[n] += 1; cents[n].append(1200 * np.log2(g / f))
    return {n: (ok[n], float(np.mean(cents[n])) if cents[n] else 0.0, each[n]) for n in notes}
def fit(model, low, high, W, log=print):
    chain = W + "/bare.json"; json.dump({**json.load(open(RT + "/presets/01_alto_1.json")), "enabled": False, "gain": 1.0}, open(chain, "w"))
    m = json.loads(json.dumps(model)); m["note_voicing"] = []; notes = list(range(low, high + 1)); base = play(m, notes, W, "base", chain); bad = [n for n in notes if base[n][0] < len(CCS)]
    log(f"as it is: {sum(v[0] for v in base.values())} of {len(notes) * len(CCS)} starts speak on pitch; notes that fail: {[(n, base[n][0]) for n in bad]}")
    if not bad: return [], base, base
    grid = [(g, h, q, l) for g in (0.8, 1.0, 1.25) for h in (0.7, 1.0, 1.4) for q in (0.5, 1.0, 2.2) for l in (0.8, 0.9, 1.0, 1.12, 1.25) if (g, h, q, l) != (1.0, 1.0, 1.0, 1.0)]       # 134 settings: a finer grid took 12 minutes a preset
    def one(a):
        i, (g, h, q, l) = a; mm = json.loads(json.dumps(m)); mm["note_voicing"] = [dict(note=on_horn(m, n), g=g, h=h, qr=q, lip=l) for n in bad]; return play(mm, bad, W, f"g{i}", chain)
    with ThreadPoolExecutor(10) as ex: rs = list(ex.map(one, enumerate(grid)))
    table = []; far = lambda c: sum(abs(np.log(v)) for v in c); same = (1.0, 1.0, 1.0, 1.0)
    for n in bad:
        cand = sorted(range(len(grid)), key=lambda i: (-rs[i][n][0], abs(rs[i][n][1]) > 25, far(grid[i]))); i = cand[0]
        if rs[i][n][0] == len(CCS) or len(CCS) != 6:                                   # one setting serves every breath
            if rs[i][n][0] > base[n][0]: g, h, q, l = grid[i]; table.append(dict(note=on_horn(m, n), g=g, h=h, qr=q, lip=l))
            continue
        # by band: the starts at the two softest breaths, the two middle, the two loudest; a start at one breath does not know the others' setting
        res = lambda i, k: sum(rs[i][n][2][2 * k:2 * k + 2]) if i >= 0 else sum(base[n][2][2 * k:2 * k + 2])
        pick = []; mid = min([-1] + list(range(len(grid))), key=lambda i: (-res(i, 1), far(grid[i]) if i >= 0 else 0.0)); cm = grid[mid] if mid >= 0 else same
        for k in (0, 1, 2): pick.append(mid if k == 1 else min([-1] + list(range(len(grid))), key=lambda i: (-res(i, k), sum(abs(np.log(a / b)) for a, b in zip(grid[i] if i >= 0 else same, cm)))))
        got = sum(res(i, k) for k, i in enumerate(pick))
        if got <= max(base[n][0], rs[i][n][0]):
            if rs[i][n][0] > base[n][0]: g, h, q, l = grid[i]; table.append(dict(note=on_horn(m, n), g=g, h=h, qr=q, lip=l))
            continue
        c = [grid[i] if i >= 0 else same for i in pick]; e = dict(note=on_horn(m, n), g=c[1][0], h=c[1][1], qr=c[1][2], lip=c[1][3])
        if c[0] != c[1]: e["soft"] = list(c[0])
        if c[2] != c[1]: e["loud"] = list(c[2])
        table.append(e)
    m["note_voicing"] = table; after = play(m, notes, W, "after", chain)
    worse = [n for n in bad if after[n][0] < base[n][0]]                   # among all the notes a start can go otherwise than among the failing ones alone
    if worse: table = [e for e in table if e["note"] not in [on_horn(m, n) for n in worse]]; m["note_voicing"] = table; after = play(m, notes, W, "after", chain)
    log(f"with {len(table)} notes given their own embouchure: {sum(v[0] for v in after.values())} of {len(notes) * len(CCS)}; still failing: {[(n, after[n][0]) for n in notes if after[n][0] < len(CCS)]}")
    log("table (note on the horn: pressure/opening/damping/lip; s = soft, l = loud): " + " ".join(f"{e['note']}:{e['g']}/{e['h']}/{e['qr']}/{e['lip']}" + (" s" + "/".join(map(str, e['soft'])) if 'soft' in e else "") + (" l" + "/".join(map(str, e['loud'])) if 'loud' in e else "") for e in table))
    return table, base, after
if __name__ == "__main__":
    W = sys.argv[5] if len(sys.argv) > 5 else os.path.dirname(os.path.abspath(sys.argv[2])); model = json.load(open(sys.argv[1])); table, _, _ = fit(model, int(sys.argv[3]), int(sys.argv[4]), W); json.dump(table, open(sys.argv[2], "w"))
