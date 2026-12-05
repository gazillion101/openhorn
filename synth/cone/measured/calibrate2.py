"""Calibrate a horn's poorly known dimensions inside their uncertainty (see duct.py). With measured resonances of a real
instrument of that kind (soprano, tenor): against them, the model in the measured state (reed replaced by a seal): octave
stretch per fingering, and how the first resonance sits against the note (its mean left free: the laboratory's temperature
is not given). Without (alto): the stretch as small as possible.
usage (from synth/cone/measured, PYTHONPATH=..:.): python calibrate2.py soprano|alto|tenor OUT.json"""
import sys, json, numpy as np, cma
from multiprocessing import Pool
import duct, alto as A
NAME = sys.argv[1]; LO = np.array([0.98, 0.3, -10e-3, 1e-3]); HI = np.array([1.05, 2.0, 12e-3, 8e-3])     # neck scale, reed compliance x published, cork place against the design, closed-hole height
def decode(z): return LO + np.clip(z, 0, 1) * (HI - LO)
def cost(z):
    hn = duct.Horn(NAME); h = hn.h; s, vr, dc, tc = decode(z); kw = dict(neck=s, reed=vr * h["reed"], cyl=max(h["design"] + dc, 0.0), tclosed=tc)
    try:
        b = hn.build(**kw); N, order = hn.tune(b, hn.holes0, quick=True); air = b["air_c"]
        if h["meas"] and len(sys.argv) < 4:        # a third argument: ignore the measurements, make the stretch small
            bs = hn.build(shut=True, **kw); bs["air_c"] = air; pk = hn.peaks(bs, N, order); ks = sorted(h["meas"])
            st = np.array([1200 * np.log2(pk[k][1] / pk[k][0] / 2) - 1200 * np.log2(h["meas"][k][1] / h["meas"][k][0] / 2) for k in ks])
            f1 = np.array([1200 * np.log2(pk[k][0] / h["meas"][k][0]) for k in ks]); f1 = f1 - f1.mean()
            c = float(np.mean(st ** 2) + np.mean(f1 ** 2)); rep = (list(map(float, st)), list(map(float, f1)))
        else:
            pk = hn.peaks(b, N, order); st = np.array([1200 * np.log2(p[1] / p[0] / 2) for p in pk]); c = float(np.mean(st ** 2)); rep = (list(map(float, st)), [])
    except Exception as e: return 1e4, None, None
    return c + 30 * max(22 - air, 0, air - 34) ** 2, air, rep
if __name__ == "__main__":
    es = cma.CMAEvolutionStrategy([0.4, 0.4, 0.45, 0.4], 0.25, dict(bounds=[0, 1], popsize=8, verbose=-9, seed=3)); best = (1e9,)
    with Pool(8) as pool:
        for it in range(10):
            zs = es.ask(); R = pool.map(cost, zs); es.tell(zs, [r[0] for r in R])
            for z, r in zip(zs, R):
                if r[0] < best[0]: best = (r[0], decode(z), r[1], r[2])
            s, vr, dc, tc = best[1]; print(f"gen {it}: rms {np.sqrt(best[0]):.1f} c | neck x{s:.3f}, reed x{vr:.2f}, cork {dc * 1000:+.1f} mm, closed hole {tc * 1000:.1f} mm, air {best[2]:.1f} C | stretch {'err' if duct.H[NAME]['meas'] else ''}: " + " ".join(f"{v:+.0f}" for v in best[3][0]) + (" | f1: " + " ".join(f"{v:+.0f}" for v in best[3][1]) if best[3][1] else ""), flush=True)
    hn = duct.Horn(NAME); json.dump(dict(neck=float(best[1][0]), reed=float(best[1][1] * hn.h["reed"]), cyl=float(max(hn.h["design"] + best[1][2], 0.0)), tclosed=float(best[1][3]), air=best[2]), open(sys.argv[2], "w"))
