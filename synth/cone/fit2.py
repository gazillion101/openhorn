"""Fit alto2 (distributed reed, curved lay, lip) to the Iowa harmonic profiles. Parameters = the knob layout:
reed (E, cut, damping), mouthpiece (tip opening, lay curve), bore losses, player (lip position/stiffness; per dynamic:
breath pressure, lip pre-load, lip damping). usage: fit2.py [generations] -> cone/fit2_result.json"""
import sys, json, time, numpy as np, cma
from pathlib import Path
from multiprocessing import Pool
sys.path.insert(0, str(Path(__file__).resolve().parent))
import alto as A, alto2 as A2, reed as R, spec

HERE = Path(__file__).resolve().parent
P = [("E", 2e9, 8e9, True), ("cut", 1.2, 2.4, False), ("zeta", 0.01, 0.2, True),
     ("tip_open", 1.0e-3, 2.4e-3, False), ("curve", 1.5, 3.0, False),
     ("a_phys", 0.5, 2.0, True), ("a_lo", 0.01, 0.5, True), ("slit", 6e-3, 14e-3, False),
     ("x_lip", 0.4, 0.8, False), ("k_lip", 300., 6000., True)]
for d in ("pp", "mf", "ff"):
    P += [("pm_" + d, 800., 8000., True), ("dlip_" + d, 0.1e-3, 1.6e-3, False), ("rlip_" + d, 0.05, 5.0, True)]
NOTES = [49, 52, 55, 57, 60, 62, 64]; DYNS = ("pp", "mf", "ff"); NH = 12


def decode(z):
    z = np.clip(z, 0, 1)
    return {n: float(np.exp(np.log(lo) + v * (np.log(hi) - np.log(lo)))) if lg else float(lo + v * (hi - lo)) for (n, lo, hi, lg), v in zip(P, z)}


_M = _T = None
def _init():
    global _M, _T
    g = json.load(open(HERE / "alto_geom.json")); _M = A2.Alto2((g["N"], [tuple(x) for x in g["order"]]))
    _T = json.load(open(HERE / "targets.json"))


def reed_of(p): return R.build(E=p["E"], b_heel=1.8e-3, cut=p["cut"], zeta=p["zeta"], tip_open=p["tip_open"], curve=p["curve"], x_lip=p["x_lip"])


def simulate(p, midi, dyn, rd=None, dur=0.6):
    fs = A.FS; n = int(dur * fs); t = np.arange(n) / fs
    out, _, _ = _M.note(midi, np.clip(t / 0.02, 0, 1) * p["pm_" + dyn], d_lip=p["dlip_" + dyn], k_lip=p["k_lip"], r_lip=p["rlip_" + dyn],
                        a_lo=p["a_lo"], a_phys=p["a_phys"], slit=p["slit"], reed=rd or reed_of(p))
    return out


def note_loss(p, midi, dyn, rd):
    out = simulate(p, midi, dyn, rd); fs = A.FS
    if not np.isfinite(out).all(): return 45.0
    r = spec.harm(out[int(0.3 * fs):int(0.58 * fs)], fs, A.midi_f(midi), NH)
    if r is None: return 40.0
    f0, H, frac = r; cents = 1200 * np.log2(f0 / A.midi_f(midi))
    tgt = np.array(_T[f"{midi}_{dyn}"]["H"][:NH])
    share = lambda h: 10 * np.log10(10 ** (h[0] / 10) / (10 ** (h / 10)).sum())
    if frac < 0.5 or abs(cents) > 150: return 35.0
    return float(np.mean(np.minimum(np.abs(H - tgt), 25))) + 0.6 * min(abs(share(H) - share(tgt)), 25) + 0.03 * min(abs(cents), 100)


def loss(z):
    p = decode(z); rd = reed_of(p)
    return float(np.mean([note_loss(p, m, d, rd) for m in NOTES for d in DYNS]))


if __name__ == "__main__":
    gens = int(sys.argv[1]) if len(sys.argv) > 1 else 80
    es = cma.CMAEvolutionStrategy(np.full(len(P), 0.5), 0.3, {"bounds": [0, 1], "popsize": 24, "seed": 5, "verbose": -9})
    best = (1e9, None); t0 = time.time()
    with Pool(12, initializer=_init) as pool:
        for g in range(gens):
            X = es.ask(); F = pool.map(loss, X); es.tell(X, F); i = int(np.argmin(F))
            if F[i] < best[0]: best = (F[i], X[i])
            print(f"gen {g:3d}  best {best[0]:6.2f}  gen-median {np.median(F):6.2f}  ({time.time() - t0:.0f}s)", flush=True)
            json.dump(dict(version="v5: distributed reed + lay + lip", loss=best[0], z=list(map(float, best[1])), params=decode(best[1])), open(HERE / "fit2_result.json", "w"), indent=1)
    print("DONE")
