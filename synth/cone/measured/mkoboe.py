"""An oboe, provisional: typical dimensions of a modern oboe from memory of the literature, NOT a measured instrument
(oboe/README.md).
  reed    a double reed 7 mm wide at the tip, slit about 0.4 mm, cane 25 mm long on a staple 47 mm long whose bore
          widens from 2.5 to 4.7 mm; reed and staple are part of the solved bore (as the duduk's reed is).
  bore    a cone from the staple (4.7 mm) to 16 mm where the bell begins, then a bell flaring to 37 mm over 60 mm.
  holes   15, one per semitone (spec/WxControl.agda), 3 mm across at the top to 8 mm at the bottom; placed by the tuner.
The tube's length is ours to find: the lowest note (B flat 3) is brought to pitch by it, then by the air temperature.
usage (from synth/cone/measured, PYTHONPATH=..:.): python mkoboe.py GEOM_OUT.json [quick]"""
import sys, json, os, subprocess, numpy as np, soundfile as sf
import alto as A, clarinet_model as M
LOW = 58; TOP1 = 73; TOP = 82; NOTES = range(LOW, TOP + 1); RADII = [float(r) for r in np.linspace(4.0e-3, 1.5e-3, 15)]
def setup(): A.FIRST = list(range(LOW, TOP1 + 1)); A.PITCH = 0
def bore(length=0.64, vmp=0.2e-6, t_hole=6.0e-3, t_closed=4.0e-3, span=6):
    tip = float(np.sqrt(7e-3 * 0.4e-3 / np.pi)); lb = length - 0.06
    return dict(profile=[[0.0, tip], [0.025, 1.25e-3], [0.072, 2.35e-3], [lb, 8.0e-3], [lb + 0.03, 10.5e-3], [length, 18.5e-3]], t_hole=t_hole, t_closed=t_closed, x0=0.24, vmp=vmp,
                reed_span=span, pitch=0, air_c=25.0, end_corr=0.61)
def build(quick=False, voicing=None, start=None, **kw):
    setup(); t0 = A.midi_f(LOW) * (2 ** (voicing[0] / 1200) if voicing is not None else 1.0); closed = [tuple(o) for o in start][::-1] if start else []; best = None
    for L in np.arange(0.56, 0.72, A.DX):
        b = bore(length=float(L), **kw); N = int(round(L / A.DX))
        if closed and closed[-1][0] >= N - 1: continue
        e = abs(np.log2(A.peak(N, closed, 0, t0, 0, b, 150) / t0))
        if best is None or e < best[0]: best = (e, float(L))
    b = bore(length=best[1], **kw); L = best[1]
    N, order = A.tune(ratio=0.55, apex=0, bmin=0.25, bmax=0.9, bore=b, length=L, calibrate=("air_c",), radii=RADII, passes=1 if quick else 2, quick=quick, start=start, voicing=voicing, span=8)
    return b, N, order
def model_of(g, base, vents=None):
    b = g["bore"]; N = g["N"]; m = json.loads(json.dumps(base)); rp, rh = A.bore_arrays(b, N); x0, vmp, th = A.mouthpiece(b)
    m.update(kind="oboe", n_cells=int(N), holes=[dict(node=int(n), radius=float(r)) for n, r in g["order"]], tune=[], air_c=b["air_c"], reed_span=b["reed_span"], pitch=0, listen_deg=60,
             vents=vents if vents is not None else [dict(note=74, node=int(round(0.11 / A.DX)), radius=0.5e-3)],
             bore=dict(rp=[float(v) for v in rp], rh=[float(v) for v in rh], x0=float(x0), vmp=float(vmp), t_hole=float(th), t_closed=float(A.closed_chimney(b))))
    for k in ("fine_cents", "fine_breaths", "membrane", "embouchure"): m.pop(k, None)
    m["note"] = "Oboe, provisional: typical dimensions, not a measured instrument; a cone with reed and staple, 15 holes placed by our tuner, one octave vent; reed and player are ours (synth/cone/measured/mkoboe.py, voice_oboe.py)."
    return m
def play(m, notes=NOTES, ccs=(60, 100), tag=""):
    """-> {(note, cc): (what, cents, ms to speak)}; what: '=' the note, 'L' an octave below, 'H' a higher register, '-' silence, '?' else."""
    json.dump(m, open(M.S + f"/ob{tag}.json", "w")); ev = []; marks = []; t = 0.3
    for cc in ccs:
        for n in notes:
            ev.append([t, 0x90, n, 100]); ev += [[t + 0.002 * i, 0xB0, 2, int(cc * i / 10)] for i in range(11)]
            ev += [[t + 0.6, 0xB0, 2, 0], [t + 0.62, 0x80, n, 0]]; marks.append((t, n, cc)); t += 0.9
    json.dump(ev, open(M.S + f"/obev{tag}.json", "w"))
    subprocess.run([M.RT + "/target/release/replay", M.S + f"/ob{tag}.json", M.S + f"/obev{tag}.json", M.S + f"/obo{tag}.wav", "--chain", M.S + "/nochain.json", "--size", "0"], check=True, capture_output=True)
    x, fs = sf.read(M.S + f"/obo{tag}.wav"); out = {}
    for t0, n, cc in marks:
        f = 440 * 2 ** ((n - 69) / 12); s = x[int((t0 + 0.35) * fs):int((t0 + 0.58) * fs)]
        if np.sqrt((s ** 2).mean()) < 1e-3: out[(n, cc)] = ("-", 0.0, 999.0); continue
        g = M.f0(s, fs, f * 0.4, f * 2.6); st = 12 * np.log2(g / f)
        r = "=" if abs(st) < 0.7 else "L" if abs(st + 12) < 1.0 else "H" if st > 6 else "?"
        e = np.abs(x[int(t0 * fs):int((t0 + 0.6) * fs)]); e = np.convolve(e, np.ones(240) / 240, "same"); lv = e[int(0.4 * fs):].mean()
        out[(n, cc)] = (r, 100 * st, 1000 * np.argmax(e > 0.5 * lv) / fs if lv > 1e-4 else 999.0)
    return out
def show(out, ccs=(60, 100)):
    print(f"right note {sum(v[0] == '=' for v in out.values())} of {len(out)}")
    for cc in ccs:
        for lbl, rng in (("first ", range(LOW, TOP1 + 1)), ("second", range(TOP1 + 1, TOP + 1))):
            print(f"  breath {cc:3d}  {lbl}: " + " ".join(f"{out[(n, cc)][1]:+4.0f}" if out[(n, cc)][0] == "=" else f"   {out[(n, cc)][0]}" for n in rng))
if __name__ == "__main__":
    b, N, order = build(quick=len(sys.argv) > 2)
    print(f"N = {N}, {N * A.DX * 1000:.0f} mm, air {b['air_c']:.1f} C; holes mm from the tip / mm across:", " ".join(f"{n * A.DX * 1000:.0f}/{2000 * r:.1f}" for n, r in order))
    json.dump(dict(N=int(N), order=[[int(a), float(r)] for a, r in order], bore=b, source="typical oboe dimensions (provisional); holes placed by our tuner (mkoboe.py)"), open(sys.argv[1], "w"))
