"""A clarinet in B flat from published measurements: the bore of one instrument, the tone holes of another (clarinet/README.md).
  bore    Debut, Kergomard, Laloe 2005, table 3: diameter against distance from the reed tip, barrel to the end of the bell
  holes   Moers, Kergomard 2011, table 1: radius and place of the 24 holes of a real clarinet. Our horns open one hole per
          semitone from the bell upward (spec/WxControl.agda), so 18 of the 24 are used: for each note of the first
          register the hole that table 2 gives as the first open one, and the next hole up for the semitones it leaves out.
          Each hole keeps its measured size as nearly as the tuning allows; its place starts at the measured one and is moved
          by the tuner (alto.tune), as for the saxophones.
  mouthpiece  ours: a duct of about 10.5 cc that ends on the barrel's diameter at 89 mm (cylinder then cone, after the model
          in van Walstijn's thesis, 2002), narrowed under the reed.
The lowest note (sounding D3) is brought to pitch by the air temperature alone.
usage (from synth/cone/measured, PYTHONPATH=..): python mkclarinet.py GEOM_OUT.json [quick]"""
import sys, json, numpy as np
import alto as A
HERE = __import__('pathlib').Path(__file__).resolve().parent
A.FIRST = list(range(50, 69)); A.PITCH = 0          # sounding D3 .. G#4 (written E3 .. A#4): the bell note and 18 holes
USED = (1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 14, 16, 17, 18, 20, 21, 23)     # Moers' hole numbers, bell upward
REGISTER = 24
def bore(vmp=1.0e-6, t_hole=9.0e-3, t_closed=7.0e-3):
    d = json.load(open(HERE / "clarinet/bore_debut2005.json"))["points_position_mm_diameter_mm"]
    body = [[x / 1000, dia / 2000] for x, dia in d if x >= 89]
    body[2][0] += 1e-4                                 # the step between barrel and upper joint, over a tenth of a millimetre
    mp = [[0.0, 3.5e-3], [0.020, 5.45e-3], [0.0353, 5.45e-3], [0.0354, 6.0e-3]]
    return dict(profile=mp + body, t_hole=t_hole, t_closed=t_closed, x0=0.24, vmp=vmp, reed_span=6, pitch=0, air_c=25.0, end_corr=0.61)
def holes():
    h = {r["no"]: r for r in json.load(open(HERE / "clarinet/holes_moers2011.json"))["holes"]}
    key = lambda r, a, b: next(v for k, v in r.items() if k.startswith(a) or k.startswith(b))
    return [(key(h[n], "x", "position") / 1000, key(h[n], "hole_radius", "radius") / 1000) for n in USED], (key(h[REGISTER], "x", "position") / 1000, key(h[REGISTER], "hole_radius", "radius") / 1000)
def build(quick=False, voicing=None, verbose=True, start=None, **kw):
    b = bore(**kw); hs, reg = holes()
    start = start or [(int(round(x / A.DX)), r) for x, r in hs]
    L = b["profile"][-1][0]
    N, order = A.tune(ratio=0.45, apex=0, bmin=0.2, bmax=0.92, bore=b, length=L, calibrate=("air_c",), radii=[r for _, r in hs], passes=1 if quick else 2, quick=quick, start=start, voicing=voicing, span=8, verbose=False)
    if verbose:
        print(f"N = {N} cells, {L * 1000:.0f} mm; air {b['air_c']:.1f} C")
        print("hole: measured mm from the tip / mm across -> ours")
        for (x, r), (nd, rr), n in zip(hs, order, USED): print(f"  {n:2d}: {x * 1000:6.1f} / {2000 * r:5.2f} -> {nd * A.DX * 1000:6.1f} / {2000 * rr:5.2f}")
    return b, N, order, reg
if __name__ == "__main__":
    quick = len(sys.argv) > 2
    b, N, order, reg = build(quick=quick)
    f1 = []; f2 = []
    for k, m in enumerate(A.FIRST):
        f = np.linspace(0.8 * A.midi_f(m), 4.2 * A.midi_f(m), 3000); z = np.abs(A.zin(f, N, order[::-1], k, bore=b))
        pk = [i for i in range(1, len(f) - 1) if z[i] > z[i - 1] and z[i] > z[i + 1] and z[i] > 0.05 * z.max()]
        f1.append(1200 * np.log2(f[pk[0]] / A.midi_f(m))); f2.append(1200 * np.log2(f[pk[1]] / f[pk[0]] / 3) if len(pk) > 1 else np.nan)
    print("first resonance against the note (cents):", " ".join(f"{e:+.0f}" for e in f1))
    print("second resonance against a twelfth above the first (cents):", " ".join(f"{e:+.0f}" for e in f2))
    json.dump(dict(N=int(N), order=[[int(a), float(r)] for a, r in order], register=[reg[0], reg[1]], bore=b,
                   source="bore: Debut, Kergomard, Laloe 2005 (table 3); hole sizes and starting places: Moers, Kergomard 2011 (table 1); mouthpiece ours; places by our tuner (mkclarinet.py)"), open(sys.argv[1], "w"))
