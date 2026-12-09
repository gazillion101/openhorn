"""Last tone stage: inside a held note a reed instrument gets brighter as it gets louder (about 1.1 dB of brightness,
harmonics 4 to 10 against 1 to 3, per dB of level on the saxophone recordings where it shows clearly, 2026-12-09). The chain's swell_db (a high shelf moved by the breath against its own
average over the last 3 s of playing) is set so that our render's brightness follows its own level inside notes as the recording's follows its own.
Where the recording does not show it clearly (r under 0.4, or under 150 frames of held notes) the figure given as
default= is aimed at; without one the preset is left alone.
usage: python fit_swell.py RECORDING REC.json MODEL.json BEST.json WORKDIR PRESET.json [secs=22] [low=49] [high=80] [default=1.0]"""
import sys, json, subprocess, numpy as np, soundfile as sf
import analyse as A, match as M, optimise as O, inside as I, compare as C
if __name__ == "__main__":
    recording, recp, model, bestp, W, presetp = sys.argv[1:7]; o = dict(a.split("=") for a in sys.argv[7:]); secs = float(o.get("secs", 22))
    rec = json.load(open(recp)); J = O.Job(recording, rec, model, W, secs, int(o.get("low", 49)), int(o.get("high", 80))); p = json.load(open(presetp)); _, b = J.build(np.array(json.load(open(bestp))["x"])); ev = J.events(b)
    json.dump(C.as_app(json.load(open(model)), p), open(W + "/sw_m.json", "w")); json.dump(ev, open(W + "/sw_ev.json", "w")); known = M.known(J.sub, ev)
    x, fs = sf.read(recording); x = x.mean(1) if x.ndim > 1 else x; Xr, df = A.frames(x, fs); rf0, rl = np.array(rec["f0"]), np.array(rec["level"]); k = min(len(Xr), len(rf0)); rf0, rl = rf0[:k], rl[:k]      # the recording: all of it, each note as tracked
    r = I.slope(Xr[:k], df, rf0, np.where(rf0 > 0, np.round(69 + 12 * np.log2(np.where(rf0 > 0, rf0, 440.0) / 440)), 0), rl); k = J.n
    clear = r[2] >= 150 and r[1] >= 0.4; target = r[0] if clear else float(o["default"]) if "default" in o else None
    print(f"recording: {r[0]:+.2f} dB of brightness per dB of level inside held notes (r {r[1]:+.2f}, {r[2]} frames): " + ("clear" if clear else "not clear") + (f"; aiming at {target:.2f}" if target is not None else "; left alone"))
    if target is None: sys.exit(0)
    target = float(np.clip(target, 0.0, 1.5))
    # our side is measured on a clean test, not on the line (there our level moves for other reasons than the breath, and the
    # slope comes out too flat): the three notes the line plays most, each held 2.4 s while the breath swings 12 % either way
    cc = [e[3] for e in ev if e[1] == 0xB0 and e[3] > 0]; b0 = float(np.median(cc)); played = [e[2] for e in ev if e[1] == 0x90]; notes = sorted(set(played), key=lambda n: -played.count(n))[:3]; cal = []; t0 = 0.0
    for n in notes:
        cal.append([t0, 0xB0, 2, int(b0)]); cal.append([t0, 0x90, int(n), 100])
        for q in range(240): tt = q * 0.01; tri = 2 * abs(2 * ((tt / 0.8) % 1) - 1) - 1; cal.append([t0 + tt + 0.002, 0xB0, 2, int(np.clip(round(b0 * (1 + 0.12 * tri)), 1, 127))])
        cal.append([t0 + 2.4, 0xB0, 2, 0]); cal.append([t0 + 2.42, 0x80, int(n), 0]); t0 += 2.8
    json.dump(cal, open(W + "/sw_cal.json", "w")); kn = M.known(dict(hop=A.HOP, fs=fs, f0=[0] * int(t0 * fs / A.HOP)), cal)
    def ours(s):
        json.dump({**p, "enabled": True, "echo_mix": 0.0, "rev_mix": 0.0, "swell_db": s}, open(W + "/sw_c.json", "w"))
        subprocess.run([M.RT + "/target/release/replay", W + "/sw_m.json", W + "/sw_cal.json", W + "/sw.wav", "--chain", W + "/sw_c.json", "--volume", "0.5"] + M.SIZE, check=True, capture_output=True)
        y, _ = sf.read(W + "/sw.wav"); Y, _ = A.frames(y, fs); f0, lev = A.follow(Y, df, kn[:len(Y)]); kk = min(len(Y), len(kn)); return I.slope(Y[:kk], df, f0[:kk], kn, lev[:kk], trim=6)[0]
    lo, hi = 0.0, 150.0; a = ours(lo); print(f"ours without: {a:+.2f}")
    if a >= target: best = 0.0
    else:
        c = ours(hi)
        if c <= target: best = hi
        else:
            for _ in range(7):
                mid = 0.5 * (lo + hi); v = ours(mid)
                if v < target: lo = mid
                else: hi = mid
            best = 0.5 * (lo + hi)
    v = ours(best); p["swell_db"] = round(best, 1); p["swell_hz"] = p.get("swell_hz", 1500.0); json.dump(p, open(presetp, "w"), indent=1); print(f"swell_db {best:.1f}: ours {v:+.2f} dB per dB (aimed at {target:.2f})")
