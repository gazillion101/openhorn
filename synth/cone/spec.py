import numpy as np
def harm(x, fs, f0, n=16):
    """f0 near the guess and harmonic levels (dB re strongest), or None if no tone."""
    if not np.isfinite(x).all() or np.abs(x).max() < 1e-9: return None
    S = np.abs(np.fft.rfft((x - x.mean()) * np.hanning(len(x)), 1 << 19)); f = np.fft.rfftfreq(1 << 19, 1 / fs)
    b = (f > f0 * 0.8) & (f < f0 * 1.25); f1 = f[b][np.argmax(S[b])]
    H = np.array([S[(f > h * f1 * 0.97) & (f < h * f1 * 1.03)].max() for h in range(1, n + 1)])
    tot = S[(f > 50) & (f < 8000)].sum(); harmfrac = sum(S[(f > h * f1 * 0.97) & (f < h * f1 * 1.03)].sum() for h in range(1, n + 1)) / tot
    return f1, 20 * np.log10(H / H.max() + 1e-12), harmfrac
