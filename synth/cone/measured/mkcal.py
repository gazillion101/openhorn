"""The alto on the calibrated dimensions (calibrate.py -> alto_cal.json): mouthpiece as a duct, tone holes placed again in
full precision, palm-key holes. usage (from synth/cone/measured, PYTHONPATH=..:.): python mkcal.py alto_cal.json OUT.json"""
import sys, json, numpy as np
import align as G
import alto as A
c = json.load(open(sys.argv[1])); s = c["neck"]; G.NECK["cal"] = lambda x: s if x < 0.20 else s - (s - 1) * min((x - 0.20) / 0.05, 1.0)
b = G.build(neck="cal", reed=c["reed"], cyl=c["cyl"], tclosed=c["tclosed"]); b["air_c"] = c["air"]; b["reed_span"] = 6; L = b["profile"][-1][0]; M = b["mp_cells"]
N, order = A.tune(ratio=0.7, apex=0, bmin=0.45, bmax=0.9, bore=b, verbose=True, length=L, calibrate=("air_c",), radii=G.REAL, passes=2, start=[(n + M, r) for n, r in G.holes0])
print("air", round(b["air_c"], 1), "C; mouthpiece", M, "cells; hole x from the neck end (cm):", " ".join(f"{(n - M) * A.DX * 100:.1f}" for n, _ in order)); print("hole d (mm):", " ".join(f"{2000 * r:.1f}" for _, r in order))
try:
    order = A.add_palm(N, order, b, [d / 2000 for d in (13.4, 13.7, 13.8, 13.7, 13.6)]); print("palm holes x (cm):", " ".join(f"{(n - M) * A.DX * 100:.1f}" for n, _ in order[15:]), "| d (mm):", " ".join(f"{2000 * r:.1f}" for _, r in order[15:]))
except ValueError as e: print("palm keys:", e)
json.dump(dict(N=int(N), order=[[int(a), float(r)] for a, r in order], apex=0, hole_nl=G.g.get("hole_nl", 0.5), bore=b, calibration=c,
               source=G.g16["source"] + "; mouthpiece as a duct; neck scale, reed compliance, place on the cork and closed-hole height calibrated on the octave alignment (calibrate.py); holes placed again by alto.tune"), open(sys.argv[2], "w"))
