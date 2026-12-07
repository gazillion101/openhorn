"""The oboe, whole: the horn (mkoboe.py), a reed and player steadied by playing, the octave vent's place and size, then the
holes voiced by how their notes play in both registers (as voice_clarinet.py does).
usage (from synth/cone/measured, PYTHONPATH=..:.): python voice_oboe.py REED_MODEL.json GEOM_OUT.json MODEL_OUT.json [rounds]"""
import sys, json, numpy as np
from concurrent.futures import ThreadPoolExecutor
import alto as A, mkoboe as K
reed_model, geom_out, model_out = sys.argv[1:4]; rounds = int(sys.argv[4]) if len(sys.argv) > 4 else 3
base = json.load(open(reed_model)); CCS = (50, 90, 127); tags = iter(range(10 ** 6)); SRC = "typical oboe dimensions (provisional); holes placed by our tuner and voiced by playing (mkoboe.py, voice_oboe.py)"
def geom(voicing, start=None):
    b, N, order = K.build(voicing=list(voicing), start=start, quick=True)
    return dict(N=int(N), order=[[int(a), float(r if r is not None else (start[i][1] if start else K.RADII[i]))] for i, (a, r) in enumerate(order)], bore=b)
def errs(m, ccs=CCS):
    o = K.play(m, ccs=ccs, tag=str(next(tags))); ok = sum(v[0] == "=" for v in o.values())
    E = {n: (float(np.mean(v)) if (v := [o[(n, cc)][1] for cc in ccs if o[(n, cc)][0] == "="]) else None) for n in K.NOTES}
    return ok, E, o
def score(m):
    ok, E, o = errs(m); cs = [abs(x) for x in E.values() if x is not None]; slow = np.mean([min(v[2], 300.0) for v in o.values()])
    return ok - 0.05 * (float(np.mean(cs)) if cs else 100.0) - 0.01 * slow
def pvar(m, key, f):
    m = json.loads(json.dumps(m)); p = m["params"]
    for k in dict(qr=("qr_pp", "qr_mf", "qr_ff"), H=("H_pp", "H_mf", "H_ff"), g=("g_pp", "g_mf", "g_ff")).get(key, (key,)): p[k] *= f
    p["pM"] = p["k_reed"] * p["H_mf"]; return m
def search(m, moves, best=None, eps=0.3):
    best = score(m) if best is None else best
    while True:
        with ThreadPoolExecutor(8) as ex: S = list(ex.map(lambda mv: score(mv[1](m)), moves))
        i = int(np.argmax(S))
        if S[i] <= best + eps: return m, best
        best = S[i]; m = moves[i][1](m); print(f"  {moves[i][0]} -> {best:.1f}", flush=True)
fmt = lambda xs: " ".join("   ?" if x is None else f"{x:+4.0f}" for x in xs)
def show(lbl, m):
    ok, E, o = errs(m); print(f"{lbl}: right note {ok} of {len(o)}\n  first 58..73:  {fmt([E[n] for n in range(58, 74)])}\n  second 74..85: {fmt([E[n] for n in range(74, 86)])}", flush=True); return E
v = np.zeros(16); g = geom(v); p = base["params"]; p["wid"] = 0.007; p["fr"] = 3500.0;
for k in ("H_pp", "H_mf", "H_ff"): p[k] *= 0.6
p["pM"] = p["k_reed"] * p["H_mf"]; p["lip_palm"] = 1.0
m = K.model_of(g, base, vents=[dict(note=74, node=40, radius=0.5e-3), dict(note=81, node=26, radius=0.5e-3)]); m["out_gain"] = 3.0; show("as built", m)
moves = [(f"{k} x{f}", (lambda k, f: lambda mm: pvar(mm, k, f))(k, f)) for k, fs in (("qr", (1.3, 0.77)), ("g", (0.92, 1.08)), ("H", (1.2, 0.83)), ("fr", (1.15, 0.87)), ("wid", (1.15, 0.87)), ("k_reed", (1.25, 0.8)), ("a_lo", (2.0, 0.5)), ("vent_qr", (1.3, 0.77)), ("vent_h", (1.2, 0.83)), ("vent_g", (0.92, 1.08))) for f in fs]
def vmove(i, dn, fr):
    def f(mm):
        mm = json.loads(json.dumps(mm)); mm["vents"][i]["node"] = max(14, mm["vents"][i]["node"] + dn); mm["vents"][i]["radius"] *= fr; return mm
    return f
vmoves = [(f"vent {i} {dn:+d} cells x{fr}", vmove(i, dn, fr)) for i in (0, 1) for dn, fr in ((-4, 1), (-2, 1), (2, 1), (4, 1), (0, 0.7), (0, 1.4))]
m, best = search(m, moves + vmoves); show("reed and vent steadied", m)
vent = m["vents"]; print("vents:", [(round(x["node"] * A.DX * 1000, 1), round(x["radius"] * 2000, 2)) for x in vent], flush=True)
start = None
for rnd in range(rounds + 1):
    if rnd: g = geom(v, start)
    start = [tuple(o) for o in g["order"]]
    mm = K.model_of(g, m, vents=vent); mm["params"] = m["params"]; E = show(f"voicing round {rnd} (air {g['bore']['air_c']:.1f} C)", mm)
    g2 = dict(g); g2.update(voicing=list(map(float, v)), source=SRC); json.dump(g2, open(geom_out, "w")); json.dump(mm, open(model_out, "w"), indent=1)
    if rnd == rounds: break
    for k in range(16):
        e = [x for x in (E.get(58 + k), E.get(70 + k) if k >= 4 else None) if x is not None]
        if e: v[k] = float(np.clip(v[k] - 0.6 * float(np.mean(e)), -90, 90))
    if rnd == 1: m, best = search(mm, moves + vmoves); vent = m["vents"]
