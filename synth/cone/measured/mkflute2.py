"""Concert flute, second voicing (rt/flute_v2.json): the tube and holes of flute_v1.json (mkflute.py), the jet, the player
and the output set against two recordings of a played flute (the owner's, not in the repository; flute/README.md).
Run from this directory: python mkflute2.py"""
import json
def build():
    m = json.load(open("../../../rt/flute_v1.json")); p = m["params"]; j = p["jet"]
    # the jet. The edge further off the jet's middle (3 degrees of the lip-to-edge distance, from 2): the 2nd harmonic
    # stands 14 to 16 dB under the 1st in the upper registers and 6 in the lowest, the recordings' 14 and 0 (it was 22
    # and 11). A stronger drive (delta 3, from 1) for the starts, and a lossier embouchure hole (vena 0.3; 0.6 is the
    # usual) so that the stronger drive does not saturate the jet, which gives a reedy tone (the 3rd harmonic over
    # the 2nd). The lips draw back less for the low notes (reach 0.5, from 1): with more, C4 to E flat 4 overblow.
    j.update(angle=3.0, delta=3.0, vena=0.3, reach=0.5)
    # the player: the pressure rises with the note's frequency to the power 1.3, with no step at the registers
    # (vent_g 1, from 1.65: with the step D5, E flat 5, D6 and E flat 6 started an octave low); the first register
    # blown softer (0.6 below C sharp 5, from 0.75 below E4), or its notes overblow; full breath 1.05 (from 1.2).
    # D5, the first note of the second register, blown 0.8 as hard as its neighbours: harder, it falls to D4.
    j.update(rise=1.3)
    p.update(vent_g=1.0, low_g=0.6, low_below=73, g_ff=1.05)
    m["note_voicing"] = [dict(note=74, g=0.8)]
    # the level (balance, not physics): 0.3 (from 1.1), the upper registers stand 10 dB over the lowest, as in the
    # recordings (12); the output's low-pass at 2 kHz (from 1.5)
    j.update(balance=0.3)
    m["out_lp_hz"] = 2000.0
    m["note"] = m["note"].replace("synth/cone/measured/mkflute.py.", "Second voicing: the jet, the player and the output set against recordings (synth/cone/measured/mkflute2.py).")
    return m
if __name__ == "__main__":
    json.dump(build(), open("../../../rt/flute_v2.json", "w"), indent=1)
