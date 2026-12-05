"""A horn with the mouthpiece as a duct instead of a lumped volume (owner, 2026-12-04: the baseline without hacks).
The bore, bell and bow are those of an existing geometry; in front of the neck goes the mouthpiece's interior from the tip:
a wedge under the baffle whose area grows to the throat, then the cylinder of the shank up to the end of the neck. The shape
is that of an open design with published dimensions (Open Mouthpiece presets; see README.md). What remains lumped at the tip
is the reed's own compliance. The length of the cylinder is the player's place on the cork: it is set so that the lowest
note is in tune. Then alto.tune places the tone holes again (measured diameters), and alto.add_palm the palm-key holes.
usage (from synth/cone): python measured/mkduct.py alto|soprano|tenor OUT.json [design]\ndesign: the mouthpiece stays where its design puts it on the cork and the air temperature is calibrated instead"""
import sys, json, time, numpy as np
import alto as A
HERE = __import__('pathlib').Path(__file__).resolve().parent
# wedge: distance from the tip (mm), cross-section (mm^2) with the reed at rest (the facing open by 1.93 mm at the tip,
# closing over 23.8 mm, 15 mm wide between the rails), up to the throat; design: the cylinder's length in that design (mm)
MP = dict(
    alto=dict(geom="alto_geom_v16.json", wedge=[(0.0, 28.9), (2.8, 53.1), (6.8, 55.8), (18.3, 87.1), (24.3, 112.0), (39.7, 185.0), (45.8, 206.0)], design=21.5, reed=1.5e-6,
              holes=(40.0, 38.8, 34.6, 32.1, 32.8, 37.4, 30.0, 28.2, 25.1, 25.1, 24.8, 20.0, 19.9, 20.0, 20.2), palm=(13.4, 13.7, 13.8, 13.7, 13.6)))
h = MP[sys.argv[1]]; out = sys.argv[2]; g = json.load(open(HERE / h["geom"])); b0 = g["bore"]; A.PITCH = b0.get("pitch", 0)
pts = [[x / 1000, float(np.sqrt(a / np.pi)) / 1000] for x, a in h["wedge"]]; rc = pts[-1][1]
def bore_with(Lc):                            # the reed lies over the facing: 23.8 mm on the alto design, 6 cells
    Lm = round((pts[-1][0] + Lc) / A.DX) * A.DX; b = dict(b0); b["vmp"] = h["reed"]; b["reed_span"] = h.get("span", 6); b["mp_cells"] = int(round(Lm / A.DX))
    b["profile"] = pts + [[Lm - 1e-6, rc]] + [[x + Lm, r] for x, r in b0["profile"]]
    if "bends" in b0: b["bends"] = [[a + Lm, c + Lm, R] for a, c, R in b0["bends"]]
    return b
t0 = A.midi_f(A.FIRST[0]); t = time.time()
def place_on_cork(holes_from_neck):          # cylinder length for the lowest note, with these tone holes closed (their chimneys count)
    lo, hi = 0.0, 0.08
    for _ in range(16):
        Lc = (lo + hi) / 2; b = bore_with(Lc); N = int(round(b["profile"][-1][0] / A.DX))
        if A.peak(N, [(n + b["mp_cells"], r) for n, r in holes_from_neck][::-1], 0, t0, 0, b) > t0: lo = Lc
        else: hi = Lc
    return Lc
holes = [(int(n), float(r)) for n, r in g["order"]]      # the old horn's holes to start with, counted from the neck end
AT_DESIGN = len(sys.argv) > 3 and sys.argv[3] == "design"   # the mouthpiece where its design puts it, the air temperature (the speed of sound) as the calibration
for rnd in range(2):                                      # place on the cork, place the holes, and once more
    Lc = h["design"] / 1000 if AT_DESIGN else place_on_cork(holes); bore = bore_with(Lc); L = bore["profile"][-1][0]
    if AT_DESIGN and rnd: bore["air_c"] = air
    N, order = A.tune(ratio=0.7, apex=0, bmin=0.45, bmax=0.9, bore=bore, verbose=rnd == 1, length=L, calibrate=("air_c",) if AT_DESIGN else ("vmp",), radii=[d / 2000 for d in h["holes"]], passes=2, start=[(n + bore["mp_cells"], r) for n, r in holes])
    holes = [(n - bore["mp_cells"], r) for n, r in order]; air = bore["air_c"]
print("air", round(bore["air_c"], 1), "C")
print(f"mouthpiece: tip to neck end {bore['mp_cells'] * A.DX * 1000:.1f} mm (cylinder {Lc * 1000:.1f} mm; the design has {h['design']}); reed compliance {bore['vmp'] * 1e6:.2f} cc; {time.time() - t:.0f}s")
print("hole x from the neck end (cm):", " ".join(f"{(n - bore['mp_cells']) * A.DX * 100:.1f}" for n, _ in order)); print("hole d (mm):", " ".join(f"{2000 * r:.1f}" for _, r in order)); print("measured d: ", " ".join(f"{d:.1f}" for d in h["holes"]))
try:
    order = A.add_palm(N, order, bore, [d / 2000 for d in h["palm"]])
    print("palm holes x from the neck end (cm):", " ".join(f"{(n - bore['mp_cells']) * A.DX * 100:.1f}" for n, _ in order[15:]), "| d (mm):", " ".join(f"{2000 * r:.1f}" for _, r in order[15:]), "| measured", h["palm"])
except ValueError as e: print("palm keys:", e)
json.dump(dict(N=int(N), order=[[int(a), float(r)] for a, r in order], apex=0, hole_nl=g.get("hole_nl", 0.5), bore=bore, source=g["source"] + "; mouthpiece as a duct (wedge and cylinder), holes placed again by alto.tune"), open(out, "w"))
