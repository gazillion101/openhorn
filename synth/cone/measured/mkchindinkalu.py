"""The chindinkalu flute (a fictitious instrument of the Star Wars films; the design is ours, see chindinkalu/README.md):
an overtone flute. A long narrow pipe without finger holes, blown through a duct, its far end open or stopped by a
finger. Builds the model and plays every note of its chart (spec/WxControl.agda `overtone`).
usage (from synth/cone/measured, PYTHONPATH=..:.): python mkchindinkalu.py MODEL_OUT.json [key=value ...]"""
import sys, json, subprocess, numpy as np, soundfile as sf, clarinet_model as M
import mkrim as R
DX = R.DX
CHART = [8, 8, 9, 10, 10, 11, 11, 12, 13, 13, 14, 15, 16, 17, 18, 19, 20, 21, 23, 24]; LOW = 67; NOTES = list(range(LOW, LOW + len(CHART))); CCS = (40, 70, 100, 127)
G = dict(g_lo=0.6, g_hi=1.5, cut=0.0, hp=0.0, focus=6.0, growth=None, lag=1.2e-4, balance=2.0, gain=15.0, length=1.72, bore_mm=28.0, window_mm=(14.0, 6.0), open_part=0.3, emb_len=6.0e-3, h=0.8e-3, w_min=0.5e-3, w_max=14.0e-3, pM=250.0, rise=2.0, phase=0.33, fund=97.91, air=27.0, lp=6000.0)
def build(**g):
    g = dict(G, **g); base = json.load(open("../../../rt/flute_v1.json")); m = json.loads(json.dumps(base)); p = m["params"]; N = int(round(g["length"] / DX)); r = g["bore_mm"] / 2000
    p["jet"].update(h=g["h"], b=g["window_mm"][0] / 1000, w_min=g["w_min"], w_max=g["w_max"], widen=0.0, reach=0.0, balance=0.0)
    for k in ("rise", "phase", "cut", "growth", "lag", "hp", "balance", "focus"):
        if g[k] is not None: p["jet"][k] = g[k]
    if g["pM"] is not None: p["pM"] = g["pM"]
    p.update(g_pp=g["g_lo"], g_mf=1.0, g_ff=g["g_hi"], g_thr=0.0)       # the breath changes the blowing pressure less than on other horns: the pressure chooses the overtone
    p.update(vent_g=1.0, vent_h=1.0, vent_qr=1.0, low_g=1.0, low_h=1.0, low_qr=1.0)
    m.update(kind="chindinkalu", n_cells=N, holes=[], vents=[], tune=[], air_c=g["air"], pitch=0, finger_ms=10.0, jet_ms=30.0, fundamental_hz=g["fund"], out_lp_hz=g["lp"], listen_deg=60,
             embouchure=dict(node=1, radius=float((g["window_mm"][0] * g["window_mm"][1] * 1e-6 / np.pi * g["open_part"] / 0.3) ** 0.5), length=g["emb_len"], lip_length=0.0),
             bore=dict(m["bore"], rp=[r] * (N + 1), rh=[r] * N, t_hole=5e-3, t_closed=5e-3))
    if g["gain"] is not None: m["out_gain"] = g["gain"]
    for k in ("fine_cents", "fine_breaths", "embouchure_note", "half_open", "membrane"): m.pop(k, None)
    m["note"] = "Chindinkalu flute: a fictitious instrument of the Star Wars films, of which only a long straight pipe is told. Ours: an overtone flute, a 28 mm pipe with a low G fundamental and no finger holes, blown through a duct, the far end open or stopped by a finger. synth/cone/measured/mkchindinkalu.py."
    return m
def play(m, ccs=CCS, tag="ch", notes=NOTES):
    """-> {(note, cc): (what, cents against the overtone aimed at, the multiple of half the fundamental that sounded)}; what: '=' that overtone, '-' silence, else '?'."""
    json.dump(m, open(M.S + f"/m{tag}.json", "w")); ev = []; marks = []; t = 0.3; f1 = m["fundamental_hz"] / 2
    for cc in ccs:
        for n in notes:
            ev.append([t, 0x90, n, 100]); ev += [[t + 0.002 * i, 0xB0, 2, int(cc * i / 10)] for i in range(11)]
            ev += [[t + 0.8, 0xB0, 2, 0], [t + 0.82, 0x80, n, 0]]; marks.append((t, n, cc)); t += 1.1
    json.dump(ev, open(M.S + f"/ev{tag}.json", "w"))
    subprocess.run([M.RT + "/target/release/replay", M.S + f"/m{tag}.json", M.S + f"/ev{tag}.json", M.S + f"/o{tag}.wav", "--chain", M.S + "/nochain.json"], check=True, capture_output=True)
    x, fs = sf.read(M.S + f"/o{tag}.wav"); out = {}
    for t0, n, cc in marks:
        k = CHART[n - LOW]; f = f1 * k; seg = x[int((t0 + 0.45) * fs):int((t0 + 0.78) * fs)]
        if np.sqrt((seg ** 2).mean()) < 1e-3: out[(n, cc)] = ("-", 0.0, 0); continue
        g0 = M.f0(seg, fs, 4.5 * f1, 45 * f1); X = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 19)); df = fs / (1 << 19); lo, hi = int(g0 * 0.97 / df), int(g0 * 1.03 / df); g = (lo + np.argmax(X[lo:hi])) * df
        kk = int(round(g / f1)); c = 1200 * np.log2(g / f); out[(n, cc)] = ("=" if kk == k else "?", c, kk, 20 * np.log10(np.sqrt((seg ** 2).mean())))
    return out
def show(o, ccs=CCS, notes=NOTES):
    print("right overtone", sum(v[0] == "=" for v in o.values()), "of", len(o)); print("   aim: " + " ".join("%4d" % CHART[n - LOW] for n in notes))
    for cc in ccs: print(f"  {cc:3d}:  " + " ".join(("%+4.0f" % o[(n, cc)][1]) if o[(n, cc)][0] == "=" else ("   -" if o[(n, cc)][0] == "-" else "  x%-2d" % o[(n, cc)][2]) for n in notes))
if __name__ == "__main__":
    g = {}
    for a in sys.argv[2:]:
        k, v = a.split("="); g[k] = float(v)
    tag = "ch%d" % (abs(hash(str(sorted(g.items())))) % 99999); m = build(**g)
    # the pipe's own fundamental: from the open overtones that sound right, the loudest partial over its number
    o = play(m, ccs=(90,), tag=tag); r = [m["fundamental_hz"] * 2 ** (o[(n, 90)][1] / 1200) for n in NOTES if o[(n, 90)][0] == "=" and CHART[n - LOW] % 2 == 0]
    if r: g["fund"] = float(np.median(r)); m = build(**g)
    o = play(m, tag=tag); show(o); print("  level at 100, dB: " + " ".join("%4.0f" % o[(n, 100)][3] if len(o[(n, 100)]) > 3 else "   -" for n in NOTES)); print("fundamental", round(m["fundamental_hz"], 2)); json.dump(m, open(sys.argv[1], "w"), indent=1)
