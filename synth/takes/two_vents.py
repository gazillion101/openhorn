"""Two register vents, as on a real saxophone: a body vent for the lower notes of the second register and a neck vent for the
upper ones, each a small hole serving several notes. Coordinate search of the two places, the hole radius and the note at which
the neck vent takes over, on the etude cost (etude.py); then the tuning table.
usage: two_vents.py MODEL.json OUT.json"""
import sys, json
inp, outp = sys.argv[1:3]; sys.argv = ['etude.py']; import etude as E
from concurrent.futures import ThreadPoolExecutor
m0 = json.load(open(inp)); m0['tune'] = [0.0] * 25; N = m0['n_cells']; sc = N / 258; rs = 2 ** (-m0.get('pitch', 0) / 12)
def model(body, neck, r, split):
    m = json.loads(json.dumps(m0))
    for v in m['vents']: v['node'] = int(round(body if v['note'] < split else neck)); v['radius'] = r
    return m
def score(m, notes=range(65, 74)):
    with ThreadPoolExecutor(12) as ex: M = list(ex.map(lambda n: E.run(m, n, K=2, first_register=False), notes))
    return sum(c[0] for c in M) + 2 * max(c[0] for c in M), M
s0, M0 = score(m0); print('a vent per note:', round(s0), ' '.join(f'{c[0]:.0f}' for c in M0), flush=True)
cur = dict(body=round(50 * sc), neck=round(23 * sc), r=1.5e-3 * rs, split=71); best, M = score(model(**cur)); print('start', cur, round(best), ' '.join(f'{c[0]:.0f}' for c in M), flush=True)
for rnd in range(2):
    for key, steps in (('body', [round(d * sc) for d in (-10, -5, 5, 10)]), ('neck', [round(d * sc) for d in (-8, -4, 4, 8)]), ('r', [-0.5e-3 * rs, -0.25e-3 * rs, 0.4e-3 * rs]), ('split', [-2, -1, 1])):
        for d in steps:
            c = dict(cur); c[key] = cur[key] + d
            if c['neck'] < 4 or c['body'] <= c['neck'] or c['r'] < 0.6e-3 * rs: continue
            s, Mc = score(model(**c))
            if s < best - 0.5: best, cur, M = s, c, Mc; print(f'  {key} -> {c[key]}: {s:.0f}', ' '.join(f'{x[0]:.0f}' for x in Mc), flush=True)
m = model(**cur)
with ThreadPoolExecutor(12) as ex: T = list(ex.map(lambda n: E.run(m, n, K=2, first_register=n <= 64), range(49, 74)))
m['tune'] = [round(t[1], 1) for t in T]; json.dump(m, open(outp, 'w'), indent=1)
print(f"two vents: body at {cur['body'] * 0.397:.1f} cm for notes below {cur['split']}, neck at {cur['neck'] * 0.397:.1f} cm from there up, hole {cur['r'] * 2000:.1f} mm across; cost {best:.0f} (a vent per note: {s0:.0f})")
print('cost 49..73:', ' '.join(f'{t[0]:.0f}' for t in T)); print('tuning table:', m['tune'])
