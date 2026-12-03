import sys, json, time, numpy as np
import alto as A
sys.path.insert(0, str(__import__('pathlib').Path(__file__).resolve().parent)); import realbore
name, out, th, bmin, bmax, vmp = sys.argv[2], sys.argv[3], float(sys.argv[4]) * 1e-3, float(sys.argv[5]), float(sys.argv[6]), float(sys.argv[7]) * 1e-6; tc = float(sys.argv[8]) * 1e-3; air_c = float(sys.argv[9]) if len(sys.argv) > 9 else 20.0
P = realbore.load(name)
# measured tone-hole diameters (mm) of a Yamaha 62 for the 15 semitone steps, bell upward (Postma's holes 1-7, 9-14, 16, 17)
REAL = [d / 2000 for d in (40.0, 38.8, 34.6, 32.1, 32.8, 37.4, 30.0, 28.2, 25.1, 25.1, 24.8, 20.0, 19.9, 20.0, 20.2)] if len(sys.argv) > 12 else None
BELL = len(sys.argv) > 11          # the flare continued to the rim (Lefebvre 2010: arc of radius 17.77 mm, centre 58 mm off the axis), wavefronts as spherical caps
if BELL:
    P = P[P[:, 0] <= 1.0101]; RA, RC = 17.77e-3, 58e-3; s = np.linspace(0, RA * 0.995, 40); arc = np.column_stack([P[-1, 0] + s, RC - np.sqrt(RA ** 2 - s ** 2)]); arc[:, 1] += P[-1, 1] - arc[0, 1]
    P = np.vstack([P, arc[1:]]); ang = np.arctan(np.gradient(P[:, 1], P[:, 0])); P = np.column_stack([P[:, 0], P[:, 1] * np.sqrt(2 / (1 + np.cos(ang)))])
bore = dict(profile=[[float(a), float(b)] for a, b in P], t_hole=th, t_closed=tc, x0=0.24, vmp=vmp, air_c=air_c)
if BELL: bore["bends"] = [[0.64, 0.81, 0.054]]      # the bow: joints at 64 and 81 cm (Postma), a half circle of that length has a 54 mm centre-line radius
t = time.time(); N, order = A.tune(ratio=min(0.7, bmax - 0.05), apex=0, bmin=bmin, bmax=bmax, bore=bore, verbose=True, length=float(P[-1, 0]) if len(sys.argv) > 10 else None, calibrate=("vmp",) if BELL else ("end_corr", "vmp"), radii=REAL)
json.dump(dict(N=int(N), order=[[int(a), float(b)] for a, b in order], apex=0, hole_nl=0.5, bore=bore, source=f"bore: digitised from M. Postma's published profile graph ({name}); holes: placed by alto.tune"), open(out, "w"))
print("mouthpiece volume", round(bore["vmp"] * 1e6, 2), "cc; bell end correction", round(bore.get("end_corr", 0.61), 3)); print(out, "N", N, f"length {N*A.DX:.3f} m of {P[-1,0]:.3f} measured; {time.time()-t:.0f}s")
print("hole x (cm):", " ".join(f"{n*A.DX*100:.1f}" for n, _ in order)); print("hole d (mm):", " ".join(f"{2000*b:.1f}" for _, b in order))
print("hole/bore:  ", " ".join(f"{b/float(A.radius(n*A.DX, bore)):.2f}" for n, b in order))
