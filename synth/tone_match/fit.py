"""Fit a preset's EQ (and turn down what the EQ cannot reach) so that our horn, playing the recording's line, has the
recording's spectral envelope. usage: python fit.py REC.json MODEL.json WORKDIR START_PRESET.json OUT_PRESET.json NAME INSTRUMENT"""
import sys, json, numpy as np
from scipy.optimize import least_squares
import analyse as A, match as M
FS = 48000.0
def peak_db(f, f0, g, q):
    """The chain's peaking band (the usual cookbook biquad): dB at f."""
    a = 10 ** (g / 40); w = 2 * np.pi * f0 / FS; al = np.sin(w) / (2 * q); z = np.exp(-1j * 2 * np.pi * np.asarray(f) / FS)
    return 20 * np.log10(np.abs(((1 + al * a) - 2 * np.cos(w) * z + (1 - al * a) * z * z) / ((1 + al / a) - 2 * np.cos(w) * z + (1 - al / a) * z * z)))
def eq_db(f, eq): return sum(peak_db(f, *b) for b in eq)
def fit_eq(f, want, start):
    x0 = np.array([[np.log(b[0]), b[1], b[2]] for b in start]).ravel(); lo = np.tile([np.log(100), -12, 0.4], 5); hi = np.tile([np.log(9000), 12, 3.0], 5)
    def res(x): return eq_db(f, [[np.exp(x[3 * i]), x[3 * i + 1], x[3 * i + 2]] for i in range(5)]) - want - x[-1]
    best = None
    for seed in range(8):
        rng = np.random.default_rng(seed); s = np.clip(x0 + (0 if seed == 0 else rng.normal(0, [0.6, 4, 0.5] * 5)), lo + 1e-6, hi - 1e-6)
        r = least_squares(res, np.append(s, 0.0), bounds=(np.append(lo, -40), np.append(hi, 40)))
        if best is None or r.cost < best.cost: best = r
    x = best.x; return sorted([[float(np.exp(x[3 * i])), float(x[3 * i + 1]), float(x[3 * i + 2])] for i in range(5)])
if __name__ == "__main__":
    rec = json.load(open(sys.argv[1])); model, W, start, outp, name, inst = sys.argv[2:8]; p = json.load(open(start)); p.pop("size", None); p.update(name=name, instrument=inst)
    ev = M.line(rec); json.dump(ev, open(W + "/line.json", "w")); known = M.known(rec, ev); bands = np.array(rec["bands"])
    # what the EQ cannot reach: the exciter and the breath-opened filter put 20 dB too much above 3 kHz
    p.update(enh_drive_breath=8.0, enh_wet=0.5, filt_lo_hz=1200.0, filt_hi_hz=7000.0, noise=0.03)
    for it in range(5):
        json.dump(p, open(outp, "w"), indent=1); M.render(model, W + "/line.json", outp, W + "/fit.wav"); a = A.analyse(W + "/fit.wav", known=known)
        ok = [i for i, (x, y) in enumerate(zip(a["envelope"], rec["envelope"])) if x is not None and y is not None and 120 <= bands[i] <= 9000]
        d = np.array([rec["envelope"][i] - a["envelope"][i] for i in ok]); d -= d.mean(); print(f"pass {it}: distance {np.sqrt((d ** 2).mean()):.1f} dB; still wanted by band: " + " ".join(f"{x:+.0f}" for x in d), flush=True)
        if it == 4: break
        p["eq"] = fit_eq(bands[ok], eq_db(bands[ok], p["eq"]) + 0.8 * d, p["eq"])
    print("growl: recording %.2f, ours %.2f" % (rec["rough"], a["rough"])); print("eq", [[round(b[0]), round(b[1], 1), round(b[2], 2)] for b in p["eq"]])
