"""usage: ventplace.py HORN.json OUT.json  VENT NOTE LO HI [RADIUS_MM LEN_MM]  ...   (groups of 4 or 6, one per vent)
Place a register vent where it leaves one note untouched: M. Postma ("Register holes", http://sax.mpostma.nl/): "When a
register hole sits in the ideal place - right at the half-wavelength pressure node - it has no influence whatsoever on the
intonation of that note ... The lower hole sits roughly in the ideal place for E; the upper for C sharp"; J. Coltman's
1977 notebook on a Conn alto finds the same for its neck vent (no shift on written C). VENT is the vent's place in the
file (0, 1), NOTE the sounding note to leave untouched, LO..HI the cells to try; RADIUS_MM and LEN_MM set its size.
The tube's resonance for that note (reed sealed, mouthpiece volume in) is compared with the vent open and shut."""
import sys, json, subprocess, tempfile, numpy as np
from concurrent.futures import ThreadPoolExecutor
RT = str(__import__('pathlib').Path(__file__).resolve().parents[3] / 'rt'); S = tempfile.mkdtemp(prefix='ohvp_')
m = json.load(open(sys.argv[1])); P = m['pitch']; ex = ThreadPoolExecutor(16)
def res(h, note, tag):
    p = f'{S}/{tag}.json'; json.dump(h, open(p, 'w'))
    o = subprocess.run([f'{RT}/target/release/zin_engine', p, f'note={note}', '--with-vmp'], capture_output=True, text=True, cwd=RT).stdout
    d = np.array([[float(x) for x in l.split(',')] for l in o.splitlines() if l and l[0].isdigit()])
    f, lz = d[:, 0], np.log(np.hypot(d[:, 1], d[:, 2])); f0 = 440 * 2 ** ((note - 69) / 12)
    idx = [i for i in range(1, len(f) - 1) if lz[i] > lz[i - 1] and lz[i] >= lz[i + 1] and 0.9 < f[i] / f0 < 1.12]
    if not idx: return np.nan
    i = max(idx, key=lambda i: lz[i]); a, b, c = lz[i - 1], lz[i], lz[i + 1]
    return f[i] + 0.5 * (a - c) / (a - 2 * b + c) * (f[1] - f[0])
args = sys.argv[3:]
while args:
    v, note, lo, hi = (int(x) for x in args[:4]); args = args[4:]
    if args and '.' in args[0]:
        m['vents'][v]['radius'] = float(args[0]) / 1000; m['vents'][v]['len'] = float(args[1]) / 1000; args = args[2:]
    shut = json.loads(json.dumps(m)); shut['vents'][v]['radius'] = 1e-5; f_shut = res(shut, note, f'shut{v}')
    def at(n):
        h = json.loads(json.dumps(m)); h['vents'][v]['node'] = n; return 1200 * np.log2(res(h, note, f'v{v}_{n}') / f_shut)
    nodes = list(range(lo, hi + 1)); sh = list(ex.map(at, nodes))
    print(f'vent {v}, note {note} (shut: {f_shut:.1f} Hz): cents the open vent moves it, by cell:', ' '.join(f'{n}:{c:+.0f}' for n, c in zip(nodes, sh)))
    best = min((abs(c), n) for n, c in zip(nodes, sh) if np.isfinite(c))[1]; print(f'  was at {m["vents"][v]["node"]}, now {best}'); m['vents'][v]['node'] = best
json.dump(m, open(sys.argv[2], 'w'), indent=1)
