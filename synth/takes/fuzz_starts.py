"""Fuzz what no published figure fixes on a horn whose bore is measured: the reed (resonance, stiffness, lay, slit), the
player (lip damping, opening and pressure at three breaths, lip position) and the two register vents (size, places), and
look for settings with which every note speaks cleanly (speaks.py). The bore stays as measured. No per-note embouchure.
usage: fuzz_starts.py MODEL.json LOW HIGH OUT.json [evals=160]
PHYSICAL=1 keeps the reed as wide as the model has it and makes the reed opening grow with the breath (pp <= mf <= ff), as
a player's does."""
import sys, os, json, numpy as np, cma
import speaks as S
m0 = json.load(open(sys.argv[1])); lo, hi = int(sys.argv[2]), int(sys.argv[3]); out = sys.argv[4]; EV = int(sys.argv[5]) if len(sys.argv) > 5 else 160
m0["note_voicing"] = []
P = ["fr", "k_reed", "lay_c", "wid", "qr_pp", "qr_mf", "qr_ff", "H_pp", "H_mf", "H_ff", "g_pp", "g_mf", "g_ff", "lip_pos"]
# log2 of the factor on each, within x0.5 .. x2 (lip damping x0.5 .. x4, lip position 0.7 .. 1.3), then the vents
LO = np.array([-1] * 4 + [-1] * 3 + [-1] * 3 + [-0.5] * 3 + [np.log2(0.7)] + [-0.6, -0.15, -0.15])
HI = np.array([1] * 4 + [2] * 3 + [1] * 3 + [0.5] * 3 + [np.log2(1.3)] + [0.6, 0.15, 0.15])
PHYS = os.environ.get("PHYSICAL") == "1"
if PHYS: LO[P.index("wid")] = HI[P.index("wid")] = 0.0
def build(z):
    v = LO + np.clip(z, 0, 1) * (HI - LO); m = json.loads(json.dumps(m0))
    for k, d in zip(P, v[:len(P)]): m["params"][k] = m0["params"][k] * 2 ** d
    if m["params"]["lay_c"] < 1.0: m["params"]["lay_c"] = 1.0
    if PHYS:
        q = m["params"]; q["H_mf"] = max(q["H_mf"], q["H_pp"]); q["H_ff"] = max(q["H_ff"], q["H_mf"])
    r, b, n = v[len(P):]; N = m["n_cells"]
    m["vents"][0]["node"] = int(round(m0["vents"][0]["node"] * 2 ** b)); m["vents"][1]["node"] = int(round(m0["vents"][1]["node"] * 2 ** n))
    for vv in m["vents"]: vv["radius"] = m0["vents"][0]["radius"] * 2 ** r
    return m
def cost(z):
    m = build(z); r = S.check(m, range(lo, hi + 1)); w = S.wrong(r)
    cs = [c for rows in r.values() for (_, _, v, c) in rows if v == "ok" and c is not None]
    spread = float(np.std(cs)) if len(cs) > 5 else 100.0
    return w + 0.05 * spread, w, spread
z0 = np.where(HI > LO, (0 - LO) / np.where(HI > LO, HI - LO, 1), 0.5); c0 = cost(z0); print("as is (no per-note embouchure):", c0, flush=True)
es = cma.CMAEvolutionStrategy(list(z0), 0.2, dict(bounds=[0, 1], popsize=10, verbose=-9, seed=5)); best = (c0[0], z0, c0); n = 0
while n < EV:
    Z = es.ask(); C = [cost(z) for z in Z]; n += len(Z); es.tell(Z, [c[0] for c in C])
    for z, c in zip(Z, C):
        if c[0] < best[0]: best = (c[0], z, c); json.dump(build(z), open(out, "w"), indent=1)
    print(f"{n} evals: best {best[2][1]} wrong, spread {best[2][2]:.0f} c; this round {min(c[1] for c in C)}..{max(c[1] for c in C)}", flush=True)
v = LO + np.clip(best[1], 0, 1) * (HI - LO); print("factors:", {k: round(2 ** d, 3) for k, d in zip(P + ["vent_r", "body", "neck"], v)})
