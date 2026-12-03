"""Robust octave vents: for each second-register note, pick the vent (node, radius) that speaks at the octave under
the conditions of live playing: cold attack and slur up from a first-register note, lip relaxed/normal (reed opening
x1.3 / x1.0), at pp, mf, ff = 12 conditions per candidate. -> cone/alto_vents.json"""
import sys, json, numpy as np
from pathlib import Path
from multiprocessing import Pool
sys.path.insert(0, str(Path(__file__).resolve().parent)); import alto as A
HERE = Path(__file__).resolve().parent
g = json.load(open(HERE / "alto_geom.json")); N = g["N"]; order = [tuple(x) for x in g["order"]]
p = json.load(open(HERE / "fit_result_v4.json"))["params"]; fs = A.FS
n = int(0.85 * fs); t = np.arange(n) / fs; SW = int(0.35 * fs)


def score(args):
    k, vn, vr = args; res = []
    hn = np.array([a for a, b in order] + [vn]); hb = np.array([b for a, b in order] + [vr])
    tgt_f = np.zeros(16, np.bool_); tgt_f[:k] = True; tgt_f[15] = True; tgt = A.midi_f(A.FIRST[k] + 12)
    low = np.zeros(16, np.bool_); low[:12] = True                         # first-register note 61, no vent
    for dyn in ("pp", "mf", "ff"):
        for hs in (1.0, 1.3):
            for slur in (False, True):
                env = np.clip(t / 0.02, 0, 1) * p["g_" + dyn] * p["pM"]
                st = np.array([SW], np.int64) if slur else np.zeros(0, np.int64)
                so = tgt_f[None, :].copy() if slur else np.zeros((0, 16), np.bool_)
                out, _ = A.run(N, hn, hb, low if slur else tgt_f, env, p["H_" + dyn] * hs, 2 * np.pi * p["fr"], p["qr_" + dyn], p["pM"], p["a_lo"], 0.0, p["wid"], False, p["a_phys"], st, so)
                seg = out[int(.55 * fs):int(.83 * fs)]
                if not np.isfinite(seg).all() or np.abs(seg).max() < 1e-3: res.append(None); continue
                S = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 18)); f = np.fft.rfftfreq(1 << 18, 1 / fs)
                lo = S[(f > tgt / 2 * 0.9) & (f < tgt / 2 * 1.1)].max(); b = (f > tgt * 0.85) & (f < tgt * 1.15); hi = S[b].max()
                res.append(None if lo > 0.3 * hi else float(1200 * np.log2(f[b][np.argmax(S[b])] / tgt)))
    return k, vn, vr, res


if __name__ == "__main__":
    ks = range(4, 16)
    jobs = [(k, vn, vr) for k in ks for vn in range(12, 124, 4) for vr in (1.0e-3, 1.5e-3, 2.0e-3, 2.8e-3, 3.8e-3)]
    with Pool(12) as pool: R = pool.map(score, jobs, chunksize=4)
    vents = []
    for k in ks:
        cand = []
        for kk, vn, vr, res in R:
            if kk != k: continue
            ok = [c for c in res if c is not None and abs(c) < 60]
            cand.append((-len(ok), np.mean(np.abs(ok)) if ok else 999, vn, vr, res))
        nok, err, vn, vr, res = min(cand)
        print(f"note {A.FIRST[k] + 12}: vent node {vn} r={vr * 1e3:.1f} mm speaks in {-nok}/12 conditions, mean |{err:.0f}| c")
        vents.append(dict(note=A.FIRST[k] + 12, n_open=k, node=vn, radius=vr, ok=-nok, cents=res))
    json.dump(vents, open(HERE / "alto_vents.json", "w"), indent=1)
