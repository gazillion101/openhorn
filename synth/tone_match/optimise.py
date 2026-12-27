"""Fit the instrument itself (reed, mouthpiece, player, listening position) to a recording, with the effects off:
our horn plays the recording's line, and the parameters move until its spectral envelope (soft and loud notes apart)
is the recording's, while the notes still speak and stay in tune.
usage: python optimise.py RECORDING REC.json MODEL.json WORKDIR OUT.json [gens=40] [pop=20] [secs=22]"""
import sys, os, json, subprocess, time, numpy as np, soundfile as sf, cma
from concurrent.futures import ThreadPoolExecutor
import analyse as A, match as M
# (name, where, low factor, high factor): searched on a log scale around the model's own value
SPACE = [("fr", "p", .6, 1.7), ("pM", "p", .6, 1.7), ("wid", "p", .6, 1.7), ("a_lo", "p", .5, 2), ("lay_c", "p", .6, 1.7), ("k_reed", "p", .5, 2), ("lip_pos", "p", .7, 1.25),
         ("g_pp", "p", .7, 1.5), ("g_mf", "p", .7, 1.5), ("g_ff", "p", .7, 1.5), ("H_pp", "p", .5, 2), ("H_mf", "p", .5, 2), ("H_ff", "p", .5, 2), ("qr_pp", "p", .5, 2), ("qr_mf", "p", .5, 2), ("qr_ff", "p", .5, 2),
         ("vent_h", "p", .6, 1.7), ("vent_qr", "p", .6, 1.7), ("vent_g", "p", .8, 1.25), ("reed_noise", "p", .3, 4), ("out_lp_hz", "m", .5, 8), ("hole_nl", "m", .3, 3), ("breath_lo", "b", .7, 1.3), ("breath_span", "b", .4, 1.6)]
# A horn with an air jet in place of a reed (recorders, flutes): the jet's own values ("j": in params.jet; "w" is the
# jet's length, w_min and w_max together), the player's pressure and crossing time. Ours, to confirm (2026-12-07).
JET_SPACE = [("pM", "p", .6, 1.7), ("g_pp", "p", .7, 1.5), ("g_mf", "p", .7, 1.5), ("g_ff", "p", .7, 1.5), ("H_pp", "p", .7, 1.4), ("H_mf", "p", .7, 1.4), ("H_ff", "p", .7, 1.4), ("vent_h", "p", .7, 1.4), ("vent_g", "p", .8, 1.25),
             ("h", "j", .6, 1.7), ("w", "j", .7, 1.4), ("phase", "j", .7, 1.4), ("conv", "j", .7, 1.4), ("growth", "j", .6, 1.7), ("cut", "j", .4, 2.5), ("angle", "j", .25, 3), ("delta", "j", .6, 1.7), ("vena", "j", .7, 1.4),
             ("noise", "j", .3, 4), ("balance", "j", .5, 1.5), ("out_lp_hz", "m", .5, 8), ("hole_nl", "m", .3, 3), ("breath_lo", "b", .7, 1.3), ("breath_span", "b", .4, 1.6),
             ("turn", "J", -2.0, 3.0)]      # "J": a value of the jet searched as it stands between the two limits, not as a factor on the model's own (which is 0)
def factor(where, lo, hi, v): return float(lo + np.clip(v, 0, 1) * (hi - lo)) if where == "J" else float(np.exp(np.clip(v, 0, 1) * np.log(hi / lo)) * lo)
def start(space, model):
    """-> the search's own coordinates of the model as it is."""
    return np.array([(model["params"]["jet"].get(k, 0.0) - lo) / (hi - lo) if w == "J" else np.log(1 / lo) / np.log(hi / lo) for k, w, lo, hi in space])
# A brass instrument: the lips ("l": in params.lips) and the player's pressure. The tongue and its burst are left as built.
# Ours, to confirm (2026-12-07).
LIPS_SPACE = [("pM", "p", .6, 1.7), ("g_pp", "p", .7, 1.5), ("g_mf", "p", .7, 1.5), ("g_ff", "p", .7, 1.5), ("ratio", "l", .93, 1.1), ("q", "l", .5, 2), ("mu", "l", .5, 2), ("width", "l", .6, 1.7), ("h0", "l", .5, 2),
              ("rise", "l", .7, 1.3), ("balance", "l", .5, 1.5), ("brassy", "l", .25, 3), ("out_lp_hz", "m", .5, 8), ("breath_lo", "b", .7, 1.3), ("breath_span", "b", .4, 1.6)]
def envelopes(X, df, f0, lev):
    """-> the envelope of the softer and of the louder half of the frames where the line sounds."""
    on = np.nonzero(f0)[0]; med = np.median(lev[on]); out = []
    for half in (lev <= med, lev > med): out.append(A.envelope(X, df, np.where(half, f0, 0.0)))
    return out
def dist(e, r, bands):
    d = []
    for a, b in zip(e, r):
        v = np.array([x - y for x, y, f in zip(a, b, bands) if x is not None and y is not None and 180 <= f <= 9000]); d.append(v - v.mean())
    return float(np.sqrt(np.mean(np.concatenate(d) ** 2))) if all(len(v) > 6 for v in d) else 40.0
class Job:
    def __init__(s, recording, rec, model, W, secs, low=49, high=80):
        global SPACE
        mp = json.load(open(model))["params"]
        if "lips" in mp: SPACE = LIPS_SPACE
        elif "jet" in mp: SPACE = JET_SPACE
        s.W = W; s.low, s.high = low, high; s.step, s.ccs, s.wfail, s.want = 2, None, 0.6, None; s.voicing = None; s.model = json.load(open(model)); s.bands = rec["bands"]; dt = rec["hop"] / rec["fs"]; f0 = np.array(rec["f0"]); n = min(int(secs / dt), len(f0))                    # a recording shorter than the stretch asked for is used whole
        dens = np.convolve(f0 > 0, np.ones(n), "valid"); i0 = int(dens.argmax()); s.t0 = i0 * dt; s.n = n                  # the stretch where the line sounds most
        x, fs = sf.read(recording); x = x.mean(1) if x.ndim > 1 else x; assert fs == 48000, "resample the recording to 48 kHz first: our render's frames are compared with its frames one for one"; X, df = A.frames(x, fs); lev = np.array(rec["level"])
        mid = np.where(f0 > 0, 69 + 12 * np.log2(np.maximum(f0, 1) / 440), 0); f0 = np.where((mid > low - 0.5) & (mid < high + 0.5), f0, 0.0)     # notes our horn does not have are left out
        s.rec_f0 = f0[i0:i0 + n]; s.rec_lev = lev[i0:i0 + n]; s.target = envelopes(X[i0:i0 + n], df, s.rec_f0, s.rec_lev)
        sub = dict(rec, f0=list(s.rec_f0), level=list(s.rec_lev)); s.sub = sub; s.dt = dt
        json.dump({**json.load(open(os.path.join(M.RT, "presets/01_alto_1.json"))), "enabled": False, "gain": 1.0}, open(W + "/bare.json", "w")); s.scale0 = 0; s.scale0 = s.scale(s.model, "base0")
    def scale(s, m, tag, notes=None, ccs=(50, 80, 115), full=False):
        """The rest of the horn must still play: every second note at three breaths -> how many speak on their own pitch."""
        notes = notes or list(range(s.low, s.high + 1, s.step)); ccs = s.ccs if not full and s.ccs else ccs; ev = []; t = 0.2; want = []
        for c in ccs:
            for n in notes: ev += [[t, 0x90, n, 100], [t, 0xB0, 2, c], [t + 0.36, 0xB0, 2, 0], [t + 0.38, 0x80, n, 0]]; want.append((t, n, c)); t += 0.5
        mp, ep, wp = (f"{s.W}/s{tag}.{e}" for e in ("json", "ev.json", "wav")); json.dump(m, open(mp, "w")); json.dump(ev, open(ep, "w"))
        subprocess.run([M.RT + "/target/release/replay", mp, ep, wp, "--chain", s.W + "/bare.json", "--volume", "0.5"] + M.SIZE, check=True, capture_output=True, timeout=120)
        y, fs = sf.read(wp); good = 0; bad = []
        for t, n, c in want:
            x = y[int((t + 0.16) * fs):int((t + 0.35) * fs)]; f = 440 * 2 ** ((n - 69) / 12); S = np.abs(np.fft.rfft(x * np.hanning(len(x)), 1 << 15)); fr = np.fft.rfftfreq(1 << 15, 1 / fs)
            k = (fr > f * 0.45) & (fr < f * 3.3); pk = fr[k][S[k].argmax()]; h = round(pk / f * 2) / 2; own = S[(fr > f * 0.97) & (fr < f * 1.03)]
            ok = np.sqrt((x ** 2).mean()) > 3e-4 and h in (1, 2, 3) and abs(1200 * np.log2(pk / (f * h))) < 30 and own.max() > 0.05 * S[k].max() and abs(1200 * np.log2(fr[(fr > f * 0.97) & (fr < f * 1.03)][own.argmax()] / f)) < 25
            good += int(bool(ok))
            if not ok: bad.append((n, c))
        return (good, len(want), bad) if full else good
    def build(s, x):
        m = json.loads(json.dumps(s.model)); b = {"breath_lo": 1.0, "breath_span": 1.0}
        for (k, where, lo, hi), v in zip(SPACE, x):
            f = factor(where, lo, hi, v)
            if where == "J": m["params"]["jet"][k] = f
            elif where == "p": m["params"][k] *= f
            elif where in "jl":
                for kk in (("w_min", "w_max") if k == "w" else (k,)): m["params"]["jet" if where == "j" else "lips"][kk] *= f
            elif where == "m": m[k] = min(m[k] * f, 20000.0) if k == "out_lp_hz" else m[k] * f
            else: b[k] = f
        if s.voicing is not None: m["note_voicing"] = s.voicing      # single notes' own embouchure (embouchure.py), once fitted
        return m, b
    def events(s, b):
        ev = M.line(s.sub)
        for e in ev:
            if e[1] == 0xB0 and e[3] > 0: e[3] = int(np.clip(70 * b["breath_lo"] + (e[3] - 70) * b["breath_span"], 30, 127))
        return ev
    def run(s, x, tag):
        m, b = s.build(x); ev = s.events(b); mp, ep, wp = (f"{s.W}/o{tag}.{e}" for e in ("json", "ev.json", "wav")); json.dump(m, open(mp, "w")); json.dump(ev, open(ep, "w"))
        try: subprocess.run([M.RT + "/target/release/replay", mp, ep, wp, "--chain", s.W + "/bare.json", "--volume", "0.5"] + M.SIZE, check=True, capture_output=True, timeout=120); sc = s.scale(m, tag)
        except Exception: return 60.0, {}
        y, fs = sf.read(wp); X, df = A.frames(y, fs); known = M.known(s.sub, ev)[:len(X)]; f0, lev = A.follow(X, df, known); k = min(len(f0), s.n)
        if not np.isfinite(y).all() or (f0 > 0).sum() < 20: return 50.0, {}
        e = envelopes(X[:k], df, np.where(s.rec_f0[:k] > 0, f0[:k], 0.0), s.rec_lev[:k]); d = dist(e, s.target, s.bands)
        both = (known[:k] > 0) & (s.rec_f0[:k] > 0); speak = float((f0[:k][both] > 0).mean()); on = f0[:k] > 0
        cents = float(np.mean(np.abs(1200 * np.log2(f0[:k][on] / known[:k][on]))))
        # a note that jumped a register has lost its fundamental: its share of the harmonics' power
        P = X[:k] ** 2; fund = float(np.median([P[i, int(round(f0[i] / df)) - 1:int(round(f0[i] / df)) + 2].sum() / (P[i, int(100 / df):].sum() + 1e-20) for i in np.nonzero(on)[0]]))
        clip = float(np.abs(y).max()) > 0.98
        cost = d + 25 * max(0.0, 0.92 - speak) + 0.15 * max(0.0, cents - 8) + 30 * max(0.0, 0.03 - fund) + s.wfail * max(0, (s.want if s.want is not None else s.scale0) - sc) + 10 * clip
        return cost, dict(dist=d, speak=speak, cents=cents, fund=fund, scale=sc)
if __name__ == "__main__":
    recording, recp, model, W, outp = sys.argv[1:6]; o = dict(a.split("=") for a in sys.argv[6:]); low, high = int(o.get("low", 49)), int(o.get("high", 80)); gens, pop, secs = int(o.get("gens", 40)), int(o.get("pop", 20)), float(o.get("secs", 22))
    J = Job(recording, json.load(open(recp)), model, W, secs, low, high); x0 = start(SPACE, J.model)
    if "start" in o:      # repair: from an earlier result, every note of the horn at four breaths must speak (owner, 2026-12-07: "67, 68 don't talk properly")
        x0 = np.array(json.load(open(o["start"]))["x"]); J.step, J.ccs, J.wfail = 1, (55, 75, 95, 115), float(o.get("wfail", 1.0)); J.want = (J.high - J.low + 1) * 4
    t = time.time(); c0, i0 = J.run(x0, "base"); print(f"stretch from {J.t0:.1f} s, {secs:.0f} s; one render {time.time() - t:.1f} s; as built: cost {c0:.2f} {i0}", flush=True)
    es = cma.CMAEvolutionStrategy(np.clip(x0, 0.001, 0.999), float(o.get("sigma", 0.12)), dict(bounds=[0, 1], popsize=pop, verbose=-9, seed=1)); best = (c0, x0, i0)
    with ThreadPoolExecutor(10) as ex:
        for g in range(gens):
            xs = es.ask(); rs = list(ex.map(lambda a: J.run(a[1], a[0]), enumerate(xs))); es.tell(xs, [r[0] for r in rs]); j = int(np.argmin([r[0] for r in rs]))
            if rs[j][0] < best[0]: best = (rs[j][0], np.array(xs[j]), rs[j][1])
            print(f"gen {g}: best {best[0]:.2f} {({k: round(v, 3) for k, v in best[2].items()})}", flush=True)
            json.dump(dict(x=list(map(float, best[1])), cost=best[0], info=best[2], factors={k: factor(w, lo, hi, v) for (k, w, lo, hi), v in zip(SPACE, best[1])}), open(outp, "w"), indent=1)
