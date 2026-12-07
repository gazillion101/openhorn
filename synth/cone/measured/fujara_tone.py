"""What the fujara's tone contains: the level of each harmonic of the (scaled) pipe while a note sounds, and the noise
between them. usage (PYTHONPATH=..:.): python fujara_tone.py [MODEL.json] [jetkey=value ...]"""
import json, subprocess, sys, numpy as np, soundfile as sf, clarinet_model as M
m = json.load(open(sys.argv[1] if len(sys.argv) > 1 else "../../../rt/fujara_v1.json"))
for k, v in [a.split("=") for a in sys.argv[2:]]:
    if k in m["params"]["jet"]: m["params"]["jet"][k] = float(v)
    else: m[k] = float(v)
CH = {n: [8, 8, 10, 10, 10, 10, 12, 12, 12, 14, 14, 16, 16, 16, 18, 20, 20, 22, 22, 24][(n - 67) % 12 + (12 if n >= 79 else 0)] for n in range(43, 87)}   # twice the harmonic; below 67 the pipe is an octave longer
json.dump(m, open(M.S + "/tn.json", "w")); ev = []; marks = []; t = 0.3
for n in (55, 62, 67, 74):
    ev += [[t, 0x90, n, 100]] + [[t + 0.004 * i, 0xB0, 2, int(62 * i / 10)] for i in range(11)] + [[t + 1.6, 0xB0, 2, 0], [t + 1.62, 0x80, n, 0]]; marks.append((t, n)); t += 2.0
json.dump(ev, open(M.S + "/tnev.json", "w"))
subprocess.run([M.RT + "/target/release/replay", M.S + "/tn.json", M.S + "/tnev.json", M.S + "/tn.wav", "--chain", M.S + "/nochain.json"], check=True, capture_output=True)
x, fs = sf.read(M.S + "/tn.wav")
for t0, n in marks:
    h = CH[n] // 2; fp = 440 * 2 ** ((n - 69) / 12) / h; s = x[int((t0 + 0.5) * fs):int((t0 + 1.5) * fs)]; X = np.abs(np.fft.rfft(s * np.hanning(len(s)))) / len(s) * 4; df = fs / len(s)
    pk = lambda f: 20 * np.log10(X[int(f * 0.98 / df):int(f * 1.02 / df) + 1].max() + 1e-12)
    lv = [pk(fp * j) for j in range(1, 25)]; ref = max(lv); gaps = [20 * np.log10(np.sqrt((X[int(fp * (j + 0.3) / df):int(fp * (j + 0.7) / df)] ** 2).mean()) + 1e-12) for j in range(1, 20)]
    print(f"key {n} (pipe harmonic {h}, pipe fundamental {fp:.0f} Hz), loudest {ref:.0f} dB; each pipe harmonic 1..24 below the loudest:")
    print("   " + " ".join(f"{l - ref:4.0f}" for l in lv)); print(f"   noise between the harmonics: {np.mean(gaps) - ref:.0f} dB")
