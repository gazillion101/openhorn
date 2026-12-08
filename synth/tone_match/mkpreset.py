"""Turn optimise.py's result into a preset with the effects set to nothing, and check the horn it describes over its
whole range. usage: python mkpreset.py RECORDING REC.json MODEL.json BEST.json WORKDIR OUT_PRESET.json NAME INSTRUMENT LOW HIGH"""
import sys, os, json, subprocess, numpy as np, soundfile as sf
import analyse as A, match as M, optimise as O
recording, recp, model, bestp, W, outp, name, inst = sys.argv[1:9]; LOW, HIGH = int(sys.argv[9]), int(sys.argv[10])
rec = json.load(open(recp)); best = json.load(open(bestp)); J = O.Job(recording, rec, model, W, min(22.0, len(rec["f0"]) * rec["hop"] / rec["fs"] - 0.5), LOW, HIGH); m, b = J.build(np.array(best["x"])); m0 = json.load(open(model))
# A preset's reed values are written for the alto; the app scales them to the horn it is used on (gui.rs preset_params):
# openings and width by 1/r, reed frequency and stiffness by r, r = 2^(the horn's pitch against the alto / 12). Ours are
# the horn's own, so the opposite is applied here. (Left out at first: every fitted tenor and soprano preset played wrong.)
R = 2 ** (m0.get("pitch", 0) / 12)
def app(k, v): return v * R if k.startswith("H_") or k == "wid" else v / R if k in ("fr", "k_reed") else v
p = json.load(open(os.path.join(M.RT, "presets/01_alto_1.json"))); p.pop("size", None); p.pop("transpose", None)
p.update(name=name, instrument=inst, enh_drive=0.0, enh_drive_breath=0.0, enh_wet=0.0, filt_lo_hz=20000.0, filt_hi_hz=20000.0, filt_q=0.707, noise=0.0, hpf_hz=20.0, eq=[[f, 0.0, 1.0] for f in (200, 600, 1800, 3200, 6500)],
         res_wet=0.0, dyn_db=0.0, echo_mix=0.0, rev_mix=0.0, gain=1.0,
         params={k: app(k, m["params"][k]) for k, w, _, _ in O.SPACE if w == "p"}, model={k: m[k] for k, w, _, _ in O.SPACE if w == "m"})
p["breath_gain"] = 1.45      # the line is played on breath 60..124 (match.line); a player's is mostly 30..70 (app logs, 2026-12-07)
if M.SIZE: p["resize"] = int(M.SIZE[1]) - m0.get("pitch", 0)      # the app scales the horn by this (gui.rs)
for where, sub in (("j", "jet"), ("l", "lips")):      # the fitted values only: the app lays them over the horn's own jet or lips
    ks = [kk for k, w, _, _ in O.SPACE if w == where for kk in (("w_min", "w_max") if k == "w" else (k,))]
    if ks: p["params"][sub] = {k: m["params"][sub][k] for k in ks}
# single notes get their own embouchure where the fitted one does not make them speak (the vent changeover)
import embouchure as E
m["note_voicing"] = []; table, before, after = E.fit(m, LOW, HIGH, W); p["model"]["note_voicing"] = table; json.dump(p, open(outp, "w"), indent=1)
t0, _, _ = E.fit(m0, LOW, HIGH, W, log=lambda x: print("the horn as built, " + x))
# the whole line, effects off, and through the preset's own (empty) effects
ev = J.events(b); full = O.Job(recording, rec, model, W, len(rec["f0"]) * rec["hop"] / rec["fs"] - 0.1, LOW, HIGH)
print("whole line, as built: %.2f dB" % full.run(np.array([np.log(1 / lo) / np.log(hi / lo) for _, _, lo, hi in O.SPACE]), "fa")[1]["dist"], end=""); full.voicing = table; c, i = full.run(np.array(best["x"]), "fb"); print("; fitted: %.2f dB" % i["dist"], {k: round(v, 3) for k, v in i.items()})
y, fs = sf.read(f"{W}/ofb.wav"); pk = float(np.abs(y).max()); print("bare peak %.3f rms %.3f" % (pk, np.sqrt((y ** 2).mean())))
print("factors", {k: round(v, 2) for k, v in best["factors"].items()})
