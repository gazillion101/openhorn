"""Brass drafts: a tube from a table of diameters, a mouthpiece, and a player's lips; and their playing test.
The valves or the slide are not in the tube: the engine plays the open tube scaled longer by 0 to 6 semitones
(spec/WxControl.agda `slide`), and the lips choose the partial.
usage (from synth/cone/measured, PYTHONPATH=..): python mkbrass.py trumpet|trombone|horn|tuba MODEL_OUT.json"""
import sys, json, numpy as np
import alto as A, clarinet_model as M, mkflute as F
DX = A.DX
def bessel(x0, x1, d0, d1, gamma=0.7, n=24):
    """A bell from diameter d0 at x0 to d1 at x1 (mm): d = B / (x1 + off - x)^gamma."""
    off = (x1 - x0) / ((d1 / d0) ** (1 / gamma) - 1); B = d1 * off ** gamma
    return [(float(x), float(B / (x1 + off - x) ** gamma)) for x in np.linspace(x0, x1, n)]
# mm from the mouthpiece rim, diameter mm.
# trumpet   tube from 85 mm on: the measured bore of a Yamaha B flat trumpet, no valves pressed (E. Poirson, PhD thesis,
#           Nantes 2005, table 1.1: outside calliper less the wall). Mouthpiece: rim 16.8 mm, throat 3.65 mm ending
#           17.7 mm in, backbore to 8.4 mm at 83.7 mm (the profile shipped with OpenWInD for the same trumpet; the
#           numbers only, the cup's shape between rim and throat is ours).
# trombone  A. Braden, PhD thesis, Edinburgh 2006, table 5.1: his 14-element template of a large-bore tenor (slide
#           closed), the bell's Bessel sections sampled. His first element (mouthpiece and leadpipe, 261 mm) has no
#           inside detail: the cup, the 6.63 mm throat (Bach's "G") and the backbore in it are ours.
# horn      PROVISIONAL, ours: no measured bore of a modern horn is published. Length of the F side 3658 mm (Myers and
#           others 2010, an Alexander double horn); throat 4.5 mm (Bach's standard); the rest typical dimensions.
# tuba      PROVISIONAL, ours: no measured bore of a tuba is published. A B flat contrabass of nominal 18 feet; throat
#           8.84 mm (Bach 18); the rest typical dimensions.
SPEC = dict(
    trumpet=dict(low=52, top=86, pM=3500.0, at=233.0,
                 bore=[(0, 16.8), (9, 15.0), (14.5, 5.0), (15.5, 3.65), (17.7, 3.65), (83.7, 8.4), (85, 9.28), (140, 10), (195, 11), (250, 11.4), (305, 11.65), (800, 11.65), (820, 12.25), (839, 12.2), (869, 11.97), (904, 12.41),
                       (934, 12.65), (963, 13.3), (993, 13.94), (1024, 14.78), (1054, 15.58), (1084, 16.9), (1115, 17.36), (1145, 18.5), (1176, 19.69), (1208, 21.29), (1238, 23.1), (1263, 25.5), (1299, 28.75), (1329, 33.4),
                       (1363, 45), (1392, 69.4), (1420, 122)]),
    trombone=dict(low=40, top=74, pM=2500.0, at=117.0,
                  bore=[(0, 25.72), (14, 23.0), (22, 9.0), (24, 6.63), (28, 6.63), (100, 12.7), (261.4, 13.28), (261.5, 13.9), (1655.8, 13.9), (1655.9, 14.5), (1924.9, 14.5), (1925.0, 15.1), (2144.8, 19.8), (2212.2, 19.8), (2212.3, 21.06),
                        (2265.5, 22.1), (2280.6, 22.72), (2295.6, 23.38), (2310.6, 24.07), (2325.7, 24.8), (2340.7, 25.56), (2355.8, 26.38), (2370.8, 27.23), (2385.9, 28.14), (2400.9, 29.11), (2415.9, 30.14), (2431.0, 31.13),
                        (2446.0, 32.19), (2461.1, 33.33), (2476.1, 34.55), (2491.2, 35.88), (2506.2, 37.32), (2521.2, 38.89), (2536.3, 40.6), (2551.3, 42.48), (2566.4, 44.56), (2576.0, 46.22), (2585.7, 48.07), (2595.4, 50.17),
                        (2605.1, 52.58), (2614.8, 55.37), (2624.5, 58.67), (2634.2, 62.64), (2643.8, 67.56), (2653.5, 73.86), (2663.2, 82.36), (2668.8, 88.03), (2674.4, 94.5), (2680.0, 101.93), (2685.6, 110.56), (2691.2, 120.69),
                        (2696.8, 132.75), (2702.4, 147.32), (2708.0, 165.27), (2713.5, 187.88), (2719.1, 217.2)]),
    horn=dict(low=35, top=77, pM=2500.0, at=87.0,
              bore=[(0, 17.5), (20, 11.0), (27, 4.5), (31, 4.5), (65, 7.6), (500, 11.9), (2100, 11.9)] + bessel(2100, 3658, 11.9, 305.0, 0.75, 40)),
    tuba=dict(low=28, top=58, pM=2000.0, at=58.0,
              bore=[(0, 32.0), (22, 26.0), (30, 8.84), (35, 8.84), (95, 13.0), (700, 18.5), (1700, 18.5)] + bessel(1700, 5500, 18.5, 480.0, 0.75, 60)))
def horn(kind, base, air=27.0, scale=1.0, pM=None, tune=(), **lips):
    sp = SPEC[kind]; xs = np.array([x for x, _ in sp["bore"]]) / 1000 * scale; rs = np.array([d / 2000 for _, d in sp["bore"]]); L = xs[-1]
    N = int(round(L / DX)); m = json.loads(json.dumps(base)); p = m["params"]
    # each cell's area is the table's mean over the cell; a node's area is the mean of its two cells, which keeps the
    # scheme stable across the step from the cup to the throat
    fine = np.interp((np.arange(N * 16) + 0.5) * DX / 16, xs, rs) ** 2; rh = np.sqrt(fine.reshape(N, 16).mean(axis=1))
    rp = np.sqrt(np.concatenate([[rh[0] ** 2], (rh[:-1] ** 2 + rh[1:] ** 2) / 2, [rh[-1] ** 2]]))
    Lp = dict(ratio=0.9, q=7.0, mu=9.0, width=12e-3, h0=0.5e-3, mass_low=1.0, mu_at=sp["at"], rise=1.0, narrow=0.0); Lp.update(lips)
    p.update(k_reed=0.0, pM=pM or sp["pM"], g_thr=0.0, g_pp=0.5, g_mf=1.0, g_ff=1.6, vent_g=1.0, vent_h=1.0, vent_qr=1.0, low_g=1.0, low_h=1.0, low_qr=1.0, lip_pos=1.0, lip_palm=1.0, reed_noise=0.0, lips=Lp)
    m.update(kind=kind, n_cells=N, holes=[], vents=[], tune=[float(t) for t in tune], jet_ms=20.0, air_c=air, reed_span=1, pitch=0, listen_deg=0, out_gain=1.0,
             bore=dict(rp=[float(v) for v in rp], rh=[float(v) for v in rh], x0=0.24, vmp=1e-9, t_hole=5e-3, t_closed=5e-3))
    for k in ("fine_cents", "fine_breaths", "embouchure", "embouchure_note", "finger_ms", "half_open"): m.pop(k, None)
    return m
def play(kind, m, ccs=(50, 90, 127), tag="br", notes=None):
    sp = SPEC[kind]; return F.play(m, ccs=ccs, tag=tag, notes=notes or range(sp["low"], sp["top"] + 1))
def show(kind, o, ccs=(50, 90, 127), notes=None):
    sp = SPEC[kind]; F.show(o, ccs=ccs, notes=notes or range(sp["low"], sp["top"] + 1))
if __name__ == "__main__":
    kind = sys.argv[1]; base = json.load(open("../../../rt/alto_v23.json")); m = horn(kind, base); show(kind, play(kind, m)); json.dump(m, open(sys.argv[2], "w"), indent=1)
