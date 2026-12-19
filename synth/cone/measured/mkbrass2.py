"""The brass, second models: a measured mouthpiece cup's size, the lips of Adachi and Sato 1996, a player who follows
measured blowing pressures, and the wave's steepening at full strength. Sources and what is ours: brass/README.md.
  trumpet: rt/trumpet_v3.json (the tube of rt/trumpet_v1.json from the mouthpiece's end on); trombone_v3, horn_v3,
  tuba_v3 likewise. trumpet_v2 and trombone_v2 were these with lips whose corners stayed open (corner 0.56 and 0.49 mm).
The tube keeps mkbrass.py's table; only the mouthpiece is drawn again here. The tube's length is then set so that the
notes stand in tune on average (the tuning slide), and the tuning table is what is left per note at a middle breath.
Run from this directory after `cargo build --release` in rt/: python mkbrass2.py [trumpet ...]"""
import sys, json, math, re, subprocess, numpy as np
from multiprocessing import Pool
RT = "../../../rt/"; DX = 343.0 / 96000 / 0.9
CFG = dict(
    trumpet=dict(
        base="trumpet_v1.json", out="trumpet_v3.json", low=52, top=86, cup="the cup 1.44 cc; ",
        # the mouthpiece, mm from the rim and diameter mm. Rim 16.8, throat 3.65 ending 17.7 mm in, backbore to 8.4 at
        # 83.7 (the dimensions of the profile shipped with OpenWInD for this trumpet). Ours: the cup, a bowl 11.2 mm
        # deep holding 1.44 cc. The first model's cup held 2.27 cc and the tube's resonances fell away above 600 Hz
        # (at 780 and 900 Hz 51 and 31 MPa s/m3); with this one they stand as on a real trumpet up to 900 Hz (116 and
        # 75; Adachi and Sato's table II, from a real trumpet's dimensions: 81 and 52), and lie closer to a harmonic row
        mouthpiece=[(0, 16.8), (3, 15.7), (6.5, 12.0), (9.7, 6.0), (11.2, 3.65), (17.7, 3.65), (83.7, 8.4)],
        # the lips (engine.rs Lips::swing). Adachi and Sato's table I: the flap 4 mm long and 2 mm thick, resting 1 mm
        # forward, 7 mm wide, mass 1.5 / (2 pi)^2 kg Hz over the lips' frequency, a spring three times the lips' own
        # and quality factor 0.5 when shut. Ours (found by search against: every note on its own resonance at every
        # breath, the pitch holding across breaths, the opening and the time shut as measured on players): quality
        # factor 5 when open (theirs 3; human lips measure 1 to 2.5 at rest, Newton 2009), the opening's corners, the
        # rest opening and how it narrows going up, the lips' frequency against the note and its easing with breath.
        # Third search (2026-12-18, owner: "What is this noise?" on E4 and G5): with the values above as they stood (lips
        # as in the table, quality factor 5, shut lips stiff and damped at once) the lips fell into a motion repeating
        # every 2, 3 or 5 periods on most notes at a middle breath, heard as a growl (tones 17 to 30 dB under the note
        # between its harmonics). Ours now: shut lips come to their spring and damping over 0.1 mm (`soft`), and the
        # flap's size, mass, spring and damping when shut are found by a search that counts those tones, the pitch's
        # drift with breath and silent notes.
        # (A growl that stayed from breath 100 up at this width was not the lips': the flow through them was computed
        # unstably, engine.rs. With that mended there is none.)
        lips=dict(swing=4.8196e-3, thick=2.1911e-3, fwd=1.9412e-3, width=7.0e-3, m_hz=0.058, k_shut=1.8289, q_shut=0.74, soft=1.0e-4,
                  q=6.9916, corner=0.0, h0=0.07e-3, narrow=0.5496, ratio=0.96, ease=0.036856,
                  # the blowing pressure rises with the note as its frequency to the power 1.2: players' threshold
                  # pressures rise in step with the frequency, 4 to 8 Pa/Hz (Fletcher and Tarnopolsky 1999); this
                  # model's own thresholds are 4.5 to 5 Pa/Hz up to F5 and rise faster above
                  rise=1.2, tongue=0.0, kick=0.0, attack=0.0, band=None, balance=0.9, brassy=1.0, mu_at=233.08),
        # the breath: 1.18 kPa at B flat 3 where it begins to sound, 4 kPa at full breath
        # (2026-12-18, slurs: heavier lips, m_hz 0.058 for 0.048, and the pressures for them: with the lighter ones a slur down
        # across a resonance at full breath stayed on the upper one)
        player=dict(pM=3600.0, g_thr=0.40, b_thr=0.06, g_pp=0.6, b_pp=0.36, g_mf=0.9, b_mf=0.65, g_ff=1.15)),
    trombone=dict(
        base="trombone_v1.json", out="trombone_v3.json", out_gain=3.0, low=40, top=74, cup="the cup 6.1 cc; ",
        # the mouthpiece: rim 25.72, throat 6.63 (Bach's "G"), as the first model's. Ours: the cup, a bowl 19 mm deep
        # holding 6.1 cc, and the backbore. The first model's cup held 8.3 cc and the tube's resonances fell away
        # above 520 Hz (at 583 and 638 Hz 15 and 13 MPa s/m3); with this one they hold to 700 Hz (22 and 20), and D5
        # keeps its own resonance at full breath
        mouthpiece=[(0, 25.72), (5, 24.5), (12, 19.0), (17, 10.0), (19, 6.63), (23, 6.63), (85, 11.5), (100, 12.7)],
        # the lips: the trumpet's, every length times 1.5 (the rim is 1.53 times as wide). Ours, found by the same
        # search as the trumpet's: the mass, the quality factor when open, the corners, the rest opening and how it
        # narrows going up, the lips' frequency against the note and its easing with breath. The opening comes to 1.4
        # to 2.7 mm from a middle to a full breath (Copley and Strong 1996, on a trombone: 1.7 to 4.5 mm)
        lips=dict(soft=0.0001202, swing=0.0077141, thick=0.0021185, fwd=0.0013984, width=0.010451, m_hz=0.07, k_shut=2.367, q_shut=0.55741,
                  q=4.3983, corner=0.0, h0=0.00024193, narrow=0.30235, ratio=0.9916, ease=0.030283,
                  rise=1.0, tongue=0.0, kick=0.0, attack=0.0, band=None, balance=1.2, brassy=1.0, mu_at=116.54),
        # the breath: 0.9 kPa at B flat 2 where it begins to sound (7.7 Pa/Hz), 1.8 kPa at full breath; the same factor at
        # every note's frequency (rise 1.0). Heavier lips (m_hz 0.07) and these pressures: with lighter lips or a harder
        # full breath a slur down across a resonance stayed on the upper one (2026-12-18)
        player=dict(pM=2400.0, g_thr=0.3747, b_thr=0.06, g_pp=0.5, b_pp=0.36, g_mf=0.65, b_mf=0.65, g_ff=0.75)),
    horn=dict(
        base="horn_v1.json", out="horn_v3.json", low=35, top=77, out_gain=7.0, cup="a measured horn's tube; ",
        # An Engelbert Schmid F/B flat double horn, F side, no valves, no hand in the bell: S. Wachter, "Untersuchungen
        # zum Stopfen bei Hoernern", Diplomarbeit, Institut fuer Wiener Klangstil / IEM Graz 2008. The mouthpiece (H.
        # Ebner) is his table (Abb. 52: cup 30.5 mm deep, throat 4.65 mm, 3.0 cc); the tube is read off his figure
        # (Abb. 88, to about 0.5 mm in diameter and 3.5 mm in length), its end 3862 mm from the rim. On it the engine's
        # resonances 2 to 17 lie within 40 cents and 4 dB of his measured ones (85.3 Hz 29 MPa s/m3 ... 305.6 Hz 57 ...
        # 753 Hz 12); the first models' guessed tube had 30 to 40 where he measures 46 to 57 (300 to 480 Hz).
        mouthpiece=[(0, 17.5), (5, 14.77), (10, 12.77), (15, 10.3), (20, 8.4), (25, 6.23), (30, 5.2), (30.5, 4.75), (31.5, 4.65), (35.9, 4.7),
                    (45.9, 4.73), (50.9, 4.73), (55.9, 5.04), (60.9, 5.5), (65.9, 5.8), (67.38, 6.3)],
        bore=[(69, 7.7), (183, 8.7), (218, 9.7), (253, 10.6), (419, 11.6), (700, 12.1), (2478, 12.1), (2727, 13.5), (2827, 14.5), (2903, 15.5),
              (2952, 16.4), (3003, 17.4), (3052, 18.4), (3093, 19.3), (3128, 20.3), (3163, 21.3), (3204, 22.2), (3253, 23.2), (3291, 24.2),
              (3339, 26.1), (3384, 28.0), (3426, 30.0), (3467, 31.9), (3505, 33.8), (3536, 36.8), (3567, 38.6), (3599, 43.4), (3640, 50.2),
              (3682, 57.0), (3702, 61.8), (3723, 65.8), (3744, 79.2), (3765, 89), (3775, 101), (3785, 109), (3796, 122), (3806, 136),
              (3817, 156), (3827, 177), (3837, 200), (3848, 245), (3858, 291), (3862, 300)],
        lips=dict(slur_ms=15.0, slur_dip=0.4, soft=0.0001216, swing=4.0e-3, thick=0.0012681, fwd=1.0e-3, width=0.0065025, m_hz=0.09, k_shut=3.0, q_shut=0.5,
                  q=6.941, corner=0.7275e-3, h0=0.1338e-3, narrow=0.3148, ratio=0.9916, ease=0.0005,
                  rise=1.3, tongue=0.0, kick=0.0, attack=0.0, band=None, balance=1.6, brassy=1.0, mu_at=87.31),
        # the breath: 0.63 kPa at F2 where it begins to sound (7.2 Pa/Hz), 1.9 kPa at full breath. The lips are twice as
        # heavy as the trumpet's (m_hz 0.075): with lighter ones a slur down across a resonance stayed on the upper one
        player=dict(pM=1850.0, g_thr=0.5, b_thr=0.06, g_pp=0.68, b_pp=0.36, g_mf=0.85, b_mf=0.65, g_ff=1.0)),
    tuba=dict(
        base="tuba_v1.json", out="tuba_v3.json", low=28, top=58, tongue_k=0.99, cup="a tube fitted to a measured tuba's resonances; ",
        # No tuba's bore is published as numbers. This tube is ours, of twelve dimensions (cup depth 30.8 mm, throat
        # 8.0, backbore to 12.0, the valves' 19.08 mm from 972 to 2400 mm, then widening as a power 2.04 to 50 mm at
        # 812 mm before the end, a bell opening to 483 mm), fitted so that the engine's resonances stand where a
        # measured B flat contrabass has them (Besson BE994, PT-50 mouthpiece: Matteoli and others, Acta Acustica 6,
        # 32, 2022, fig. 3a, read off the figure): 58 to 290 Hz within 20 cents and 2.1 dB. Not matched: above 300 Hz
        # the measured resonances fall at once to 5 MPa s/m3 and less; ours fall slowly (9, 7, 6).
        mouthpiece=[(0, 32.5), (23.13, 26), (30.84, 8), (36.84, 8), (100.84, 12)],
        bore=[
              (971.9, 19.08), (2400, 19.08), (2507.6, 19.13), (2615.2, 19.3), (2722.8, 19.57), (2830.3, 19.96),
              (2937.9, 20.46), (3045.5, 21.09), (3153.1, 21.82), (3260.7, 22.68), (3368.3, 23.66), (3475.9, 24.75),
              (3583.5, 25.97), (3691, 27.3), (3798.6, 28.76), (3906.2, 30.33), (4013.8, 32.03), (4121.4, 33.85),
              (4229, 35.79), (4336.6, 37.85), (4444.1, 40.03), (4551.7, 42.34), (4659.3, 44.77), (4766.9, 47.32),
              (4874.5, 50), (4895.3, 51.04), (4916.1, 52.13), (4937, 53.28), (4957.8, 54.48), (4978.6, 55.74),
              (4999.4, 57.06), (5020.2, 58.46), (5041.1, 59.93), (5061.9, 61.48), (5082.7, 63.12), (5103.5, 64.86),
              (5124.4, 66.71), (5145.2, 68.68), (5166, 70.78), (5186.8, 73.02), (5207.6, 75.42), (5228.5, 78),
              (5249.3, 80.78), (5270.1, 83.78), (5290.9, 87.04), (5311.8, 90.58), (5332.6, 94.45), (5353.4, 98.7),
              (5374.2, 103.38), (5395, 108.58), (5415.9, 114.38), (5436.7, 120.89), (5457.5, 128.26),
              (5478.3, 136.68), (5499.2, 146.41), (5520, 157.76), (5540.8, 171.22), (5561.6, 187.44),
              (5582.4, 207.41), (5603.3, 232.64), (5624.1, 265.64), (5644.9, 310.79), (5665.7, 376.72),
              (5686.6, 483)],
        lips=dict(soft=1.9e-4, swing=7.6e-3, thick=3.8e-3, fwd=1.9e-3, width=13.3e-3, m_hz=0.1307, k_shut=3.0, q_shut=0.5,
                  q=4.4, corner=0.729e-3, h0=0.0004, narrow=0.1729, ratio=0.9887, ease=0.0755,
                  rise=1.15, tongue=0.0, kick=0.0, attack=0.0, band=None, balance=1.4, brassy=1.0, mu_at=58.27),
        # the breath: 0.6 kPa at B flat 1 where the tongue lets the lips go (10 Pa/Hz; on this tube the lips' own threshold is
        # near 0.5 kPa; Matteoli and others' model of the same tuba: 0.4; let go lower, a note's end rings on another
        # resonance), 1.95 kPa at full breath
        player=dict(pM=1450.0, g_thr=0.4176, b_thr=0.06, g_pp=0.6, b_pp=0.36, g_mf=0.9, b_mf=0.65, g_ff=1.35)))
RX = re.compile(r"\s*([\d.]+) Hz \(\s*([-+\d]+|-inf) c\).*bell-ward wave\s+(-?\d+) \.\.\s+(-?\d+) Pa")
def probe(a):
    o = subprocess.run([RT + "target/release/lipprobe", a[0], str(a[1]), str(a[2])], capture_output=True, text=True).stdout; m = RX.match(o)
    return float(m.group(2)) if m and m.group(2) != "-inf" and int(m.group(4)) - int(m.group(3)) > 30 else None
def cents(m, c, breaths=(45, 60, 80)):
    """Cents off per note: the middle one of three middle breaths (a single breath can catch a note wavering)."""
    json.dump(m, open("/tmp/mkbrass2.json", "w")); notes = range(c["low"], c["top"] + 1)
    with Pool(16) as p: r = p.map(probe, [("/tmp/mkbrass2.json", n, b) for n in notes for b in breaths])
    out = []
    for i in range(len(notes)):
        v = sorted(x for x in r[i * len(breaths):(i + 1) * len(breaths)] if x is not None); out.append(v[len(v) // 2] if v else None)
    return out
def build(kind, length=1.0, tune=()):
    c = CFG[kind]; m = json.load(open(RT + c["base"])); old = np.array(m["bore"]["rh"]); mp = c["mouthpiece"]; end = mp[-1][0] / 1000
    m["out_gain"] = c.get("out_gain", m["out_gain"])
    # the lips go to a new note over 2 ms, not at once: with a jump, a slur to another resonance gave a burst of high
    # frequencies 24 dB under the tone; with this 40 or more (owner, 2026-12-18: "unpleasant noise at transition")
    m["jet_ms"] = 2.0
    # the tube after the mouthpiece as it was, stretched by `length`; the mouthpiece itself keeps its size
    if "bore" in c:
        # a tube of its own (mm from the rim, diameter mm), after the mouthpiece; its length times `length`
        pts = mp + c["bore"]; xs = np.array([x if x <= mp[-1][0] else mp[-1][0] + (x - mp[-1][0]) * length for x, _ in pts]) / 1000
        N = int(round(xs[-1] / DX)); fine = np.interp((np.arange(N * 16) + 0.5) * DX / 16, xs, [d / 2000 for _, d in pts]) ** 2
        rh = np.sqrt(fine.reshape(N, 16).mean(axis=1))
    else:
        k0 = int(round(end / DX)); tube = old[k0:]; n_t = int(round(len(tube) * length))
        tube = np.interp((np.arange(n_t) + 0.5) / n_t, (np.arange(len(tube)) + 0.5) / len(tube), tube)
        fine = np.interp((np.arange(k0 * 16) + 0.5) * DX / 16, [x / 1000 for x, _ in mp], [d / 2000 for _, d in mp]) ** 2
        rh = np.concatenate([np.sqrt(fine.reshape(k0, 16).mean(axis=1)), tube]); N = len(rh)
    rp = np.sqrt(np.concatenate([[rh[0] ** 2], (rh[:-1] ** 2 + rh[1:] ** 2) / 2, [rh[-1] ** 2]]))
    m["n_cells"] = N; m["bore"].update(rp=[float(v) for v in rp], rh=[float(v) for v in rh]); m["tune"] = [float(t) for t in tune]
    p = m["params"]; p.update(c["player"]); p["lips"] = dict(p["lips"], **c["lips"]); p["lips"]["ease_at"] = [p["g_thr"] * p["pM"], p["g_ff"] * p["pM"]]
    # the tongue lets the lips go, and stops them, just under the pressure at which they begin to sound: without it a
    # note's end rang on another resonance while the breath fell (owner, 2026-12-18: "cracks")
    p["lips"].update(tongue=c.get("tongue_k", 0.9) * p["g_thr"] * p["pM"], tongue_off=0.9)
    m["note"] = re.sub(r"Lips:.*", "", m.get("note", "")) + "Second model: " + c.get("cup", "") + "the lips of Adachi and Sato 1996 (they swing and stretch); the wave's steepening in full. synth/cone/measured/mkbrass2.py."
    return m
if __name__ == "__main__":
    for kind in sys.argv[1:] or list(CFG):
        c = CFG[kind]; m = build(kind); cs = [x for x in cents(m, c) if x is not None]; length = 2 ** (float(np.median(cs)) / 1200)
        m = build(kind, length); cs = cents(m, c)
        tune = [float(np.clip(x, -150, 150)) if x is not None else 0.0 for x in cs]
        m = build(kind, length, tune); json.dump(m, open(RT + c["out"], "w"), indent=1)
        print(kind, "tube times %.4f; left per note (cents):" % length, " ".join("%+.0f" % t for t in tune))
        print(" after the table:", " ".join("-" if x is None else "%+.0f" % x for x in cents(m, c)))
