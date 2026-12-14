"""Find an embouchure for single notes (meant for the palm keys) that holds one clean tone: pressure, opening,
lip damping and the lip's place along the reed, scored by purity.py's cost; the eight cleanest are then put
through the start check and the best of cost + 8 x weighted wrong starts is kept.

usage: palm.py MODEL.json OUT.json NOTES      NOTES as fingered, comma list, e.g. 80,81
"""
import itertools, sys
import horn, purity

src, out = sys.argv[1], sys.argv[2]
notes = [int(v) for v in sys.argv[3].split(',')]
cur = horn.load(src)
for n in notes:
    sounded = n + cur['pitch']
    r0 = purity.held(cur, n)
    print(n, 'was: cost %.1f, starts %.2f |' % (purity.cost(r0), horn.speaks(cur, sounded)[1]), purity.show(r0), flush=True)
    tries = []
    for g, h, qr, lip in itertools.product((0.8, 1.0, 1.25), (0.7, 0.85, 1.0, 1.2, 1.45), (0.7, 1.0, 1.5), (0.7, 0.8, 0.9, 1.0)):
        m = horn.set_voicing(cur, n, g, h, qr, lip)
        tries.append((purity.cost(purity.held(m, n)), (g, h, qr, lip), m))
    tries.sort(key=lambda r: r[0])
    best = None
    for c, setting, m in tries[:8]:
        w = horn.speaks(m, sounded)[1]
        print('  ', setting, 'cost %.1f starts %.2f' % (c, w), flush=True)
        if best is None or c + 8 * w < best[0]:
            best = (c + 8 * w, m, setting)
    cur = best[1]
    print(n, 'now', best[2], '|', purity.show(purity.held(cur, n)), flush=True)
horn.save(cur, out)
