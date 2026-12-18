"""The brass, second models: a measured mouthpiece cup's size, the lips of Adachi and Sato 1996, a player who follows
measured blowing pressures, and the wave's steepening at full strength. Sources and what is ours: brass/README.md.
  trumpet: rt/trumpet_v2.json (the tube of rt/trumpet_v1.json from the mouthpiece's end on)
The tube keeps mkbrass.py's table; only the mouthpiece is drawn again here. The tube's length is then set so that the
notes stand in tune on average (the tuning slide), and the tuning table is what is left per note at a middle breath.
Run from this directory after `cargo build --release` in rt/: python mkbrass2.py [trumpet ...]"""
import sys, json, math, re, subprocess, numpy as np
from multiprocessing import Pool
RT = "../../../rt/"; DX = 343.0 / 96000 / 0.9
CFG = dict(
    trumpet=dict(
        base="trumpet_v1.json", out="trumpet_v2.json", low=52, top=86, cup="the cup 1.44 cc; ",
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
        lips=dict(swing=4.8196e-3, thick=2.1911e-3, fwd=1.9412e-3, width=7.0e-3, m_hz=0.048, k_shut=1.8289, q_shut=0.74, soft=1.0e-4,
                  q=6.9916, corner=0.55826e-3, h0=0.07e-3, narrow=0.5496, ratio=0.96, ease=0.036856,
                  # the blowing pressure rises with the note as its frequency to the power 1.2: players' threshold
                  # pressures rise in step with the frequency, 4 to 8 Pa/Hz (Fletcher and Tarnopolsky 1999); this
                  # model's own thresholds are 4.5 to 5 Pa/Hz up to F5 and rise faster above
                  rise=1.2, tongue=0.0, kick=0.0, attack=0.0, band=None, balance=0.9, brassy=1.0, mu_at=233.08),
        # the breath: 1.18 kPa at B flat 3 where it begins to sound, 4 kPa at full breath
        player=dict(pM=2946.0, g_thr=0.40, b_thr=0.06, g_pp=0.6, b_pp=0.36, g_mf=0.9, b_mf=0.65, g_ff=1.35)),
    trombone=dict(
        base="trombone_v1.json", out="trombone_v2.json", out_gain=1.7, low=40, top=74, cup="the cup 6.1 cc; ",
        # the mouthpiece: rim 25.72, throat 6.63 (Bach's "G"), as the first model's. Ours: the cup, a bowl 19 mm deep
        # holding 6.1 cc, and the backbore. The first model's cup held 8.3 cc and the tube's resonances fell away
        # above 520 Hz (at 583 and 638 Hz 15 and 13 MPa s/m3); with this one they hold to 700 Hz (22 and 20), and D5
        # keeps its own resonance at full breath
        mouthpiece=[(0, 25.72), (5, 24.5), (12, 19.0), (17, 10.0), (19, 6.63), (23, 6.63), (85, 11.5), (100, 12.7)],
        # the lips: the trumpet's, every length times 1.5 (the rim is 1.53 times as wide). Ours, found by the same
        # search as the trumpet's: the mass, the quality factor when open, the corners, the rest opening and how it
        # narrows going up, the lips' frequency against the note and its easing with breath. The opening comes to 1.4
        # to 2.7 mm from a middle to a full breath (Copley and Strong 1996, on a trombone: 1.7 to 4.5 mm)
        lips=dict(soft=0.0001202, swing=0.0077141, thick=0.0021185, fwd=0.0013984, width=0.010451, m_hz=0.054817, k_shut=2.367, q_shut=0.55741,
                  q=4.3983, corner=0.00049286, h0=0.00024193, narrow=0.30235, ratio=0.9916, ease=0.030283,
                  rise=1.103, tongue=0.0, kick=0.0, attack=0.0, band=None, balance=1.2, brassy=1.0, mu_at=116.54),
        # the breath: 0.62 kPa at B flat 2 where it begins to sound (5.3 Pa/Hz), 1.8 kPa at full breath: the lips then open
        # 4.6 mm, as Copley and Strong measured at most (4.5); blown harder, F sharp 3 to B flat 3 leap to the resonance above
        player=dict(pM=1661.0, g_thr=0.3747, b_thr=0.06, g_pp=0.6, b_pp=0.36, g_mf=0.85, b_mf=0.65, g_ff=1.1)),
    horn=dict(
        base="horn_v1.json", out="horn_v2.json", out_gain=5.1, low=35, top=77,
        # the tube and the mouthpiece are the first model's (provisional, ours: no measured bore of a modern horn is published)
        mouthpiece=[(0, 17.5), (20, 11.0), (27, 4.5), (31, 4.5), (65, 7.6)],
        # the lips: the trumpet's dimensions (the rim is as wide). Ours, by the same search: the mass, the quality
        # factor when open, the corners, the rest opening, the lips' frequency against the note. The pressure rises
        # with the note's frequency to the power 1.3: with 1.1, the notes above A4 need a third of the breath to speak; with more, F5 falls to the resonance below at full breath
        lips=dict(soft=0.0001216, swing=4.0e-3, thick=0.0012681, fwd=1.0e-3, width=0.0065025, m_hz=0.075, k_shut=3.0, q_shut=0.5,
                  q=6.941, corner=0.7275e-3, h0=0.1338e-3, narrow=0.3148, ratio=0.9916, ease=0.0005,
                  rise=1.3, tongue=0.0, kick=0.0, attack=0.0, band=None, balance=1.6, brassy=1.0, mu_at=87.31),
        # the breath: 0.63 kPa at F2 where it begins to sound (7.2 Pa/Hz), 1.9 kPa at full breath. The lips are twice as
        # heavy as the trumpet's (m_hz 0.075): with lighter ones a slur down across a resonance stayed on the upper one
        player=dict(pM=1700.0, g_thr=0.3701, b_thr=0.06, g_pp=0.6, b_pp=0.36, g_mf=0.9, b_mf=0.65, g_ff=1.1)),
    tuba=dict(
        base="tuba_v1.json", out="tuba_v2.json", low=28, top=58,
        # the tube and the mouthpiece are the first model's (provisional, ours: no measured bore of a tuba is published)
        mouthpiece=[(0, 32.0), (22, 26.0), (30, 8.84), (35, 8.84), (95, 13.0)],
        # the lips: the trumpet's, every length times 1.9 (the rim is 1.9 times as wide). Ours, by the same search:
        # the mass, the quality factor when open, the corners, the rest opening, the lips' frequency and its easing.
        lips=dict(soft=1.9e-4, swing=7.6e-3, thick=3.8e-3, fwd=1.9e-3, width=13.3e-3, m_hz=0.1307, k_shut=3.0, q_shut=0.5,
                  q=4.4, corner=0.729e-3, h0=0.0004, narrow=0.1729, ratio=0.9887, ease=0.0755,
                  rise=1.15, tongue=0.0, kick=0.0, attack=0.0, band=None, balance=1.4, brassy=1.0, mu_at=58.27),
        # the breath: 0.63 kPa at B flat 1 where it begins to sound, 2 kPa at full breath. That threshold is 10.8
        # Pa/Hz, above what players measure (4 to 8, Fletcher and Tarnopolsky 1999): this tube's resonances are weak
        # (23 MPa s/m3 and falling from 200 Hz), and with less pressure nothing sounds under a third of the breath
        player=dict(pM=1500.0, g_thr=0.4176, b_thr=0.06, g_pp=0.6, b_pp=0.36, g_mf=0.9, b_mf=0.65, g_ff=1.35)))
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
    k0 = int(round(end / DX)); tube = old[k0:]; n_t = int(round(len(tube) * length))
    tube = np.interp((np.arange(n_t) + 0.5) / n_t, (np.arange(len(tube)) + 0.5) / len(tube), tube)
    fine = np.interp((np.arange(k0 * 16) + 0.5) * DX / 16, [x / 1000 for x, _ in mp], [d / 2000 for _, d in mp]) ** 2
    rh = np.concatenate([np.sqrt(fine.reshape(k0, 16).mean(axis=1)), tube]); N = len(rh)
    rp = np.sqrt(np.concatenate([[rh[0] ** 2], (rh[:-1] ** 2 + rh[1:] ** 2) / 2, [rh[-1] ** 2]]))
    m["n_cells"] = N; m["bore"].update(rp=[float(v) for v in rp], rh=[float(v) for v in rh]); m["tune"] = [float(t) for t in tune]
    p = m["params"]; p.update(c["player"]); p["lips"] = dict(p["lips"], **c["lips"]); p["lips"]["ease_at"] = [p["g_thr"] * p["pM"], p["g_ff"] * p["pM"]]
    # the tongue lets the lips go, and stops them, just under the pressure at which they begin to sound: without it a
    # note's end rang on another resonance while the breath fell (owner, 2026-12-18: "cracks")
    p["lips"].update(tongue=0.9 * p["g_thr"] * p["pM"], tongue_off=0.9)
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
