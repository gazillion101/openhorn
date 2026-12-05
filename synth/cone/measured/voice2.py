"""A whole horn on the common method (duct.py): build it on its calibration, give it the alto's reed and player scaled to its
size, find its two register vents, then voice it by playing (each hole moved by how its notes play, the registers splitting the
difference), and write the geometry and the playable model.
usage (from synth/cone/measured, PYTHONPATH=..:.:../../takes): python voice2.py soprano|alto|tenor CAL.json REED_MODEL.json GEOM_OUT.json MODEL_OUT.json [rounds]"""
import sys, json, os, numpy as np
import duct, alto as A
HERE = os.path.dirname(os.path.abspath(__file__)); RT = os.path.join(HERE, "../../../rt")
name, cal, reed_model, geom_out, model_out = sys.argv[1:6]; rounds = int(sys.argv[6]) if len(sys.argv) > 6 else 3
hn = duct.Horn(name); c = json.load(open(cal)); base = json.load(open(reed_model)); r = 2 ** (hn.h["pitch"] / 12)
def horn(v15, vpalm, start):
    b = hn.build(neck=c["neck"], reed=c["reed"], cyl=c["cyl"], tclosed=c["tclosed"]); b["air_c"] = c["air"]
    N, order = hn.tune(b, start, passes=2, voicing=[v0[0]] + list(v15)); 
    try: order = A.add_palm(N, order, b, hn.palm, voicing=list(vpalm))
    except ValueError as e: print("  palm keys left out:", e, flush=True)       # the horn then tops at 76
    return b, N, order, b["mp_cells"]
def model_of(b, N, order, vents):
    m = json.loads(json.dumps(base)); p = m["params"]; rp, rh = A.bore_arrays(b, N); x0, vmp, th = A.mouthpiece(b)
    if base.get("pitch", 0) != hn.h["pitch"]:                      # the reed and player of another horn, scaled as the horn is
        for k in ("H_pp", "H_mf", "H_ff", "wid"): p[k] = p[k] / r
        for k in ("fr", "k_reed"): p[k] = p[k] * r
        p["pM"] = p["k_reed"] * p["H_mf"]; m["out_gain"] = m.get("out_gain", 0.3) * r
    m.update(n_cells=N, holes=[dict(node=int(n), radius=float(rad)) for n, rad in order], tune=[], air_c=b["air_c"], reed_span=b["reed_span"], pitch=hn.h["pitch"], vents=vents,
             bore=dict(rp=[float(v) for v in rp], rh=[float(v) for v in rh], x0=float(x0), vmp=float(vmp), t_hole=float(th), t_closed=float(A.closed_chimney(b))))
    m["note"] = f"{name.capitalize()}: measured bore (M. Postma's graphs and hole tables), mouthpiece as a duct (an open design's dimensions), calibrated and voiced by playing (synth/cone/measured/duct.py, voice2.py); a body vent and a neck vent; palm-key holes. Reed and player: {os.path.basename(reed_model)}"
    return m
def run(m, ccs=(70, 110)):
    import voct
    cwd = os.getcwd(); os.chdir(RT)
    try:
        E = {}; ok = []
        for rng in (range(49, 65), range(65, 77), range(77, 62 + len(m["holes"]))):
            if not len(rng): continue
            n_ok, out = voct.test(m, "", notes=rng, ccs=ccs, verbose=False); ok.append(n_ok)
            for n in rng:
                v = [out[(n, cc, sl)][1] for cc in ccs for sl in (False, True) if out[(n, cc, sl)][0] == "2"]; E[n] = float(np.mean(v)) if v else None
    finally: os.chdir(cwd)
    return E, ok
fmt = lambda xs: " ".join("   ?" if x is None else f"{x:+4.0f}" for x in xs)
def show(lbl, E, ok): print(f"{lbl}: right register {ok}\n  first 49..64:  {fmt([E[n] for n in range(49, 65)])}\n  second 65..76: {fmt([E[n] for n in range(65, 77)])}\n  palm 77..81:   {fmt([E[n] for n in range(77, 82) if n in E])}", flush=True)
# 1. the horn on its calibration; vents where the alto has its own, scaled along the bore
v15 = np.zeros(15); vp = np.zeros(5); v0 = [0.0]; b, N, order, M = horn(v15, vp, hn.holes0); start = [(n - M, rad) for n, rad in order[:15]]
bl = len(base["bore"]["rp"]) - 1; bm = bl - int(round(1.015 / A.DX)) if base.get("pitch", 0) == 0 else 0     # the alto model's mouthpiece cells
scale = (N - M) / max(bl - bm, 1)
vents = [dict(note=v["note"], node=int(round((v["node"] - bm) * scale)) + M, radius=v["radius"] / (r if base.get("pitch", 0) != hn.h["pitch"] else 1.0)) for v in base["vents"]]
if base.get("pitch", 0) == hn.h["pitch"] and base["n_cells"] == N: vents = json.loads(json.dumps(base["vents"]))     # this horn's own model: its vents as they are
m = model_of(b, N, order, vents); E, ok = run(m); show("as built", E, ok)
# 1b. the reed and player steadied for this horn: coordinate search on the count of notes in the right register
def pscore(mm):
    E, ok = run(mm, ccs=(50, 90, 127)); cs = [abs(x) for x in E.values() if x is not None]; return sum(ok) - 0.1 * float(np.mean(cs)) if cs else 0.0
def pvar(mm, key, f):
    mm = json.loads(json.dumps(mm)); p = mm["params"]
    for k in dict(qr=("qr_pp", "qr_mf", "qr_ff"), H=("H_pp", "H_mf", "H_ff"), g=("g_pp", "g_mf", "g_ff")).get(key, (key,)): p[k] *= f
    p["pM"] = p["k_reed"] * p["H_mf"]; return mm
if base.get("pitch", 0) != hn.h["pitch"]:
    pb = pscore(m)
    for rnd in range(2):
        for key, vals in (("qr", (1.5, 0.67)), ("g", (0.9, 1.1)), ("H", (1.2, 0.83)), ("fr", (1.2, 0.83)), ("lay_c", (1.25, 0.8)), ("wid", (1.2, 0.83)), ("k_reed", (1.25, 0.8)), ("a_lo", (2.0, 0.5))):
            for f in vals:
                c2 = pvar(m, key, f); s2 = pscore(c2)
                if s2 > pb + 0.3: pb, m = s2, c2; print(f"  reed: {key} x{f} -> {s2:.1f}", flush=True)
    base = json.loads(json.dumps(m)); base["pitch"] = hn.h["pitch"]      # from here the reed is this horn's own (not scaled again)
    E, ok = run(m); show("reed steadied", E, ok)
# 2. the two vents: places and size, on the count of notes in the right register and their tuning
def score(vs):
    mm = json.loads(json.dumps(m)); mm["vents"] = vs; E, ok = run(mm, ccs=(50, 90, 127)); cs = [abs(x) for x in E.values() if x is not None]; return sum(ok) - 0.6 * float(np.mean(cs)) if cs else 0.0
best = score(vents)
for rnd in range(2):
    for key, vals in (("r", (0.7, 1.4)), ("neck", (-6, -3, 3, 6)), ("body", (-8, -4, 4, 8))):
        for d in vals:
            vs = json.loads(json.dumps(vents))
            if key == "r":
                for v in vs: v["radius"] *= d
            else: vs[0 if key == "body" else 1]["node"] += int(round(d * scale)) or (1 if d > 0 else -1)
            if vs[1]["node"] < M + 2 or vs[0]["node"] <= vs[1]["node"] + 3 or vs[0]["node"] >= order[14][0]: continue
            s = score(vs)
            if s > best + 0.3: best, vents = s, vs
print("vents:", [(v["note"], round((v["node"] - M) * A.DX * 100, 1), round(v["radius"] * 2000, 1)) for v in vents], "(first note, cm from the neck tip, mm across)", flush=True)
# 3. voicing
for rnd in range(rounds + 1):
    if rnd: b, N, order, M = horn(v15, vp, start); start = [(n - M, rad) for n, rad in order[:15]]
    m = model_of(b, N, order, vents); E, ok = run(m); show(f"voicing round {rnd} (air {b['air_c']:.1f} C)", E, ok)
    json.dump(dict(N=int(N), order=[[int(a), float(rad)] for a, rad in order], apex=0, hole_nl=0.5, bore=b, calibration=c, voicing=dict(holes=list(map(float, v15)), palm=list(map(float, vp))),
                   source=hn.g["source"] + "; mouthpiece as a duct; calibrated (calibrate2.py); voiced by playing (voice2.py)"), open(geom_out, "w")); json.dump(m, open(model_out, "w"), indent=1)
    if rnd == rounds: break
    if E.get(49) is not None: v0[0] -= 0.8 * E[49]          # the bell note: by the air temperature
    for k in range(1, 16):
        e = [x for x in (E.get(49 + k), E.get(61 + k) if 61 + k >= 65 else None) if x is not None]
        if e: v15[k - 1] -= 0.8 * float(np.mean(e))
    for j in range(5):
        if E.get(77 + j) is not None: vp[j] -= 0.8 * E[77 + j]
