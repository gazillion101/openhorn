"""Horns with the mouthpiece as a duct, for soprano, alto and tenor: the same steps for each.
  bore      the digitised bore of an existing geometry (neck tip to bell rim, with its bell and bends)
  mouthpiece  in front of it, from the tip: a wedge under the baffle, then the cylinder of the shank up to the neck's tip
              (Open Mouthpiece presets: roof heights along the length, inner width, bore, lengths; see README.md)
  reed      lies over the facing (reed_span cells); its compliance is lumped at the tip
  calibrated (calibrate): neck bore scale, place on the cork, height of air in a closed hole, reed compliance; air temperature keeps the lowest note
  holes     alto.tune (measured diameters), palm-key holes alto.add_palm, voicing by playing (voice.py)
MEAS: resonances measured on real instruments with the mouthpiece on and the reed replaced by a rigid seal (UNSW compendium,
Chen, Smith, Wolfe; data files ImpedTenorSax.xlsx, ImpedSorpranoSax.xlsx): fingering (open holes) -> first two impedance peaks, Hz."""
import json, numpy as np
import alto as A
HERE = __import__('pathlib').Path(__file__).resolve().parent
def wedge_of(overall, baffle, width, bore, tip_area=10.0):
    """[(mm from the tip, mm^2)] with the reed shut: 0.85 x inner width x roof height, not above the bore's area."""
    cap = np.pi * (bore / 2) ** 2; pts = sorted(((1 - f) * overall, min(0.85 * width * h, cap)) for f, h in baffle)
    return [(0.0, tip_area)] + [(round(x, 1), round(a, 1)) for x, a in pts[:-1]] + [(round(pts[-1][0], 1), round(cap, 1))]
H = dict(
    alto=dict(geom="alto_geom_v16.json", pitch=0, neck=0.20, span=6, reed=2.0e-6, facing=(1.93, 23.8, 15.0), design=21.5e-3,
              wedge=[(0.0, 0.0), (2.8, 30.0), (6.8, 40.0), (18.3, 85.0), (24.3, 112.0), (39.7, 185.0), (45.8, 206.0)],
              holes=(40.0, 38.8, 34.6, 32.1, 32.8, 37.4, 30.0, 28.2, 25.1, 25.1, 24.8, 20.0, 19.9, 20.0, 20.2), palm=(13.4, 13.7, 13.8, 13.7, 13.6), meas=None),
    soprano=dict(geom="soprano_geom_v2.json", pitch=7, neck=0.13, span=5, reed=1.5e-6, facing=(1.65, 20.0, 11.0), design=6.8e-3,
                 wedge=wedge_of(66.0, [[0.49, 15.4], [0.51, 14.5], [0.52, 13.6], [0.53, 12.1], [0.54, 10.6], [0.57, 10.0], [0.64, 8.6], [0.89, 3.2], [0.96, 2.0]], 11.0, 13.6, 8.0),
                 holes=(31.2, 31.2, 27.6, 28.5, 20.0, 24.7, 20.3, 22.0, 16.0, 14.5, 18.7, 11.0, 11.0, 11.0, 12.3), palm=(6.5, 6.4, 6.5, 6.5, 6.0),
                 meas={0: (208.8, 422.0), 1: (221.5, 447.3), 2: (235.1, 473.9), 4: (262.6, 526.3), 6: (295.5, 588.7), 7: (313.1, 623.9), 9: (350.7, 695.8), 11: (392.4, 779.1), 13: (438.1, 879.1), 15: (486.3, 1001.4)}),
    tenor=dict(geom="tenor_geom_v1.json", pitch=-5, neck=0.275, span=6, reed=3.25e-6, facing=(2.41, 25.2, 14.4), design=22.0e-3,
               wedge=wedge_of(96.7, [[0.419, 20.7], [0.46, 19.7], [0.496, 18.7], [0.559, 16.9], [0.595, 15.5], [0.703, 10.8], [0.765, 8.5], [0.853, 5.7], [0.915, 3.8], [0.977, 2.7]], 14.4, 17.0),
               holes=(42.5, 42.4, 33.8, 37.7, 32.0, 40.6, 29.7, 37.4, 31.3, 26.6, 31.3, 21.0, 24.6, 21.0, 27.8), palm=(15.8, 15.6, 13.6, 13.0, 13.9),
               meas={1: (110.7, 226.4), 2: (118.0, 240.6), 4: (132.2, 268.8), 6: (149.2, 302.6), 7: (158.4, 321.2), 9: (178.3, 361.2), 11: (201.4, 406.9), 13: (225.6, 458.6), 15: (253.7, 520.1)}))
# Baritone: no published mouthpiece interior was found; the tenor's design scaled by 1.15 in every length (ours).
_K = 1.15
H["baritone"] = dict(geom="baritone_geom_v1.json", pitch=-12, neck=0.42, span=7, reed=4.5e-6, facing=(2.41 * _K, 25.2 * _K, 14.4 * _K), design=22.0e-3 * _K,
                     wedge=wedge_of(96.7 * _K, [[f, hgt * _K] for f, hgt in [[0.419, 20.7], [0.46, 19.7], [0.496, 18.7], [0.559, 16.9], [0.595, 15.5], [0.703, 10.8], [0.765, 8.5], [0.853, 5.7], [0.915, 3.8], [0.977, 2.7]]], 14.4 * _K, 17.0 * _K, 12.0),
                     holes=(54.2, 46.5, 40.0, 45.8, 35.0, 38.9, 28.0, 38.2, 34.9, 32.2, 28.2, 28.3, 29.1, 23.6, 27.4), palm=(23.3, 22.9, 15.6, 15.5), meas=None)
class Horn:
    def __init__(self, name):
        self.name = name; self.h = H[name]; self.g = json.load(open(HERE / self.h["geom"])); self.b0 = self.g["bore"]; A.PITCH = self.h["pitch"]
        self.prof = self.b0["profile"]; self.real = [d / 2000 for d in self.h["holes"]]; self.palm = [d / 2000 for d in self.h["palm"]]
        self.holes0 = [(int(n), float(r)) for n, r in self.g["order"]][:15]        # counted from the neck tip (the old geometries have no mouthpiece cells)
    def build(self, neck=1.0, reed=None, cyl=None, tclosed=None, shut=False):
        """shut: as measured, the reed replaced by a rigid seal (no gap along the facing, no reed compliance)."""
        h = self.h; op, fl, w = h["facing"]; wd = h["wedge"]
        pts = [[x / 1000, float(np.sqrt(max(a + (0.0 if shut else w * op * max(1 - x / fl, 0.0) ** 1.8), 4.0) / np.pi)) / 1000] for x, a in wd]; rc = pts[-1][1]
        cyl = h["design"] if cyl is None else cyl; Lm = round((pts[-1][0] + cyl) / A.DX) * A.DX; b = dict(self.b0)
        b.update(vmp=1e-9 if shut else (h["reed"] if reed is None else reed), mp_cells=int(round(Lm / A.DX)), reed_span=h["span"], pitch=h["pitch"])
        if tclosed is not None: b["t_closed"] = tclosed
        nl = h["neck"]; sc = lambda x: neck if x < nl else neck - (neck - 1) * min((x - nl) / 0.05, 1.0)
        b["profile"] = pts + [[Lm - 1e-6, rc]] + [[x + Lm, r * sc(x)] for x, r in self.prof]
        if "bends" in self.b0: b["bends"] = [[a + Lm, c + Lm, R] for a, c, R in self.b0["bends"]]
        b.pop("listen", None); return b
    def tune(self, b, start, quick=False, passes=1, voicing=None, verbose=False):
        M = b["mp_cells"]
        return A.tune(ratio=0.7, apex=0, bmin=0.45, bmax=0.92, bore=b, length=b["profile"][-1][0], calibrate=("air_c",), radii=self.real, passes=passes, quick=quick,
                      start=[(n + M, r) for n, r in start], voicing=voicing, verbose=verbose)
    def peaks(self, b, N, order):
        out = []
        for k, m in enumerate(A.FIRST):
            fs, zs = A.peaks2(N, order[::-1], k, A.midi_f(m), 0, b); out.append((fs[0], fs[1]) if len(fs) > 1 else (np.nan, np.nan))
        return out
