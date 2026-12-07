import json, subprocess, numpy as np, soundfile as sf, clarinet_model as M
m = json.load(open("../../../rt/fujara_v1.json")); json.dump(m, open(M.S + "/p.json", "w")); ev = []; marks = []; t = 0.3
CH = {n: [8, 8, 10, 10, 10, 10, 12, 12, 12, 14, 14, 16, 16, 16, 18, 20, 20, 22, 22, 24][(n - 67) % 12 + (12 if n >= 79 else 0)] for n in range(43, 87)}   # twice the harmonic; below 67 the pipe is an octave longer
for n in (55, 62, 74, 79):
    ev.append([t, 0x90, n, 100]); ev += [[t + 0.004 * i, 0xB0, 2, int(70 * i / 10)] for i in range(11)]; ev += [[t + 1.0 + 0.004 * i, 0xB0, 2, 70 + int(4.6 * i)] for i in range(11)]
    ev += [[t + 2.2, 0xB0, 2, 0], [t + 2.22, 0x80, n, 0]]; marks.append((t, n)); t += 2.6
json.dump(ev, open(M.S + "/pev.json", "w"))
subprocess.run([M.RT + "/target/release/replay", M.S + "/p.json", M.S + "/pev.json", M.S + "/p.wav", "--chain", M.S + "/nochain.json"], check=True, capture_output=True)
x, fs = sf.read(M.S + "/p.wav")
for t0, n in marks:
    h = CH[n] // 2; fp = 440 * 2 ** ((n - 69) / 12) / h; row = []
    for a, b in ((0.05, 0.2), (0.6, 0.95), (1.06, 1.2), (1.2, 1.35), (1.6, 2.1)):
        s = x[int((t0 + a) * fs):int((t0 + b) * fs)]; X = np.abs(np.fft.rfft(s * np.hanning(len(s)), 1 << 17)); df = fs / (1 << 17)
        lv = [20 * np.log10(X[int(fp * j * 0.96 / df):int(fp * j * 1.04 / df)].max() / len(s) * 4 + 1e-9) for j in (h, h + 1)]; row.append("%4.0f/%4.0f" % tuple(lv))
    print(f"key {n}: dB of harmonic {h}/{h + 1} | attack {row[0]} | steady 70 {row[1]} | just after rising to 116: {row[2]} then {row[3]} | steady 116 {row[4]}")
