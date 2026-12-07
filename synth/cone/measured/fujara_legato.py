"""Fujara played legato (the breath held, the keys changing): the pitch that sounds against each note.
usage (PYTHONPATH=..:.): python fujara_legato.py [MODEL.json] [breath]"""
import json, subprocess, sys, numpy as np, soundfile as sf, clarinet_model as M
m = json.load(open(sys.argv[1] if len(sys.argv) > 1 else "../../../rt/fujara_v1.json")); cc = int(sys.argv[2]) if len(sys.argv) > 2 else 70
TUNES = [[55, 57, 59, 60, 62, 64, 66, 67, 69, 71, 72, 74, 76, 78, 79, 81, 83, 84, 86], [79, 74, 71, 67, 62, 59, 55], [67, 74, 67, 72, 67, 71, 67, 69, 62, 67, 59, 62], [86, 79, 86, 74, 83, 76]]
json.dump(m, open(M.S + "/lg.json", "w")); ev = []; marks = []; t = 0.3
for tune in TUNES:
    ev += [[t, 0x90, tune[0], 100]] + [[t + 0.004 * i, 0xB0, 2, int(cc * i / 10)] for i in range(11)]
    for i, n in enumerate(tune):
        if i: ev += [[t, 0x90, n, 100], [t + 0.001, 0x80, tune[i - 1], 0]]
        marks.append((t, n)); t += 0.5
    ev += [[t, 0xB0, 2, 0], [t + 0.02, 0x80, tune[-1], 0]]; t += 0.5
json.dump(ev, open(M.S + "/lgev.json", "w"))
subprocess.run([M.RT + "/target/release/replay", M.S + "/lg.json", M.S + "/lgev.json", M.S + "/lg.wav", "--chain", M.S + "/nochain.json"], check=True, capture_output=True)
x, fs = sf.read(M.S + "/lg.wav"); ok = 0; row = []
for t0, n in marks:
    f = 440 * 2 ** ((n - 69) / 12); s = x[int((t0 + 0.25) * fs):int((t0 + 0.48) * fs)]
    if np.sqrt((s ** 2).mean()) < 1e-3: row.append(f"{n}:silent"); continue
    g0 = M.f0(s, fs, 0.3 * f, 4 * f); X = np.abs(np.fft.rfft(s * np.hanning(len(s)), 1 << 18)); df = fs / (1 << 18); lo, hi = int(g0 * 0.97 / df), int(g0 * 1.03 / df); g = (lo + np.argmax(X[lo:hi])) * df
    c = 1200 * np.log2(g / f); ok += abs(c) < 30; row.append(f"{n}:{c:+.0f}")
print(f"breath {cc}: in tune {ok} of {len(marks)}"); print(" ".join(row))
