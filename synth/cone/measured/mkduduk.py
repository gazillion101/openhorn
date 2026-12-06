"""A duduk in A, provisional: no complete measured duduk could be read (duduk/README.md).
  body    355 mm long with a 12 mm bore: an owner's and a seller's figures (HyeForum thread "Duduk", 2003)
  reed    105 mm long, 18 mm wide at the tip, slit about 0.3 mm: figures reported from Maugeais and Dalmont, "What makes
          the duduk special" (Acta Acustica 2024), which we have not read ourselves. Its inside shape here is ours: flat
          at the tip, widening to the bore where it enters the body, 95 mm of it outside the body.
  holes   12, one per semitone (spec/WxControl.agda), each about 9.5 mm across as the real finger holes are; placed by the tuner.
The lowest note (sounding F sharp 3) is brought to pitch by the air temperature.
usage (from synth/cone/measured, PYTHONPATH=..): python mkduduk.py"""
import json, numpy as np
import alto as A
LOW = 54; HOLE_R = 4.75e-3
def setup(): A.FIRST = list(range(LOW, LOW + 13)); A.PITCH = 0
def bore(reed=0.095, body=0.355, vmp=1.5e-6, t_hole=9.0e-3, t_closed=5.5e-3, span=8):
    f = reed / 0.095
    return dict(profile=[[0.0, 1.5e-3], [0.030 * f, 4.0e-3], [0.060 * f, 5.0e-3], [reed, 6.0e-3], [reed + body, 6.0e-3]], t_hole=t_hole, t_closed=t_closed, x0=0.24, vmp=vmp,
                reed_span=span, pitch=0, air_c=25.0, end_corr=0.61)
def build(quick=False, voicing=None, start=None, **kw):
    setup(); b = bore(**kw); L = b["profile"][-1][0]
    N, order = A.tune(ratio=0.75, apex=0, bmin=0.3, bmax=0.92, bore=b, length=L, calibrate=("air_c",), radii=[HOLE_R] * 12, passes=1 if quick else 2, quick=quick, start=start, voicing=voicing, span=10)
    return b, N, order
def model_of(b, N, order, base):
    m = json.loads(json.dumps(base)); rp, rh = A.bore_arrays(b, N); x0, vmp, th = A.mouthpiece(b)
    m.update(kind="duduk", n_cells=int(N), holes=[dict(node=int(n), radius=float(r)) for n, r in order], tune=[], air_c=b["air_c"], reed_span=b["reed_span"], pitch=0, vents=[], listen_deg=60,
             bore=dict(rp=[float(v) for v in rp], rh=[float(v) for v in rh], x0=float(x0), vmp=float(vmp), t_hole=float(th), t_closed=float(A.closed_chimney(b))))
    for k in ("fine_cents", "fine_breaths"): m.pop(k, None)
    return m
if __name__ == "__main__":
    b, N, order = build(quick=True)
    print(f"N = {N}, air {b['air_c']:.1f} C; holes mm from the tip / mm across:", " ".join(f"{n * A.DX * 1000:.0f}/{2000 * r:.1f}" for n, r in order))
