"""Level, third-octave spectrum and peak of a tenor preset at six breaths, effects on, echo and reverb off.
From the repository root: bands.py WORKDIR PRESET...   prints the level and the share above 2 and 3 kHz at each breath."""
import os, sys, json, subprocess, time, numpy as np, soundfile as sf
sys.path.insert(0, "synth/tone_match")
import compare as C
W = sys.argv[1] if len(sys.argv) > 1 else "."
BR = (30, 45, 60, 75, 95, 127); NOTES = (46, 50, 55, 60, 65, 70, 74)
ev = []; t = 0.2
for b in BR:
    for n in NOTES: ev += [[t, 0xB0, 2, b], [t, 0x90, n, 100], [t + 0.6, 0xB0, 2, 0], [t + 0.62, 0x80, n, 0]]; t += 0.8
os.makedirs(W, exist_ok=True); json.dump(ev, open(W + "/ev.json", "w"))
EDGES = 100 * 2 ** (np.arange(0, 22) / 3.0)   # third octaves 100 Hz .. 12.8 kHz
def render(model, chain, tag="x"):
    json.dump(model, open(W + "/m_%s.json" % tag, "w")); json.dump({**chain, "echo_mix": 0.0, "rev_mix": 0.0}, open(W + "/c_%s.json" % tag, "w"))
    subprocess.run(["rt/target/release/replay", W + "/m_%s.json" % tag, W + "/ev.json", W + "/o_%s.wav" % tag, "--chain", W + "/c_%s.json" % tag, "--volume", "1.0", "--fine"], check=True, capture_output=True)
    x, fs = sf.read(W + "/o_%s.wav" % tag); x = x.mean(1) if x.ndim > 1 else x; L = []; S = []; P = []
    for i in range(len(BR)):
        Q = np.zeros(len(EDGES) - 1); e = 0; pk = 0
        for j in range(len(NOTES)):
            t0 = 0.2 + 0.8 * (i * len(NOTES) + j); s = x[int((t0 + 0.2) * fs):int((t0 + 0.58) * fs)]; q = np.abs(np.fft.rfft(s * np.hanning(len(s)))) ** 2; fr = np.fft.rfftfreq(len(s), 1 / fs)
            Q += np.array([q[(fr >= a) & (fr < b)].sum() for a, b in zip(EDGES[:-1], EDGES[1:])]); e += (s ** 2).mean(); pk = max(pk, np.abs(x[int(t0 * fs):int((t0 + 0.8) * fs)]).max())
        L.append(10 * np.log10(e / len(NOTES) + 1e-12)); S.append(10 * np.log10(Q / Q.sum() + 1e-9)); P.append(pk)
    return np.array(L), np.array(S), np.array(P)
V14 = json.load(open("rt/tenor_v14.json"))
if __name__ == "__main__":
    hi = EDGES[:-1] >= 2000; h3 = EDGES[:-1] >= 3000; sh = lambda S, k: " ".join("%6.1f" % (10 * np.log10((10 ** (s[k] / 10)).sum())) for s in S)
    for f in sys.argv[2:]:
        p = json.load(open(f)); L, S, P = render(C.as_app(V14, p), p)
        print("%-28s level %s  >2k %s  >3k %s  peak %.2f" % (f.split("/")[-1], " ".join("%6.1f" % v for v in L), sh(S, hi), sh(S, h3), P.max()))
