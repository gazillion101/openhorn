"""Calibrate the dimensions we do not know well enough, inside their uncertainty, on what is known of every real alto: its
registers are in tune with each other (Postma's intonation charts: notes within about 20 cents). Free: the neck's bore scale
(digitised to about 2 %), the reed's compliance, the mouthpiece's place on the cork (players differ by a centimetre), the
height of air in a closed tone hole. The lowest note is kept by the air temperature; the tone holes are placed again each time.
Cost: mean square of the octave stretch over the 16 first-register fingerings (cents^2), plus the temperature leaving 24-34 C.
usage (from synth/cone): python measured/calibrate.py OUT.json"""
import sys, json, numpy as np, cma
from multiprocessing import Pool
import align as G
import alto as A
LO = np.array([1.00, 0.5e-6, 11.5e-3, 2e-3]); HI = np.array([1.04, 3.0e-6, 31.5e-3, 8e-3])
def decode(z): return LO + np.clip(z, 0, 1) * (HI - LO)
def cost(z):
    s, vr, cyl, tc = decode(z); G.NECK["cal"] = lambda x, s=s: s if x < 0.20 else s - (s - 1) * min((x - 0.20) / 0.05, 1.0)
    try: name, air, out = G.run(("", dict(neck="cal", reed=vr, cyl=cyl, tclosed=tc)))
    except Exception: return 1e4, None, None
    o = np.array(out); return float(np.mean(o ** 2) + 30 * max(24 - air, 0, air - 34) ** 2), air, out
if __name__ == "__main__":
    es = cma.CMAEvolutionStrategy([0.6, 0.3, 0.5, 0.3], 0.25, dict(bounds=[0, 1], popsize=8, verbose=-9, seed=3)); best = (1e9,)
    with Pool(8) as pool:
        for it in range(9):
            zs = es.ask(); R = pool.map(cost, zs); es.tell(zs, [r[0] for r in R])
            for z, r in zip(zs, R):
                if r[0] < best[0]: best = (r[0], decode(z), r[1], r[2])
            s, vr, cyl, tc = best[1]; print(f"gen {it}: rms stretch {np.sqrt(best[0]):.1f} c | neck x{s:.3f}, reed {vr * 1e6:.2f} cc, cylinder {cyl * 1000:.1f} mm, closed chimney {tc * 1000:.1f} mm, air {best[2]:.1f} C |", " ".join(f"{v:+.0f}" for v in best[3]), flush=True)
    json.dump(dict(neck=float(best[1][0]), reed=float(best[1][1]), cyl=float(best[1][2]), tclosed=float(best[1][3]), air=best[2], stretch=best[3]), open(sys.argv[1], "w"))
