"""A fit_char.py result, searched from a preset's own horn, as a preset on the tenor's "dark" setup.
From synth/tone_match, PYTHONPATH=. : setup_preset.py START_MODEL BEST PRESET_IN PRESET_OUT NAME
START_MODEL is what the search started from (compare.as_app of the horn and PRESET_IN, without "setups"), BEST its best.json."""
import sys, json, numpy as np
import optimise as O
start, bestp, pin, pout, name = sys.argv[1:6]
m0 = json.load(open(start)); best = json.load(open(bestp)); V = json.load(open("../../rt/tenor_v14.json")); dark = V["setups"]["dark"]["params"]
class J: model = m0; voicing = None
m, b = O.Job.build(J, np.array(best["x"])); print("breath", b); R = 2 ** (V["pitch"] / 12)
app = lambda k, v: v * R if k.startswith("H_") or k == "wid" else v / R if k in ("fr", "k_reed") else v
p = json.load(open(pin)); p["params"] = {k: app(k, v) for k, v in m["params"].items() if not isinstance(v, dict) and (k not in dark or abs(v - dark[k]) > 1e-12 * max(1, abs(v)))}
p["model"] = {"out_lp_hz": m["out_lp_hz"], "hole_nl": m["hole_nl"], "note_voicing": [], "tune": m.get("tune", []), "fine_breaths": [], "fine_cents": []}
p["name"] = name; p["setup"] = "dark"; json.dump(p, open(pout, "w"), indent=1); print(sorted(p["params"]), p["model"]["out_lp_hz"], p["model"]["hole_nl"])
