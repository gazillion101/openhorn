"""Fujara, third model (rt/fujara_v3.json): the pipe of fujara_v2.json with a duct built as the instrument's is, and the
jet of the recorders' second models in place of the settings found by search (fujara/README.md, 2026-12-17).
Run from this directory: python mkfujara3.py"""
import json, math
# the duct. Owner, 2026-12-17, of the fujara he made: its window is smaller than his alto recorder's (an alto's is about
# 11 by 4 mm). Ours: 8 mm wide and 3.5 mm high, a 1 mm air cleft. The window's height sets the pressure each harmonic
# needs (it goes as the height squared): with 8 and 10 mm the pipe stopped at the 10th or 11th harmonic at 6 kPa and
# whistled far above the note at soft breath; with 5 mm it reached the 14th; with 3.5 mm every harmonic from the 2nd up
# speaks in its turn, the 2nd and 3rd very quietly (Rusko 2004: the basic tone and the first overtone are "extremely
# quiet"), the 10th from 800 Pa, the 16th from 4.5 kPa
WINDOW = (8.0e-3, 3.5e-3)
WINDWAY = 1.0e-3
OFFSET = 0.03e-3               # ours: the edge off the jet's middle
FUND = 0.9945                  # measured: with the second model's figure the 6th harmonic stood 10 cents under the key
GAIN = 0.38                    # the level: the owner's recorded playing peaks at about half of full scale at the app's volume
def build():
    m = json.load(open("../../../rt/fujara_v2.json")); p = m["params"]; j = p["jet"]
    # the jet as the recorders' (mkrecorder.py): the wave on it averaged over its transit (smooth), so that it carries no
    # wave shorter than the window; no low-pass and high-pass on the jet's wave (cut, hp: the second model's, found by
    # search, with which the pipe also sounded its 15th to 25th harmonic, a whistle three times over the note)
    j.update(h=WINDWAY, b=WINDOW[0], w_min=WINDOW[1], w_max=WINDOW[1], conv=0.5, growth=0.178, steep=4.0, smooth=1.0, cut=0.0, hp=0.0, delta=2.25,
             angle=math.degrees(math.atan(OFFSET / WINDOW[1])), vena=0.6, flow=2 / 3, noise=0.01,
             # the air cleft's own length (ours: 60 mm): its air's inertia lets the jet come up smoothly. Without it the jet's
             # flow starts at a stroke and the pipe answers with a thump before the note (owner: "sort of a click in the
             # beginning of each blow")
             channel=0.06)
    m["embouchure"]["radius"] = math.sqrt(WINDOW[0] * WINDOW[1] / math.pi)
    # the window's acoustic length: 4.5 mm (the second model's, found by its search, was 10.5). The air in the window is a
    # mass at the pipe's top; with 10.5 mm no harmonic over the 11th spoke at any pressure (owner, 2026-12-17: "I'd add
    # even more harmonics. Real one goes higher easily")
    m["embouchure"]["length"] = 4.5e-3
    # the key's note is the pipe's 6th harmonic (it was the 5th). Ours, to confirm: with this duct the 5th speaks only from
    # 70 to 110 Pa and 12 dB under the harmonics above it (owner: "I have to blow hard to hear the sound"); the 6th holds
    # from 120 to 190 Pa at their level. The pipe's fundamental is set so that the 6th stands on the key (FUND, measured)
    m["free_blow"] = 6.0
    m["fundamental_hz"] *= FUND
    # the breath, by the pressures at which each harmonic speaks: the 6th, the key's note, 120 to 190 Pa; the 7th 210 to 330;
    # the 9th 365 to 700; the 10th 790 to 1180; the 11th near 1340; the 12th near 1500; the 13th 1700 to 2900; the 14th 3200
    # to 3900; the 16th from 4500. 130 Pa as soon as it speaks and 180 Pa at breath 0.3 (the owner's "any soft breath
    # sounds the key's note"), 700 Pa at 0.6, 6000 Pa at full breath (more than a player's breath: to confirm)
    p.update(pM=6000.0, g_thr=130 / 6000, b_thr=0.03, g_pp=180 / 6000, b_pp=0.3, g_mf=700 / 6000, b_mf=0.6, g_ff=1.0)
    m["out_gain"] *= GAIN        # the level: the owner's recorded playing peaks at half of full scale at the app's volume
    m["note"] = ("Fujara whose breath chooses the harmonic (spec/WxControl.agda, fourth reading). The 28 mm pipe with a duct as the instrument's: a window "
                 "8 mm wide and 3.5 mm high, a 1 mm air cleft, the recorders' jet. Breath up to 0.3 sounds the pipe's 6th harmonic, the key's note; above, the "
                 "7th to the 16th. Provisional pipe (not a measured fujara). synth/cone/measured/mkfujara3.py.")
    return m
if __name__ == "__main__":
    json.dump(build(), open("../../../rt/fujara_v3.json", "w"), indent=1)
