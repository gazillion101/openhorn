"""usage: realkeys.py BASE.json OUT.json D1,...,D15 [PASSES [CENTS | play]]   (the 15 hole diameters in mm under real keywork, bell upward:
M. Postma's holes 1-7, 9-12, 14, 15, 17, 18; spec/WxControl.agda, keyed). Needs rt/target/release/zin_engine. About 20 minutes.
Re-place a saxophone's 15 tone holes for real keywork: each note's tube resonance (reed sealed, mouthpiece volume in)
is kept where BASE has it; each hole takes the place where its measured diameter is nearest to what the note needs.
With "play" the holes are placed as a maker places them, by playing: each note in tune at a medium breath with a neutral
player (no per-note voicing; KEEP=1 in the environment keeps the horn's voicing, for a last pass after voicing),
since a note over a closed hole or a fork does not play at its tube resonance.
With "unsw" (a tenor) each hole goes where the fingering's first resonance is the measured tenor's (unsw_keys.py: the
reed sealed, no reed give, 24.5 C): the real horn's tube, whatever our reed then makes of it. Low B flat is not
measured; the bell is left as it is."""
import sys, json, subprocess, numpy as np, os
from concurrent.futures import ThreadPoolExecutor
import tempfile
RT = str(__import__('pathlib').Path(__file__).resolve().parents[3] / 'rt'); S = tempfile.mkdtemp(prefix='ohrk_')
base = json.load(open(sys.argv[1])); out = sys.argv[2]; dia = [float(x) for x in sys.argv[3].split(',')]; P = base['pitch']
ex = ThreadPoolExecutor(16); cnt = [0]
def res(m, on_horn, tag):
    """first resonance near the note, Hz"""
    p = f'{S}/rk_{tag}.json'; json.dump(m, open(p, 'w')); cnt[0] += 1
    o = subprocess.run([f'{RT}/target/release/zin_engine', p, f'note={on_horn + P}', '--with-vmp'], capture_output=True, text=True, cwd=RT).stdout
    d = np.array([[float(x) for x in l.split(',')] for l in o.splitlines() if l and l[0].isdigit()])
    f, lz = d[:, 0], np.log(np.hypot(d[:, 1], d[:, 2])); f0 = 440 * 2 ** ((on_horn + P - 69) / 12)
    idx = [i for i in range(1, len(f) - 1) if lz[i] > lz[i - 1] and lz[i] >= lz[i + 1] and 0.84 < f[i] / f0 < 1.19]
    if not idx: return np.nan
    i = max(idx, key=lambda i: lz[i]); a, b, c = lz[i - 1], lz[i], lz[i + 1]
    return f[i] + 0.5 * (a - c) / (a - 2 * b + c) * (f[1] - f[0])
PLAY = len(sys.argv) > 5 and sys.argv[5] == 'play'
def played(m, on_horn, tag):
    """the pitch the note plays at a medium breath (rt tuning), as a frequency"""
    p = f'{S}/rk_{tag}.json'; json.dump(m, open(p, 'w')); cnt[0] += 1
    o = subprocess.run([f'{RT}/target/release/tuning', p], capture_output=True, text=True, cwd=RT, env=dict(os.environ, NOTE=str(on_horn + P), B='0.6')).stdout.split()
    return 440 * 2 ** ((on_horn + P - 69) / 12) * 2 ** (float(o[-1]) / 1200) if o and o[-1] != '--' else np.nan
UNSW = len(sys.argv) > 5 and sys.argv[5] == 'unsw'
if PLAY:
    res = played
    if not os.environ.get('KEEP'): base['note_voicing'] = [e for e in base.get('note_voicing', []) if e['note'] > 64]      # a neutral player on the notes being tuned
steps = list(range(1, 16))
# targets: BASE's own resonances, or with a fifth argument C each note's pitch raised C cents (a tube whose notes are not yet right)
if UNSW:
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import unsw_keys
    def res(m, on_horn, tag):
        p = f'{S}/rk_{tag}.json'; json.dump(dict(m, air_c=24.5), open(p, 'w')); cnt[0] += 1
        o = subprocess.run([f'{RT}/target/release/zin_engine', p, f'note={on_horn + P}'], capture_output=True, text=True, cwd=RT).stdout
        d = np.array([[float(x) for x in l.split(',')] for l in o.splitlines() if l and l[0].isdigit()])
        f0 = unsw_keys.MEAS[on_horn - 50][0][0]; pk = [q for q in unsw_keys.peaks(d[:, 0], np.hypot(d[:, 1], d[:, 2]), 8, 70.0) if 0.84 < q[0] / f0 < 1.19]
        return max(pk, key=lambda q: q[1])[0] if pk else np.nan
    target = {k: unsw_keys.MEAS[k - 1][0][0] for k in steps}
elif PLAY: target = {k: 440 * 2 ** ((49 + k + P - 69) / 12) for k in steps}
elif len(sys.argv) > 5: target = {k: 440 * 2 ** ((49 + k + P - 69) / 12) * 2 ** (float(sys.argv[5]) / 1200) for k in steps}
else: target = dict(zip(steps, ex.map(lambda k: res(base, 49 + k, f'b{k}'), steps)))
print('targets (cents from the note):', ' '.join(f'{1200 * np.log2(target[k] / (440 * 2 ** ((49 + k + P - 69) / 12))):+.0f}' for k in steps), flush=True)
m = json.loads(json.dumps(base)); m['keys'] = 'real'; H = m['holes']; old = [h['node'] for h in H]
# identities: bits 0-10 as before (Postma 1-7, 9-12); bit 11 = his 14, bit 12 = 15 (bis), bit 13 = 17, bit 14 = 18
start = old[:11] + [old[12], (old[12] + old[14]) // 2, old[14], (old[14] + old[15]) // 2 if len(old) > 15 else old[14] - 4]
if base.get('keys') == 'real': start = old[:15]          # already under real keywork: its holes are the ones named above
for j in range(15): H[j]['node'] = start[j]; H[j]['radius'] = dia[j] / 2000
cents = lambda f, k: 1200 * np.log2(f / target[k])
def trial(j, node, r, k, tag):
    t = json.loads(json.dumps(m)); t['holes'][j]['node'] = node; t['holes'][j]['radius'] = r; return cents(res(t, 49 + k, tag), k)
for p in range(int(sys.argv[4]) if len(sys.argv) > 4 else 3):
    for k in steps:
        j = k - 1; real = dia[j] / 2000
        lo = H[j + 1]['node'] + 1 if j + 1 < len(H) else 1; hi = H[j - 1]['node'] - 1 if j > 0 else base['n_cells'] - 2
        nodes = [n for n in range(H[j]['node'] - 5, H[j]['node'] + 6) if lo <= n <= hi]
        errs = list(ex.map(lambda n: trial(j, n, real, k, f't{n}'), nodes))
        ok = [(abs(e), n, e) for n, e in zip(nodes, errs) if np.isfinite(e)]
        if not ok: print('step', k, 'no resonance found'); continue
        _, node, e0 = min(ok)
        # the radius that brings it to pitch at that place, within 15 % of the measured one (a larger hole is sharper)
        a, b = 0.85 * real, 1.15 * real; ea, eb = list(ex.map(lambda r: trial(j, node, r[0], k, r[1]), [(a, 'ra'), (b, 'rb')]))
        if not (np.isfinite(ea) and np.isfinite(eb)) or ea * eb > 0: r = real
        else:
            for _ in range(7):
                c = (a + b) / 2; ec = trial(j, node, c, k, 'rc')
                if ec * ea > 0: a, ea = c, ec
                else: b, eb = c, ec
            r = (a + b) / 2
        H[j]['node'] = node; H[j]['radius'] = r
        print(f'pass {p} step {k:2}: hole {j:2} node {old[j] if j < len(old) else 0:3} -> {node:3}, dia {2e3 * r:5.1f} (measured {dia[j]:5.1f}), was {e0:+.0f} c at the measured size', flush=True)
fin = list(ex.map(lambda k: cents(res(m, 49 + k, f'f{k}'), k), steps))
print('left, cents from target:', ' '.join(f'{e:+.0f}' for e in fin), '| impedance runs', cnt[0])
json.dump(m, open(out, 'w'), indent=1)
