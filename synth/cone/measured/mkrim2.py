"""Kaval and ney, second voicing (rt/kaval_v2.json, rt/ney_v2.json): the tubes and holes of the first models (mkrim.py),
with the jet, player and output of the flute's second voicing (mkflute2.py, set against recordings of a played flute;
no recording of a kaval or a ney was used) and the tuning tables measured anew with it (each note from silence at a
medium breath). Run from this directory: python mkrim2.py"""
import json
FIRST_TOP = dict(kaval=73, ney=71)          # the top of the first register (spec/WxControl.agda firstTop)
# cents each note stands off with this voicing, from the lowest note up; the voice corrects them by resizing the horn
TUNE = dict(kaval=[-65.0, -19.0, -48.0, -53.0, -72.0, -61.0, -47.0, -40.0, -20.0, -17.0, -13.0, 11.0, -17.0, -15.0, -33.0, -26.0, -44.0, -37.0, -24.0, -14.0, 9.0, 18.0, 20.0, 23.0],
            ney=[41.0, 62.0, 11.0, 7.0, -50.0, -3.0, -9.0, -2.0, 8.0, -34.0, -30.0, -25.0, 70.0, 87.0, 39.0, 31.0, -23.0, 29.0, 28.0, 38.0, 46.0, 8.0, 10.0, 12.0])
# kaval: its lowest note blown 0.7 as hard as its neighbours (harder, D4 overblows at a medium breath).
# ney: the upper register blown 1.2 times as hard (without, F5 starts an octave low at a soft breath)
OWN = dict(kaval=dict(note_voicing=[dict(note=62, g=0.7)], vent_g=1.0), ney=dict(note_voicing=[], vent_g=1.2))
def build(kind):
    m = json.load(open("../../../rt/%s_v1.json" % kind)); p = m["params"]; j = p["jet"]
    # as the flute's second voicing: the edge further off the jet's middle (more 2nd harmonic in the upper register), a
    # stronger drive with a lossier opening (quicker starts without a reedy tone), the lips drawn back less for low notes,
    # the pressure rising with the note's frequency to the power 1.3, the first register blown softer, a narrow range
    # of pressure over the breath, the level balance and the output's low-pass
    j.update(angle=3.0, delta=3.0, vena=0.3, reach=0.5, rise=1.3, balance=0.3)
    p.update(vent_g=OWN[kind]["vent_g"], low_g=0.6, low_below=FIRST_TOP[kind], g_ff=1.05)
    m.update(out_lp_hz=2000.0, tune=TUNE[kind], note_voicing=OWN[kind]["note_voicing"])
    m["note"] += " Second voicing: the jet, the player and the output as the flute's second voicing, the tuning table measured anew (synth/cone/measured/mkrim2.py)."
    return m
if __name__ == "__main__":
    for kind in TUNE: json.dump(build(kind), open("../../../rt/%s_v2.json" % kind, "w"), indent=1)
