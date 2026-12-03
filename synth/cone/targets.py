"""Harmonic-profile targets from the Iowa alto (anechoic, commercially clean): first register, concert MIDI 49-64.
ff: single NoVib notes; mf/pp: notes cut from the NoVib chromatic scales. -> cone/targets.json"""
import sys, json, numpy as np, soundfile as sf
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1])); sys.path.insert(0, str(Path(__file__).resolve().parent))
import features as fe, spec
D = Path(__file__).resolve().parents[2] / "data/iowa_alto"
NAMES = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"]
name = lambda m: f"{NAMES[m % 12]}{m // 12 - 1}"
mf = lambda m: 440 * 2 ** ((m - 69) / 12)
out = {}
for m in range(49, 65):
    y, fs = sf.read(D / f"AltoSax.NoVib.ff.{name(m)}.stereo.aif"); y = y.mean(1)
    i = np.argmax(np.abs(y) > 0.1 * np.abs(y).max()); seg = y[i + int(.3 * fs):i + int(.9 * fs)]
    r = spec.harm(seg, fs, mf(m)); out[f"{m}_ff"] = dict(f0=r[0], H=r[1].tolist())
for dyn in ("mf", "pp"):
    for rng in ("Db3B3", "C4B4"):
        y, fs = sf.read(D / f"scales_pp_mf_ff/AltoSax.NoVib.{dyn}.{rng}.aiff"); y = y.mean(1) if y.ndim > 1 else y
        x = np.interp(np.arange(0, len(y), fs / 44100), np.arange(len(y)), y) if fs != 44100 else y
        f0, _ = fe.yin(x, fmin=100, fmax=800); hop = len(x) / len(f0)
        lvl = 20 * np.log10(np.sqrt((fe.frames(x, 1024, fe.HOP) ** 2).mean(1)) + 1e-9)[:len(f0)]
        for m in range(49, 65):
            ok = (np.abs(1200 * np.log2(np.maximum(f0, 1) / mf(m))) < 35) & (lvl > np.percentile(lvl, 30))
            best, cur, start = (0, 0), 0, 0
            for j, o in enumerate(ok):
                if o: cur += 1
                else: cur = 0
                if cur > best[0]: best = (cur, j - cur + 1)
            if best[0] * hop / 44100 < 0.35: continue
            a = int((best[1] + best[0] / 2) * hop) - int(0.15 * 44100); seg = x[a:a + int(0.3 * 44100)]
            r = spec.harm(seg, 44100, mf(m))
            if r: out[f"{m}_{dyn}"] = dict(f0=r[0], H=r[1].tolist())
json.dump(out, open(Path(__file__).parent / "targets.json", "w"), indent=0)
print(len(out), "targets:", " ".join(sorted(out, key=lambda k: (k.split('_')[1], int(k.split('_')[0])))))
for k in ("57_ff", "57_mf", "57_pp"):
    if k in out: print(k, np.round(out[k]["H"][:12]).astype(int))
