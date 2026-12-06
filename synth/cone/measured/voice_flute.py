"""The flute's own settings found by playing (mkflute.py builds and plays it): the lip over the embouchure hole, the padded
holes' acoustic length, the jet and the player. The measured tube and holes are not moved.
usage (from synth/cone/measured, PYTHONPATH=..): python voice_flute.py MODEL_OUT.json"""
import sys, json, numpy as np
from concurrent.futures import ThreadPoolExecutor
import mkflute as F
base = json.load(open("../../../rt/alto_v23.json")); tags = iter(range(10 ** 6)); CCS = (40, 70, 100, 127)
G = dict(emb_len=8.4e-3, lip_len=5.7e-3, h=0.64e-3, pM=500.0, t_hole=12.0e-3, t_closed=2.5e-3, air=27.0, cover=0.25, phase=0.2, cut=0.2, growth=0.5, offset=0.1, delta=1.0)
P = dict(vent_g=1.65, vent_h=1.0, g_pp=0.625, g_mf=1.0, g_ff=1.36)
def model(g, p):
    m = F.flute(base, **g); m["params"].update(p); return m
def score(g, p):
    o = F.play(model(g, p), ccs=CCS, tag="v%d" % next(tags)); ok = sum(v[0] == "=" for v in o.values()); cs = [abs(v[1]) for v in o.values() if v[0] == "="]
    return ok - 0.1 * (float(np.mean(cs)) if cs else 100.0)
MOVES = [("g", k, f) for k, fs in (("emb_len", (0.8, 1.25)), ("lip_len", (0.7, 1.4)), ("air", (0.9, 1.1)), ("t_hole", (0.8, 1.25)), ("pM", (0.8, 1.25)), ("phase", (0.85, 1.18)), ("cut", (0.8, 1.25)), ("growth", (0.85, 1.18)), ("offset", (0.5, 2.0)), ("delta", (0.7, 1.4)), ("h", (0.8, 1.25)), ("cover", (0.6, 1.5)), ("t_closed", (0.6, 1.6))) for f in fs] + \
        [("p", k, f) for k, fs in (("vent_g", (0.85, 1.18)), ("vent_h", (0.85, 1.18)), ("g_pp", (0.8, 1.25)), ("g_mf", (0.85, 1.18)), ("g_ff", (0.85, 1.18))) for f in fs]
def moved(g, p, mv):
    g, p = dict(g), dict(p); (g if mv[0] == "g" else p)[mv[1]] *= mv[2]; return g, p
best = score(G, P); print("start", round(best, 1), flush=True)
for it in range(40):
    with ThreadPoolExecutor(8) as ex: S = list(ex.map(lambda mv: score(*moved(G, P, mv)), MOVES))
    i = int(np.argmax(S))
    if S[i] <= best + 0.15: break
    best = S[i]; G, P = moved(G, P, MOVES[i]); print(f"  {MOVES[i][1]} x{MOVES[i][2]} -> {best:.1f}", flush=True)
m = model(G, P); F.show(F.play(m, ccs=CCS)); print({k: round(v, 5) for k, v in G.items()}, {k: round(v, 3) for k, v in P.items()})
json.dump(m, open(sys.argv[1], "w"), indent=1); json.dump(dict(G=G, P=P), open(sys.argv[1] + ".settings", "w"))
