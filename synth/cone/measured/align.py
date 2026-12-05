"""Which dimensions bend the octave alignment of the fingerings: one change at a time, the tone holes placed again each time,
the lowest note kept by the air temperature. Prints the stretch (second resonance against twice the first, cents) over the 16
first-register fingerings. usage (from synth/cone): python measured/align.py"""
import sys, json, numpy as np
from multiprocessing import Pool
import alto as A
HERE = __import__('pathlib').Path(__file__).resolve().parent
g = json.load(open(HERE / "alto_geom_v20.json")); b0 = g["bore"]; M0 = b0["mp_cells"]; holes0 = [(n - M0, r) for n, r in g["order"]][:15]
g16 = json.load(open(HERE / "alto_geom_v16.json")); horn = g16["bore"]["profile"]; REAL = [d / 2000 for d in (40.0, 38.8, 34.6, 32.1, 32.8, 37.4, 30.0, 28.2, 25.1, 25.1, 24.8, 20.0, 19.9, 20.0, 20.2)]
WEDGE = [(0.0, 28.9), (2.8, 53.1), (6.8, 55.8), (18.3, 87.1), (24.3, 112.0), (39.7, 185.0), (45.8, 206.0)]
NECK = dict(none=lambda x: 1.0, wide=lambda x: 1.03 if x < 0.20 else 1.03 - 0.03 * min((x - 0.20) / 0.05, 1.0), tip=lambda x: 1.0 + 0.04 * max(1 - x / 0.20, 0.0),
            bump=lambda x: 1.0 + 0.04 * max(1 - abs(x - 0.10) / 0.06, 0.0), bump2=lambda x: 1.0 + 0.04 * max(1 - abs(x - 0.18) / 0.06, 0.0), narrowtip=lambda x: 1.0 - 0.04 * max(1 - x / 0.20, 0.0))
def build(neck="none", body=1.0, tclosed=4e-3, thole=8e-3, wedge=1.0, chamber=206.0, reed=1.5e-6, cyl=21.5e-3):
    pts = [[x / 1000, float(np.sqrt(a * wedge / np.pi)) / 1000] for x, a in WEDGE[:-1]] + [[WEDGE[-1][0] / 1000, float(np.sqrt(chamber / np.pi)) / 1000]]; rc = pts[-1][1]
    Lm = round((pts[-1][0] + cyl) / A.DX) * A.DX; b = dict(b0); b.update(vmp=reed, mp_cells=int(round(Lm / A.DX)), t_closed=tclosed, t_hole=thole)
    b["profile"] = pts + [[Lm - 1e-6, rc]] + [[x + Lm, r * NECK[neck](x) * (body if x > 0.25 else 1.0)] for x, r in horn]
    if "bends" in g16["bore"]: b["bends"] = [[a + Lm, c + Lm, R] for a, c, R in g16["bore"]["bends"]]
    return b
def run(job):
    name, kw = job; b = build(**kw); L = b["profile"][-1][0]
    N, order = A.tune(ratio=0.7, apex=0, bmin=0.45, bmax=0.9, bore=b, length=L, calibrate=("air_c",), radii=REAL, passes=1, quick=True, start=[(n + b["mp_cells"], r) for n, r in holes0])
    out = []
    for k, m in enumerate(A.FIRST):
        fs, zs = A.peaks2(N, order[::-1], k, A.midi_f(m), 0, b); out.append(1200 * np.log2(fs[1] / fs[0] / 2) if len(fs) > 1 else np.nan)
    return name, b["air_c"], out
JOBS = [("as built (v20)", {}),
        ("neck 3 % wider (first 20 cm)", dict(neck="wide")),
        ("neck tip 4 % wider, tapering to none at 20 cm", dict(neck="tip")),
        ("neck 4 % wider at 10 cm only (bump)", dict(neck="bump")), ("neck 4 % wider at 18 cm only", dict(neck="bump2")), ("neck tip 4 % narrower, tapering to none at 20 cm", dict(neck="narrowtip")),
        ("body 2 % wider below 25 cm", dict(body=1.02)),
        ("closed-hole chimney 8 mm (4)", dict(tclosed=8e-3)), ("closed-hole chimney 1 mm", dict(tclosed=1e-3)),
        ("open-hole length 5 mm (8)", dict(thole=5e-3)), ("open-hole length 12 mm", dict(thole=12e-3)),
        ("wedge 25 % more area", dict(wedge=1.25)), ("chamber 14 mm across (16.2)", dict(chamber=154.0)),
        ("reed compliance 3 cc (1.5)", dict(reed=3.0e-6)), ("reed compliance 0.5 cc", dict(reed=0.5e-6)),
        ("mouthpiece 6 mm further on the cork", dict(cyl=15.5e-3)), ("mouthpiece 6 mm further off", dict(cyl=27.5e-3))]
if __name__ == "__main__":
    with Pool(8) as pool:
        for name, air, out in pool.imap(run, JOBS):
            print(f"{name:46s} air {air:4.1f} C |", " ".join(f"{v:+4.0f}" for v in out), flush=True)
