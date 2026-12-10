"""Rim-blown flutes: a kaval in D and a Persian ney in C from published makers' tables, a quena in G, a siku and a kalyuka set of typical sizes
(see SPEC), and their playing test.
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
usage (from synth/cone/measured, PYTHONPATH=..): python mkrim.py kaval|ney|quena MODEL_OUT.json"""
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
# Recorders (the window in place of the rim; sources and what is ours: recorder/README.md). Places in mm from the block line.
_PB = [(60, 19.3), (70, 19.2), (80, 19.0), (90, 18.7), (100, 18.5), (110, 18.4), (120, 18.2), (130, 18.0), (140, 17.8), (150, 17.6), (160, 17.3), (170, 18.0), (180, 17.8), (190, 17.8), (200, 17.7), (210, 17.6), (220, 17.5), (230, 17.2),
       (240, 16.9), (250, 16.7), (260, 16.6), (270, 16.5), (280, 16.4), (290, 16.1), (300, 15.8), (310, 15.7), (320, 15.5), (330, 15.3), (340, 15.0), (350, 14.8), (360, 14.6), (370, 14.4), (380, 14.0), (390, 13.7), (400, 13.2), (410, 13.3),
       (420, 13.0), (430, 12.4), (440, 12.1), (450, 11.7), (460, 11.4), (470, 11.3), (480, 11.2), (490, 10.6), (492, 10.6)]
_GB = [(49, 18.9), (59, 18.9), (69, 19.3), (79, 19.4), (89, 19.5), (99, 19.7), (109, 19.9), (119, 20.0), (129, 20.0), (139, 20.0), (149, 19.9), (159, 19.9), (169, 19.9), (179, 19.9), (189, 19.7), (199, 19.6), (209, 19.4), (219, 19.3),
       (229, 19.3), (239, 19.3), (249, 19.3), (259, 19.2), (269, 19.2), (279, 19.1), (289, 19.1), (299, 19.1), (309, 18.9), (319, 18.8), (329, 18.7), (339, 18.7), (349, 19.0), (359, 19.2), (369, 19.6), (379, 20.3), (389, 20.5), (399, 20.7),
       (409, 20.7), (419, 20.8), (427, 21.7), (427.4, 21.7)]
# A quena in G: typical sizes, not a measured instrument (none is published with its bore). Ours: a cylinder of 18.5 mm,
# six finger holes of 8 to 11 mm and a thumb hole of 9 mm, and the length and the hole places, which were found by playing
# this model until the holes opened in order sound G major (each within 11 cents before the tuning table; the grid is 4 mm). The B hole
# is 11 mm and the C hole 8 mm so that the two stand apart.
SPEC.update(
    quena=dict(length=405.1, bore=[(0.0, 18.5), (405.1, 18.5)], low=67, top=91, pitch=0,
               holes=[(329.6, 10.0), (290.0, 11.0), (272.0, 8.0), (237.3, 10.0), (206.0, 10.0), (178.9, 10.0), (169.9, 9.0)],
               note="Quena in G. Typical sizes, not a measured instrument: an 18.5 mm cylinder, six finger holes of 8 to 11 mm and a thumb hole of 9 mm; the length and the hole places are ours, found by playing the model until the holes sound G major. Blown across a notch at the open top. "))
# A siku (Andean pan flute): typical sizes, not a measured instrument. The file holds the one pipe of the lowest key, E4;
# the engine sets the pipe's length by the key (spec/WxControl.agda `scaled`), the far end stopped (`stopped`).
# Ours: a 12 mm cylinder 250 mm long, cane 1 mm thick. mksiku.py makes and voices the model.
SPEC.update(
    siku=dict(length=250.0, bore=[(0.0, 12.0), (250.0, 12.0)], low=64, top=88, pitch=0, holes=[],
              note="Siku (Andean pan flute). Typical sizes, not a measured instrument: the pipe of the lowest key, E4, a 12 mm cylinder 250 mm long stopped at the far end, cane 1 mm thick; every key has its own pipe, this one scaled to the key's note. "))
# A set of kalyukas (калюки): typical sizes, not a measured instrument. The file holds the one open pipe of the lowest
# key, G3; the engine sets the pipe's length by the key (spec/WxControl.agda `scaled`), the far end open.
# Ours: a 20 mm cylinder 860 mm long, wall 1.5 mm. mkkalyuka.py makes and voices the model.
SPEC.update(
    kalyuka=dict(length=860.0, bore=[(0.0, 20.0), (860.0, 20.0)], low=55, top=79, pitch=0, holes=[],
                 note="Kalyuka set. Typical sizes, not a measured instrument: the pipe of the lowest key, G3, a 20 mm cylinder 860 mm long open at the far end, wall 1.5 mm; every key has its own pipe, this one scaled to the key's note. "))
SPEC.update(
    recorder=dict(length=435.0, bore=[(0.0, 19.3)] + [(x - 57.0, d) for x, d in _PB], low=65, top=89, pitch=0, window_mm2=11.0 * 4.1, jet=dict(w_min=4.1e-3, w_max=4.1e-3, b=11.0e-3, h=0.8e-3, widen=0.0, reach=0.0),
                  holes=[(409.5 - 57, 4.95), (383.0 - 57, 4.95), (357.0 - 57, 5.75), (325.0 - 57, 5.75), (287.0 - 57, 5.75), (255.0 - 57, 5.8), (225.5 - 57, 5.8), (207.0 - 57, 5.8)],
                  note="Baroque alto recorder in F after the J. Poerschmann alto in the Danish Music Museum (CL 417), as measured and drawn by T. Bergstroem in 1997: bore, holes, window. "),
    ganassi=dict(length=380.3, bore=[(0.0, 18.9)] + [(x - 47.1, d) for x, d in _GB if x > 47.1], low=67, top=88, pitch=0, window_mm2=13.6 * 5.4, jet=dict(w_min=5.4e-3, w_max=5.4e-3, b=13.6e-3, h=1.0e-3, widen=0.0, reach=0.0),
                 holes=[(307.7, 8.3), (278.0, 10.15), (252.0, 9.9), (225.5, 10.15), (192.4, 8.95), (166.3, 8.3), (139.6, 7.5), (125.6, 6.3)],
                 note="Renaissance alto recorder in G after the alto SAM 135 in the Kunsthistorisches Museum, Vienna, as measured by A. Brown in 2000: bore, holes, window. "))
def rim(kind, base, wall=4.0e-3, open_part=0.3, emb_len=3.0e-3, lip_len=1.0e-3, air=27.0, half_open=0.5, pM=None, tune=(), **jet):
    """base: the flute model (its jet and player are the start)."""
    sp = SPEC[kind]; L = sp["length"] / 1000; N = int(round(L / DX)); m = json.loads(json.dumps(base)); p = m["params"]
    xs = np.array([x for x, _ in sp["bore"]]) / 1000; rs = np.array([d / 2000 for _, d in sp["bore"]])
    rp = np.interp(np.arange(N + 1) * DX, xs, rs); rh = np.interp((np.arange(N) + 0.5) * DX, xs, rs)
    holes = [dict(node=int(round(x / 1000 / DX)), radius=float(d / 2000)) for x, d in sp["holes"]]
    p["jet"].update(sp.get("jet", {})); p["jet"].update(jet)
    if pM is not None: p["pM"] = pM
    m.update(kind=kind, n_cells=N, holes=holes, vents=[], tune=[float(t) for t in tune], air_c=air, pitch=0, half_open=half_open, finger_ms=10.0, jet_ms=30.0,
             embouchure=dict(node=1, radius=float((sp["window_mm2"] * 1e-6 / np.pi * open_part / 0.3) ** 0.5 if "window_mm2" in sp else rs[0] * open_part ** 0.5), length=emb_len, lip_length=lip_len),
             bore=dict(m["bore"], rp=[float(v) for v in rp], rh=[float(v) for v in rh], t_hole=wall + 0.7 * (holes[-1]["radius"] if holes else 0.0) * 2, t_closed=wall))
    m["note"] = sp["note"] + ("A windway and a window: an air jet onto the edge (jet-drive model). The wall, the window's acoustic length, the jet and the player are ours. synth/cone/measured/mkrim.py." if "window_mm2" in sp else "Blown across the rim: an air jet (jet-drive model). The opening at the rim, the wall, the jet and the player are ours. synth/cone/measured/mkrim.py.")
    return m
def play(kind, m, ccs=(40, 70, 100, 127), tag="rm"):
    return F.play(m, ccs=ccs, tag=tag, notes=range(SPEC[kind]["low"], SPEC[kind]["top"] + 1))
def show(kind, o, ccs=(40, 70, 100, 127)): F.show(o, ccs=ccs, notes=range(SPEC[kind]["low"], SPEC[kind]["top"] + 1))
if __name__ == "__main__":
    kind = sys.argv[1]; base = json.load(open("../../../rt/flute_v1.json")); m = rim(kind, base); show(kind, play(kind, m)); json.dump(m, open(sys.argv[2], "w"), indent=1)
