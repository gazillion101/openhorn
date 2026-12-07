"""What a solo wind line in a recording sounds like, in numbers we can compare with our own render: the pitch line, and
the spectral envelope read on the harmonics of that line (which keeps most of the band out of it).
usage: python analyse.py RECORDING OUT.json [lo_hz hi_hz]"""
import sys, json, numpy as np, soundfile as sf
N = 4096; HOP = 1024; SAL = 0.45; BANDS = [100 * 2 ** (i / 3) for i in range(21)]          # third octaves, 100 Hz to 10 kHz
def frames(x, fs):
    w = np.hanning(N); n = 1 + (len(x) - N) // HOP
    return np.abs(np.fft.rfft(np.stack([x[i * HOP:i * HOP + N] * w for i in range(n)]), axis=1)) / (N / 4), fs / N
def track(X, df, lo, hi):
    """-> f0 per frame (0: no clear line) by summing the spectrum on the harmonics of each candidate."""
    cand = lo * 2 ** (np.arange(int(12 * 8 * np.log2(hi / lo))) / 96); P = X ** 2; S = np.zeros((len(X), len(cand)))
    for j, f in enumerate(cand):
        ks = np.arange(1, 13); b = np.round(ks * f / df).astype(int); b = b[b < X.shape[1] - 1]
        S[:, j] = ((P[:, b] + P[:, b - 1] + P[:, b + 1]) * (0.85 ** np.arange(len(b)))).sum(1)                # a peak is three bins wide under this window
        hb = np.round((ks[:6] - 0.5) * f / df).astype(int); S[:, j] -= 0.5 * P[:, hb].sum(1)                 # an octave too low has nothing between its harmonics
    j = S.argmax(1); tot = P[:, int(80 / df):int(6000 / df)].sum(1) + 1e-12; sal = S.max(1) / tot
    lev = 10 * np.log10(tot); ok = (sal > SAL) & (lev > np.percentile(lev, 40))
    f0 = np.where(ok, cand[j], 0.0)
    for i in range(1, len(f0) - 1):                                                                      # a lone frame is not a note
        if f0[i] and not f0[i - 1] and not f0[i + 1]: f0[i] = 0.0
    return f0, lev
def envelope(X, df, f0):
    """-> dB per third-octave band: the mean level of the line's harmonics that fall in the band, each frame set to 0 dB in all."""
    acc = [[] for _ in BANDS]
    for i in np.nonzero(f0)[0]:
        ks = np.arange(1, int(11000 / f0[i]) + 1); b = np.round(ks * f0[i] / df).astype(int); b = b[b < X.shape[1] - 1]
        a = np.maximum(X[i, b], np.maximum(X[i, b - 1], X[i, b + 1])) ** 2; a = a / (a.sum() + 1e-20)
        for k, p in zip(ks, a):
            j = int(round(3 * np.log2(k * f0[i] / 100)))
            if 0 <= j < len(BANDS): acc[j].append(p)
    return [float(10 * np.log10(np.mean(v) + 1e-12)) if len(v) > 20 else None for v in acc]
def rough(x, fs, f0):
    """Growl: how deeply the level beats at 20 to 120 Hz while the line sounds (ratio of that modulation to the mean level)."""
    e = np.abs(x); k = int(fs / 400); e = np.convolve(e, np.ones(k) / k, "same")[::k]; fe = fs / k; out = []
    for i in np.nonzero(f0)[0][::8]:
        s = e[int(i * HOP / k):int((i * HOP + 8 * HOP) / k)]
        if len(s) < 60: continue
        S = np.abs(np.fft.rfft((s - s.mean()) * np.hanning(len(s)))) / (len(s) / 4); d = fe / len(s); out.append(np.sqrt((S[int(20 / d):int(120 / d)] ** 2).sum()) / (s.mean() + 1e-9))
    return float(np.median(out)) if out else 0.0
def follow(X, df, known):
    """The line is known (our own render of it): -> f0 per frame, the known pitch set right within 3% on the spectrum; 0 where it is silent."""
    P = X ** 2; n = min(len(X), len(known)); f0 = np.zeros(len(X)); tot = P[:, int(80 / df):].sum(1) + 1e-12; lev = 10 * np.log10(tot); loud = lev > lev.max() - 30
    for i in range(n):
        if not known[i] or not loud[i]: continue
        best = (0.0, 0.0)
        for c in known[i] * 2 ** (np.arange(-6, 7) / 144):
            b = np.round(np.arange(1, int(8000 / c) + 1) * c / df).astype(int); v = P[i, b].sum()
            if v > best[0]: best = (v, c)
        f0[i] = best[1]
    return f0, lev
def analyse(path, lo=95.0, hi=900.0, known=None):
    x, fs = sf.read(path); x = x.mean(1) if x.ndim > 1 else x; X, df = frames(x, fs); f0, lev = track(X, df, lo, hi) if known is None else follow(X, df, known)
    return dict(fs=fs, hop=HOP, n=N, f0=[float(f) for f in f0], level=[float(l) for l in lev], bands=BANDS, envelope=envelope(X, df, f0), rough=rough(x, fs, f0))
if __name__ == "__main__":
    for o in [o for o in sys.argv if "=" in o and o.split("=")[0] in ("N", "HOP", "SAL")]:      # N=2048 HOP=512 for fast lines; SAL: how clear the line must be
        sys.argv.remove(o); globals()[o.split("=")[0]] = float(o.split("=")[1]) if o[0] == "S" else int(o.split("=")[1])
    a = analyse(sys.argv[1], *map(float, sys.argv[3:5])); json.dump(a, open(sys.argv[2], "w"))
    f0 = np.array(a["f0"]); v = f0[f0 > 0]; m = np.round(69 + 12 * np.log2(v / 440)).astype(int)
    print(f"{len(f0) * HOP / a['fs']:.0f} s; the line sounds in {len(v) / len(f0):.0%} of it; notes {m.min()}..{m.max()}, middle {int(np.median(m))}; growl {a['rough']:.2f}")
    print("notes heard (MIDI: frames):", " ".join(f"{n}:{c}" for n, c in zip(*np.unique(m, return_counts=True))))
    print("envelope dB by third octave from 100 Hz:", " ".join("  ." if e is None else f"{e:.0f}" for e in a["envelope"]))
