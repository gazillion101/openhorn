"""Voicing, as a maker does it: play every note, see how far off it is, and move its tone hole. The tuner (alto.tune) puts each
hole where the tube's resonance is on a target; a reed instrument plays below its resonance (more on short fingerings), and the
two registers of a fingering cannot both be right, so the target of each hole is set off its note by minus the mean of what its
first-register and second-register notes played off. Palm-key holes: by their one note. A few rounds.
usage (from synth/cone/measured, PYTHONPATH=..:.:../../takes; cwd rt for replay is set here): python voice.py CAL.json MODEL_IN.json GEOM_OUT.json MODEL_OUT.json [rounds]"""
import sys, json, os, numpy as np
import align as G
import alto as A
HERE = os.path.dirname(os.path.abspath(__file__)); RT = os.path.join(HERE, "../../../rt")
cal, model_in, geom_out, model_out = sys.argv[1:5]; rounds = int(sys.argv[5]) if len(sys.argv) > 5 else 3
c = json.load(open(cal)); s = c["neck"]; G.NECK["cal"] = lambda x: s if x < 0.20 else s - (s - 1) * min((x - 0.20) / 0.05, 1.0)
PALM = [d / 2000 for d in (13.4, 13.7, 13.8, 13.7, 13.6)]
def horn(v15, vpalm, start):
    b = G.build(neck="cal", reed=c["reed"], cyl=c["cyl"], tclosed=c["tclosed"]); b["air_c"] = c["air"]; b["reed_span"] = 6; L = b["profile"][-1][0]; M = b["mp_cells"]
    N, order = A.tune(ratio=0.7, apex=0, bmin=0.45, bmax=0.92, bore=b, length=L, calibrate=("air_c",), radii=G.REAL, passes=2, start=[(n + M, r) for n, r in start], voicing=[0.0] + list(v15))
    order = A.add_palm(N, order, b, PALM, voicing=list(vpalm)); return b, N, order, M
def model_of(b, N, order, M, base):
    m = json.loads(json.dumps(base)); rp, rh = A.bore_arrays(b, N); x0, vmp, th = A.mouthpiece(b)
    shift = M - base.get("_mp", M)
    m.update(n_cells=N, holes=[dict(node=int(n), radius=float(r)) for n, r in order], tune=[], air_c=b["air_c"], reed_span=6,
             bore=dict(rp=[float(v) for v in rp], rh=[float(v) for v in rh], x0=float(x0), vmp=float(vmp), t_hole=float(th), t_closed=float(A.closed_chimney(b))))
    return m
def played(m):
    import voct
    cwd = os.getcwd(); os.chdir(RT)
    try:
        E = {}
        for rng in (range(49, 65), range(65, 77), range(77, 82)):
            ok, out = voct.test(m, "", notes=rng, ccs=(70, 110), verbose=False)
            for n in rng:
                v = [out[(n, cc, sl)][1] for cc in (70, 110) for sl in (False, True) if out[(n, cc, sl)][0] == "2"]; E[n] = float(np.mean(v)) if v else None
    finally: os.chdir(cwd)
    return E
base = json.load(open(model_in)); v15 = np.zeros(15); vp = np.zeros(5); start = G.holes0
for rnd in range(rounds + 1):
    b, N, order, M = horn(v15, vp, start); m = model_of(b, N, order, M, base); E = played(m); start = [(n - M, r) for n, r in order[:15]]
    first = [E[n] for n in range(49, 65)]; second = [E[n] for n in range(65, 77)]; palm = [E[n] for n in range(77, 82)]
    fmt = lambda xs: " ".join("   ?" if x is None else f"{x:+4.0f}" for x in xs)
    print(f"round {rnd}: air {b['air_c']:.1f} C\n  first register 49..64: {fmt(first)}\n  second 65..76:         {fmt(second)}\n  palm 77..81:           {fmt(palm)}", flush=True)
    json.dump(dict(N=int(N), order=[[int(a), float(r)] for a, r in order], apex=0, hole_nl=0.5, bore=b, calibration=c, voicing=dict(holes=list(map(float, v15)), palm=list(map(float, vp))),
                   source=G.g16["source"] + "; mouthpiece as a duct; calibrated on the octave alignment; holes voiced by playing (voice.py)"), open(geom_out, "w")); json.dump(m, open(model_out, "w"), indent=1)
    if rnd == rounds: break
    for k in range(1, 16):                       # hole k is the top open hole of note 49 + k and, with a vent, of 61 + k
        e = [x for x in (E.get(49 + k), E.get(61 + k) if 61 + k >= 65 else None) if x is not None]
        if e: v15[k - 1] -= 0.8 * float(np.mean(e))
    for j in range(5):
        if E.get(77 + j) is not None: vp[j] -= 0.8 * E[77 + j]
