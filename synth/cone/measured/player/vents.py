"""Place the two register vents by the start check and the second register's tuning.

usage: vents.py MODEL.json RADIUS_M SPLITS NECK_NODES RADIUS_FACTORS BODY_NODES
  the last four are comma lists, e.g. 72,73,74 35,41,47 1.0,0.8 77,83,89
  SPLITS: the fingered note from which the neck vent serves; nodes: cells from the mouthpiece.

The second register's per-note voicing is dropped first (voice the winner again with voice.py). Score:
weighted wrong starts + (rms cents over the second register at a medium breath) / 4; a note that does not
sound its pitch counts as 200 cents.
"""
import itertools, sys
import numpy as np
import horn

base = horn.load(sys.argv[1])
radius = float(sys.argv[2])
grids = [[float(v) if '.' in v else int(v) for v in g.split(',')] for g in sys.argv[3:7]]
key = base['pitch']
base['note_voicing'] = [v for v in base['note_voicing'] if v['note'] < 65]
second = range(65 + key, 81 + key)


def score(m):
    weighted = horn.speaks(m, tag='vent')[1]
    x, fs, starts = horn.hold(m, [(n, 70) for n in second], length=0.8, gap=0.2, tag='vent')
    cents = []
    for n, t in zip(second, starts):
        mag, freq, _ = horn.spectrum(x, fs, t + 0.4, t + 0.75, bits=17)
        f0 = horn.note_hz(n)
        f1, a1 = horn.peak(mag, freq, f0 * 0.86, f0 * 1.16)
        cents.append(1200 * np.log2(f1 / f0) if a1 > 0.05 * mag.max() else 200.0)
    return weighted, float(np.sqrt(np.mean(np.square(cents)))), cents


results = []
for split, neck, factor, body in itertools.product(*grids):
    m = horn.clone(base)
    r = radius * factor
    m['vents'][0].update(node=body, radius=r)
    m['vents'][1].update(node=neck, radius=r, note=split)
    w, rms, cents = score(m)
    results.append((w + rms / 4, w, rms, split, neck, r, body))
    print('from %s neck %s radius %.5f body %s: starts %.1f tuning rms %.0f |' % (split, neck, r, body, w, rms),
          ' '.join('%+.0f' % c for c in cents), flush=True)
results.sort()
print('best (score, starts, rms, from, neck, radius, body):')
for r in results[:6]:
    print('  ', tuple(round(v, 5) for v in r))
