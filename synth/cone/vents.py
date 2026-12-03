"""Second register: for each fingering k (note FIRST[k]+12), find an octave vent (node, radius) that makes the
model overblow to the octave at pp, mf and ff. A real sax has two vents and the player's help; ours has one per note.
-> cone/alto_vents.json"""
import sys, json, numpy as np
from pathlib import Path
from multiprocessing import Pool
sys.path.insert(0, str(Path(__file__).resolve().parent)); import alto as A
HERE = Path(__file__).resolve().parent
g = json.load(open(HERE / "alto_geom.json")); N = g["N"]; order = [tuple(x) for x in g["order"]]
p = json.load(open(HERE / "fit_result_v4.json"))["params"]; fs = A.FS
n = int(0.6 * fs); t = np.arange(n) / fs


def score(args):
    k, vn, vr = args; res = []
    hn = np.array([a for a, b in order] + [vn]); hb = np.array([b for a, b in order] + [vr])
    ho = np.zeros(16, np.bool_); ho[:k] = True; ho[15] = True; tgt = A.midi_f(A.FIRST[k] + 12)
    for dyn in ("pp", "mf", "ff"):
        env = np.clip(t / 0.02, 0, 1) * p["g_" + dyn] * p["pM"]
        out, _ = A.run(N, hn, hb, ho, env, p["H_" + dyn], 2 * np.pi * p["fr"], p["qr_" + dyn], p["pM"], p["a_lo"], 0.0, p["wid"], False, p["a_phys"])
        seg = out[int(.3 * fs):int(.58 * fs)]
        if not np.isfinite(seg).all() or np.abs(seg).max() < 1e-3: res.append(None); continue
        S = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 18)); f = np.fft.rfftfreq(1 << 18, 1 / fs)
        lo = S[(f > tgt / 2 * 0.9) & (f < tgt / 2 * 1.1)].max(); b = (f > tgt * 0.85) & (f < tgt * 1.15); hi = S[b].max()
        res.append(None if lo > 0.3 * hi else float(1200 * np.log2(f[b][np.argmax(S[b])] / tgt)))
    return k, vn, vr, res


if __name__ == "__main__":
    jobs = [(k, vn, vr) for k in range(4, 16) for vn in range(16, 124, 4) for vr in (1.0e-3, 1.5e-3, 2.0e-3, 2.8e-3)]
    with Pool(12) as pool: R = pool.map(score, jobs, chunksize=8)
    vents = []
    for k in range(4, 16):
        cand = [(sum(abs(c) for c in res) / 3 + 15 * (max(res) - min(res) > 40), vn, vr, res) for kk, vn, vr, res in R if kk == k and all(c is not None for c in res)]
        if not cand: print(f"note {A.FIRST[k] + 12}: NO vent works at all three dynamics"); vents.append(None); continue
        s, vn, vr, res = min(cand)
        print(f"note {A.FIRST[k] + 12} (fingering of {A.FIRST[k]}): vent node {vn} (x={vn * A.DX * 100:.0f} cm) r={vr * 1e3:.1f} mm  cents pp/mf/ff {[round(c) for c in res]}  ({len(cand)} candidates)")
        vents.append(dict(note=A.FIRST[k] + 12, n_open=k, node=vn, radius=vr, cents=res))
    json.dump(vents, open(HERE / "alto_vents.json", "w"), indent=1)
