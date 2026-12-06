"""Voice a brass draft (mkbrass.py) by playing: the lips and the blowing pressure, for every note on its partial; then the
tube's length for the pitch as a whole; then the tuning table takes the rest.
usage (from synth/cone/measured, PYTHONPATH=..): python voice_brass.py trumpet|trombone|horn|tuba MODEL_OUT.json"""
import sys, json, numpy as np
from concurrent.futures import ThreadPoolExecutor
import mkbrass as B
kind = sys.argv[1]; base = json.load(open("../../../rt/alto_v23.json")); sp = B.SPEC[kind]; NOTES = list(range(sp["low"], sp["top"] + 1)); tags = iter(range(10 ** 6)); CCS = (60, 110)
G = dict(ratio=0.9, q=7.0, mu=9.0, h0=0.5e-3, rise=1.0, narrow=0.0, pM=sp["pM"], scale=1.0)
def played(g, ccs=CCS): return B.play(kind, B.horn(kind, base, **g), ccs=ccs, tag="w%s%d" % (kind[:2], next(tags)))
def score(g):
    o = played(g); c = np.array([o[(n, cc)][1] if o[(n, cc)][0] == "=" else 150.0 for cc in CCS for n in NOTES])
    return -float(np.mean(np.abs(c - np.median(c)))) / 10 - 3.0 * sum(v[0] != "=" for v in o.values())
MOVES = [(k, f) for k, fs in (("ratio", (0.93, 1.07)), ("q", (0.7, 1.4)), ("mu", (0.6, 1.6)), ("h0", (0.6, 1.6)), ("pM", (0.7, 1.4))) for f in fs] + [("rise", -0.25), ("rise", 0.25), ("narrow", -0.3), ("narrow", 0.3)]
def moved(g, mv):
    g = dict(g); g[mv[0]] = max(g[mv[0]] + mv[1], 0.0) if mv[0] in ("rise", "narrow") else g[mv[0]] * mv[1]; return g
best = score(G); print("start", round(best, 1), flush=True)
for it in range(25):
    with ThreadPoolExecutor(9) as ex: Sc = list(ex.map(lambda mv: score(moved(G, mv)), MOVES))
    i = int(np.argmax(Sc))
    if Sc[i] <= best + 0.3: break
    best = Sc[i]; G = moved(G, MOVES[i]); print(f"  {MOVES[i][0]} {MOVES[i][1]} -> {best:.1f}", flush=True)
o = played(G, ccs=(90,)); c = [o[(n, 90)][1] for n in NOTES if o[(n, 90)][0] == "="]
if c: G["scale"] = float(2 ** (np.median(c) / 1200))          # the tube as a whole to pitch (the tuning slide)
o = played(G, ccs=(90,)); tune = [float(np.clip(o[(n, 90)][1], -250, 250)) if o[(n, 90)][0] != "-" else 0.0 for n in NOTES]
m = B.horn(kind, base, **G, tune=tune); o = B.play(kind, m); B.show(kind, o)
print({k: round(v, 5) for k, v in G.items()}); print("tuning table", [round(t) for t in tune])
json.dump(m, open(sys.argv[2], "w"), indent=1); json.dump(G, open(sys.argv[2] + ".settings", "w"))
