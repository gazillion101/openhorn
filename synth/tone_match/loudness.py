"""Make a fitted preset's loudness follow the breath by one rule. The fit matches spectra with the level taken out, so
nothing told it how loud each breath should be: fitted horns came out flat (7 dB over the whole breath), with a dip in
the middle (blowing harder made it quieter), or falling above breath 90 (measured 2026-12-09).
The rule (Ours, to confirm, 2026-12-09): a straight line in dB against breath, RANGE dB from breath 30 to 127, through
the preset's level at breath 87 (which level.py has set). The chain's "lvl_db" (dB added at breath 0, 0.1 ... 1.0)
carries the difference between that line and what the preset does, measured on held notes over the horn's range.
Then the tone follows that loudness: inside a held note a saxophone's brightness (harmonics 4 to 10 against 1 to 3)
rises about 1.1 dB for each dB of level (dry soprano 1.15, tenors 1.20, clear on few recordings; Ours, to confirm,
2026-12-09). The chain's "swell_db" is set so that ours does, on three held notes with the breath swinging 12 % either
way about 87.
The brass show it higher up (harmonics 7 and up against 1 to 3: trumpet 1.1, trombone 1.3 dB per dB, 2026-12-09):
for them slope=1.2 first=7.
Run after level.py.
usage: python loudness.py MODEL.json LOW HIGH PRESET.json ... [range=24] [slope=1.1] [first=4]      (presets are rewritten; OH_SIZE as in match.py)"""
import sys, json, subprocess, tempfile, numpy as np, soundfile as sf
import match as M, compare as C, analyse as A, inside as I
RANGE, REF, PEAK = 24.0, 87 / 127, 0.9
def measure(m, p, notes, W):
    ev = []; t = 0.2; want = []
    for k in range(1, 11):
        for n in notes: ev += [[t, 0x90, n, 100], [t, 0xB0, 2, int(round(12.7 * k))], [t + 0.6, 0xB0, 2, 0], [t + 0.62, 0x80, n, 0]]; want.append((t, k)); t += 0.8
    json.dump(m, open(W + "/m.json", "w")); json.dump(ev, open(W + "/e.json", "w")); json.dump({**p, "echo_mix": 0.0, "rev_mix": 0.0, "swell_db": 0.0}, open(W + "/c.json", "w"))
    subprocess.run([M.RT + "/target/release/replay", W + "/m.json", W + "/e.json", W + "/o.wav", "--chain", W + "/c.json", "--volume", "1.0"] + M.SIZE, check=True, capture_output=True)
    y, fs = sf.read(W + "/o.wav"); y = y.mean(1) if y.ndim > 1 else y; L = np.full(11, np.nan)
    for k in range(1, 11):
        v = [20 * np.log10(np.sqrt((y[int((t + 0.3) * fs):int((t + 0.58) * fs)] ** 2).mean()) + 1e-9) for t, kk in want if kk == k]; L[k] = float(np.median(v))
    return L, float(np.abs(y[int(want[-len(notes)][0] * fs):]).max())
def swell(m, p, notes, W, target, first=4):
    cal = []; t0 = 0.0
    for n in notes:
        cal.append([t0, 0xB0, 2, 87]); cal.append([t0, 0x90, int(n), 100])
        for q in range(240): tt = q * 0.01; tri = 2 * abs(2 * ((tt / 0.8) % 1) - 1) - 1; cal.append([t0 + tt + 0.002, 0xB0, 2, int(round(87 * (1 + 0.12 * tri)))])
        cal.append([t0 + 2.4, 0xB0, 2, 0]); cal.append([t0 + 2.42, 0x80, int(n), 0]); t0 += 2.8
    json.dump(m, open(W + "/m.json", "w")); json.dump(cal, open(W + "/cal.json", "w")); kn = M.known(dict(hop=A.HOP, fs=48000, f0=[0] * int(t0 * 48000 / A.HOP)), cal)
    def ours(s):
        json.dump({**p, "echo_mix": 0.0, "rev_mix": 0.0, "swell_db": s}, open(W + "/c.json", "w"))
        subprocess.run([M.RT + "/target/release/replay", W + "/m.json", W + "/cal.json", W + "/s.wav", "--chain", W + "/c.json", "--volume", "0.5"] + M.SIZE, check=True, capture_output=True)
        y, fs = sf.read(W + "/s.wav"); y = y.mean(1) if y.ndim > 1 else y; Y, df = A.frames(y, fs); f0, lev = A.follow(Y, df, kn[:len(Y)]); k = min(len(Y), len(kn)); return I.slope(Y[:k], df, f0[:k], kn, lev[:k], trim=6, first=first)[0]
    a = ours(0.0); lo, va = 0.0, a          # too much tilt turns the level round (the low harmonics carry it), so the first crossing is taken
    if a >= target: return 0.0, a, a
    for hi in (8.0, 16.0, 24.0, 32.0, 44.0, 60.0):
        v = ours(hi)
        if v >= target: break
        if v < va - 0.2: return lo, a, va      # going the wrong way: stay with the best so far
        lo, va = hi, v
    else: return lo, a, va
    for _ in range(5):
        mid = 0.5 * (lo + hi)
        if ours(mid) < target: lo = mid
        else: hi = mid
    s = round(0.5 * (lo + hi), 1); return s, a, ours(s)
def loudness(model, low, high, presetp, W, rng=RANGE, slope=1.1, first=4):
    m0 = json.load(open(model)); p = json.load(open(presetp)); m = C.as_app(m0, p); notes = list(range(low + 2, high - 1, 3)); p["lvl_db"] = [0.0] * 11
    L, _ = measure(m, p, notes, W); b = np.arange(11) / 10; ok = np.isfinite(L) & (L > -70); ref = float(np.interp(REF, b[ok], L[ok]))
    ok &= L > ref - 30          # a breath at which the notes do not speak has no level to set right: it takes the correction of the lowest that does
    # (without this the dying note was turned up 24 dB as the breath fell through 0.1: owner, 2026-12-09, "when I stop blowing, it spikes volume")
    T = ref + rng / (1 - 30 / 127) * (b - REF)
    c = np.where(ok, np.clip(T - L, -30.0, 18.0), np.nan); c = np.interp(b, b[ok], c[ok])
    for k in range(5, -1, -1): c[k] = min(c[k], c[k + 1] + 8.0)          # and towards soft breath it is never turned up by more than 8 dB a step
    p["lvl_db"] = [round(float(v), 2) for v in c]
    L2, pk = measure(m, p, notes, W); peak = 0.4 if "lips" in m["params"] else PEAK      # brass: the app plays at volume 3, and its limiter made loud brass harsh (owner, 2026-12-09: "overloads")
    if pk > peak: p["gain"] = p.get("gain", 1.0) * peak / pk
    mid = (low + high) // 2; p["swell_hz"] = round((first - 0.5) * 440 * 2 ** ((mid - 69) / 12))      # the tilt turns just under the first of the upper harmonics of the middle note
    sw = swell(m, p, [low + 8, mid, high - 8], W, slope, first) if slope > 0 else (0.0, float("nan"), float("nan")); p["swell_db"] = sw[0]      # slope=0: the tone does not follow loudness (a ney's does not in our recordings)
    json.dump(p, open(presetp, "w"), indent=1); return L, L2, pk, sw
if __name__ == "__main__":
    o = dict(a.split("=") for a in sys.argv[4:] if "=" in a)
    with tempfile.TemporaryDirectory() as W:
        for pp in [a for a in sys.argv[4:] if "=" not in a]:
            L, L2, pk, sw = loudness(sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), pp, W, float(o.get("range", RANGE)), float(o.get("slope", 1.1)), int(o.get("first", 4)))
            print("%-24s breath 13..127 was " % pp.split("/")[-1] + " ".join("%4.0f" % v for v in L[1:]) + "\n%-24s              now " % "" + " ".join("%4.0f" % v for v in L2[1:]) + "   peak at full breath %.2f" % pk + ("  (gain lowered if over %.1f)" % (0.4 if "trumpet" in sys.argv[1] or "horn" in sys.argv[1] or "trombone" in sys.argv[1] or "tuba" in sys.argv[1] else PEAK)) + "\n%-24s brightness per dB of level: was %+.2f, with swell_db %.1f %+.2f" % ("", sw[1], sw[0], sw[2]), flush=True)
