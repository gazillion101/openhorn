"""Sweep reed softness and blowing pressure on a horn, by the start check (before any per-note voicing).

usage: blow.py MODEL.json OUT_DIR LIP_POSITIONS PRESSURES_KPA GAMMAS
  each of the last three a comma list, e.g. 0.8,0.9 4.2,4.6 0.66,0.72

The reed's stiffness goes as 1 / lip_pos^2 (free length). PRESSURES_KPA is the blowing pressure at medium breath
(soft 0.6x, full 1.5x); GAMMAS is that pressure as a fraction of the pressure that closes the reed, so the rest
opening follows: H = pressure / (gamma * stiffness). Each setting is written to OUT_DIR and scored.
"""
import itertools, os, sys
import horn

src, out_dir = sys.argv[1], sys.argv[2]
lips, pressures, gammas = ([float(v) for v in a.split(',')] for a in sys.argv[3:6])
base = horn.load(src)
name = os.path.basename(src).replace('.json', '')
os.makedirs(out_dir, exist_ok=True)
for lip, p_mf, g_mf in itertools.product(lips, pressures, gammas):
    m = horn.clone(base)
    q = m['params']
    q['lip_pos'] = lip
    stiffness = q['k_reed'] / lip ** 2
    for dyn, p, g in zip(('pp', 'mf', 'ff'), (0.6 * p_mf, p_mf, 1.5 * p_mf), (0.75 * g_mf, g_mf, min(0.9, 1.07 * g_mf))):
        q['g_' + dyn] = g
        q['H_' + dyn] = p * 1e3 / (g * stiffness)
    path = os.path.join(out_dir, f'{name}_lip{lip}_{p_mf}kPa_{g_mf}.json')
    horn.save(m, path)
    wrong, weighted, ordinary, _ = horn.speaks(path)
    print(os.path.basename(path), 'reed %.3f mm2/hPa,' % (q['wid'] / stiffness * 1e8),
          'opening mm', [round(q['H_' + d] * 1e3, 2) for d in ('pp', 'mf', 'ff')],
          '| wrong starts %d, weighted %.2f, in ordinary playing %d' % (wrong, weighted, ordinary), flush=True)
