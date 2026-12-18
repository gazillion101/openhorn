"""The recorders' second models: the measured originals as copies at a' = 440, their holes tuned as a maker tunes a copy.
  recorder: rt/recorder_v2.json, the Poerschmann baroque alto in F (original at a' = 415: every length times 2^(-1/12))
  ganassi:  rt/ganassi_v2.json, the renaissance alto SAM 135 in G (original near a' = 466: every length times 2^(1/12))
A maker's copy at another pitch has every length scaled, and so have these: bore, holes, wall, window, windway. Sources,
checks and what is ours: recorder/README.md. The output filter and the rest of the player are those of the first models.
Run from this directory with PYTHONPATH=..: python mkrecorder.py [recorder|ganassi ...]"""
import sys, json, math, numpy as np
import mkrim
CFG = dict(
    recorder=dict(
        out="recorder_v2.json", base="recorder_v1.json",
        scale=2 ** (-1 / 12),
        hole=1.107,                   # ours: the holes' acoustic size against the drawn diameter (all are undercut)
        # ours: each hole's size again, from the foot up, as a maker tunes a copy: set so that F4 to D6 stand in tune at a
        # medium breath (fit, 2026-12-17; limits 0.7 to 1.3: the lowest hole is at its limit)
        tuned=[0.700, 1.084, 1.055, 0.918, 1.070, 1.048, 0.917, 1.003],
        wall=4.5e-3,                  # ours: the holes' depth
        window_len=8.340e-3,          # ours: the window's acoustic length
        window=(10.9e-3, 4.1e-3),     # drawn: the window's width and cut-up
        windway=(0.6e-3, 27.0e-3),    # drawn: the windway's height at its exit; ours: the length that gives its air's inertia
        # ours: the edge stands this far off the jet's middle. It sets the even harmonics: with it the 2nd stands 33 to 36 dB
        # under the 1st, as in a recording of a baroque alto (README)
        chamfer=0.025e-3,
        # the tuning table: E6 only. Its fingering sounds a fourth low on this model (a stronger resonance there), so the note
        # is that sound moved up 451 cents. Owner, 2026-12-17: "If we can't play those notes, let's transpose or use a tuning table."
        tune=[0.0] * 23 + [-451.0, 0.0],
        # the player: pressure rises with the note (150 Pa at A4, power 1.35: 110 Pa at F4, 714 Pa at F6; the sheet has 118 to
        # 471, so the top is blown half as hard again), no extra pressure for upper or lower notes. The breath moves the
        # pressure only from 0.85 to 1.03 of that, as a recorder player does: less, and the note goes flat, speaks late and
        # the upper notes drop
        player=dict(pM=150.0, g_pp=0.85, g_mf=1.0, g_ff=1.03, vent_g=1.0, low_g=1.0),
        # the jet (Verge, Fabre, Auvray; engine.rs Jet). Ours: delta, growth with steep, smooth.
        # balance (not physics): the level falls 5.8 dB an octave more than the model's own, to stand as in a recording of a
        # baroque alto's chromatic scale, where F4 to D6 differ by about 3 dB; the model's upper octave is 8 dB louder
        jet=dict(conv=0.5, growth=0.178, steep=4.0, smooth=1.0, cut=0.0, delta=2.25, balance=1.93, rise=1.35, flow=2 / 3),
        note="A copy at a' = 440: every length of the original (a' = 415) times 0.944. A tuning table for E6 only. "),
    ganassi=dict(
        out="ganassi_v2.json", base="ganassi_v1.json",
        scale=2 ** (1 / 12),
        hole=1.107,                   # ours: as the baroque alto's
        # ours: each hole's size again, from the foot up, set so that G4 to C6 stand in tune at a medium breath (fit,
        # 2026-12-17, limits 0.7 to 1.3 in each of two rounds)
        tuned=[1.113, 1.394, 0.986, 1.013, 0.949, 1.113, 0.939, 1.395],
        wall=4.0e-3,                  # ours: the holes' depth
        window_len=6.069e-3,           # ours: the window's acoustic length
        # B flat 5 is a fork (spec/WxControl.agda): it speaks only blown harder than its neighbours, as a player blows a fork
        note_voicing=[dict(note=82, g=1.4)],
        window=(13.6e-3, 5.4e-3),     # measured: the window's width and cut-up
        windway=(1.0e-3, 27.0e-3),    # ours: the windway's height at its exit and the length that gives its air's inertia
        chamfer=0.04e-3, tune=[],
        player=dict(pM=190.0, g_pp=0.85, g_mf=1.0, g_ff=1.03, vent_g=1.0, low_g=1.0),
        # the jet drives less than the baroque alto's and the window loses more (vena 0.4; 0.6 is the usual): with the
        # baroque values the 3rd harmonic stood 9 dB under the 1st, in a recording of a renaissance recorder 22; with
        # these 17, and G4 still starts in about 125 ms (with a weaker jet alone, 230 ms)
        jet=dict(conv=0.5, growth=0.12, steep=4.0, smooth=1.0, cut=0.0, delta=1.5, vena=0.4, balance=1.93, rise=1.35, flow=2 / 3),
        note="A copy at a' = 440: every length of the original (near a' = 466) times 1.059. "))
def build(kind, **over):
    c = dict(CFG[kind], **over); S = c["scale"]; sp = mkrim.SPEC[kind]; DX = mkrim.DX; m = json.load(open("../../../rt/" + c["base"])); p = m["params"]
    xs = np.array([x for x, _ in sp["bore"]]) / 1000 * S; rs = np.array([d / 2000 for _, d in sp["bore"]]) * S
    N = int(round(sp["length"] / 1000 * S / DX))
    m["n_cells"] = N
    m["bore"].update(rp=[float(v) for v in np.interp(np.arange(N + 1) * DX, xs, rs)], rh=[float(v) for v in np.interp((np.arange(N) + 0.5) * DX, xs, rs)], t_hole=c["wall"] * S, t_closed=3.0e-3 * S)
    m["holes"] = [dict(node=int(round(x / 1000 * S / DX)), radius=float(d / 2000 * c["hole"] * S * t)) for (x, d), t in zip(sp["holes"], c["tuned"])]
    (wb, ww), (wh, wl) = c["window"], c["windway"]
    m["embouchure"].update(radius=math.sqrt(wb * ww / math.pi) * S, length=c["window_len"] * S)
    m.update(tune=list(c["tune"]), air_c=22.0, half_open=c.get("half_open", 0.25), part_loss=True)
    if "thumb_open" in c: m["thumb_open"] = c["thumb_open"]
    if "note_voicing" in c: m["note_voicing"] = c["note_voicing"]
    p.update(c["player"])
    p["jet"].update(h=wh * S, b=wb * S, w_min=ww * S, w_max=ww * S, channel=wl * S, angle=math.degrees(math.atan(c["chamfer"] / ww)), **c["jet"])
    m["note"] = sp["note"] + c["note"] + "A windway and a window: an air jet onto the edge (jet-drive model). The holes' depth and acoustic size, the window's acoustic length, the jet and the player are ours. synth/cone/measured/mkrecorder.py."
    return m
if __name__ == "__main__":
    for kind in sys.argv[1:] or list(CFG):
        json.dump(build(kind), open("../../../rt/" + CFG[kind]["out"], "w"), indent=1)
