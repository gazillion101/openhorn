"""Tone of an alto against the University of Iowa recordings: harmonic levels of each recorded note and dynamic
(synth/cone/targets2.json) against the same note rendered from the horn file.

usage: tone.py MODEL.json [MODEL.json ...]
Prints, per dynamic: mean absolute error of the first 12 harmonics (dB), brightness against the recording
(difference of the power-weighted mean harmonic number) and level; then the error over all notes.
"""
import json, os, sys
import numpy as np
import horn

CONE = os.path.normpath(os.path.join(horn.HERE, '..', '..'))
sys.path.insert(0, CONE)
import targets2

TARGETS = json.load(open(os.path.join(CONE, 'targets2.json')))
BREATH = {'pp': 46, 'mf': 83, 'ff': 127}
HARMONICS = 12

for path in sys.argv[1:]:
    keys = sorted(TARGETS, key=lambda k: (int(k.split('_')[0]), k))
    wanted = [(int(k.split('_')[0]), k.split('_')[1]) for k in keys]
    x, fs, starts = horn.hold(path, [(n, BREATH[d]) for n, d in wanted], length=1.0, gap=0.3, tag='tone')
    err = {d: [] for d in BREATH}
    level = {d: [] for d in BREATH}
    bright = {d: [] for d in BREATH}
    bad = 0
    for (n, d), t in zip(wanted, starts):
        s = x[int((t + 0.45) * fs):int((t + 0.95) * fs)]
        target = TARGETS[f'{n}_{d}']
        r = targets2.wide(s, fs, horn.note_hz(n))
        rms = np.sqrt(np.mean(s ** 2))
        if r is None or abs(1200 * np.log2(r[0] / target['f0'])) > 80 or rms < 1e-4:
            bad += 1
            continue
        a = np.maximum(np.array(r[1][:HARMONICS]), -50)
        b = np.maximum(np.array(target['H'][:HARMONICS]), -50)
        m = min(len(a), len(b))
        err[d].append(np.mean(np.abs(a[:m] - b[:m])))
        level[d].append(20 * np.log10(rms))
        pa, pb, k = 10 ** (a[:m] / 10), 10 ** (b[:m] / 10), np.arange(1, m + 1)
        bright[d].append((pa * k).sum() / pa.sum() - (pb * k).sum() / pb.sum())
    print(os.path.basename(path), '| not sounding or off pitch:', bad, 'of', len(wanted))
    for d in BREATH:
        print('   %s: harmonic error dB %.1f (n=%d)  brightness against the recording %+.2f  level dB %.1f'
              % (d, np.mean(err[d]), len(err[d]), np.mean(bright[d]), np.mean(level[d])))
    print('   all: %.2f' % np.mean(sum(err.values(), [])))
