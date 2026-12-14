"""Tuning of every note of a horn, held at a medium and a loud breath.

usage: pitch.py MODEL.json [MODEL.json ...]
Prints cents against equal temperament per note; `low`: a lower tone is strong in the sound; `oct`: the note sounds
an octave up; `--`: silent.
"""
import sys
import numpy as np
import horn

for path in sys.argv[1:]:
    model = horn.load(path)
    lo, hi = horn.sounded_range(model)
    for breath in (60, 95):
        x, fs, starts = horn.hold(path, [(n, breath) for n in range(lo, hi + 1)])
        cells = []
        for n, t in zip(range(lo, hi + 1), starts):
            mag, freq, level = horn.spectrum(x, fs, t + 0.45, t + 0.85)
            f0 = horn.note_hz(n)
            if level < 1e-4:
                cells.append('  --')
                continue
            f1, a1 = horn.peak(mag, freq, f0 * 0.86, f0 * 1.16)
            _, a2 = horn.peak(mag, freq, 2 * f0 * 0.86, 2 * f0 * 1.16)
            _, a_low = horn.peak(mag, freq, f0 / 2 * 0.86, f0 / 2 * 1.16)
            if a_low > 0.3 * max(a1, a2):
                cells.append(' low')
            elif a1 < 0.03 * a2:
                cells.append(' oct')
            else:
                cells.append('%+4.0f' % (1200 * np.log2(f1 / f0)))
        print(path.split('/')[-1], 'breath', breath, 'notes %d-%d cents:' % (lo, hi), ' '.join(cells))
