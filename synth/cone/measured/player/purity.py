"""Is each held note one clean tone? Renders every note at six breaths and reports the strongest other tone
(below the note, or between it and its octave) against the note itself, and the cents.

usage: purity.py MODEL.json [FIRST LAST]      notes as fingered (default: the whole horn)
As a module: held(model, fingered note) and cost(result) are used by palm.py.
"""
import sys
import numpy as np
import horn

BREATHS = (45, 60, 75, 90, 105, 127)


def held(model, fingered):
    """[(other tone / note, cents, level)] per breath."""
    note = fingered + model['pitch']
    x, fs, starts = horn.hold(model, [(note, b) for b in BREATHS], tag='pure')
    f0 = horn.note_hz(note)
    out = []
    for t in starts:
        mag, freq, level = horn.spectrum(x, fs, t + 0.3, t + 0.88, bits=17)
        f1, a1 = horn.peak(mag, freq, f0 * 0.92, f0 * 1.08)
        below = horn.peak(mag, freq, 60, f0 * 0.9)[1]
        between = horn.peak(mag, freq, f0 * 1.1, f0 * 1.9)[1]
        out.append((max(below, between) / max(a1, 1e-12), 1200 * np.log2(f1 / f0), level))
    return out


def cost(result):
    return sum(min(other, 2.0) * 10 + abs(cents) / 20 + (5 if level < 1e-4 else 0) for other, cents, level in result)


def show(result):
    return ' '.join('%.2f/%+.0f' % (o, c) for o, c, _ in result)


if __name__ == '__main__':
    model = horn.load(sys.argv[1])
    lo, hi = horn.sounded_range(model)
    first, last = (int(sys.argv[2]), int(sys.argv[3])) if len(sys.argv) > 3 else (lo - model['pitch'], hi - model['pitch'])
    print('note, worst other tone, then other tone / cents at breaths', BREATHS)
    for n in range(first, last + 1):
        r = held(model, n)
        print(n, '%.2f' % max(o for o, _, _ in r), show(r), flush=True)
