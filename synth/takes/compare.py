"""Score replayed model renders against a take's VL recording. usage: compare.py TAKE_PREFIX name=render.wav ..."""
import sys, json, numpy as np, soundfile as sf
T = sys.argv[1]; ev = json.load(open(T + "_midi.json")); fs = 48000
mf = lambda m: 440 * 2 ** ((m - 69) / 12)
bt = np.array([e[0] for e in ev if e[1] & 0xF0 == 0xB0 and e[2] == 2]); bv = np.array([e[3] for e in ev if e[1] & 0xF0 == 0xB0 and e[2] == 2])
ons = [(e[0], e[2]) for e in ev if e[1] & 0xF0 == 0x90 and e[3] > 0]; grid = np.arange(0, 95, 0.01); br = np.interp(grid, bt, bv, left=0, right=0)
def load(p):
    x, f = sf.read(p); x = x.mean(1) if x.ndim > 1 else x; assert f == fs; return x
def lag(x):
    h = fs // 100; n = min(len(x) // h, len(grid)); e = np.sqrt((x[:n * h].reshape(n, h) ** 2).mean(1)); e /= e.max() + 1e-9; b = br[:n] / 127; best = (-1, 0)
    for L in range(-50, 200):
        c = np.corrcoef(np.roll(e, -L)[200:-200], b[200:-200])[0, 1]
        if c > best[0]: best = (c, L)
    return best[1] * 0.01
def note(x, a, b, f_exp):
    seg = x[int(a * fs):int(b * fs)]
    if len(seg) < fs * 0.12 or np.sqrt((seg ** 2).mean()) < 1e-4: return None
    S = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 17)); f = np.fft.rfftfreq(1 << 17, 1 / fs); best = None
    for k in (-2, -1, 0, 1, 2):
        f0 = f_exp * 2 ** k; m = (f > f0 * 0.94) & (f < f0 * 1.06); f1 = f[m][np.argmax(S[m])]
        hs = sum(S[(f > h * f1 * 0.97) & (f < h * f1 * 1.03)].max() for h in range(1, 7))
        if best is None or hs > best[0] * 1.15: best = (hs, k, f1)
    _, k, f1 = best
    H = np.array([S[(f > h * f1 * 0.97) & (f < h * f1 * 1.03)].max() for h in range(1, 17)]); H = 20 * np.log10(H / H.max() + 1e-9)
    band = (f > 60) & (f < 16000); return dict(oct=k, H=H, cen=(f[band] * S[band] ** 2).sum() / (S[band] ** 2).sum(), rms=20 * np.log10(np.sqrt((seg ** 2).mean())))
def table(x):
    L = lag(x); rows = []
    for i, (t, n) in enumerate(ons):
        t2 = ons[i + 1][0] if i + 1 < len(ons) else t + 2.0; a, b = t + 0.08, min(t2, t + 1.5) - 0.02; bm = br[int(a * 100):int(b * 100)]
        if b - a < 0.15 or len(bm) == 0 or bm.mean() < 25: continue
        rows.append((n, bm.mean(), note(x, a + L, b + L, mf(n))))
    return rows
srcs = [("VL", T + "_vl.wav")] + [tuple(a.split("=")) for a in sys.argv[2:]]
print("             harmonics 1-16 (dB re strongest), notes 55-72                                      centroid: soft / hard   level soft/hard   octave errs")
for name, p in srcs:
    R = [r for r in table(load(p)) if r[2]]; ok = [r for r in R if r[2]["oct"] == 0 and 55 <= r[0] <= 72]
    H = np.mean([r[2]["H"] for r in ok], 0); b = np.array([r[1] for r in ok]); c = np.array([r[2]["cen"] for r in ok]); l = np.array([r[2]["rms"] for r in ok])
    lo, hi = b < np.percentile(b, 33), b > np.percentile(b, 67)
    print(f"{name:10s}", " ".join(f"{x:4.0f}" for x in H), f"   {c[lo].mean():5.0f} / {c[hi].mean():5.0f} Hz   {l[lo].mean():5.1f}/{l[hi].mean():5.1f} dB   {sum(r[2]['oct'] != 0 for r in R)}/{len(R)}")
