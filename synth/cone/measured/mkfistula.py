"""The gnus fistula (B. Vian's flutiau bourru, a fictitious instrument; the design is ours, see fistula/README.md): the
voiced baroque alto recorder played a fifth higher (the horn file's pitch 7 and oversize 7: every dimension two thirds, a soprano in C)
with a buzzing membrane over a side hole. Measures the tuning table again with the membrane on.
usage (from synth/cone/measured, PYTHONPATH=..:.): python mkfistula.py MODEL_OUT.json [key=value membrane settings]"""
import sys, json, numpy as np, soundfile as sf, mkflute as F, clarinet_model as M
NOTES = list(range(72, 97)); CCS = (40, 70, 100, 127)
MEMBRANE = dict(node=10, radius=5.0e-3, hz=1800.0, q=20.0, mass=0.003, slack=20e-6, amount=1.0)        # as on the alto: the size scales it too
def build(tune=None, **mem):
    mem = dict(mem)
    m = json.load(open("../../../rt/recorder_v1.json")); lp = mem.pop("lp", 9000.0); m.update(kind="fistula", pitch=7, oversize=7, out_lp_hz=lp, membrane=dict(MEMBRANE, **mem))     # no saxophone bell here: the output low-pass of the alto recorder file (1.5 kHz) would hide the buzz
    m["membrane"]["node"] = int(m["membrane"]["node"])
    if tune is not None: m["tune"] = tune
    m["note"] = "Flutiau bourru, of Boris Vian's story L'Ecrevisse (N. Mavlevich's Russian: gnus fistula), which gives no construction. Ours: the baroque alto recorder model at soprano size (pitch 7) and a buzzing membrane over a side hole for the gruff voice. synth/cone/measured/mkfistula.py."
    return m
def play(m, ccs=CCS, tag="fi", notes=NOTES):
    """Play every note at every breath, at the horn's own size (clarinet_model.play forces size 0).
    -> {(note, cc): (what sounded, cents, 0)}; what: '=' the note, 'L' an octave low, 'H' higher, '-' silence, '?' else.
    The pitch is read from the fundamental's peak in the spectrum: autocorrelation is too coarse for a bright tone this high."""
    import subprocess
    json.dump(m, open(M.S + f"/m{tag}.json", "w")); ev = []; marks = []; t = 0.3
    for cc in ccs:
        for n in notes:
            ev.append([t, 0x90, n, 100]); ev += [[t + 0.002 * i, 0xB0, 2, int(cc * i / 10)] for i in range(11)]
            ev += [[t + 0.6, 0xB0, 2, 0], [t + 0.62, 0x80, n, 0]]; marks.append((t, n, cc)); t += 0.9
    json.dump(ev, open(M.S + f"/ev{tag}.json", "w"))
    subprocess.run([M.RT + "/target/release/replay", M.S + f"/m{tag}.json", M.S + f"/ev{tag}.json", M.S + f"/o{tag}.wav", "--chain", M.S + "/nochain.json"], check=True, capture_output=True)
    x, fs = sf.read(M.S + f"/o{tag}.wav"); out = {}
    for t0, n, cc in marks:
        f = 440 * 2 ** ((n - 69) / 12); seg = x[int((t0 + 0.35) * fs):int((t0 + 0.58) * fs)]
        if np.sqrt((seg ** 2).mean()) < 1e-3: out[(n, cc)] = ("-", 0.0, 999.0); continue
        st = 12 * np.log2(M.f0(seg, fs, f * 0.28, f * 2.6) / f); r = "=" if abs(st) < 1.5 else "L" if abs(st + 12) < 1.5 else "H" if st > 5 else "?"; c = 100 * st
        if r == "=":
            X = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 19)); df = fs / (1 << 19); lo, hi = int(f * 2 ** (-2 / 12) / df), int(f * 2 ** (2 / 12) / df); c = 1200 * np.log2((lo + np.argmax(X[lo:hi])) * df / f)
        out[(n, cc)] = (r, c, 0.0)
        if r == "=":           # how buzzy: harmonics 2 to 12 against the fundamental, dB, and the hiss between harmonics
            H = [X[int(k * f * 2 ** (c / 1200) / df) - 40:int(k * f * 2 ** (c / 1200) / df) + 41].max() for k in range(1, 13) if k * f < 0.45 * fs]
            out[(n, cc)] = (r, c, 0.0, [int(round(20 * np.log10(h / H[0] + 1e-9))) for h in H[1:]])
    return out
if __name__ == "__main__":
    mem = {k: float(v) for k, v in (a.split("=") for a in sys.argv[2:])}; tag = "fi%d" % (abs(hash(str(sorted(mem.items())))) % 99999)
    m = build(**mem); tune = list(m["tune"])
    for it in range(2):
        o = play(m, ccs=(90,), tag=tag); tune = [t + (float(o[(n, 90)][1]) if o[(n, 90)][0] == "=" else 0.0) for t, n in zip(tune, NOTES)]; m = build(tune=tune, **mem)
    o = play(m, tag=tag); F.show(o, ccs=CCS, notes=NOTES)
    for n in (72, 77, 84, 88, 91, 94):
        if len(o[(n, 100)]) > 3: print("  harmonics of", n, o[(n, 100)][3][:7])
    print("tuning table", [round(t) for t in tune]); json.dump(m, open(sys.argv[1], "w"), indent=1)
