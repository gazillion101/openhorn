"""The clarinet, whole: the horn on its measurements (mkclarinet.py), a reed and player steadied by playing, the register
vent's place and size, then the holes voiced by how their notes play in both registers (as voice2.py does for the saxophones).
usage (from synth/cone/measured, PYTHONPATH=..): python voice_clarinet.py REED_MODEL.json GEOM_OUT.json MODEL_OUT.json [rounds]"""
import sys, json, numpy as np
from concurrent.futures import ThreadPoolExecutor
import alto as A, mkclarinet as K, clarinet_model as M
reed_model, geom_out, model_out = sys.argv[1:4]; rounds = int(sys.argv[4]) if len(sys.argv) > 4 else 3
base = json.load(open(reed_model)); CCS = (50, 90, 127); tags = iter(range(10 ** 6))
def geom(voicing, start=None):
    b, N, order, reg = K.build(voicing=list(voicing), verbose=False, start=start)
    return dict(N=int(N), order=[[int(a), float(r)] for a, r in order], register=[reg[0], reg[1]], bore=b)
def errs(m, ccs=CCS):
    o = M.play(m, ccs=ccs, tag=str(next(tags))); ok = sum(v[0] == "=" for v in o.values())
    E = {n: (float(np.mean(v)) if (v := [o[(n, cc)][1] for cc in ccs if o[(n, cc)][0] == "="]) else None) for n in range(50, 83)}
    return ok, E, o
def score(m):
    ok, E, o = errs(m); cs = [abs(x) for x in E.values() if x is not None]; slow = np.mean([min(v[2], 300.0) for v in o.values()])
    return ok - 0.05 * (float(np.mean(cs)) if cs else 100.0) - 0.01 * slow
def pvar(m, key, f):
    m = json.loads(json.dumps(m)); p = m["params"]
    for k in dict(qr=("qr_pp", "qr_mf", "qr_ff"), H=("H_pp", "H_mf", "H_ff"), g=("g_pp", "g_mf", "g_ff")).get(key, (key,)): p[k] *= f
    p["pM"] = p["k_reed"] * p["H_mf"]; return m
def search(m, moves, best=None, eps=0.3):
    """One round of coordinate search: all moves tried at once, the best one taken, until none helps."""
    best = score(m) if best is None else best
    while True:
        with ThreadPoolExecutor(8) as ex: S = list(ex.map(lambda mv: score(mv[1](m)), moves))
        i = int(np.argmax(S))
        if S[i] <= best + eps: return m, best
        best = S[i]; m = moves[i][1](m); print(f"  {moves[i][0]} -> {best:.1f}", flush=True)
fmt = lambda xs: " ".join("   ?" if x is None else f"{x:+4.0f}" for x in xs)
def show(lbl, m):
    ok, E, o = errs(m); print(f"{lbl}: right note {ok} of {len(o)}\n  first 50..68:  {fmt([E[n] for n in range(50, 69)])}\n  second 69..82: {fmt([E[n] for n in range(69, 83)])}", flush=True); return E
# 1. the horn as measured; a clarinet's reed to start from: narrower, closer to the lay and more damped than the alto's
v = np.zeros(19); g = geom(v); p = base["params"]
for k in ("H_pp", "H_mf", "H_ff"): p[k] *= 0.4
for k in ("qr_pp", "qr_mf", "qr_ff"): p[k] *= 2.0
p["wid"] = 0.013; p["fr"] = 2500.0; p["pM"] = p["k_reed"] * p["H_mf"]; p["lip_palm"] = 1.0
m = M.model_of(g, base); show("as built", m)
# 2. reed and player
moves = [(f"{k} x{f}", (lambda k, f: lambda mm: pvar(mm, k, f))(k, f)) for k, fs in (("qr", (1.3, 0.77)), ("g", (0.92, 1.08)), ("H", (1.2, 0.83)), ("fr", (1.15, 0.87)), ("lay_c", (1.25, 0.8)), ("wid", (1.15, 0.87)), ("k_reed", (1.25, 0.8)), ("a_lo", (2.0, 0.5)), ("vent_qr", (1.3, 0.77)), ("vent_h", (1.2, 0.83)), ("vent_g", (0.92, 1.08))) for f in fs]
m, best = search(m, moves); show("reed steadied", m)
# 3. the register vent
def vmove(dn, fr):
    def f(mm):
        mm = json.loads(json.dumps(mm)); mm["vents"][0]["node"] += dn; mm["vents"][0]["radius"] *= fr; return mm
    return f
m, best = search(m, [(f"vent {dn:+d} cells x{fr}", vmove(dn, fr)) for dn, fr in ((-2, 1), (-1, 1), (1, 1), (2, 1), (0, 0.8), (0, 1.25))], best)
vent = m["vents"]; print("vent:", round(vent[0]["node"] * A.DX * 1000, 1), "mm from the tip,", round(vent[0]["radius"] * 2000, 2), "mm across", flush=True)
# 4. voicing: each hole by its note in the first register and, where it has one, the note a twelfth above
start = None
for rnd in range(rounds + 1):
    if rnd: g = geom(v, start)
    start = [tuple(o) for o in g["order"]]
    mm = M.model_of(g, m); mm["params"] = m["params"]; mm["vents"] = vent; E = show(f"voicing round {rnd} (air {g['bore']['air_c']:.1f} C)", mm)
    g2 = dict(g); g2.update(voicing=list(map(float, v)), source="bore: Debut, Kergomard, Laloe 2005 (table 3); hole sizes and starting places: Moers, Kergomard 2011 (table 1); mouthpiece ours; holes placed by our tuner and voiced by playing (mkclarinet.py, voice_clarinet.py)")
    json.dump(g2, open(geom_out, "w")); json.dump(mm, open(model_out, "w"), indent=1)
    if rnd == rounds: break
    for k in range(19):
        e = [x for x in (E.get(50 + k), E.get(69 + k) if k < 14 else None) if x is not None]
        if e: v[k] -= 0.8 * float(np.mean(e))
