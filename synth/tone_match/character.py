"""How a wind line is played and how its tone behaves, in numbers: what the long-term envelope (analyse.py) cannot see.
Written after an instrument maker heard our tenor as a beginner's playing: the reed too soft, a rattle in the sound,
too little air (2026-12-27). For each recording or render given, the line is found
(analyse.py's tracker), cut into notes, and each note is read:

 starts     attack: ms for the line's harmonics to rise from 20 dB under the note's level to 3 dB under it (only notes
            that start from under that; the rest are counted as joined to the note before)
            bright late: ms by which the harmonics above 1.5 kHz arrive after those under 1 kHz
            start noise: dB by which the sound between the harmonics, against the harmonics, exceeds the held note's
            start pitch: cents from the note's own pitch in its first frame (a scoop is negative)
 ends       release: ms from 3 dB under to 20 dB under
 tone       centre: the centre of gravity of the harmonics, Hz; above 3 kHz: their share there, dB; odd over even:
            harmonics 3, 5, 7 against 2, 4, 6, dB; brighter when louder: octaves of the centre, counted in harmonics of the note, per 10 dB of level
 air        between the harmonics against the harmonics, dB, at 1 to 4 kHz and at 4 to 10 kHz
 rattle     level beating at 20 to 60 Hz and at 60 to 150 Hz, as a part of the level (a growl, a reed that chatters);
            octave below: sound at half the note's pitch and odd multiples of it against harmonics 1 to 3, dB;
            pitch flutter: cents the pitch moves from one frame (21 ms) to the next
 spectrum   the share of all the sound in each octave from 250 Hz to 8 kHz, dB, frame by frame while the line sounds:
            the median with the 10th to 90th percentile. Not the harmonics alone: the air is in it. A horn that is
            dull until blown hard and one that is open at every dynamic can have the same median; the 10th
            percentile tells them apart (owner, 2026-12-27, of a fit that the rows above called close: "playing
            from a barrel. No highs at all, until it breaks")
 phrasing   vibrato: rate, Hz, and depth, cents each way, in notes of half a second or more (0: none found);
            note length, s; dynamics: dB between the soft and the loud notes (10th to 90th percentile)

Each is the median over the notes with the 20th to 80th percentile. With several files the first is the reference:
a row is marked where another file's median lies outside the reference's 20th to 80th percentile.
Limits: a recording with a band has the band in "air", "start noise" and the beating; attack times under some 15 ms
are the window's (1024 samples), not the player's; notes under 190 Hz have no reading between their harmonics at the
start. Ours, to confirm: every measure here and its bounds. Not a judgement of how it sounds.

usage: python character.py FILE [FILE ...] [lo=95] [hi=900] [json=OUT.json]"""
import sys, json, numpy as np, soundfile as sf
import analyse as A
NF = 1024; HF = 128
def refine(P, df, f):
    """The pitch from the peaks of harmonics 1 to 6, each set between the bins by a parabola through its log level."""
    num = den = 0.0
    for k in range(1, 7):
        b = int(round(k * f / df))
        if b < 2 or b > len(P) - 3: break
        b += int(np.argmax(P[b - 1:b + 2])) - 1; l = np.log(P[b - 1:b + 2] + 1e-30); d = l[0] - 2 * l[1] + l[2]
        if d >= 0: continue
        num += P[b] * (b + 0.5 * (l[0] - l[2]) / d) * df / k; den += P[b]
    return num / den if den > 0 else f
def notes_of(f0):
    """-> [(first frame, one past the last, pitch)]: runs of the line within 0.7 of a semitone, 6 frames or longer."""
    out = []; i = 0; n = len(f0)
    while i < n:
        if f0[i] <= 0: i += 1; continue
        j = i + 1
        while j < n and f0[j] > 0 and abs(12 * np.log2(f0[j] / np.median(f0[i:j]))) < 0.7: j += 1
        if j - i >= 6: out.append((i, j, float(np.median(f0[i:j]))))
        i = j
    return out
def read(path, lo=95.0, hi=900.0):
    x, fs = sf.read(path); x = x.mean(1) if x.ndim > 1 else x
    X, df = A.frames(x, fs); f0, lev = A.track(X, df, lo, hi); P = X ** 2; fr = np.arange(X.shape[1]) * df
    w = np.hanning(NF); nf = 1 + (len(x) - NF) // HF; dff = fs / NF; ms = 1000 * HF / fs
    Y = np.abs(np.fft.rfft(np.stack([x[i * HF:i * HF + NF] * w for i in range(nf)]), axis=1)) ** 2
    rows = []; joined = 0; notes = notes_of(f0)
    for a, b, f in notes:
        r = {}
        # --- the held note, frame by frame (4096 samples)
        cen = []; hi3 = []; oe = []; air1 = []; air2 = []; sub = []; lv = []; pit = []
        for i in range(a, b):
            fi = refine(P[i], df, f0[i]); pit.append(fi); ks = np.arange(1, int(10000 / fi) + 1); bb = np.round(ks * fi / df).astype(int); bb = bb[bb < P.shape[1] - 1]; ks = ks[:len(bb)]
            p = P[i, bb - 1] + P[i, bb] + P[i, bb + 1]; tot = p.sum() + 1e-30
            cen.append((ks * fi * p).sum() / tot); hi3.append(10 * np.log10(p[ks * fi > 3000].sum() / tot + 1e-9)); lv.append(10 * np.log10(tot))
            if len(p) >= 7: oe.append(10 * np.log10((p[2] + p[4] + p[6]) / (p[1] + p[3] + p[5] + 1e-30)))
            near = np.abs(((fr + 0.5 * fi) % fi) - 0.5 * fi) < 0.08 * fi + 25
            for lo_, hi_, acc in ((1000, 4000, air1), (4000, 10000, air2)):
                m = (fr > lo_) & (fr < hi_); hh = P[i, m & near].sum()
                if hh > 0: acc.append(10 * np.log10(P[i, m & ~near].sum() / hh + 1e-9))
            sb = np.round(np.array([0.5, 1.5, 2.5]) * fi / df).astype(int)
            if sb[0] >= 2: sub.append(10 * np.log10((P[i, sb - 1] + P[i, sb] + P[i, sb + 1]).sum() / (p[:3].sum() + 1e-30) + 1e-9))
        mid = slice(1, -1) if b - a > 4 else slice(None)
        for k, v in (("centre", cen), ("above 3 kHz", hi3), ("odd over even", oe), ("air 1-4 kHz", air1), ("air 4-10 kHz", air2), ("octave below", sub)):
            if len(v[mid] if len(v) == b - a else v): r[k] = float(np.median(v[mid] if len(v) == b - a else v))
        r["level"] = float(np.median(lv[mid])); r["pitch"] = f; c = 1200 * np.log2(np.array(pit) / np.median(pit)); r["start pitch"] = float(c[0]); r["length"] = (b - a) * A.HOP / fs
        if b - a > 4: r["pitch flutter"] = float(np.median(np.abs(np.diff(c[mid]))))
        if (b - a) * A.HOP / fs >= 0.5:
            s = c[1:-1] - np.polyval(np.polyfit(np.arange(len(c) - 2), c[1:-1], 1), np.arange(len(c) - 2)); S = np.abs(np.fft.rfft(s * np.hanning(len(s)), 256)) / (len(s) / 4); q = np.fft.rfftfreq(256, A.HOP / fs)
            m = (q >= 4) & (q <= 8); k = int(np.argmax(S * m)); found = S[k] > 3 * np.median(S[q > 1]) and S[k] > 4 and S[k] >= S[k - 1] and S[k] >= S[k + 1]
            r["vibrato rate"] = float(q[k]) if found else 0.0; r["vibrato depth"] = float(S[k]) if found else 0.0
        # --- its start and end, 128 samples apart
        ks = np.arange(1, int(8000 / f) + 1); kb = np.round(ks * f / dff).astype(int); kb = kb[kb < Y.shape[1] - 1]; ks = ks[:len(kb)]
        t0 = max(0, int((a * A.HOP + A.N / 2 - NF / 2) / HF)); t1 = min(nf, int((b * A.HOP + A.N / 2 - NF / 2) / HF)); pad = int(0.2 * fs / HF)
        if t1 - t0 < 8: rows.append(r); continue
        ta, tb = max(0, t0 - pad), min(nf, t1 + pad); band = Y[ta:tb][:, kb - 1] + Y[ta:tb][:, kb] + Y[ta:tb][:, kb + 1]; h = band.sum(1)
        L = np.median(h[t0 - ta:t1 - ta]); up = np.nonzero(h >= L * 0.5)[0]
        if len(up):
            t3 = int(up[0]); under = np.nonzero(h[:t3] < L * 0.01)[0]
            if len(under) and t3 - under[-1] < pad:
                t20 = int(under[-1]); r["attack"] = (t3 - t20) * ms
                lo_h = band[:, ks * f < 1000].sum(1); hi_h = band[:, ks * f > 1500].sum(1)
                if hi_h[t0 - ta:t1 - ta].mean() > 0 and lo_h[t0 - ta:t1 - ta].mean() > 0:
                    c1 = np.nonzero(lo_h[t20:] >= 0.25 * np.median(lo_h[t0 - ta:t1 - ta]))[0]; c2 = np.nonzero(hi_h[t20:] >= 0.25 * np.median(hi_h[t0 - ta:t1 - ta]))[0]
                    if len(c1) and len(c2): r["bright late"] = float(c2[0] - c1[0]) * ms
                if f / dff >= 4:
                    gb = np.round((ks - 0.5) * f / dff).astype(int); gb = gb[gb < Y.shape[1]]; g = Y[ta:tb][:, gb].sum(1); e = slice(t20, t3 + int(0.02 * fs / HF) + 1); sus = slice(t0 - ta + 4, t1 - ta - 4)
                    if sus.stop > sus.start: r["start noise"] = float(10 * np.log10(g[e].sum() / (h[e].sum() + 1e-30) + 1e-9) - 10 * np.log10(g[sus].sum() / (h[sus].sum() + 1e-30) + 1e-9))
            else: joined += 1
            dn = np.nonzero(h >= L * 0.5)[0]; t3e = int(dn[-1]); under = np.nonzero(h[t3e:] < L * 0.01)[0]
            if len(under) and under[0] < pad: r["release"] = float(under[0]) * ms
        e = np.sqrt(h[t0 - ta + 4:t1 - ta - 4])
        if len(e) >= 64:
            S = np.abs(np.fft.rfft((e - e.mean()) * np.hanning(len(e)))) / (len(e) / 4); q = np.fft.rfftfreq(len(e), HF / fs)
            for lo_, hi_, k in ((20, 60, "beating 20-60 Hz"), (60, 150, "beating 60-150 Hz")): r[k] = float(np.sqrt((S[(q >= lo_) & (q < hi_)] ** 2).sum()) / (e.mean() + 1e-30))
        rows.append(r)
    out = {}
    for k in ROWS:
        v = np.array([r[k] for r in rows if k in r])
        if k == "vibrato rate": v = v[v > 0]
        if len(v) >= 3: out[k] = [float(np.median(v)), float(np.percentile(v, 20)), float(np.percentile(v, 80)), int(len(v))]
    lv = np.array([r["level"] for r in rows]); cn = np.array([np.log2(r["centre"] / r["pitch"]) for r in rows])       # as a harmonic number: a high note is not a bright one
    if len(rows) >= 8:
        out["dynamics"] = [float(np.percentile(lv, 90) - np.percentile(lv, 10))] * 3 + [len(rows)]
        if lv.std() > 0.5: out["brighter when louder"] = [float(10 * np.polyfit(lv, cn, 1)[0])] * 3 + [len(rows)]
    S = P[f0 > 0]; tot = S.sum(1) + 1e-30
    for c in OCT:
        v = 10 * np.log10(S[:, (fr >= c / 2 ** 0.5) & (fr < c * 2 ** 0.5)].sum(1) / tot + 1e-12)
        if len(v) >= 8: out[f"share at {c} Hz"] = [float(np.median(v)), float(np.percentile(v, 10)), float(np.percentile(v, 90)), int(len(v))]
    started = sum(1 for r in rows if "attack" in r)
    if started + joined: out["joined"] = [joined / (started + joined)] * 3 + [started + joined]
    return dict(seconds=len(x) / fs, notes=len(rows), sounding=float((f0 > 0).mean()), rows=out)
ROWS = ["attack", "bright late", "start noise", "start pitch", "release", "centre", "above 3 kHz", "odd over even", "air 1-4 kHz", "air 4-10 kHz", "beating 20-60 Hz", "beating 60-150 Hz", "octave below", "pitch flutter", "vibrato rate", "vibrato depth", "length", "level"]
OCT = [250, 500, 1000, 2000, 4000, 8000]
SHOW = [("starts", "attack", "ms", 0), ("", "bright late", "ms", 0), ("", "start noise", "dB", 0), ("", "start pitch", "cents", 0), ("", "joined", "part", 2), ("ends", "release", "ms", 0),
        ("tone", "centre", "Hz", 0), ("", "above 3 kHz", "dB", 0), ("", "odd over even", "dB", 0), ("", "brighter when louder", "oct/10 dB", 2),
        ("air", "air 1-4 kHz", "dB", 0), ("", "air 4-10 kHz", "dB", 0),
        ("rattle", "beating 20-60 Hz", "part", 2), ("", "beating 60-150 Hz", "part", 2), ("", "octave below", "dB", 0), ("", "pitch flutter", "cents", 1),
        ("spectrum", "share at 250 Hz", "dB", 0), ("", "share at 500 Hz", "dB", 0), ("", "share at 1000 Hz", "dB", 0), ("", "share at 2000 Hz", "dB", 0), ("", "share at 4000 Hz", "dB", 0), ("", "share at 8000 Hz", "dB", 0),
        ("phrasing", "vibrato rate", "Hz", 1), ("", "vibrato depth", "cents", 0), ("", "length", "s", 2), ("", "dynamics", "dB", 0)]
if __name__ == "__main__":
    o = dict(a.split("=", 1) for a in sys.argv[1:] if "=" in a and a.split("=")[0] in ("lo", "hi", "json")); files = [a for a in sys.argv[1:] if not ("=" in a and a.split("=")[0] in ("lo", "hi", "json"))]
    res = [read(p, float(o.get("lo", 95)), float(o.get("hi", 900))) for p in files]
    if "json" in o: json.dump(dict(zip(files, res)), open(o["json"], "w"), indent=1)
    names = [p.split("/")[-1][:24] for p in files]; W = 26
    print(" " * 34 + "".join(f"{n:<{W}}" for n in names))
    print(" " * 34 + "".join("{:<{}}".format("{:.0f} s, {} notes, {:.0%}".format(r["seconds"], r["notes"], r["sounding"]), W) for r in res))
    for group, k, unit, d in SHOW:
        cells = []
        for j, r in enumerate(res):
            v = r["rows"].get(k)
            if v is None: cells.append(f"{'.':<{W}}"); continue
            s = f"{v[0]:.{d}f}" if v[1] == v[2] else f"{v[0]:.{d}f} [{v[1]:.{d}f}..{v[2]:.{d}f}]"
            ref = res[0]["rows"].get(k); far = j > 0 and ref is not None and ref[1] != ref[2] and not (ref[1] <= v[0] <= ref[2])
            cells.append(f"{s + (' *' if far else ''):<{W}}")
        print(f"{group:<9}{k + ', ' + unit:<25}" + "".join(cells))
