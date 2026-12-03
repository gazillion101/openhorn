"""Robustness score of a model on a recorded take: replay the take's MIDI K times with small random variations
(event timing ±6 ms, breath ×0.92..1.08, lip offset ±300) and count notes that sound at the wrong pitch.
usage: robust.py TAKE_PREFIX MODEL.json [K]     (as a module: score(model_dict, K) -> wrong-note fraction, detail)"""
import sys, json, subprocess, tempfile, os, collections, numpy as np, soundfile as sf
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
RT = Path(__file__).resolve().parents[2] / "rt"
fs = 48000
mf = lambda m: 440 * 2 ** ((m - 69) / 12)


def variants(ev, K, seed=1):
    rng = np.random.default_rng(seed); out = []
    for k in range(K):
        bs = 1.0 if k == 0 else rng.uniform(0.92, 1.08); lo = 0 if k == 0 else int(rng.integers(-300, 301)); v = []
        for e in ev:
            t = e[0] + (0 if k == 0 else rng.uniform(-0.006, 0.006)); s, a, b = e[1], e[2], e[3]
            if s & 0xF0 == 0xB0 and a == 2: b = int(np.clip(round(b * bs), 0, 127))
            if s & 0xF0 == 0xE0:
                x = int(np.clip(b * 128 + a - 8192 + lo, -8192, 8191)) + 8192; a, b = x & 127, x >> 7
            v.append([max(t, 0.0), s, a, b])
        v.sort(key=lambda e: e[0]); out.append(v)
    return out


def lowest(x, a, b):
    seg = x[int(a * fs):int(b * fs)]
    if len(seg) < 2048 or np.sqrt((seg ** 2).mean()) < 1e-4: return None
    S = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 16)); f = np.fft.rfftfreq(1 << 16, 1 / fs); m = (f > 60) & (f < 4000); thr = 0.12 * S[m].max()
    idx = np.where(m[1:-1] & (S[1:-1] > thr) & (S[1:-1] > S[:-2]) & (S[1:-1] > S[2:]))[0] + 1
    return f[idx[0]] if len(idx) else None


def judge(ev, wav, tr=0):
    x, _ = sf.read(wav); bad = collections.Counter(); tot = 0
    bt = np.array([e[0] for e in ev if e[1] & 0xF0 == 0xB0 and e[2] == 2]); bv = np.array([e[3] for e in ev if e[1] & 0xF0 == 0xB0 and e[2] == 2])
    lt = np.array([[e[0], e[3] * 128 + e[2] - 8192] for e in ev if e[1] & 0xF0 == 0xE0]); ons = [(e[0], e[2]) for e in ev if e[1] & 0xF0 == 0x90 and e[3] > 0]
    for i, (t, n) in enumerate(ons):
        t2 = ons[i + 1][0] if i + 1 < len(ons) else t + 2; a, b = t + 0.09, min(t2, t + 1.5) - 0.02
        if b - a < 0.15 or np.interp((a + b) / 2, bt, bv) < 25 or np.interp(a, bt, bv) < 25: continue
        lip = np.interp(t + 0.1, lt[:, 0], lt[:, 1]) if len(lt) else 0
        f0 = lowest(x, a, b); tot += 1
        if f0 is None: bad[(n, "silent")] += 1
        elif abs(12 * np.log2(f0 / (mf(n + tr) * 2 ** (lip / 8192 * 2 / 12)))) > 3: bad[(n, f"{12 * np.log2(f0 / mf(n + tr)):+.0f}st")] += 1
    return bad, tot


def score(model, vs, tag="m", tr=0, size=0):
    d = tempfile.mkdtemp(prefix="openhorn_rob_"); mp = os.path.join(d, "model.json"); json.dump(model, open(mp, "w")); off = os.path.join(d, "off.json"); json.dump({"enabled": False}, open(off, "w"))
    def one(k):
        mj, w = os.path.join(d, f"{k}.json"), os.path.join(d, f"{k}.wav"); json.dump(vs[k], open(mj, "w"))
        subprocess.run([str(RT / "target/release/replay"), mp, mj, w, "--chain", off, "--transpose", str(tr), "--size", str(size)], capture_output=True, check=True)
        return judge(vs[k], w, tr)
    with ThreadPoolExecutor(12) as ex: res = list(ex.map(one, range(len(vs))))
    bad = collections.Counter(); tot = 0
    for b, t in res: bad.update(b); tot += t
    for f in os.listdir(d): os.remove(os.path.join(d, f))
    os.rmdir(d)
    return sum(bad.values()) / tot, bad, tot


if __name__ == "__main__":
    T = sys.argv[1]; model = json.load(open(sys.argv[2])); K = int(sys.argv[3]) if len(sys.argv) > 3 else 12
    vs = variants(json.load(open(T + "_midi.json")), K)
    r, bad, tot = score(model, vs)
    by = collections.Counter(); 
    for (n, w), c in bad.items(): by[n] += c
    print(f"wrong notes {sum(bad.values())}/{tot} = {100 * r:.1f}%  by note: " + ", ".join(f"{n}×{c}" for n, c in sorted(by.items())))
