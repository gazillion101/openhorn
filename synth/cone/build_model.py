"""Assemble a model file for the Rust engine (rt/) from a tuned geometry and a fit result.
usage: build_model.py GEOM.json FIT.json OUT.json [BASE_MODEL.json]
BASE_MODEL supplies the player settings the fit does not cover (vents and their voicing, breath smoothing);
the low-register special case is switched off and the tuning table emptied: etude.py fills vents and table."""
import json, sys

geom, fit = (json.load(open(a)) for a in sys.argv[1:3]); out = sys.argv[3]
base = json.load(open(sys.argv[4])) if len(sys.argv) > 4 else dict(params={}, vents=[])
p = dict(base["params"]); p.update(fit["params"]); p.update(low_g=1.0, low_h=1.0, low_qr=1.0)
top = {}
if "K" in p:                      # physical reed: stiffness; pM is then only a reference value
    p["k_reed"] = p.pop("K"); p["pM"] = p["k_reed"] * p["H_mf"]
    for k in ("vent_g", "vent_h", "vent_qr"): p[k] = fit["params"].get(k, 1.0)   # no register voicing: the fitted reed has to carry both registers
if "out_lp_hz" in p: top["out_lp_hz"] = p.pop("out_lp_hz")
for k in ("hole_nl", "out_gain"):
    if k in base: top[k] = base[k]
if "hole_nl" in geom: top["hole_nl"] = geom["hole_nl"]
if isinstance(geom.get("bore"), dict):   # free profile: the radii the Python engine uses, written out so that the Rust engine has the same numbers
    import alto as A
    rp, rh = A.bore_arrays(geom["bore"], geom["N"]); x0, vmp, th = A.mouthpiece(geom["bore"])
    top["bore"] = dict(rp=[float(v) for v in rp], rh=[float(v) for v in rh], x0=float(x0), vmp=float(vmp), t_hole=float(th), t_closed=float(A.closed_chimney(geom["bore"])))
elif "bore" in geom: top["bore"] = geom["bore"]
if isinstance(geom.get("bore"), dict) and "air_c" in geom["bore"]: top["air_c"] = geom["bore"]["air_c"]
if isinstance(geom.get("bore"), dict) and "end_corr" in geom["bore"]: top["end_corr"] = geom["bore"]["end_corr"]
if isinstance(geom.get("bore"), dict) and "listen" in geom["bore"]: top["listen_deg"] = geom["bore"]["listen"]
if isinstance(geom.get("bore"), dict) and geom["bore"].get("pitch"): top["pitch"] = geom["bore"]["pitch"]
model = dict(note=f"geometry {sys.argv[1]}; fit {sys.argv[2]} ({fit.get('version', '')}, loss {fit['loss']:.2f})",
             n_cells=geom["N"], apex=geom.get("apex", 0), holes=[dict(node=n, radius=b) for n, b in geom["order"]],
             vents=base.get("vents", []), tune=[], params=p, **top)
json.dump(model, open(out, "w"), indent=1)
print(f"wrote {out}: {model['n_cells']} cells, apex {model['apex']}, {len(model['holes'])} holes, {len(model['vents'])} vents")
