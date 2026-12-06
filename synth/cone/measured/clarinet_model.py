"""The playable clarinet model from a geometry (mkclarinet.py), and its playing test: every note of both registers tongued
cold through the real-time engine (rt replay), the pitch that sounds against the note.
usage (from synth/cone/measured, PYTHONPATH=..): python clarinet_model.py GEOM.json REED_MODEL.json MODEL_OUT.json"""
import sys, json, os, subprocess, tempfile, numpy as np, soundfile as sf
import alto as A
HERE = os.path.dirname(os.path.abspath(__file__)); RT = os.path.join(HERE, "../../../rt")
S = tempfile.mkdtemp(prefix="ohcl_"); json.dump({"enabled": False}, open(S + "/nochain.json", "w"))
def model_of(g, base, vent_r=None, vent_x=None):
    b = g["bore"]; N = g["N"]; m = json.loads(json.dumps(base)); rp, rh = A.bore_arrays(b, N); x0, vmp, th = A.mouthpiece(b)
    vx, vr = g["register"]; vr = vr * np.sqrt(th / 12.5e-3) if vent_r is None else vent_r        # the register tube is 12.5 mm long, ours t_hole: same inertance
    m["out_gain"] = 2.83                # level with the saxophones at the same breath (a small reed opening radiates far less)
    m.update(kind="clarinet", n_cells=N, holes=[dict(node=int(n), radius=float(r)) for n, r in g["order"]], tune=[], air_c=b["air_c"], reed_span=b["reed_span"], pitch=0,
             vents=[dict(note=69, node=int(round((vx if vent_x is None else vent_x) / A.DX)), radius=float(vr))], listen_deg=60,
             bore=dict(rp=[float(v) for v in rp], rh=[float(v) for v in rh], x0=float(x0), vmp=float(vmp), t_hole=float(th), t_closed=float(A.closed_chimney(b))))
    for k in ("fine_cents", "fine_breaths"): m.pop(k, None)
    m["note"] = "Clarinet in B flat: bore after Debut, Kergomard and Laloe (2005), tone-hole sizes after Moers and Kergomard (2011), 18 holes placed by our tuner, one register vent; mouthpiece, reed and player are ours (synth/cone/measured/mkclarinet.py, clarinet_model.py)."
    return m
def f0(s, fs, lo, hi):
    """Pitch by autocorrelation (a clarinet's even harmonics are weak, so a harmonic comb misreads it): the shortest period
    whose correlation is within a tenth of the best."""
    s = s - s.mean(); n = len(s); X = np.fft.rfft(s, 2 * n); ac = np.fft.irfft(np.abs(X) ** 2)[:n]; ac = ac / (ac[0] + 1e-20) * n / (n - np.arange(n))
    l0, l1 = int(fs / hi), int(fs / lo); seg = ac[l0:l1]; pk = [i for i in range(1, len(seg) - 1) if seg[i] > seg[i - 1] and seg[i] >= seg[i + 1]]
    if not pk: return lo
    best = max(seg[i] for i in pk); i = next(i for i in pk if seg[i] > 0.9 * best) + l0
    d = (ac[i - 1] - ac[i + 1]) / (2 * (ac[i - 1] - 2 * ac[i] + ac[i + 1]) + 1e-20); return fs / (i + d)
def play(m, notes=range(50, 83), ccs=(60, 100), tag=""):
    """-> {(note, cc): (what sounded, cents, ms to speak)}; what: '=' the note, 'L' its lower register (a twelfth down), 'H' a higher one, '-' silence, '?' else."""
    json.dump(m, open(S + f"/m{tag}.json", "w")); ev = []; marks = []; t = 0.3
    for cc in ccs:
        for n in notes:
            ev.append([t, 0x90, n, 100]); ev += [[t + 0.002 * i, 0xB0, 2, int(cc * i / 10)] for i in range(11)]
            ev += [[t + 0.6, 0xB0, 2, 0], [t + 0.62, 0x80, n, 0]]; marks.append((t, n, cc)); t += 0.9
    json.dump(ev, open(S + f"/ev{tag}.json", "w"))
    subprocess.run([RT + "/target/release/replay", S + f"/m{tag}.json", S + f"/ev{tag}.json", S + f"/o{tag}.wav", "--chain", S + "/nochain.json", "--size", "0"], check=True, capture_output=True)
    x, fs = sf.read(S + f"/o{tag}.wav"); out = {}
    for t0, n, cc in marks:
        f = 440 * 2 ** ((n - 69) / 12); s = x[int((t0 + 0.35) * fs):int((t0 + 0.58) * fs)]
        if np.sqrt((s ** 2).mean()) < 1e-3: out[(n, cc)] = ("-", 0.0, 999.0); continue
        g = f0(s, fs, f * 0.28, f * 2.6); st = 12 * np.log2(g / f)
        r = "=" if abs(st) < 0.7 else "L" if abs(st + 19) < 1.0 else "H" if st > 6 else "?"
        e = np.abs(x[int(t0 * fs):int((t0 + 0.6) * fs)]); e = np.convolve(e, np.ones(240) / 240, "same"); lv = e[int(0.4 * fs):].mean()
        out[(n, cc)] = (r, 100 * st if r == "=" else 100 * st, 1000 * np.argmax(e > 0.5 * lv) / fs if lv > 1e-4 else 999.0)
    return out
def show(out, notes=range(50, 83), ccs=(60, 100)):
    ok = sum(v[0] == "=" for v in out.values())
    print(f"right note {ok} of {len(out)}")
    for cc in ccs:
        print(f"  breath {cc:3d}  50..68: " + " ".join(f"{out[(n, cc)][1]:+4.0f}" if out[(n, cc)][0] == "=" else f"   {out[(n, cc)][0]}" for n in notes if n <= 68))
        print(f"              69..82: " + " ".join(f"{out[(n, cc)][1]:+4.0f}" if out[(n, cc)][0] == "=" else f"   {out[(n, cc)][0]}" for n in notes if n > 68))
    return ok
if __name__ == "__main__":
    g = json.load(open(sys.argv[1])); base = json.load(open(sys.argv[2])); m = model_of(g, base)
    show(play(m)); json.dump(m, open(sys.argv[3], "w"), indent=1)
