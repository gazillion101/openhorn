"""Minimise the played pitch deviations of a horn over the reed and embouchure settings (no per-note or per-register terms).
Every note of the horn, cold attack and slur from the octave below, at breaths 50/90/127; a wrong register counts as 100 cents.
The loudness of each note at each breath is held to the starting horn's (1 dB counts as 4 cents), so the dynamics stay.
Run from rt/:  python ../synth/takes/tune_reed.py HORN.json OUT.json [generations] [--tone W]
--ref FILE takes the loudness to hold from another horn. A horn with `tip_open` set gets that as a free setting too.
--tone W also judges the tone against the recorded alto (alto only): 1 dB rms of band error counts as W cents."""
import sys, json, subprocess, tempfile, os, numpy as np, soundfile as sf, cma
from multiprocessing import Pool
sys.path.insert(0, os.path.dirname(__file__)); from voct import f0
KEYS = ['g_pp', 'g_mf', 'g_ff', 'H_pp', 'H_mf', 'H_ff', 'qr_pp', 'qr_mf', 'qr_ff', 'lip_pos', 'lay_c', 'fr', 'lip_palm']
CCS = (50, 90, 127); S = None; LV = {}; DB = 4.0   # LV: level of each note of the last play; DB: cents that 1 dB of loudness change counts as
def init():
    global S; S = tempfile.mkdtemp(prefix='ohtr_'); json.dump({'enabled': False}, open(S + '/nochain.json', 'w'))
def play(model, ccs=None, extra=(), fine=None):
    ccs = ccs or CCS; fine = fine or f0
    top = 61 + len(model['holes']); ev = []; marks = []; t = 0.3
    for cc in ccs:
        for n in range(49, top + 1):
            for slur in ((False, True) if n >= 61 else (False,)):
                if slur:
                    ev.append([t, 0x90, n - 12, 100]); ev += [[t + 0.002 * i, 0xB0, 2, int(cc * i / 10)] for i in range(11)]
                    ev.append([t + 0.35, 0x90, n, 100]); ev.append([t + 0.36, 0x80, n - 12, 0]); t0 = t + 0.35
                else:
                    ev.append([t, 0x90, n, 100]); ev += [[t + 0.002 * i, 0xB0, 2, int(cc * i / 10)] for i in range(11)]; t0 = t
                ev += [[t0 + 0.6, 0xB0, 2, 0], [t0 + 0.62, 0x80, n, 0]]; marks.append((t0, n, cc, slur)); t = t0 + 0.9
    ev.sort(key=lambda e: e[0]); json.dump(ev, open(S + '/m.json', 'w')); json.dump(model, open(S + '/h.json', 'w'))
    subprocess.run(['./target/release/replay', S + '/h.json', S + '/m.json', S + '/o.wav', '--chain', S + '/nochain.json', '--size', '0', *extra], check=True, capture_output=True)
    x, fs = sf.read(S + '/o.wav'); out = {}; LV.clear()
    if not np.isfinite(x).all(): return {m[1:]: None for m in marks}
    for t0, n, cc, slur in marks:
        f = 440 * 2 ** ((n - 69) / 12); s = x[int((t0 + 0.35) * fs):int((t0 + 0.58) * fs)]
        LV[(n, cc, slur)] = 20 * np.log10(np.sqrt((s ** 2).mean()) + 1e-9)
        if np.sqrt((s ** 2).mean()) < 1e-3: out[(n, cc, slur)] = None; continue
        st = 12 * np.log2(fine(s, fs, f * 0.4, f * 2.3) / f); out[(n, cc, slur)] = 100 * st if abs(st) < 0.7 else None
    return out
def cost(out):
    return float(np.sqrt(np.mean([min(abs(c), 100.0) ** 2 if c is not None else 100.0 ** 2 for c in out.values()])))
def apply(m0, x):
    m = json.loads(json.dumps(m0))
    for k, v in zip(KEYS, x): m['params'][k] = m0['params'][k] * float(v)
    if len(x) > len(KEYS): m['out_lp_hz'] = m0['out_lp_hz'] * float(x[len(KEYS)])      # with tone judged, the output low-pass is free too
    return m
def report(out, label):
    top = max(k[0] for k in out); reg = lambda n: 0 if n <= 64 else 1 if n <= 76 else 2; s = [label, f'rms {cost(out):.1f} c']
    for r, nm in enumerate(('first', 'second', 'palm')):
        v = [c for k, c in out.items() if reg(k[0]) == r]
        if not v: continue
        ok = [c for c in v if c is not None]; s.append(f'{nm} {len(ok)}/{len(v)} {min(ok):+.0f}..{max(ok):+.0f}')
        d = [out[(n, 50, sl)] - out[(n, 127, sl)] for (n, cc, sl) in out if cc == 50 and reg(n) == r and out[(n, 50, sl)] is not None and out[(n, 127, sl)] is not None]
        s.append(f'soft-full {np.mean(d):+.0f}')
    print(' | '.join(s), flush=True)
TONE = 0.0          # cents that 1 dB rms of third-octave band error against the real alto counts as (0: tone not judged)
def tone(model):
    """Band levels (re total) of every second note at pp/mf/ff against the recorded alto (synth/cone/targets2.json):
    (rms dB over all bands, mean model-real dB below 600 Hz)."""
    global T2, TG
    if 'T2' not in globals():
        sys.path.insert(0, os.path.join(os.path.dirname(__file__), '../cone')); import targets2 as T2
        TG = json.load(open(os.path.join(os.path.dirname(__file__), '../cone/targets2.json')))
    ev = []; marks = []; t = 0.3
    for d, cc in (('pp', 25), ('mf', 76), ('ff', 127)):
        for n in range(49, 77, 2):
            ev.append([t, 0x90, n, 100]); ev += [[t + 0.002 * i, 0xB0, 2, int(cc * i / 10)] for i in range(11)]
            ev += [[t + 0.9, 0xB0, 2, 0], [t + 0.92, 0x80, n, 0]]; marks.append((t, n, d)); t += 1.2
    ev.sort(key=lambda e: e[0]); json.dump(ev, open(S + '/tm.json', 'w')); json.dump(model, open(S + '/h.json', 'w'))
    subprocess.run(['./target/release/replay', S + '/h.json', S + '/tm.json', S + '/t.wav', '--chain', S + '/nochain.json', '--size', '0'], check=True, capture_output=True)
    x, fs = sf.read(S + '/t.wav'); E = []; lowb = []; nb = int(np.sum(np.array(T2.BANDS) < 600))
    for t0, n, d in marks:
        tg = TG.get(f'{n}_{d}'); r = T2.wide(x[int((t0 + 0.45) * fs):int((t0 + 0.85) * fs)], fs, T2.mf(n))
        if tg is None: continue
        B = np.array(tg['B']); ok = B > -70
        if r is None or abs(1200 * np.log2(r[0] / T2.mf(n))) > 80: E += [20.0] * int(ok.sum()); continue
        e = np.clip(r[2] - B, -20, 20); E += list(e[ok]); lowb += list(e[:nb][ok[:nb]])
    return float(np.sqrt(np.mean(np.square(E)))), float(np.mean(lowb))
def ev(a):
    global KEYS; m0, x, ref, KEYS = a; m = apply(m0, x); c = cost(play(m))
    c2 = c ** 2 + np.mean([(DB * min(abs(LV.get(k, -99) - v), 25.0)) ** 2 for k, v in ref.items()])
    return float(np.sqrt(c2 + (TONE * tone(m)[0]) ** 2 if TONE else c2))
if __name__ == '__main__':
    m0 = json.load(open(sys.argv[1])); gens = int(sys.argv[3]) if len(sys.argv) > 3 and sys.argv[3].isdigit() else 40
    if '--tone' in sys.argv: TONE = float(sys.argv[sys.argv.index('--tone') + 1])
    init()
    if '--ref' in sys.argv: report(play(json.load(open(sys.argv[sys.argv.index('--ref') + 1]))), 'loudness reference'); ref = dict(LV); report(play(m0), 'start')
    else: report(play(m0), 'start'); ref = dict(LV)
    if m0['params'].get('tip_open', 0) > 0: KEYS.append('tip_open'); LO, HI = 0.5, 2.5      # the open-tip reed: wider search
    else: LO, HI = 0.65, 1.5
    nv = len(KEYS) + (1 if TONE else 0)
    if TONE: print('tone against the real alto: rms %.1f dB, below 600 Hz %+.1f dB' % tone(m0), flush=True)
    es = cma.CMAEvolutionStrategy([1.0] * nv, 0.06, {'bounds': [[LO] * nv, [HI] * len(KEYS) + [4.0] * (nv - len(KEYS))], 'popsize': 22, 'verbose': -9, 'seed': 1})
    with Pool(22, init) as pool:
        for g in range(gens):
            X = es.ask(); F = pool.map(ev, [(m0, x, ref, KEYS) for x in X]); es.tell(X, F)
            print(f'gen {g}: best {min(F):.1f}  mean {np.mean(F):.1f}  best ever {es.result.fbest:.1f}', flush=True)
            json.dump(apply(m0, es.result.xbest), open(sys.argv[2], 'w'))
    best = apply(m0, es.result.xbest); report(play(best), 'best')
    print('loudness change by breath, dB: ' + ', '.join(f'{cc}: {np.mean([LV[k] - ref[k] for k in ref if k[1] == cc]):+.1f}' for cc in CCS))
    if TONE: print('tone against the real alto: rms %.1f dB, below 600 Hz %+.1f dB' % tone(best))
    print('factors: ' + ', '.join(f'{k} {v:.2f}' for k, v in zip(KEYS + ['out_lp_hz'], es.result.xbest)))
