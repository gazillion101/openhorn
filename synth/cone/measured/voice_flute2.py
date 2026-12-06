"""Second pass on the flute's jet and player, by playing: besides every note speaking in its register when tongued, an
octave slur must land in the upper register, and the tone must have a flute's harmonics (a strong second, a weaker
third: a jet aimed off the edge), not a square wave's.
usage (from synth/cone/measured, PYTHONPATH=..): python voice_flute2.py SETTINGS_IN.json MODEL_OUT.json"""
import sys, json, numpy as np
from concurrent.futures import ThreadPoolExecutor
import mkflute as F, flute_diag as D
base = json.load(open("../../../rt/alto_v23.json")); tags = iter(range(10 ** 6)); CCS = (40, 70, 100, 127)
S = json.load(open(sys.argv[1])); G, P = S["G"], S["P"]
def model(g, p):
    m = F.flute(base, **g); m["params"].update(p); return m
def measure(g, p):
    m = model(g, p); t = next(tags)
    o = F.play(m, ccs=CCS, tag="x%d" % t); ok = sum(v[0] == "=" for v in o.values()); cs = [abs(v[1]) for v in o.values() if v[0] == "="]
    sl = sum(D.slur(m, n - 12, n, cc, tag="x%d" % t) == "=" for cc in (50, 90, 127) for n in range(74, 86, 2))
    st = sum(D.slur(m, n - 2, n, cc, tag="x%d" % t) == "=" for cc in (60, 110) for n in (74, 75, 76, 78))
    hp = 0.0
    for n in (62, 67, 72, 79):
        _, H, _ = D.harmonics(m, n, 90, tag="x%d" % t); hp += max(-12 - H[1], 0) + max(H[2] + 8, 0) + max(H[4] + 18, 0)     # second above -12 dB, third below -8, fifth below -18
    return ok, sl, st, hp, float(np.mean(cs)) if cs else 100.0
def score(g, p):
    ok, sl, st, hp, c = measure(g, p); return ok + 2.0 * sl + 2.0 * st - 0.25 * hp - 0.1 * c
MOVES = [("g", k, f) for k, fs in (("pM", (0.85, 1.18)), ("phase", (0.85, 1.18)), ("cut", (0.8, 1.25)), ("growth", (0.8, 1.2)), ("angle", (0.6, 1.6)), ("delta", (0.7, 1.4)), ("h", (0.8, 1.25)), ("vena", (0.8, 1.2))) for f in fs] + \
        [("p", k, f) for k, fs in (("vent_g", (0.85, 1.18)), ("vent_h", (0.8, 1.2)), ("g_pp", (0.85, 1.18)), ("g_ff", (0.9, 1.1)), ("low_g", (0.85, 1.18))) for f in fs]
def moved(g, p, mv):
    g, p = dict(g), dict(p); (g if mv[0] == "g" else p)[mv[1]] = (g if mv[0] == "g" else p).get(mv[1], 0.6 if mv[1] == "vena" else 1.0) * mv[2]; return g, p
G.pop("offset", None); G.setdefault("angle", 2.0)
best = score(G, P); print("start", round(best, 1), measure(G, P), flush=True)
for it in range(40):
    with ThreadPoolExecutor(8) as ex: Sc = list(ex.map(lambda mv: score(*moved(G, P, mv)), MOVES))
    i = int(np.argmax(Sc))
    if Sc[i] <= best + 0.2: break
    best = Sc[i]; G, P = moved(G, P, MOVES[i]); print(f"  {MOVES[i][1]} x{MOVES[i][2]} -> {best:.1f}", flush=True)
m = model(G, P); print("tongued, octave slurs of 18, step slurs of 8, harmonic penalty, mean cents:", measure(G, P)); F.show(F.play(m, ccs=CCS))
for n in (60, 67, 72, 76, 81, 84): print(n, D.harmonics(m, n, 90))
print({k: round(v, 5) for k, v in G.items()}, {k: round(v, 3) for k, v in P.items()})
json.dump(m, open(sys.argv[2], "w"), indent=1); json.dump(dict(G=G, P=P), open(sys.argv[2] + ".settings", "w"))
