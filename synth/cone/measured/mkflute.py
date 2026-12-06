"""A concert flute in C (C foot) from published measurements of one real flute, and its playing test.
  tube, holes  P. Dickens, "Flute acoustics: measurement, modelling and design", PhD thesis, UNSW 2007, appendix B: the
               measured geometry of a modern open-hole flute. Positions below are from the centre of the embouchure hole
               (our sums of his segment lengths); the cork is 17.5 mm behind it. Of its 16 holes the 13 that the plain
               first-octave fingerings open one after another are used (spec/WxControl.agda: one hole per semitone);
               the two trill holes and the duplicate G sharp are left out.
  embouchure   his equivalent hole (radius 5.7 mm outside, 6.4 mm at the bore, 4.4 mm deep), a quarter of it covered by
               the lip as he measured on one player. Outside it the face adds a length that grows with the note, as he
               measured (Embouchure::lip_length in rt/src/engine.rs); the two lengths themselves are ours.
  open holes   a pad hangs 2 to 3 mm over every hole; the acoustic length of an open hole with its pad is ours, after
               J. Coltman, "Designing the scale of the Boehm flute" (1994), who gives about 27 mm of bore-sized tube for a
               13.5 mm hole under a cup at 2 mm.
  jet, player  the jet-drive model (Verge, Fabre and others, as printed in Terrien et al., arXiv:1402.3143); blowing
               pressure about 0.8 Pa per Hz (Fletcher 1975). The numbers are ours, found by playing.
usage (from synth/cone/measured, PYTHONPATH=..): python mkflute.py MODEL_OUT.json"""
import sys, json, numpy as np
import alto as A, clarinet_model as M
DX = A.DX; CORK = 17.5
# mm from the embouchure centre, hole diameter mm; bell upward: C#4 D D# E F F# G G# A A# B C5 C#5
HOLES = [(557.3, 15.4), (524.3, 15.4), (490.3, 15.4), (458.7, 14.2), (429.9, 14.2), (402.6, 14.2), (376.9, 14.2), (352.0, 13.4), (330.3, 13.2), (307.1, 13.2), (286.1, 13.2), (266.9, 13.2), (234.4, 7.0)]
END = 600.4
BORE = [(-17.5, 16.8), (0.0, 17.07), (113.5, 18.8), (150.5, 18.8), (150.6, 19.0), (END, 19.0)]     # mm from the embouchure, diameter mm (the 4 mm gap of the drawn tuning slide left out)
def flute(base, emb_len=8.4e-3, lip_len=5.7e-3, t_hole=12.0e-3, t_closed=2.5e-3, air=27.0, cover=0.25, hole_scale=None, pM=400.0, **jet):
    L = (CORK + END) / 1000; N = int(round(L / DX)); m = json.loads(json.dumps(base)); p = m["params"]
    xs = np.array([x + CORK for x, _ in BORE]) / 1000; rs = np.array([d / 2000 for _, d in BORE])
    rp = np.interp(np.arange(N + 1) * DX, xs, rs); rh = np.interp((np.arange(N) + 0.5) * DX, xs, rs)
    sc = hole_scale if hole_scale is not None else [1.0] * 13
    holes = [dict(node=int(round((x + CORK) / 1000 / DX)), radius=float(d / 2000 * s)) for (x, d), s in zip(HOLES, sc)]
    J = dict(h=1.0e-3, b=10e-3, w_min=3e-3, w_max=12e-3, phase=0.2, conv=0.4, growth=0.5, cut=0.2, angle=2.0, delta=1.0, vena=0.6, noise=0.02, widen=0.0, reach=0.0, rise=1.0, balance=0.0); J.update(jet)
    p.update(k_reed=0.0, pM=pM, g_thr=0.0, g_pp=0.5, g_mf=1.0, g_ff=1.6, H_pp=1e-3, H_mf=1e-3, H_ff=1e-3, vent_g=1.4, vent_h=1.0, vent_qr=1.0, low_g=1.0, low_h=1.0, low_qr=1.0, lip_pos=1.0, lip_palm=1.0, a_phys=1.0, reed_noise=0.0, jet=J)
    r_emb = float(np.sqrt((1 - cover) * (5.7e-3 * 6.4e-3)))
    m.update(kind="flute", n_cells=N, holes=holes, vents=[], tune=[], air_c=air, reed_span=1, pitch=0, listen_deg=60, out_gain=0.3,
             embouchure=dict(node=int(round(CORK / 1000 / DX)), radius=r_emb, length=emb_len, lip_length=lip_len),
             bore=dict(rp=[float(v) for v in rp], rh=[float(v) for v in rh], x0=0.24, vmp=1e-9, t_hole=t_hole, t_closed=t_closed))
    for k in ("fine_cents", "fine_breaths", "embouchure_note"): m.pop(k, None)
    m["note"] = ("Concert flute in C. Tube and tone holes: the measured geometry of one modern flute (P. Dickens, PhD thesis, UNSW 2007); 13 of its 16 holes, one per semitone. "
                 "No reed: an air jet across the embouchure hole (jet-drive model). Jet, player, the lip over the embouchure hole and the acoustic length of the padded holes are ours. synth/cone/measured/mkflute.py.")
    return m
NOTES = range(60, 86)
def play(m, ccs=(40, 70, 100, 127), tag="fl", notes=NOTES):
    o = M.play(m, notes=notes, ccs=ccs, tag=tag); out = {}
    for (n, cc), (r, c, ms) in o.items():
        st = c / 100; out[(n, cc)] = ("-" if r == "-" else "=" if abs(st) < 1.5 else "L" if abs(st + 12) < 1.5 else "H" if st > 5 else "?", c, ms)
    return out
def show(o, ccs=(40, 70, 100, 127), notes=NOTES):
    print("right note", sum(v[0] == "=" for v in o.values()), "of", len(o))
    for cc in ccs: print(f"  {cc:3d}: " + " ".join(f"{o[(n, cc)][1]:+4.0f}" if o[(n, cc)][0] == "=" else f"   {o[(n, cc)][0]}" for n in notes))
if __name__ == "__main__":
    base = json.load(open("../../../rt/alto_v23.json")); m = flute(base); show(play(m)); json.dump(m, open(sys.argv[1], "w"), indent=1)
