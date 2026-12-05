"""Measure a horn's optional fine-tuning table (Model::fine_breaths, fine_cents): the cents each note sounds off at each breath,
mean of a cold attack and a slur from the octave below. The voice applies it only when fine tuning is switched on.
Run from rt/:  python ../synth/takes/fine_tune.py HORN.json OUT.json"""
import sys, json, os, numpy as np
sys.path.insert(0, os.path.dirname(__file__)); import tune_reed as TR
from voct import f0
BREATHS = (40, 50, 70, 90, 110, 127)
def f0fine(s, fs, lo, hi):
    """voct.f0, then refined to a fraction of a cent on the first six harmonics."""
    q0 = f0(s, fs, lo, hi); w = s * np.hanning(len(s)); t = np.arange(len(s)) / fs; qs = q0 + np.arange(-1.0, 1.0001, 0.02)
    sc = [sum(np.log(abs(np.dot(w, np.exp(-2j * np.pi * h * q * t))) + 1e-9) for h in range(1, 7) if h * q < 9000) for q in qs]
    return qs[int(np.argmax(sc))]
def measure(m, extra=()):
    out = TR.play(m, BREATHS, extra, f0fine); top = 61 + len(m['holes']); T = np.full((len(BREATHS), top - 48), np.nan)
    for i, cc in enumerate(BREATHS):
        for n in range(49, top + 1):
            v = [out[k] for k in ((n, cc, False), (n, cc, True)) if out.get(k) is not None]
            if v: T[i, n - 49] = np.mean(v)
    return T, out
def show(T, label):
    print(label + f': {np.nanmin(T):+.1f}..{np.nanmax(T):+.1f} c, rms {np.sqrt(np.nanmean(T ** 2)):.1f} c, no pitch on {int(np.isnan(T).sum())} of {T.size}')
if __name__ == '__main__':
    TR.init(); m = json.load(open(sys.argv[1])); m.pop('fine_breaths', None); m.pop('fine_cents', None)
    T, _ = measure(m); show(T, 'as it plays')
    def filled(T):            # a note that gave no pitch at a breath takes the nearest breath's value, or nothing
        T = T.copy()
        for j in range(T.shape[1]):
            ok = np.where(~np.isnan(T[:, j]))[0]
            for i in np.where(np.isnan(T[:, j]))[0]: T[i, j] = T[ok[np.argmin(abs(ok - i))], j] if len(ok) else 0.0
        return T
    C = filled(T)
    for rnd in range(2):
        m['fine_breaths'] = [b / 127 for b in BREATHS]; m['fine_cents'] = [[round(float(v), 2) for v in r] for r in C]
        R, out = measure(m, ('--fine',)); show(R, f'with fine tuning, round {rnd + 1}')
        if rnd == 0: C = C + np.nan_to_num(R)
    v = [c for c in out.values() if c is not None]; print(f'every attack with fine tuning: {min(v):+.1f}..{max(v):+.1f} c, {len(v)} of {len(out)} in the right register')
    json.dump(m, open(sys.argv[2], 'w'))
