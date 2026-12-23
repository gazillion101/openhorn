"""Fit a bowed instrument's body to recordings.

The body is what stands between the string's force on the bridge and the sound. A bowed string in Helmholtz motion
pushes on the bridge with a sawtooth: harmonic n has 1/n of the fundamental's force. For every steady frame of the
recordings (pitch and harmonic amplitudes, from iowa_frames.py) each recorded harmonic is divided by that 1/n: that is
the body's gain at that harmonic's frequency, up to one unknown factor per frame (how loud the player was, how far the
microphone). What the bow does to the sawtooth (its corner rounder at light force, far from the bridge) is then left to
the string model, not folded into the body. (Before 2026-12-22 the recording was divided by our own string model's
harmonics: where those were nearly nothing, above a few kHz, the body came out tens of dB too bright.)
Only harmonics within 40 dB of the frame's strongest and below 6 kHz are used; above 6 kHz the curve is held. The gains
of all frames are laid over each other on a 1/24-octave grid, each frame shifted to agree with the rest, and the curve
is then built from resonators side by side (rt/src/string.rs `Body`), their gains adjusted until the curve is met.

usage: fit_body.py MODEL.json FRAMES.json OUT.json [--plot FILE.png]
"""
import sys, os, json, subprocess, numpy as np
from concurrent.futures import ThreadPoolExecutor
HERE = os.path.dirname(os.path.abspath(__file__)); BOWED = HERE + "/../../rt/target-single/release/bowed"
FS = 48000

def render(model_path, string, key, breath, work):
    out = "%s/fit_%d_%d_%s.f64" % (work, string, key, breath)
    subprocess.run([BOWED, "voice", model_path, str(key), str(breath), "0", "2", out], capture_output=True, env=dict(os.environ, SUL=str(string)))
    x = np.fromfile(out); os.remove(out)
    y = x[int(0.9 * FS):int(1.7 * FS)]; n = len(y); w = np.hanning(n); X = np.abs(np.fft.rfft(y * w)) / w.sum() * 2; q = np.fft.rfftfreq(n, 1 / FS)
    f0 = 440 * 2 ** ((key - 69) / 12); i = int(round(f0 / q[1])); r = max(2, int(0.03 * i)); j = i - r + np.argmax(X[i - r:i + r + 1]); f1 = q[j]
    H = []
    for h in range(1, int(10000 / f1) + 1):
        c = int(round(h * f1 / q[1])); H.append(float(X[max(0, c - 3):c + 4].max()))
    return f1, H

def body_response(modes, direct, f):
    """|H| of the resonator bank as the engine builds it (48 kHz)."""
    z = np.exp(-2j * np.pi * f / FS); H = np.full(len(f), direct, complex)
    for hz, q, g in modes:
        th = 2 * np.pi * hz / FS; r = np.exp(-th / (2 * q))
        H += g * 0.5 * (1 - r * r) * (1 - z * z) / (1 - 2 * r * np.cos(th) * z + r * r * z * z)
    return np.abs(H)

if __name__ == "__main__":
    model_path, frames_path, out_path = sys.argv[1:4]
    work = os.environ.get("TMPDIR", "/tmp"); m = json.load(open(model_path)); opens = [s["open"] for s in m["bowed"]["strings"]]
    bare = json.loads(json.dumps(m)); bare["bowed"].update(body=[], direct=1.0, gain=1.0); bare_path = work + "/bare_%d.json" % os.getpid(); json.dump(bare, open(bare_path, "w"))
    frames = json.load(open(frames_path)); names = {"C": 0, "G": 1, "D": 2, "A": 3} if opens[0] in (36, 48) else {"G": 0, "D": 1, "A": 2, "E": 3} if opens[0] == 55 else {"E": 0, "A": 1, "D": 2, "G": 3}
    mod = None
    # points: (frame, frequency, dB of recorded over model)
    grid = 60 * 2 ** (np.arange(0, 24 * 7.4) / 24); P = []
    for fi, f in enumerate(frames):
        if f["sul"] not in names: continue
        R = np.array(f["harm"]); floor = R.max() * 10 ** (-40 / 20)
        for h in range(len(R)):
            fr = (h + 1) * f["f0"]
            if R[h] > floor and fr < 6000: P.append((fi, fr, 20 * np.log10(R[h] * (h + 1))))
    P = np.array(P); fi = P[:, 0].astype(int); b = np.clip(np.searchsorted(grid, P[:, 1]) - 1, 0, len(grid) - 1); d = P[:, 2]
    off = np.zeros(len(frames)); E = np.zeros(len(grid))
    for _ in range(30):
        for j in range(len(grid)):
            s = b == j
            if s.sum() >= 3: E[j] = np.median(d[s] - off[fi[s]])
            else: E[j] = np.nan
        E[grid > 6000] = np.nan
        ok = ~np.isnan(E); E = np.interp(np.arange(len(grid)), np.where(ok)[0], E[ok])
        res = d - E[b]
        for k in np.unique(fi): off[k] = np.median(res[fi == k])
    E -= np.median(E[(grid > 200) & (grid < 2000)])
    spread = np.median(np.abs(d - E[b] - off[fi] - np.median(d - E[b] - off[fi])))
    # resonators: sixteen to the octave over the whole range, each as wide as its neighbours are far (alternating sign, so
    # neighbours do not cancel between them); gains adjusted until the bank meets the curve at every one
    Es = np.convolve(np.pad(E, 1, mode='edge'), np.ones(3) / 3, 'valid'); target = 10 ** (Es / 20)        # an eighth of an octave: what the bank can follow
    pk = [j for j in range(2, len(grid) - 2) if grid[j] < 1200 and Es[j] > Es[j - 1] and Es[j] >= Es[j + 1] and Es[j] - min(Es[max(0, j - 6):j + 7]) > 3.0]
    centres = list(grid[0] * 1.02 * 2 ** (np.arange(0, 16 * np.log2(grid[-1] / grid[0])) / 16)); modes = []
    for i, c in enumerate(centres):
        modes.append([float(c), 16 / np.log(2) / 1.3, float(np.interp(c, grid, target)) * (1 if i % 2 == 0 else -1)])
    fine = grid[0] * 2 ** (np.arange(0, 96 * np.log2(grid[-1] / grid[0])) / 96); tf = np.interp(fine, grid, target)
    for _ in range(400):
        H = body_response(modes, 0.0, fine)
        for mo in modes:
            mo[2] *= float(np.clip((np.interp(mo[0], fine, tf) / np.interp(mo[0], fine, H)) ** 0.5, 0.7, 1.4))
    H = body_response(modes, 0.0, grid); err = 20 * np.log10(H / target)
    print("worst at %d Hz" % grid[np.argmax(np.abs(err))], "; error by octave:", "  ".join("%d-%d:%.1f" % (lo, 2 * lo, np.sqrt(np.mean(err[(grid >= lo) & (grid < 2 * lo)] ** 2))) for lo in (60, 120, 240, 480, 960, 1920, 3840)))
    print("%d frames, %d notes, %d points; spread of a point about the curve (median abs) %.1f dB" % (len(np.unique(fi)), len(set((f["sul"], int(round(f["midi"]))) for f in frames)), len(P), spread))
    print("%d resonators; the bank against the curve: rms %.1f dB, worst %.1f dB" % (len(modes), np.sqrt(np.mean(err ** 2)), np.abs(err).max()))
    print("peaks below 1.2 kHz (Hz):", [int(round(grid[j])) for j in pk])
    json.dump(dict(grid=list(grid), curve_db=list(E), modes=modes), open(out_path, "w"))
    print("curve, dB at Hz:", "  ".join("%d:%+.0f" % (f, np.interp(f, grid, E)) for f in (65, 100, 150, 200, 300, 400, 600, 800, 1000, 1500, 2000, 3000, 4000, 6000, 8000)))
    if "--plot" in sys.argv:
        import matplotlib; matplotlib.use("Agg"); import matplotlib.pyplot as plt
        plt.figure(figsize=(11, 4.5)); plt.semilogx(P[:, 1], d - off[fi], ".", ms=1, alpha=0.15, color="gray"); plt.semilogx(grid, E, "k", lw=1.5, label="curve from the recordings"); plt.semilogx(grid, 20 * np.log10(H), "r", lw=1, label="resonator bank")
        plt.ylim(-45, 30); plt.xlim(60, 10000); plt.grid(True, which="both", alpha=0.3); plt.legend(); plt.xlabel("Hz"); plt.ylabel("dB"); plt.tight_layout(); plt.savefig(sys.argv[sys.argv.index("--plot") + 1], dpi=110)
