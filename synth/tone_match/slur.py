"""Does a horn stay clean when notes are slurred, not only when each is started from silence? A chromatic scale up and
down and a set of leaps, on one breath, at three breaths; a note is bad when, a quarter second after the change, more
than 3% of its energy lies off its own harmonics (or it is silent). The French horn failed this from C sharp 4 to A 4 while every single note passed
(owner, 2026-12-09: "History matters. A note can be clean and then becomes dirty").
usage: python slur.py MODEL.json LOW HIGH [WORKDIR]"""
import json, os, subprocess, sys, tempfile
import numpy as np, soundfile as sf
RT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "rt")
def pitch_near(s, fs, f0):
    """The note's own pitch within 80 cents of the tempered one: a note that is merely out of tune is not dirty
    (its upper harmonics fell outside the bands drawn on the tempered pitch and were counted as dirt)."""
    S = np.abs(np.fft.rfft(s * np.hanning(len(s)), 1 << 18)); f = np.fft.rfftfreq(1 << 18, 1 / fs)
    b = (f > f0 * 0.955) & (f < f0 * 1.047)
    return float(f[b][np.argmax(S[b])])
def scale(model, notes, b, W, tag, dur=0.4):
    mp, ep, wp, cp = (f"{W}/{tag}.{x}" for x in ("m.json", "e.json", "wav", "c.json"))
    json.dump(model, open(mp, "w")); json.dump({"enabled": False, "gain": 1.0}, open(cp, "w")); ev = [[0.1, 0xB0, 2, b]]; t = 0.1
    for i, n in enumerate(notes):
        ev.append([t, 0x90, n, 100])
        if i: ev.append([t + 0.005, 0x80, notes[i - 1], 0])
        t += dur
    ev += [[t, 0xB0, 2, 0], [t + 0.1, 0x80, notes[-1], 0]]; json.dump(ev, open(ep, "w"))
    subprocess.run([RT + "/target/release/replay", mp, ep, wp, "--chain", cp, "--volume", "0.3"], capture_output=True, check=True)
    y, fs = sf.read(wp); bad = []
    for i, n in enumerate(notes):
        s = y[int((0.1 + i * dur + 0.25) * fs):int((0.1 + (i + 1) * dur - 0.02) * fs)]; P = np.abs(np.fft.rfft(s * np.hanning(len(s)))) ** 2
        f = np.fft.rfftfreq(len(s), 1 / fs); f0 = pitch_near(s, fs, 440 * 2 ** ((n - 69) / 12)); lo = int(30 / f[1]); H = np.zeros_like(P, bool)
        for k in np.round(np.arange(1, int(12000 / f0)) * f0 / f[1]).astype(int): H[max(k - 3, 0):k + 4] = True
        Q = P.copy(); Q[H] = 0; Q[:lo] = 0; tot = P[lo:].sum()
        if tot < 1e-6 or Q.sum() / tot > 0.03: bad.append(n)
    return bad
def test(model, low, high, W):
    chrom = list(range(low, high + 1)); up_down = chrom + chrom[-2::-1]; leaps = []
    for n in range(low + 2, high - 12, 3): leaps += [n, n + 7, n, n + 12, n + 4]
    return {(name, b): scale(model, seq, b, W, f"{name}{b}") for name, seq in (("chromatic", up_down), ("leaps", leaps)) for b in (45, 70, 110)}
if __name__ == "__main__":
    W = sys.argv[4] if len(sys.argv) > 4 else tempfile.mkdtemp(); os.makedirs(W, exist_ok=True)
    r = test(json.load(open(sys.argv[1])), int(sys.argv[2]), int(sys.argv[3]), W)
    for (name, b), bad in r.items(): print(f"{name:10s} breath {b:3d}: bad notes {sorted(set(bad))}")
    print("total bad:", sum(len(v) for v in r.values()))
