"""Two rim-blown flutes, a kaval in D and a Persian ney in C, from published makers' tables, and their playing test.
  kaval  hole places of a D kaval, mm from the blown end: W. Slama's table for a kaval of plastic pipe (his site, read
         2026-12-06), which agrees with M. Papuga's within 3 mm a hole. 635 mm long, a 16 mm cylinder, every hole 8 mm.
         The four unfingered bottom holes are in the file as three (the lowest pair, at one place, as one hole of twice
         the area) and are always open. Not a measured wooden kaval: none is published.
  ney    the C ney of K. van den Doel's table of 21 cane neys (persianney.com, "construction", read 2026-12-06): 560 mm
         long, 19 mm inside at the top and 14 mm at the bottom, holes 9 mm; places in mm from the blown end.
  ours   the taper of the ney between its two ends (a straight line), the wall (the holes' depth), the opening the lips
         leave at the rim and its length, the jet and the player (the flute's, then found by playing), how far a half
         hole is open. The ney's cane nodes are left out: their size is not published. The ney's second hole is tuned
         to E natural by the tuning table (the cane's is E koron).
usage (from synth/cone/measured, PYTHONPATH=..): python mkrim.py kaval|ney MODEL_OUT.json"""
import sys, json, numpy as np
import alto as A, clarinet_model as M, mkflute as F
DX = A.DX
SPEC = dict(
    kaval=dict(length=635.0, bore=[(0.0, 16.0), (635.0, 16.0)], low=62, top=85, pitch=2,
               holes=[(578.0, 8.0 * 2 ** 0.5), (548.0, 8.0), (520.0, 8.0), (454.0, 8.0), (429.0, 8.0), (409.0, 8.0), (377.0, 8.0), (351.0, 8.0), (325.0, 8.0), (299.0, 8.0), (278.0, 8.0)],
               note="Kaval in D. Hole places: W. Slama's table for a D kaval (agrees with M. Papuga's); a 16 mm cylinder 635 mm long, holes 8 mm, the unfingered bottom holes always open. "),
    ney=dict(length=560.0, bore=[(0.0, 19.0), (560.0, 14.0)], low=60, top=83, pitch=0,
             holes=[(478.0, 9.0), (437.0, 9.0), (395.0, 9.0), (373.0, 9.0), (347.0, 9.0), (300.0, 9.0)],
             note="Persian ney in C. Length, end diameters, hole places and sizes: the C ney of K. van den Doel's table (persianney.com); the taper between the ends is ours, the cane's nodes are left out. "))
def rim(kind, base, wall=4.0e-3, open_part=0.3, emb_len=3.0e-3, lip_len=1.0e-3, air=27.0, half_open=0.5, pM=None, tune=(), **jet):
    """base: the flute model (its jet and player are the start)."""
    sp = SPEC[kind]; L = sp["length"] / 1000; N = int(round(L / DX)); m = json.loads(json.dumps(base)); p = m["params"]
    xs = np.array([x for x, _ in sp["bore"]]) / 1000; rs = np.array([d / 2000 for _, d in sp["bore"]])
    rp = np.interp(np.arange(N + 1) * DX, xs, rs); rh = np.interp((np.arange(N) + 0.5) * DX, xs, rs)
    holes = [dict(node=int(round(x / 1000 / DX)), radius=float(d / 2000)) for x, d in sp["holes"]]
    p["jet"].update(jet)
    if pM is not None: p["pM"] = pM
    m.update(kind=kind, n_cells=N, holes=holes, vents=[], tune=[float(t) for t in tune], air_c=air, pitch=0, half_open=half_open, finger_ms=10.0, jet_ms=30.0,
             embouchure=dict(node=1, radius=float(rs[0] * open_part ** 0.5), length=emb_len, lip_length=lip_len),
             bore=dict(m["bore"], rp=[float(v) for v in rp], rh=[float(v) for v in rh], t_hole=wall + 0.7 * holes[-1]["radius"] * 2, t_closed=wall))
    m["note"] = sp["note"] + "Blown across the rim: an air jet (jet-drive model). The opening at the rim, the wall, the jet and the player are ours. synth/cone/measured/mkrim.py."
    return m
def play(kind, m, ccs=(40, 70, 100, 127), tag="rm"):
    return F.play(m, ccs=ccs, tag=tag, notes=range(SPEC[kind]["low"], SPEC[kind]["top"] + 1))
def show(kind, o, ccs=(40, 70, 100, 127)): F.show(o, ccs=ccs, notes=range(SPEC[kind]["low"], SPEC[kind]["top"] + 1))
if __name__ == "__main__":
    kind = sys.argv[1]; base = json.load(open("../../../rt/flute_v1.json")); m = rim(kind, base); show(kind, play(kind, m)); json.dump(m, open(sys.argv[2], "w"), indent=1)
