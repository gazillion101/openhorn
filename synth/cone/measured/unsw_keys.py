"""A tenor on real keywork against the measured tenor, fingering by fingering (UNSW: Chen, Smith and Wolfe 2009;
data/unsw_tenor/, see unsw_tenor.py). The measurement is the bore with its mouthpiece, the reed sealed; ours is the
engine's own impedance (rt/target/release/zin_engine MODEL note=N, no reed give) at the measurement's 24.5 C.
usage: unsw_keys.py MODEL.json [quiet]     written B flat 3... is not measured; rows are written B3 to F sharp 6.
Prints per fingering the first four resonances: ours against measured in cents, and height ours / measured; then the
summary the fit uses (cost()). Import: rows(model_dict) -> [(name, note, [(cents, height ratio) x4])]."""
import json, sys, os, subprocess, tempfile, pathlib
import numpy as np
from concurrent.futures import ThreadPoolExecutor
ROOT = pathlib.Path(__file__).resolve().parents[3]
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from unsw_tenor import measured
NAMES = ['B3', 'C4', 'Cx4', 'D4', 'Dx4', 'E4', 'F4', 'Fx4norm', 'G4', 'Gx4', 'A4', 'Ax4bis', 'B4', 'C5norm', 'Cx5',
         'D5', 'Dx5', 'E5', 'F5', 'Fx5', 'G5', 'Gx5', 'A5', 'Ax5bis', 'B5', 'C6', 'Cx6', 'D6', 'Dx6', 'E6', 'F6norm', 'Fx6norm']
F, ZM, MN = measured()
TMP = tempfile.mkdtemp(prefix='ohuk_'); EX = ThreadPoolExecutor(8); CNT = [0]


def peaks(f, a, n=4, fmin=0.0):
    out = []
    for i in range(2, len(f) - 2):
        if f[i] > fmin and a[i] == a[i - 2:i + 3].max() and a[i] > 1.3 * np.median(a):
            y0, y1, y2 = np.log(a[i - 1:i + 2]); d = 0.5 * (y0 - y2) / (y0 - 2 * y1 + y2)
            out.append((f[i] + d * (f[1] - f[0]), float(np.exp(y1 - 0.25 * (y0 - y2) * d))))
            if len(out) == n: break
    return out


MEAS = [peaks(F, np.abs(ZM[:, MN.index(nm)])) for nm in NAMES]


def rows(model, only=None):
    m = dict(model, air_c=24.5); CNT[0] += 1; p = f'{TMP}/m{CNT[0]}.json'; json.dump(m, open(p, 'w'))
    def one(k):
        o = subprocess.run([str(ROOT / 'rt/target/release/zin_engine'), p, f'note={45 + k}'], capture_output=True, text=True).stdout
        d = np.array([[float(x) for x in l.split(',')] for l in o.splitlines() if l[:1].isdigit()])
        return d[:, 0], np.hypot(d[:, 1], d[:, 2])
    out = []
    ks = list(range(len(NAMES))) if only is None else list(only)
    for k, (f, a) in zip(ks, EX.map(one, ks)):
        po = peaks(f, a, 8, 70.0); r = []
        for fm, hm in MEAS[k]:                       # ours nearest each measured resonance
            fo, ho = min(po, key=lambda q: abs(np.log(q[0] / fm)))
            r.append((1200 * np.log2(fo / fm), ho / hm))
        out.append((NAMES[k], 45 + k, r))
    os.remove(p); return out


def cost(R, show=False):
    """Mean square of: resonance places (per 10 cents, the first three) and heights (per 0.1 in log, the first three)."""
    c = np.array([[x[0] for x in r[:3]] for _, _, r in R]); h = np.log(np.array([[x[1] for x in r[:3]] for _, _, r in R]))
    if show:
        for j in range(3): print(f'  resonance {j + 1}: place {c[:, j].mean():+.0f} c mean, {c[:, j].std():.0f} c spread; height x{np.exp(h[:, j].mean()):.2f}, spread {h[:, j].std():.2f} in log')
        print(f'  octave (2nd against 1st), first register: ours wider by {np.mean(c[:15, 1] - c[:15, 0]):+.0f} c (spread {np.std(c[:15, 1] - c[:15, 0]):.0f})')
    return float(np.mean((c / 10) ** 2) + np.mean((h / 0.1) ** 2))


if __name__ == '__main__':
    R = rows(json.load(open(sys.argv[1])))
    if len(sys.argv) < 3:
        for nm, n, r in R: print(f'{n} {nm:8s}', '  '.join(f'{c:+4.0f} c x{h:.2f}' for c, h in r))
    print('cost %.1f' % cost(R, True))
