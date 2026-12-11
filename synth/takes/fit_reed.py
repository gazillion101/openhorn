"""Fit a horn's player around a measured reed. The reed's resonance and stiffness are taken from the published figures
(set with --fr and --k; the tenor's: Munoz Arancon et al. 2016, JASA 139, 2754, measured while playing: 672 Hz,
4.8e6 Pa/m, damping 0.88; also used by Colinot et al. 2021 for the alto); the lip stays where those were measured
(lip_pos 1) and the reed as wide as the model has it. Free: the breath pressures and reed openings at three breaths
(the opening growing with the breath, as a player's does), the lip damping at three breaths (0.5 .. 1.5 around the
measured 0.88) and the two register vents (size and places), which no figure fixes.
Cost: the start check (speaks.weighted: every note started five ways at three breaths) plus 0.2 times the steady fit
of tune_reed.py (pitch of every note, cold and slurred, at three breaths; loudness held to the starting horn's).
Run from rt/:  python ../synth/takes/fit_reed.py HORN.json OUT.json [evals=150] [--fr 672] [--k 4.8e6]
Ours, to confirm (2026-12-10): the weights (0.2; speaks.LOW_W), the ranges, and that the horn's other settings
(low-note voicing, palm keys) stay as they are."""
import sys, os, json, numpy as np, cma
from multiprocessing import Pool
sys.path.insert(0, os.path.dirname(__file__))
import speaks as SP, tune_reed as TR
arg = lambda k, d: float(sys.argv[sys.argv.index(k) + 1]) if k in sys.argv else d
m0 = json.load(open(sys.argv[1])); out = sys.argv[2]
EV = int(sys.argv[3]) if len(sys.argv) > 3 and sys.argv[3].isdigit() else 150
FR, K = arg("--fr", 672.0), arg("--k", 4.8e6)
m0["note_voicing"] = []
lo, hi = 44, 76                 # the tenor's range as speaks.py checks it (horn numbering)
REF = None             # the loudness to hold: the horn as it was (set in __main__)

# x: g_pp, g_mf, g_ff (log2 factor, +-1), H_pp (log2 factor, +-2), H_mf/H_pp, H_ff/H_mf (log2 ratio 0 .. 2),
#    qr_pp, qr_mf, qr_ff (absolute 0.5 .. 1.5), lay_c (log2 factor +-1), vent radius (log2 +-0.6), vent nodes (log2 +-0.15)
LO = np.array([-1, -1, -1, -2, 0, 0, 0.5, 0.5, 0.5, -1, -0.6, -0.15, -0.15])
HI = np.array([1, 1, 1, 2, 2, 2, 1.5, 1.5, 1.5, 1, 0.6, 0.15, 0.15])
LO[9] = HI[9] = 0.0     # lay_c: unused with the published contact (Params::contact_kc)


def build(z):
    v = LO + np.clip(z, 0, 1) * (HI - LO); m = json.loads(json.dumps(m0)); p = m["params"]; q = m0["params"]
    p["fr"], p["k_reed"], p["lip_pos"], p["contact_kc"] = FR, K, 1.0, 100.0     # the published reed and its contact
    for k, d in zip(("g_pp", "g_mf", "g_ff"), v[:3]): p[k] = q[k] * 2 ** d
    p["H_pp"] = q["H_pp"] * 2 ** v[3]; p["H_mf"] = p["H_pp"] * 2 ** v[4]; p["H_ff"] = p["H_mf"] * 2 ** v[5]
    p["qr_pp"], p["qr_mf"], p["qr_ff"] = (float(x) for x in v[6:9])
    p["lay_c"] = max(1.0, q["lay_c"] * 2 ** v[9])
    for vv in m["vents"]: vv["radius"] = m0["vents"][0]["radius"] * 2 ** v[10]
    m["vents"][0]["node"] = int(round(m0["vents"][0]["node"] * 2 ** v[11])); m["vents"][1]["node"] = int(round(m0["vents"][1]["node"] * 2 ** v[12]))
    return m


def steady(a):
    """The steady fit of one horn (one long render, so the candidates of a round run side by side): (pitch rms, loudness rms)."""
    m, ref = a; pitch = TR.cost(TR.play(m)); lv = np.mean([(TR.DB * min(abs(TR.LV.get(k, -99) - v), 25.0)) ** 2 for k, v in ref.items()])
    return pitch, float(lv)


def costs(Z, pool):
    M = [build(z) for z in Z]; S = pool.map(steady, [(m, REF) for m in M]); out = []
    for m, (pitch, lv) in zip(M, S):
        w = SP.weighted(SP.check(m, range(lo, hi + 1)), lo)
        out.append((w + 0.2 * float(np.sqrt(pitch ** 2 + lv)), w, pitch, float(np.sqrt(lv) / TR.DB)))
    return out


def z_of(m):
    """The starting point: the horn's own settings where they fit in the ranges."""
    q = m["params"]; v = np.array([0, 0, 0, 0, np.log2(q["H_mf"] / q["H_pp"]), np.log2(q["H_ff"] / q["H_mf"]),
                                   q["qr_pp"], q["qr_mf"], q["qr_ff"], 0, 0, 0, 0], float)
    return np.clip((v - LO) / np.where(HI > LO, HI - LO, 1.0), 0, 1)


if __name__ == "__main__":
    TR.init(); TR.play(m0); REF = dict(TR.LV)
    pool = Pool(10, TR.init); z0 = z_of(m0); c0 = costs([z0], pool)[0]
    print(f"start (measured reed {FR:.0f} Hz, {K:.2g} Pa/m): cost {c0[0]:.1f}, starts {c0[1]:.2f}, pitch {c0[2]:.1f} c, loudness {c0[3]:.1f} dB", flush=True)
    es = cma.CMAEvolutionStrategy(list(z0), 0.25, dict(bounds=[0, 1], popsize=10, verbose=-9, seed=7)); best = (c0[0], z0, c0); n = 0
    json.dump(build(z0), open(out, "w"), indent=1)
    while n < EV:
        Z = es.ask(); C = costs(Z, pool); n += len(Z); es.tell(Z, [c[0] for c in C])
        for z, c in zip(Z, C):
            if c[0] < best[0]: best = (c[0], z, c); json.dump(build(z), open(out, "w"), indent=1)
        b = best[2]; print(f"{n} evals: cost {b[0]:.1f}, starts {b[1]:.2f}, pitch {b[2]:.1f} c, loudness {b[3]:.1f} dB", flush=True)
    p = build(best[1])["params"]
    print("best:", {k: round(p[k], 6) for k in ("g_pp", "g_mf", "g_ff", "H_pp", "H_mf", "H_ff", "qr_pp", "qr_mf", "qr_ff", "lay_c")},
          "vents:", build(best[1])["vents"])
