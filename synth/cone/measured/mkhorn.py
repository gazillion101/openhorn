"""Soprano and tenor horns on measured bores, made the way mkreal.py makes the alto: the bore is the digitised trace
(postma_bore/), the flare is continued to the rim with the alto's bell arc scaled to this horn, and alto.tune places
the 15 tone holes, each as near its measured diameter as the bounds allow. The fingerings and note numbers are the
alto's; the horn's own pitch (semitones from the alto) is written into the geometry.
usage (from synth/cone): python measured/mkhorn.py soprano|tenor OUT.json"""
import sys, json, time, numpy as np
import alto as A
sys.path.insert(0, str(__import__('pathlib').Path(__file__).resolve().parent)); import realbore
# hole diameters (mm): Postma's tables GatenS / GatenT, holes 1-7, 9-14, 16, 17 (the 15 semitone steps, bell upward)
HORN = dict(
    soprano=dict(trace="sop_y922", pitch=7, holes=(31.2, 31.2, 27.6, 28.5, 20.0, 24.7, 20.3, 22.0, 16.0, 14.5, 18.7, 11.0, 11.0, 11.0, 12.3), k=0.72, x0=0.15, vmp=5.0e-6, bell_extra=0.025, th=6.5e-3, tc=3.3e-3, bends=[],
                 source="a modern soprano"),
    # the soprano with its geometry as read and the air temperature (the speed of sound) as the calibration instead (owner, 2026-12-04:
    # "it's just yet another knob"); the mouthpiece volume is that of a real soprano mouthpiece with its reed (Chen, Smith, Wolfe 2009: 2.25 cc + 1.2 to 1.9 cc)
    soprano_air=dict(trace="sop_y922", pitch=7, holes=(31.2, 31.2, 27.6, 28.5, 20.0, 24.7, 20.3, 22.0, 16.0, 14.5, 18.7, 11.0, 11.0, 11.0, 12.3), k=0.72, x0=0.15, vmp=4.0e-6, th=6.5e-3, tc=3.3e-3, bends=[],
                     calibrate=("air_c",), source="a modern soprano"),
    baritone=dict(trace="bari_c12m", pitch=-12, holes=(54.2, 46.5, 40.0, 45.8, 35.0, 38.9, 28.0, 38.2, 34.9, 32.2, 28.2, 28.3, 29.1, 23.6, 27.4), k=1.40, x0=0.33, vmp=19.4e-6, th=11e-3, tc=5.5e-3,
                  bends=[[0.43, 0.57, 0.0446], [1.37, 1.72, 0.111]], source="a mid-century baritone to low B flat"),
    tenor=dict(trace="ten_y62", pitch=-5, holes=(42.5, 42.4, 33.8, 37.7, 32.0, 40.6, 29.7, 37.4, 31.3, 26.6, 31.3, 21.0, 24.6, 21.0, 27.8), k=1.20, x0=0.24, vmp=14.9e-6, th=9.5e-3, tc=4.7e-3, bends=[[0.88, 1.08, 0.0637]],
               source="a modern tenor"))
h = HORN[sys.argv[1]]; out = sys.argv[2]; A.PITCH = h["pitch"]
P = realbore.load(h["trace"]); k = h["k"]
# the trace is cut where the alto's is (radius 40.5 mm on the alto, scaled) and the rim is the alto's arc (Lefebvre 2010), scaled
cut = float(np.interp(40.5e-3 * k, P[:, 1], P[:, 0])); P = P[P[:, 0] <= cut]; RA, RC = 17.77e-3 * k, 58e-3 * k
# Soprano: the last of the trace cannot be read (it runs into the other instruments' traces), and the tube as read is
# about 45 cents sharp with a mouthpiece of realistic volume. The body's cone is continued by `bell_extra` before the arc:
# our calibration on the lowest note, checked against the resonance ratios of a measured soprano (Chen, Smith, Wolfe 2009).
if h.get("bell_extra"):
    sl = (P[-1, 1] - P[-4, 1]) / (P[-1, 0] - P[-4, 0]); P = np.vstack([P, [P[-1, 0] + h["bell_extra"], P[-1, 1] + sl * h["bell_extra"]]])
s = np.linspace(0, RA * 0.995, 40); arc = np.column_stack([P[-1, 0] + s, RC - np.sqrt(RA ** 2 - s ** 2)]); arc[:, 1] += P[-1, 1] - arc[0, 1]
P = np.vstack([P, arc[1:]]); ang = np.arctan(np.gradient(P[:, 1], P[:, 0])); P = np.column_stack([P[:, 0], P[:, 1] * np.sqrt(2 / (1 + np.cos(ang)))])
bore = dict(profile=[[float(a), float(b)] for a, b in P], t_hole=h["th"], t_closed=h["tc"], x0=h["x0"], vmp=h["vmp"], air_c=27.0, pitch=h["pitch"])
if h["bends"]: bore["bends"] = h["bends"]
t = time.time(); N, order = A.tune(ratio=0.7, apex=0, bmin=0.45, bmax=0.85, bore=bore, verbose=True, length=float(P[-1, 0]), calibrate=h.get("calibrate", ("vmp",)), radii=[d / 2000 for d in h["holes"]])
json.dump(dict(N=int(N), order=[[int(a), float(b)] for a, b in order], apex=0, hole_nl=0.5, bore=bore,
               source=f"bore: digitised from M. Postma's published profile graph ({h['source']}); hole diameters: his tables; holes placed by alto.tune"), open(out, "w"))
print("air", round(bore["air_c"], 1), "C; mouthpiece volume", round(bore["vmp"] * 1e6, 2), "cc; bell end correction", round(bore.get("end_corr", 0.61), 3)); print(out, "N", N, f"length {N * A.DX:.3f} m of {P[-1, 0]:.3f} measured; {time.time() - t:.0f}s")
print("hole x (cm):", " ".join(f"{n * A.DX * 100:.1f}" for n, _ in order)); print("hole d (mm):", " ".join(f"{2000 * b:.1f}" for _, b in order)); print("measured d: ", " ".join(f"{d:.1f}" for d in h["holes"]))
