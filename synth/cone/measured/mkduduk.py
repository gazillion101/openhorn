"""A duduk in A, provisional: no complete measured duduk could be read (duduk/README.md).
  body    12 mm bore; 355 mm long with an always-open tuning hole 59 mm above the bottom: an owner's and a seller's
          figures (HyeForum thread "Duduk", 2003). Our tube ends where it has to for the lowest note (see build).
  reed    one piece of cane tube, round where it enters the body and pressed flat at the other end, where the two sides
          of the same tube leave a slit; no mouthpiece. 105 mm long, 18 mm wide at the tip, slit about 0.3 mm: figures
          reported from Maugeais and Dalmont, "What makes the duduk special" (Acta Acustica 2024), which we have not read
          ourselves. Its inside shape here is ours, from that and a photograph: a tube of 11.5 mm inside (half its
          circumference is the 18 mm of the tip) whose height falls evenly from round at the bridle, 55 mm from the tip, to
          the slit; the circumference stays. The last 15 mm sit inside the body.
  holes   17, one per semitone from F sharp 3 to B4 (spec/WxControl.agda; 12 until 2026-12-09), each about 9.5 mm across as the real finger holes are; placed by the tuner.
The lowest note (sounding F sharp 3) is brought to pitch by the tube's length, then the air temperature.
usage (from synth/cone/measured, PYTHONPATH=..): python mkduduk.py"""
import json, numpy as np
import alto as A
LOW = 54; HOLES = 17; HOLE_R = 4.75e-3
def setup(): A.FIRST = list(range(LOW, LOW + HOLES + 1)); A.PITCH = 0
REED = dict(length=0.105, inside=11.5e-3, flat=0.055, slit=0.3e-3, in_body=0.015)
def reed_profile(n=12):
    """[[m from the tip, radius of the circle with the same area]] along the flattened part: a tube of constant
    circumference pressed to height h is two flat sides and two half-round ends."""
    d = REED["inside"]; P = np.pi * d; out = []
    for i in range(n + 1):
        x = REED["flat"] * i / n; h = REED["slit"] + (d - REED["slit"]) * i / n; a = h * (P - np.pi * h) / 2 + np.pi * h * h / 4; out.append([x, float(np.sqrt(a / np.pi))])
    return out
def bore(body=0.355, vmp=1.5e-6, t_hole=9.0e-3, t_closed=5.5e-3, span=8):
    L = REED["length"]; join = L - REED["in_body"]
    return dict(profile=reed_profile() + [[join, REED["inside"] / 2], [join + 1e-4, 6.0e-3], [join + body, 6.0e-3]], t_hole=t_hole, t_closed=t_closed, x0=0.24, vmp=vmp,
                reed_span=span, pitch=0, air_c=25.0, end_corr=0.61)
def build(quick=False, voicing=None, start=None, **kw):
    """The tube's sounding length is ours to find: a duduk's lowest note comes from a tuning hole that is always open,
    59 mm above the bottom end on the measured instrument, and no measurement says how long the tube acts. The length is
    chosen (whole cells) so that the lowest note is in tune with air near 25 degrees; the temperature takes the rest."""
    setup(); t0 = A.midi_f(LOW) * (2 ** (voicing[0] / 1200) if voicing is not None else 1.0); closed = [tuple(o) for o in start][::-1] if start else []
    best = None
    for body in np.arange(0.250, 0.3551, A.DX):
        b = bore(body=float(body), **kw); N = int(round(b["profile"][-1][0] / A.DX))
        if closed and closed[-1][0] >= N - 1: continue
        b["air_c"] = 25.0; e = abs(np.log2(A.peak(N, closed, 0, t0, 0, b, 150) / t0))
        if best is None or e < best[0]: best = (e, float(body))
    # the closed holes' chimneys add air to the tube and flatten the lowest note: with 17 of them the length found on the
    # bare tube needs air above 45 degrees, so the tube is shortened a cell at a time until the temperature can take the rest
    for cut in range(40):
        body = best[1] - cut * A.DX; b = bore(body=body, **kw); L = b["profile"][-1][0]; b["body"] = body
        try:
            N, order = A.tune(ratio=0.75, apex=0, bmin=0.3, bmax=0.92, bore=b, length=L, calibrate=("air_c",), radii=[HOLE_R] * HOLES, passes=1 if quick else 2, quick=quick, start=start, voicing=voicing, span=10)
            return b, N, order
        except ValueError as e:
            if "lowest note" not in str(e): raise
    raise ValueError("no body length brings the lowest note in tune")
def model_of(b, N, order, base):
    m = json.loads(json.dumps(base)); rp, rh = A.bore_arrays(b, N); x0, vmp, th = A.mouthpiece(b)
    m.update(kind="duduk", n_cells=int(N), holes=[dict(node=int(n), radius=float(r)) for n, r in order], tune=[], air_c=b["air_c"], reed_span=b["reed_span"], pitch=0, vents=[], listen_deg=60,
             bore=dict(rp=[float(v) for v in rp], rh=[float(v) for v in rh], x0=float(x0), vmp=float(vmp), t_hole=float(th), t_closed=float(A.closed_chimney(b))))
    for k in ("fine_cents", "fine_breaths"): m.pop(k, None)
    return m
if __name__ == "__main__":
    b, N, order = build(quick=True)
    print(f"N = {N}, air {b['air_c']:.1f} C; holes mm from the tip / mm across:", " ".join(f"{n * A.DX * 1000:.0f}/{2000 * r:.1f}" for n, r in order))
