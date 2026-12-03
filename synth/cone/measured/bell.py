"""Bell experiments on the measured Yamaha bore: where does the lowest note land with (a) the tube cut at the last
digitised point, (b) the real flare continued to the rim (Lefebvre 2010: tangent circular arc of radius 17.77 mm whose
centre is 58 mm from the axis), (c) the same with wavefronts taken as spherical caps instead of planes.
All holes of alto_geom_v15.json closed, 27 degrees, mouthpiece 10.9 cc. usage: bell.py"""
import sys, json, numpy as np
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent)); sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import alto as A, realbore
g = json.load(open(Path(__file__).resolve().parent / "alto_geom_v15.json")); holes = [tuple(h) for h in g["order"]][::-1]
P = realbore.load("yas62"); P = P[P[:, 0] <= 1.0101]                      # measured profile up to 101 cm (80 mm across)
RA, RC = 17.77e-3, 58e-3; x1 = P[-1, 0]; s = np.linspace(0, RA * 0.995, 40)
arc = np.column_stack([x1 + (RC - RA - P[-1, 1]) * 0 + s, RC - np.sqrt(RA ** 2 - s ** 2)])   # r from 40.2 mm to the rim
arc[:, 1] += P[-1, 1] - arc[0, 1]                                         # join the measured radius
full = np.vstack([P, arc[1:]])
def spherical(prof):                                                      # plane area -> spherical cap area through the wall
    x, r = prof[:, 0], prof[:, 1]; th = np.arctan(np.gradient(r, x)); return np.column_stack([x, r * np.sqrt(2 / (1 + np.cos(th)))])
def f1(prof, ec, label):
    b = dict(profile=prof.tolist(), t_hole=8e-3, t_closed=4e-3, x0=0.24, vmp=10.9e-6, air_c=27.0, end_corr=ec); N = int(round(prof[-1, 0] / A.DX))
    f = A.peak(N, holes, 0, A.midi_f(49), apex=0, bore=b); fs2, _ = A.peaks2(N, holes, 0, f, apex=0, bore=b)
    print(f"{label:58s} length {prof[-1,0]*100:6.1f} cm, end radius {prof[-1,1]*1e3:5.1f} mm, end corr {ec:4.2f}: lowest note {1200*np.log2(f/A.midi_f(49)):+6.1f} c, octave {1200*np.log2(fs2[1]/fs2[0]/2):+5.1f} c")
cut = realbore.load("yas62")
f1(cut, 0.61, "cut at the last digitised point"); f1(cut, 0.05, "the same, end correction at its floor (the calibration)")
f1(full, 0.61, "flare continued to the rim, plane waves"); f1(full, 0.82, "the same, flanged-pipe end correction")
f1(spherical(full), 0.61, "flare to the rim, spherical wavefronts"); f1(spherical(full), 0.05, "the same, end correction at its floor")
