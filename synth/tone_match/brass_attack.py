"""The start of a tongued brass note: how far from its pitch it is over the first 160 ms and when it is settled, for a
range of tongue bursts (Lips::kick). usage: python brass_attack.py REPLAY MODEL.json WORKDIR NOTE,NOTE,... [kick ...]"""
import json, sys, subprocess, numpy as np, soundfile as sf
from concurrent.futures import ThreadPoolExecutor
REPLAY, MODEL, S = sys.argv[1:4]; NOTES = [int(a) for a in sys.argv[4].split(",")]; KICKS = [float(a) for a in sys.argv[5:]] or [0, 4, 6, 8, 12, 16, 24]; base = json.load(open(MODEL))
TS = (0.02, 0.03, 0.04, 0.05, 0.06, 0.08, 0.1, 0.13, 0.16); CCS = (60, 90, 120)
def measure(a):
    tag, kick = a; m = json.loads(json.dumps(base)); m["params"]["lips"]["kick"] = kick; json.dump(m, open(f"{S}/ba{tag}.json", "w")); ev = []; t = 0.3; want = []
    for c in CCS:
        for n in NOTES: ev += [[t, 0x90, n, 100], [t, 0xB0, 2, c], [t + 0.8, 0xB0, 2, 0], [t + 0.82, 0x80, n, 0]]; want.append((t, n)); t += 1.1
    json.dump(ev, open(f"{S}/ba{tag}ev.json", "w"))
    r = subprocess.run([REPLAY, f"{S}/ba{tag}.json", f"{S}/ba{tag}ev.json", f"{S}/ba{tag}.wav", "--chain", f"{S}/ba_bare.json", "--volume", "0.5"], capture_output=True, text=True)
    assert r.returncode == 0, r.stderr[-400:]
    x, fs = sf.read(f"{S}/ba{tag}.wav"); off = []; settle = []; over = []; steady = []
    for t, n in want:
        f = 440 * 2 ** ((n - 69) / 12); s = x[int((t - 0.05) * fs):int((t + 0.8) * fs)]; X = np.fft.rfft(s); fr = np.fft.rfftfreq(len(s), 1 / fs); X[(fr < f * 0.6) | (fr > f * 1.6)] = 0
        y = np.fft.irfft(X, len(s)); z = np.nonzero((y[:-1] < 0) & (y[1:] >= 0))[0]; zt = (z + (-y[z]) / (y[z + 1] - y[z])) / fs - 0.05
        def at(u):
            k = np.searchsorted(zt, u); return 12 * np.log2(4 / (zt[k + 2] - zt[k - 2]) / f) if 2 < k < len(zt) - 3 else 2.0
        tr = [abs(at(u)) for u in TS]; off.append(np.mean(tr)); st = abs(at(0.6)); steady.append(st)
        late = [u for u in np.arange(0.02, 0.5, 0.01) if abs(at(u)) > 0.25]; settle.append((late[-1] + 0.01) * 1000 if late else 20.0)
        k = int(fs * 0.005); e = np.sqrt(np.convolve(s ** 2, np.ones(k) / k, "same")); fin = e[int(0.55 * fs):int(0.8 * fs)].mean(); over.append(20 * np.log10(e[:int(0.45 * fs)].max() / (fin + 1e-12)))
    return float(np.mean(off)), float(np.mean(settle)), float(np.max(settle)), float(np.mean(over)), float(np.max(steady))
json.dump({**json.load(open(MODEL.rsplit("/", 1)[0] + "/presets/01_alto_1.json")), "enabled": False, "gain": 1.0}, open(f"{S}/ba_bare.json", "w"))
with ThreadPoolExecutor(6) as ex: rs = list(ex.map(measure, enumerate(KICKS)))
print(MODEL.split("/")[-1], "notes", NOTES, "at breaths", CCS)
for k, r in zip(KICKS, rs): print(f"  kick {k:4.0f}: off pitch in the first 160 ms {r[0]:.2f} semitones; settled within a quarter tone after {r[1]:3.0f} ms on average, {r[2]:3.0f} ms at worst; overshoot {r[3]:+.1f} dB; steady error at most {r[4]:.2f}")
