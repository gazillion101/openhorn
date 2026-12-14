"""Voice a horn note by note: for every note that starts wrong, try other embouchures for that note alone
(pressure, opening, lip damping; the lip's place along the reed is kept) and keep the best by the start check.

usage: voice.py MODEL.json OUT.json
"""
import itertools, sys
import horn

src, out = sys.argv[1], sys.argv[2]
cur = horn.load(src)
key = cur['pitch']
for note in horn.notes_checked(src):
    fingered = note - key
    _, w0, ord0, _ = horn.speaks(cur, note)
    if w0 == 0 and ord0 == 0:
        continue
    lip = next((v.get('lip', 1.0) for v in cur['note_voicing'] if v['note'] == fingered), 1.0)   # the lip's place stays
    tries = []
    for g, h, qr in itertools.product((0.8, 1.0, 1.25), (0.7, 0.85, 1.0, 1.2, 1.45), (0.7, 1.0, 1.5, 2.2)):
        m = horn.set_voicing(cur, fingered, g, h, qr, lip)
        _, w, o, _ = horn.speaks(m, note)
        tries.append((o, w, abs(g - 1) + abs(h - 1) + abs(qr - 1) / 2, g, h, qr, m))
    tries.sort(key=lambda r: r[:3])
    best = tries[0]
    if best[:2] < (ord0, w0):
        cur = best[6]
    print(note, 'was', ord0, w0, 'now', best[:6], flush=True)
horn.save(cur, out)
wrong, weighted, ordinary, _ = horn.speaks(out)
print('wrong starts %d of the check, weighted %.2f, in ordinary playing %d' % (wrong, weighted, ordinary))
