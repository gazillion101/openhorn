"""What moves inside a held note: how the brightness (harmonics 4 to 10 against harmonics 1 to 3) follows the level while
the pitch stays. Each sound is measured against its own level (our render runs two frames ahead of the recording). The fit of the average spectrum does not see this; fit_fx.py asks for it.
usage (as a module): slope(X, df, f0, known, level) -> dB of brightness per dB of level, r, frames, rms movement in dB"""
import numpy as np
def brightness(X, df, f0, first=4):
    K = first + 6                              # reeds: harmonics 4 to 10 against 1 to 3; brass shows it higher up: 7 to 13 against 1 to 3
    out = np.full(len(X), np.nan)
    for i in np.nonzero(f0)[0]:
        b = np.round(np.arange(1, K + 1) * f0[i] / df).astype(int); b = b[b < X.shape[1] - 1]
        if len(b) <= first: continue
        a = np.maximum(X[i, b], np.maximum(X[i, b - 1], X[i, b + 1])) ** 2; out[i] = 10 * np.log10((a[first - 1:].sum() + 1e-30) / (a[:3].sum() + 1e-30))
    return out
def slope(X, df, f0, known, level, least=8, trim=2, first=4):
    k = min(len(X), len(f0), len(known), len(level)); br = brightness(X[:k], df, f0[:k], first); kn = np.asarray(known[:k], float); ok = (f0[:k] > 0) & np.isfinite(br); bs, ls = [], []; i = 0
    while i < k:
        j = i
        while j < k and kn[j] == kn[i]: j += 1
        s = np.arange(i + trim, j - trim)[ok[i + trim:j - trim]] if kn[i] > 0 and j - i > 2 * trim else []       # a note's first and last frames are its start and stop, not held
        if len(s) >= least: bs += list(br[s] - br[s].mean()); ls += list(level[s] - level[s].mean())
        i = j
    if len(bs) < 30 or np.std(ls) < 0.2: return 0.0, 0.0, len(bs), 0.0
    bs, ls = np.array(bs), np.array(ls); return float(np.polyfit(ls, bs, 1)[0]), float(np.corrcoef(ls, bs)[0, 1]), len(bs), float(bs.std())
