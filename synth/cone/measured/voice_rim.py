"""Tune and voice a kaval or a ney (mkrim.py) by playing: first the rim opening, its length, the wall and how far a half
hole is open, for every note in its register and as near in tune as the tube allows; then the tuning table takes the
rest (the engine plays each note that much off, as on the other horns).
usage (from synth/cone/measured, PYTHONPATH=..): python voice_rim.py kaval|ney|quena MODEL_OUT.json
OPENHORN_RT: another rt folder whose target/release/replay plays (a build not yet installed)."""
import sys, json, numpy as np
from concurrent.futures import ThreadPoolExecutor
import mkrim as R, clarinet_model as _M, os
if os.environ.get("OPENHORN_RT"): _M.RT = os.environ["OPENHORN_RT"]
kind = sys.argv[1]; base = json.load(open("../../../rt/flute_v1.json")); sp = R.SPEC[kind]; NOTES = list(range(sp["low"], sp["top"] + 1)); tags = iter(range(10 ** 6)); CCS = (60, 110)
G = dict(wall=4.0e-3, open_part=0.3, emb_len=3.0e-3 if kind == "kaval" else 8.0e-3, lip_len=0.0, half_open=0.25 if "window_mm2" in sp else 0.5, air=27.0)
def cents(g, ccs=CCS):
    o = R.play(kind, R.rim(kind, base, **g), ccs=ccs, tag="v%d" % next(tags)); return o
def score(g):
    o = cents(g); c = np.array([[o[(n, cc)][1] if o[(n, cc)][0] != "-" else 400.0 for n in NOTES] for cc in CCS]); c = np.clip(c, -400, 400)
    return -float(np.mean(np.abs(c - np.median(c)) + 0.3 * np.abs(c))) - 3.0 * sum(v[0] != "=" for v in o.values())
MOVES = [(k, f) for k, fs in (("emb_len", (0.7, 1.4)), ("open_part", (0.75, 1.33)), ("wall", (0.75, 1.33)), ("half_open", (0.7, 1.3)), ("phase", (0.85, 1.18)), ("vent_gx", (0.8, 1.25)), ("pM", (0.8, 1.25)), ("h", (0.8, 1.25))) for f in fs]
def moved(g, mv):
    g = dict(g); g[mv[0]] = g.get(mv[0], dict(phase=base["params"]["jet"]["phase"], vent_gx=1.0, pM=base["params"]["pM"], h=sp.get("jet", {}).get("h", base["params"]["jet"]["h"])).get(mv[0])) * mv[1]; return g
def build(g, **kw):
    g = dict(g); vg = g.pop("vent_gx", 1.0); m = R.rim(kind, base, **g, **kw); m["params"]["vent_g"] = base["params"]["vent_g"] * vg; return m
_rim = R.rim
def rim2(kind_, base_, **g):
    vg = g.pop("vent_gx", 1.0); m = _rim(kind_, base_, **g); m["params"]["vent_g"] = base_["params"]["vent_g"] * vg; return m
R.rim = rim2
best = score(G); print("start", round(best, 1), flush=True)
for it in range(30):
    with ThreadPoolExecutor(8) as ex: Sc = list(ex.map(lambda mv: score(moved(G, mv)), MOVES))
    i = int(np.argmax(Sc))
    if Sc[i] <= best + 0.3: break
    best = Sc[i]; G = moved(G, MOVES[i]); print(f"  {MOVES[i][0]} x{MOVES[i][1]} -> {best:.1f}", flush=True)
o = cents(G, ccs=(90,)); tune = [0.0] * (sp["top"] - sp["low"] + 1)
for n in NOTES:
    if o[(n, 90)][0] != "-": tune[n - sp["low"]] = float(np.clip(o[(n, 90)][1], -300, 300))
m = R.rim(kind, base, **G, tune=tune); o = R.play(kind, m); R.show(kind, o)
print({k: round(v, 5) for k, v in G.items()}); print("tuning table", [round(t) for t in tune])
json.dump(m, open(sys.argv[2], "w"), indent=1); json.dump(G, open(sys.argv[2] + ".settings", "w"))
