"""Write the string files of violin, viola and double bass (rt/NAME_v1.json), as rt/cello_v1.json was made by hand.

Strings: length and mass per length are the middle of the ranges K. Guettler gives for commonly used strings (2012);
inharmonicity and the decay of the modes are the medians G. Percival measured on five violins and two violas (thesis,
Glasgow 2013, tables 3.3 and 3.5). Nothing of the kind was found for the double bass: its strings take the cello's
figures, string for string from the lowest, except the decay of the low E (0.45 s, measured on a bass: Bavu, Smith and
Wolfe 2005). Twisting is measured for a cello D string only (Woodhouse, Euphonics 9.6.3): every string here is given
the same torsional wave speed (1060 m/s) and the same ratio of torsional to transverse impedance (2.7).
The bow: the cello's settings, its place and forces scaled to the instrument (ours, to confirm).
The body is fitted afterwards (fit_body.py) and put in with --body.

usage: mkstrings.py NAME [--body BODY.json] [--gain G]
"""
import sys, os, json
HERE = os.path.dirname(os.path.abspath(__file__))
# open note, mass kg/m, inharmonicity, b1, b2 (lowest string first)
DATA = {
 "violin": dict(length=0.328, strings=[(55, 2.605e-3, 25.9e-5, 1.63, 0.225), (62, 1.275e-3, 36.3e-5, 3.44, 0.300), (69, 0.665e-3, 21.7e-5, 3.24, 0.324), (76, 0.43e-3, 5.0e-5, 6.64, 0.053)],
                force_max=2.0, rest_force=0.12, words="Violin. Inharmonicity and decay: medians of five violins (Percival)."),
 "viola": dict(length=0.375, strings=[(48, 5.63e-3, 27.5e-5, 2.90, 0.084), (55, 2.505e-3, 15.2e-5, 1.02, 0.155), (62, 1.115e-3, 9.8e-5, 3.42, 0.136), (69, 0.74e-3, 7.8e-5, 5.14, 0.122)],
               force_max=2.5, rest_force=0.19, words="Viola. Inharmonicity and decay: means of two violas (Percival)."),
 "bass": dict(length=1.06, strings=[(28, 40.72e-3, 58.2e-5, 2.2, 0.125), (33, 22.165e-3, 21.7e-5, 1.05, 0.090), (38, 12.04e-3, 16.8e-5, 1.84, 0.138), (43, 6.615e-3, 6.0e-5, 3.05, 0.089)],
              force_max=5.0, rest_force=1.25, accel=3, words="Double bass, orchestra tuning (sounding pitch). Inharmonicity and decay are NOT measured on a bass: the cello's figures, string for string, except the low E's decay (0.45 s, Bavu, Smith and Wolfe 2005)."),
}
if __name__ == "__main__":
    name = sys.argv[1]; d = DATA[name]; L = d["length"]; arg = lambda k, dflt: sys.argv[sys.argv.index(k) + 1] if k in sys.argv else dflt
    strings = []
    for o, m, inh, b1, b2 in d["strings"]:
        z = m * 2 * L * 440 * 2 ** ((o - 69) / 12)
        strings.append(dict(open=o, length=L, mass=m, inharm=inh, b1=b1, b2=b2, twist_hz=round(1060 / (2 * L), 1), twist_z=round(2.7 * z, 3), twist_q=34))
    body = json.load(open(arg("--body", ""))) if "--body" in sys.argv else None
    model = dict(
        note=d["words"] + " Strings: length and mass per length from K. Guettler's table of commonly used strings (2012); the tension is what tunes each string. Twisting: assumed as on a cello D string. Bow: the friction of rosin within a cycle of the string, as measured with a cello bow (J. Woodhouse, Euphonics, section 9.6.2). Body: fitted to the University of Iowa recordings (bowed, mf and ff). synth/strings/mkstrings.py, fit_body.py.",
        out_gain=float(arg("--gain", "6.5")),
        bowed=dict(instrument=name, strings=strings, friction="cycle", bow_from_bridge=round(0.13 * L, 4), bow_reach=1.5, bow_follow=0.7, bow_speed=0.5, force_max=d["force_max"], bow_accel=d.get("accel", 6), bow_ms=30, open_ms=150,
                   force_part=0.1, rest_force=d["rest_force"], body=[dict(hz=round(h, 1), q=round(q, 1), gain=float("%.4g" % g)) for h, q, g in body["modes"]] if body else [], direct=0.0 if body else 1.0, gain=1.0))
    out = HERE + "/../../rt/%s_v1.json" % name
    s = json.dumps(model, indent=1)
    open(out, "w").write(s); print(out, len(strings), "strings,", len(model["bowed"]["body"]), "body resonances")
