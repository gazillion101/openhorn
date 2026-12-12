"""Our tenor's bore against the measured input impedance of a tenor saxophone (UNSW Music Acoustics).

The measurement: https://www.phys.unsw.edu.au/music/saxophone/ImpedTenorSax.xlsx (W. Li, J. Wolfe et al., UNSW),
83 fingerings, 79 Hz to 4 kHz, bore only (the reed's own impedance not included). Fingerings are named by written
pitch: B3 is low B. Not kept in the repository; put it in data/unsw_tenor/ (first run converts it to impedance.npz).

usage: python unsw_tenor.py [MODEL.json]       (default rt/tenor_v5.json)
Prints, for low B to C#5 (holes opened one by one from the bell), the first resonance (ours against measured, in
cents), the ratio of the second resonance to the first and of the third to the first, and the height of the second
resonance against the first. Ours is the bore alone (no reed volume), as measured.
"""
import json, sys, math, zipfile, pathlib
import xml.etree.ElementTree as ET
import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / 'synth' / 'cone'))
import alto as A  # noqa: E402

DATA = ROOT / 'data' / 'unsw_tenor'
FIRST = ['B3', 'C4', 'Cx4', 'D4', 'Dx4', 'E4', 'F4', 'Fx4norm', 'G4', 'Gx4', 'A4', 'Ax4norm', 'B4', 'C5norm', 'Cx5']


def measured(data=DATA, xlsx='ImpedTenorSax.xlsx'):
    """(frequencies, impedance per fingering [Pa s / m^3], fingering names). Also the soprano's (unsw_soprano.py)."""
    npz = data / 'impedance.npz'
    if not npz.exists():
        z = zipfile.ZipFile(data / xlsx)
        ns = {'m': 'http://schemas.openxmlformats.org/spreadsheetml/2006/main'}
        ss = [''.join(t.itertext()) for t in ET.fromstring(z.read('xl/sharedStrings.xml')).findall('m:si', ns)]

        def sheet(f):
            hdr, data = None, []
            for r in ET.fromstring(z.read(f)).find('m:sheetData', ns):
                vals = [ss[int(c.find('m:v', ns).text)] if c.get('t') == 's' else c.find('m:v', ns).text for c in r]
                if hdr is None:
                    hdr = vals
                else:
                    data.append([float(x) for x in vals])
            return hdr, np.array(data)
        h, re_ = sheet('xl/worksheets/sheet3.xml')       # sheets: magnitude, angle, real, imaginary
        h2, im = sheet('xl/worksheets/sheet4.xml')
        assert h == h2
        np.savez_compressed(npz, f=re_[:, 0], Z=re_[:, 1:] + 1j * im[:, 1:], names=np.array(h[1:]))
    d = np.load(npz)
    return d['f'], d['Z'], list(d['names'])


def peaks(a, f, n=3):
    """The first n resonances of |Z|: (frequency, height), the frequency refined on a parabola in log |Z|."""
    out = []
    for i in range(2, len(f) - 2):
        if a[i] == a[i - 2:i + 3].max() and a[i] > 1.3 * np.median(a):
            y0, y1, y2 = np.log(a[i - 1:i + 2])
            out.append((f[i] + 0.5 * (y0 - y2) / (y0 - 2 * y1 + y2) * (f[1] - f[0]), a[i]))
            if len(out) == n:
                break
    return out


def ours(model_path):
    m = json.load(open(model_path))
    b = m['bore']
    c, rho = A.air({'air_c': m['air_c']})
    rh, rp, N = np.array(b['rh']), np.array(b['rp']), m['n_cells']
    H = [(h['node'], h['radius']) for h in m['holes'][:15]][::-1]
    nodes, radii = np.array([n for n, _ in H]), np.array([r for _, r in H])

    def Z(f, k):                                       # k holes open from the bell; no reed volume (bore only)
        return A._zin(np.asarray(f, float), N, nodes, radii, np.arange(15) >= 15 - k, 0, rh, rp[N], b['x0'], 1e-12,
                      b['t_hole'], b['t_closed'], c, rho, 0.61)
    return Z


def main():
    model = sys.argv[1] if len(sys.argv) > 1 else str(ROOT / 'rt' / 'tenor_v5.json')
    f, Zm, names = measured()
    Z = ours(model)
    cents = lambda a, b: 1200 * math.log2(a / b)
    print('fingering   f1 measured  ours  cents | f2/f1 measured ours cents | f3/f1 measured ours | Z2/Z1 measured ours')
    for k, nm in enumerate(FIRST, 1):
        pm, po = peaks(np.abs(Zm[:, names.index(nm)]), f), peaks(np.abs(Z(f, k)), f)
        print(f"{nm:9} {pm[0][0]:8.1f} {po[0][0]:7.1f} {cents(po[0][0], pm[0][0]):+5.0f} | "
              f"{pm[1][0] / pm[0][0]:.3f} {po[1][0] / po[0][0]:.3f} {cents(po[1][0] / po[0][0], pm[1][0] / pm[0][0]):+4.0f} | "
              f"{pm[2][0] / pm[0][0]:.3f} {po[2][0] / po[0][0]:.3f} | {pm[1][1] / pm[0][1]:.2f} {po[1][1] / po[0][1]:.2f}")


if __name__ == '__main__':
    main()
