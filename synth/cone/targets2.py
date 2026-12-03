"""Wide-band targets from the Iowa alto (anechoic): notes 49-64, pp/mf/ff. For each: f0, all harmonic levels up to
8 kHz (dB re strongest), third-octave band levels 100 Hz-10 kHz (dB re total), harmonic-to-rest ratio (dB).
Same segments as targets.py. -> cone/targets2.json.  segments() yields (midi, dyn, samples, fs)."""
import sys, json, numpy as np, soundfile as sf
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1])); sys.path.insert(0, str(Path(__file__).resolve().parent))
D = Path(__file__).resolve().parents[2] / "data/iowa_alto"
NAMES = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"]
name = lambda m: f"{NAMES[m % 12]}{m // 12 - 1}"
mf = lambda m: 440 * 2 ** ((m - 69) / 12)
BANDS = [100 * 2 ** (k / 3) for k in range(21)]          # third-octave centres, 100 Hz .. 10 kHz
FMAX = 8000.0


def wide(x, fs, f0):
    """(f1, harmonic levels dB re strongest up to FMAX, band levels dB re total, harmonic-to-rest dB) or None."""
    if not np.isfinite(x).all() or np.abs(x).max() < 1e-9: return None
    n = 1 << 18; S = np.abs(np.fft.rfft((x - x.mean()) * np.hanning(len(x)), n)) ** 2; f = np.fft.rfftfreq(n, 1 / fs)
    b = (f > f0 * 0.8) & (f < f0 * 1.25); f1 = f[b][np.argmax(S[b])]
    nh = int(FMAX / f1); df = f[1]; w = max(8.0, 0.012 * f1)
    H = np.array([S[int((h * f1 - min(w * h ** 0.5, 0.4 * f1)) / df):int((h * f1 + min(w * h ** 0.5, 0.4 * f1)) / df) + 1].sum() for h in range(1, nh + 1)])
    band = (f > 60) & (f < 10000); tot = S[band].sum()
    B = np.array([S[(f >= c / 2 ** (1 / 6)) & (f < c * 2 ** (1 / 6))].sum() for c in BANDS])
    rest = max(tot - H.sum(), 1e-30)
    return f1, 10 * np.log10(H / H.max() + 1e-12), 10 * np.log10(B / tot + 1e-12), 10 * np.log10(H.sum() / rest)


def segments():
    import features as fe
    for m in range(49, 81):
        y, fs = sf.read(D / f"AltoSax.NoVib.ff.{name(m)}.stereo.aif"); y = y.mean(1)
        i = np.argmax(np.abs(y) > 0.1 * np.abs(y).max()); yield m, "ff", y[i + int(.3 * fs):i + int(.9 * fs)], fs
    for dyn in ("mf", "pp"):
        for rng in ("Db3B3", "C4B4", "C5Ab5"):
            y, fs = sf.read(D / f"scales_pp_mf_ff/AltoSax.NoVib.{dyn}.{rng}.aiff"); y = y.mean(1) if y.ndim > 1 else y
            x = np.interp(np.arange(0, len(y), fs / 44100), np.arange(len(y)), y) if fs != 44100 else y
            f0, _ = fe.yin(x, fmin=100, fmax=800 if rng != "C5Ab5" else 1000); hop = len(x) / len(f0)
            lvl = 20 * np.log10(np.sqrt((fe.frames(x, 1024, fe.HOP) ** 2).mean(1)) + 1e-9)[:len(f0)]
            for m in range(49, 81):
                ok = (np.abs(1200 * np.log2(np.maximum(f0, 1) / mf(m))) < 35) & (lvl > np.percentile(lvl, 30))
                best, cur = (0, 0), 0
                for j, o in enumerate(ok):
                    cur = cur + 1 if o else 0
                    if cur > best[0]: best = (cur, j - cur + 1)
                if best[0] * hop / 44100 < 0.35: continue
                a = int((best[1] + best[0] / 2) * hop) - int(0.15 * 44100); yield m, dyn, x[a:a + int(0.3 * 44100)], 44100


if __name__ == "__main__":
    out = {}
    for m, dyn, seg, fs in segments():
        r = wide(seg, fs, mf(m))
        if r: out[f"{m}_{dyn}"] = dict(f0=r[0], H=r[1].tolist(), B=r[2].tolist(), hnr=r[3])
    json.dump(out, open(Path(__file__).parent / "targets2.json", "w"), indent=0)
    print(len(out), "targets")
    for d in ("pp", "mf", "ff"):
        print(d, "mean harmonic-to-rest dB:", round(np.mean([v["hnr"] for k, v in out.items() if k.endswith(d)]), 1),
              " bands:", np.round(np.mean([v["B"] for k, v in out.items() if k.endswith(d)], 0)).astype(int))
