"""A playable model from a duct-mouthpiece geometry (mkduct.py) and an existing model of the same horn (its reed and player).
Two register vents (a body vent from 65, a neck vent from 71) at the old model's places, moved by the mouthpiece's length.
usage (from synth/cone): python measured/mkductmodel.py GEOM.json BASE_MODEL.json OUT.json"""
import sys, json
import alto as A
g, m, out = json.load(open(sys.argv[1])), json.load(open(sys.argv[2])), sys.argv[3]; b = g["bore"]; N = g["N"]; M = b["mp_cells"]; A.PITCH = b.get("pitch", 0)
rp, rh = A.bore_arrays(b, N); x0, vmp, th = A.mouthpiece(b)
body = min(v["node"] for v in m["vents"] if v["note"] < 71); neck = min(v["node"] for v in m["vents"] if v["note"] >= 71); r = m["vents"][0]["radius"]
m.update(n_cells=N, holes=[dict(node=n, radius=rad) for n, rad in g["order"]], tune=[],
         bore=dict(rp=[float(v) for v in rp], rh=[float(v) for v in rh], x0=float(x0), vmp=float(vmp), t_hole=float(th), t_closed=float(A.closed_chimney(b))),
         vents=[dict(note=65, node=body + M, radius=r), dict(note=71, node=neck + M, radius=r)])
if "reed_span" in b: m["reed_span"] = b["reed_span"]
m["note"] = "Mouthpiece as a duct (wedge and cylinder; an open design's dimensions), the reed's compliance lumped at the tip; tone holes placed again; palm-key holes; a body vent and a neck vent. " + g["source"]
json.dump(m, open(out, "w"), indent=1); print(out, N, "cells,", len(m["holes"]), "holes, mouthpiece", M, "cells, tip radius", round(rp[0] * 1000, 2), "mm")
