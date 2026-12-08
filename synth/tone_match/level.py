"""Give a fitted preset a loudness and the player's breath range. The fit compares spectra with the level taken out, so
its presets came out anywhere within 25 dB of one another (owner, 2026-12-07: "too quiet ... all the quiet ones
misbehave when overblown"). Here "breath_gain" is set to 1.45 (played breath 60 becomes the fit's 87) and "gain" so that
the horn's notes at that breath are at TARGET dB rms, or lower where the loudest breath would pass PEAK.
usage: python level.py MODEL.json LOW HIGH PRESET.json ...      (presets are rewritten; OH_SIZE as in match.py)"""
import sys, json, subprocess, tempfile, numpy as np, soundfile as sf
import match as M, compare as C
TARGET, PEAK, BG = -20.0, 0.9, 1.45
def level(model, low, high, presetp, W):
    m0 = json.load(open(model)); p = json.load(open(presetp)); m = C.as_app(m0, p); notes = list(range(low + 2, high - 1, 3)); ev = []; t = 0.2; want = []
    for c in (87, 127):
        for n in notes: ev += [[t, 0x90, n, 100], [t, 0xB0, 2, c], [t + 0.6, 0xB0, 2, 0], [t + 0.62, 0x80, n, 0]]; want.append((t, c)); t += 0.8
    json.dump(m, open(W + "/m.json", "w")); json.dump(ev, open(W + "/e.json", "w")); json.dump({**p, "echo_mix": 0.0, "rev_mix": 0.0}, open(W + "/c.json", "w"))
    subprocess.run([M.RT + "/target/release/replay", W + "/m.json", W + "/e.json", W + "/o.wav", "--chain", W + "/c.json", "--volume", "1.0"] + M.SIZE, check=True, capture_output=True)
    y, fs = sf.read(W + "/o.wav"); y = y.mean(1) if y.ndim > 1 else y
    rms = 20 * np.log10(np.mean([np.sqrt((y[int((t + 0.3) * fs):int((t + 0.58) * fs)] ** 2).mean()) for t, c in want if c == 87]) + 1e-9); pk = float(np.abs(y).max())
    g = min(10 ** ((TARGET - rms) / 20), PEAK / pk); was = p.get("gain", 1.0); p["gain"] = was * g; p["breath_gain"] = BG; json.dump(p, open(presetp, "w"), indent=1)
    return rms, pk, was, p["gain"], rms + 20 * np.log10(g)
if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as W:
        for pp in sys.argv[4:]:
            r = level(sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), pp, W); print("%-28s at breath 87: %5.1f dB, peak %.2f; gain %.2f -> %.2f; now %5.1f dB" % ((pp.split("/")[-1],) + r), flush=True)
