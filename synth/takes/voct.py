"""Which register sounds on the second-register notes 65..73, and how fast, for a model variant.
Cold tongued attack and slur up from the octave below, at three breaths. Prints per note: register heard (2 = right, 1 = an octave low,
? = other), cents, ms to speak."""
import sys, json, subprocess, numpy as np, soundfile as sf
import tempfile; S = tempfile.mkdtemp(prefix='ohvo_'); json.dump({'enabled': False}, open(S + '/nochain.json', 'w'))   # run from rt/
def f0(s, fs, lo, hi):
    X = np.abs(np.fft.rfft(s * np.hanning(len(s)), 1 << 16)); df = fs / (1 << 16); c = np.arange(lo, hi, 0.5)
    sc = [sum(np.log(X[int(round(h * q / df))] + 1e-9) for h in range(1, 7) if h * q < 9000) for q in c]; return c[int(np.argmax(sc))]
def test(model, label, notes=range(65, 74), ccs=(50, 90, 127), verbose=True):
    json.dump(model, open(S + '/vo.json', 'w')); ev = []; marks = []; t = 0.3
    for cc in ccs:
        for n in notes:
            for slur in (False, True):
                if slur:
                    ev.append([t, 0x90, n - 12, 100]); ev += [[t + 0.002 * i, 0xB0, 2, int(cc * i / 10)] for i in range(11)]
                    ev.append([t + 0.35, 0x90, n, 100]); ev.append([t + 0.36, 0x80, n - 12, 0]); t0 = t + 0.35
                else:
                    ev.append([t, 0x90, n, 100]); ev += [[t + 0.002 * i, 0xB0, 2, int(cc * i / 10)] for i in range(11)]; t0 = t
                ev += [[t0 + 0.6, 0xB0, 2, 0], [t0 + 0.62, 0x80, n, 0]]; marks.append((t0, n, cc, slur)); t = t0 + 0.9
    ev.sort(key=lambda e: e[0]); json.dump(ev, open(S + '/vo_midi.json', 'w'))
    subprocess.run(['./target/release/replay', S + '/vo.json', S + '/vo_midi.json', S + '/vo.wav', '--chain', S + '/nochain.json', '--size', '0'], check=True, capture_output=True)
    x, fs = sf.read(S + '/vo.wav'); out = {}; ok = 0
    for t0, n, cc, slur in marks:
        f = 440 * 2 ** ((n - 69) / 12); s = x[int((t0 + 0.35) * fs):int((t0 + 0.58) * fs)]
        if np.sqrt((s ** 2).mean()) < 1e-3: r = '-'; c = 0
        else:
            g = f0(s, fs, f * 0.4, f * 2.3); st = 12 * np.log2(g / f)
            r = '2' if abs(st) < 0.7 else '1' if abs(st + 12) < 0.7 else '?'; c = 100 * (st if r == '2' else 0)
        e = np.abs(x[int(t0 * fs):int((t0 + 0.6) * fs)]); e = np.convolve(e, np.ones(240) / 240, 'same'); lv = e[int(0.4 * fs):].mean()
        ms = 1000 * np.argmax(e > 0.5 * lv) / fs if lv > 1e-4 else 999
        out[(n, cc, slur)] = (r, c, ms); ok += r == '2'
    if verbose:
        print(f'{label}: right register {ok} of {len(marks)}')
        for cc in ccs:
            for slur in (False, True):
                print(f'   breath {cc:3d} {"slur" if slur else "cold"}: ' + ' '.join(f'{out[(n, cc, slur)][0]}{out[(n, cc, slur)][1]:+4.0f}' if out[(n, cc, slur)][0] == '2' else f' {out[(n, cc, slur)][0]}   ' for n in notes))
    return ok, out
def with_vents(m, body, neck, r_mm, split=71):
    m = json.loads(json.dumps(m)); m['tune'] = [0.0] * 25
    for v in m['vents']: v['node'] = int(round((body if v['note'] < split else neck) / 0.397)); v['radius'] = r_mm / 1000
    return m
if __name__ == '__main__':
    m = json.load(open('alto_v17.json')); m0 = json.loads(json.dumps(m)); m0['tune'] = [0.0] * 25
    test(m0, 'v17 as is (a vent per note)')
    for r in (1.0, 1.5):
        test(with_vents(m, 20.0, 9.0, r), f'two vents (body 20 cm for 65-70, neck 9 cm for 71-73), radius {r} mm')
    nv = json.loads(json.dumps(m0)); 
    for v in nv['vents']: v['radius'] = 1e-5
    test(nv, 'no vents at all (holes shut), upper-register embouchure')
