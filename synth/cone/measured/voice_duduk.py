"""The duduk, whole: the horn (mkduduk.py), a reed and player found by playing, the holes voiced by how their notes play.
A duduk plays well below its tube's resonances (the big soft reed), so the holes cannot be placed on the resonances alone:
each is set off its note by what playing shows.
usage (from synth/cone/measured, PYTHONPATH=..): python voice_duduk.py REED_MODEL.json GEOM_OUT.json MODEL_OUT.json [rounds]"""
import sys, json, numpy as np
from concurrent.futures import ThreadPoolExecutor
import alto as A, mkduduk as K, clarinet_model as M
reed_model, geom_out, model_out = sys.argv[1:4]; rounds = int(sys.argv[4]) if len(sys.argv) > 4 else 4
base = json.load(open(reed_model)); CCS = (50, 90, 127); NOTES = range(54, 54 + K.HOLES + 1); tags = iter(range(10 ** 6))
def errs(m, ccs=CCS):
    o = M.play(m, notes=NOTES, ccs=ccs, tag="d" + str(next(tags))); E = {}
    for n in NOTES:
        v = [o[(n, cc)][1] for cc in ccs if o[(n, cc)][0] != "-" and abs(o[(n, cc)][1]) < 450]; E[n] = float(np.mean(v)) if len(v) == len(ccs) else None
    return sum(e is not None for e in E.values()), E, o
def score(m):
    ok, E, o = errs(m); spread = [np.ptp([o[(n, cc)][1] for cc in CCS]) for n in NOTES if E[n] is not None]; slow = np.mean([min(v[2], 300.0) for v in o.values()])
    return ok - 0.02 * (float(np.mean(spread)) if spread else 300.0) - 0.01 * slow            # every note speaks at every breath; the pitch moves little with breath; quick to speak
def pvar(m, key, f):
    m = json.loads(json.dumps(m)); p = m["params"]
    for k in dict(qr=("qr_pp", "qr_mf", "qr_ff"), H=("H_pp", "H_mf", "H_ff"), g=("g_pp", "g_mf", "g_ff")).get(key, (key,)): p[k] *= f
    p["pM"] = p["k_reed"] * p["H_mf"]; return m
def search(m, moves, eps=0.2):
    best = score(m)
    while True:
        with ThreadPoolExecutor(8) as ex: S = list(ex.map(lambda mv: score(mv[1](m)), moves))
        i = int(np.argmax(S))
        if S[i] <= best + eps: return m, best
        best = S[i]; m = moves[i][1](m); print(f"  {moves[i][0]} -> {best:.1f}", flush=True)
fmt = lambda xs: " ".join("   ?" if x is None else f"{x:+4.0f}" for x in xs)
def show(lbl, m):
    ok, E, o = errs(m); print(f"{lbl}: {ok} of {len(NOTES)} notes speak at every breath\n  54..{NOTES[-1]}: {fmt([E[n] for n in NOTES])}", flush=True)
    for cc in CCS: print(f"   breath {cc:3d}: " + " ".join(f"{o[(n, cc)][1]:+4.0f}" if o[(n, cc)][0] != "-" else "   -" for n in NOTES))
    return E
# the reed as reported for a duduk: wide, a narrow slit, soft, and a resonance far lower than a single reed's.
# No mouthpiece and no facing to roll onto (lay_c 1): the two sides of the flattened cane simply meet and shut the slit.
p = base["params"]; p.update(lay_c=1.0, lay=0.0, tip_open=0.0, wid=0.018, k_reed=1.5e7, fr=float(sys.argv[5]) if len(sys.argv) > 5 else 480.0, H_pp=0.2e-3, H_mf=0.3e-3, H_ff=0.42e-3, lip_palm=1.0, lip_pos=1.0, vent_h=1.0, vent_g=1.0, vent_qr=1.0)
q = float(sys.argv[6]) if len(sys.argv) > 6 else 1.0
for k in ("qr_pp", "qr_mf", "qr_ff"): p[k] *= q
p["pM"] = p["k_reed"] * p["H_mf"]
v = np.full(len(NOTES), 100.0); start = None; m = None      # a duduk plays below its tube's resonances: start a semitone off
for rnd in range(rounds + 1):
    b, N, order = K.build(voicing=list(v), start=start); start = [tuple(o) for o in order]
    mm = K.model_of(b, N, order, base if m is None else m)
    if rnd == 0:
        show("as built", mm)
        moves = [(f"{k} x{f}", (lambda k, f: lambda x: pvar(x, k, f))(k, f)) for k, fs in (("qr", (1.4, 0.7)), ("g", (0.92, 1.08)), ("H", (1.2, 0.83)), ("fr", (1.2, 0.83)), ("lay_c", (1.3, 0.77)), ("wid", (1.15, 0.87)), ("k_reed", (1.25, 0.8)), ("a_lo", (2.0, 0.5))) for f in fs]
        mm, _ = search(mm, moves)
    m = mm; E = show(f"voicing round {rnd} (body {b['body'] * 1000:.0f} mm, air {b['air_c']:.1f} C)", m)
    m["note"] = ("Duduk in A, provisional. Body: 355 mm with a 12 mm bore (an owner's and a seller's figures, HyeForum 2003). Reed: one cane tube pressed flat at the tip, no mouthpiece; length, tip width, slit, stiffness and low resonance as reported from "
                 "Maugeais and Dalmont (Acta Acustica 2024), not read by us; its inside shape is ours. 17 holes, one per semitone from F sharp 3 to B4, placed by our tuner and voiced by playing; one register. "
                 "synth/cone/measured/mkduduk.py, voice_duduk.py.")
    json.dump(dict(N=int(N), order=[[int(a), float(r)] for a, r in order], bore=b, voicing=list(map(float, v))), open(geom_out, "w")); json.dump(m, open(model_out, "w"), indent=1)
    if rnd == rounds: break
    for k, n in enumerate(NOTES):
        if E[n] is not None: v[k] -= 0.8 * E[n]
