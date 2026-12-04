"""A playable soprano or tenor model from its geometry (mkhorn.py) and the alto model: the alto's reed and player, scaled
to this horn's size as a horn scaled in every dimension would have them (lengths / r, reed stiffness and resonance x r,
r = 2^(pitch/12)); octave vents start at the alto's places, scaled. takes/etude.py then chooses the vents and the tuning table.
usage (from synth/cone): python measured/mkmodel.py GEOM.json ALTO_MODEL.json OUT.json"""
import sys, json
import alto as A
geom, alto, out = json.load(open(sys.argv[1])), json.load(open(sys.argv[2])), sys.argv[3]
b = geom["bore"]; pitch = b["pitch"]; r = 2 ** (pitch / 12); N = geom["N"]; A.PITCH = pitch
p = dict(alto["params"])
for k in ("H_pp", "H_mf", "H_ff", "wid"): p[k] = p[k] / r
for k in ("fr", "k_reed"): p[k] = p[k] * r
p["pM"] = p["k_reed"] * p["H_mf"]
rp, rh = A.bore_arrays(b, N); x0, vmp, th = A.mouthpiece(b)
m = dict(note=f"{'Soprano' if pitch > 0 else 'Tenor'}: bore digitised from the profile graph published by M. Postma (sax.mpostma.nl), hole diameters from his tables; {geom['source']}. "
              f"Reed and player: the alto's ({sys.argv[2].split('/')[-1]}), scaled to this horn. geometry {sys.argv[1].split('/')[-1]}",
         n_cells=N, apex=0, holes=[dict(node=n, radius=rad) for n, rad in geom["order"]],
         vents=[dict(note=v["note"], node=int(round(v["node"] * N / alto["n_cells"])), radius=v["radius"] / r) for v in alto["vents"]], tune=[],
         params=p, out_lp_hz=alto["out_lp_hz"], hole_nl=geom["hole_nl"], out_gain=alto["out_gain"] * r,
         bore=dict(rp=[float(v) for v in rp], rh=[float(v) for v in rh], x0=float(x0), vmp=float(vmp), t_hole=float(th), t_closed=float(A.closed_chimney(b))),
         air_c=b["air_c"], listen_deg=alto["listen_deg"], pitch=pitch)
if "end_corr" in b: m["end_corr"] = b["end_corr"]
json.dump(m, open(out, "w"), indent=1); print(out, N, "cells; mouthpiece", round(vmp * 1e6, 2), "cc; reed resonance", round(p["fr"]), "Hz")
