"""The fujara as we play it (owner, 2026-12-06: an overtone flute without fingering, the pipe's length changed for every
note; see fujara/README.md): the chindinkalu's pipe and jet (mkchindinkalu.py), every note from G3 to D6 on the
harmonic nearest to it (spec/WxControl.agda `overtone`, `scaled`). Measures the tuning table.
usage (from synth/cone/measured, PYTHONPATH=..:.): python mkfujara.py MODEL_OUT.json [key=value ...]"""
import sys, json, subprocess, numpy as np, soundfile as sf, clarinet_model as M, mkchindinkalu as C
CHART = [8, 8, 10, 10, 10, 10, 12, 12, 12, 14, 14, 16, 16, 16, 18, 20, 20, 22, 22, 24]; LOW = 67; NOTES = list(range(LOW, LOW + len(CHART))); CCS = (40, 70, 100, 127)
def build(tune=(), **g):
    m = C.build(**g); m.update(kind="fujara", tune=[float(t) for t in tune]); m["params"]["jet"]["noise"] = 0.05; m["params"]["g_pp"] = 1.0      # the breath in the pipe: see fujara/README.md
    m["note"] = "Fujara, as an overtone flute without fingering: a 28 mm pipe with a low G fundamental, blown through a duct; every note sounds on the nearest harmonic and the pipe's length is changed to bring it in tune. The pipe's dimensions are provisional (not a measured fujara). synth/cone/measured/mkfujara.py."
    return m
def play(m, ccs=CCS, tag="fu", notes=NOTES):
    """-> {(note, cc): (what, cents against the tempered note, semitones off, level dB)}; what: '=' the note, '-' silence, else '?'."""
    json.dump(m, open(M.S + f"/m{tag}.json", "w")); ev = []; marks = []; t = 0.3
    for cc in ccs:
        for n in notes:
            ev.append([t, 0x90, n, 100]); ev += [[t + 0.002 * i, 0xB0, 2, int(cc * i / 10)] for i in range(11)]
            ev += [[t + 0.8, 0xB0, 2, 0], [t + 0.82, 0x80, n, 0]]; marks.append((t, n, cc)); t += 1.1
    json.dump(ev, open(M.S + f"/ev{tag}.json", "w"))
    subprocess.run([M.RT + "/target/release/replay", M.S + f"/m{tag}.json", M.S + f"/ev{tag}.json", M.S + f"/o{tag}.wav", "--chain", M.S + "/nochain.json"], check=True, capture_output=True)
    x, fs = sf.read(M.S + f"/o{tag}.wav"); out = {}
    for t0, n, cc in marks:
        f = 440 * 2 ** ((n - 69) / 12); seg = x[int((t0 + 0.45) * fs):int((t0 + 0.78) * fs)]
        if np.sqrt((seg ** 2).mean()) < 1e-3: out[(n, cc)] = ("-", 0.0, 0, -99.0); continue
        g0 = M.f0(seg, fs, 0.3 * f, 6 * f); X = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 19)); df = fs / (1 << 19); lo, hi = int(g0 * 0.97 / df), int(g0 * 1.03 / df); g = (lo + np.argmax(X[lo:hi])) * df
        c = 1200 * np.log2(g / f); out[(n, cc)] = ("=" if abs(c) < 60 else "?", c, int(round(c / 100)), 20 * np.log10(np.sqrt((seg ** 2).mean())))
    return out
def show(o, ccs=CCS, notes=NOTES):
    print("right note", sum(v[0] == "=" for v in o.values()), "of", len(o)); print(" harm: " + " ".join("%3d" % (CHART[n - LOW] // 2) for n in notes))
    for cc in ccs: print(f"  {cc:3d}: " + " ".join(("%+3.0f" % o[(n, cc)][1]) if o[(n, cc)][0] == "=" else ("  -" if o[(n, cc)][0] == "-" else "%+2d~" % o[(n, cc)][2]) for n in notes))
    print("  dB : " + " ".join("%3.0f" % o[(n, ccs[len(ccs) // 2])][3] for n in notes))
if __name__ == "__main__":
    g = {}; kind = "fujara"
    for a in sys.argv[2:]:
        k, v = a.split("=")
        if k == "kind": kind = v
        else: g[k] = float(v)
    tag = "fu%d" % (abs(hash(str(sorted(g.items())))) % 99999); tune = [0.0] * len(NOTES); m = build(tune, **g)
    for it in range(2):
        o = play(m, ccs=(62,), tag=tag); tune = [t + (float(o[(n, 62)][1]) if o[(n, 62)][0] == "=" else 0.0) for t, n in zip(tune, NOTES)]; m = build(tune, **g)
    # the level table, by the pipe's harmonic that sounds: all as loud as the loudest less 3 dB (every 4th harmonic is weak)
    HC = (30, 62, 95, 118); o = play(m, ccs=HC, tag=tag); by = {}
    for n in NOTES:
        for c in HC:
            v = o[(n, c)]
            if v[0] != "-": by.setdefault(int(round(CHART[n - LOW] / 2 * 2 ** (v[1] / 1200))), []).append(v[3])
    lv = {h: float(np.mean(x)) for h, x in by.items() if 1 <= h <= 20 and len(x) >= 2}; top = max(lv.values()) - 3.0
    m["harm_db"] = [float(np.clip(top - lv[h], -6.0, 18.0)) if h in lv else 0.0 for h in range(1, 21)]
    o = play(m, ccs=(45, 62, 80, 95, 118), tag=tag); show(o, ccs=(45, 62, 80)); print("tuning table", [round(t) for t in tune]); print("level by harmonic", [round(l) for l in m["harm_db"]])
    for c in (62, 95, 118): print(f"  dB at breath {c}: " + " ".join("%3.0f" % o[(n, c)][3] for n in NOTES))
    if kind == "chindinkalu":  # the same instrument under its other name (owner, 2026-12-06: "better do a fujara scheme")
        m.update(kind="chindinkalu", note="Chindinkalu flute (fictitious; Star Wars), played by the fujara's scheme: a 28 mm pipe with a low G fundamental, blown through a duct; every note from G4 to D6 on the nearest harmonic, the pipe's length changed to bring it in tune. synth/cone/measured/mkfujara.py kind=chindinkalu.")
    json.dump(m, open(sys.argv[1], "w"), indent=1)
