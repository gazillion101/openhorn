"""Third stage: the breath noise. optimise.py and fit_fx.py compare levels on the line's harmonics only, so they cannot
hear noise, and fit_fx.py's cost of use drove it to nothing. Here the floor between the harmonics (1 to 5 kHz, against
the harmonics beside it) is read in the recording and in our render, and the preset's noise is set to match.
A recording with a band behind the horn has a floor that is not all breath: give cap= (the most noise allowed).
usage: python fit_noise.py RECORDING REC.json MODEL.json BEST.json WORKDIR PRESET.json [secs=22] [cap=0.1]   (PRESET is rewritten)"""
import sys, json, subprocess, numpy as np, soundfile as sf
from concurrent.futures import ThreadPoolExecutor
import analyse as A, match as M, optimise as O
TRY = [0.0, 0.005, 0.01, 0.02, 0.04, 0.07, 0.1]
def floor(X, df, f0):
    """-> dB of the spectrum midway between harmonics under the harmonics themselves, median over the frames with a note."""
    out = []
    for x, f in zip(X, f0):
        if f < 120: continue
        k = np.arange(int(np.ceil(1000 / f)), int(5000 / f)); h = np.rint(k * f / df).astype(int); m = np.rint((k + 0.5) * f / df).astype(int)
        if len(k) >= 3: out.append(20 * np.log10(np.median(x[m]) + 1e-12) - 20 * np.log10(np.mean(x[h]) + 1e-12))
    return float(np.median(out)) if len(out) >= 20 else None
if __name__ == "__main__":
    recording, recp, model, bestp, W, presetp = sys.argv[1:7]; o = dict(a.split("=") for a in sys.argv[7:]); cap = float(o.get("cap", 0.1))
    rec = json.load(open(recp)); J = O.Job(recording, rec, model, W, float(o.get("secs", 22)), int(o.get("low", 49)), int(o.get("high", 80))); base = json.load(open(presetp)); J.voicing = base.get("model", {}).get("note_voicing")
    m, b = J.build(np.array(json.load(open(bestp))["x"])); ev = J.events(b); json.dump(m, open(W + "/nz_model.json", "w")); json.dump(ev, open(W + "/nz_ev.json", "w")); known = M.known(J.sub, ev)
    x, fs = sf.read(recording); x = x.mean(1) if x.ndim > 1 else x; X, df = A.frames(x, fs); i0 = int(round(J.t0 / J.dt)); want = floor(X[i0:i0 + J.n], df, J.rec_f0)
    def run(a):
        i, nz = a; cp, wp = f"{W}/nz{i}.json", f"{W}/nz{i}.wav"; json.dump({**base, "enabled": True, "noise": nz, "echo_mix": 0.0, "rev_mix": 0.0}, open(cp, "w"))
        subprocess.run([M.RT + "/target/release/replay", W + "/nz_model.json", W + "/nz_ev.json", wp, "--chain", cp, "--volume", "0.5"] + M.SIZE, check=True, capture_output=True, timeout=180)
        y, fs = sf.read(wp); Y, df = A.frames(y, fs); f0, lev = A.follow(Y, df, known[:len(Y)]); return floor(Y, df, f0)
    with ThreadPoolExecutor(7) as ex: got = list(ex.map(run, enumerate(TRY)))
    print("recording: floor between the harmonics", None if want is None else round(want, 1), "dB under them; ours by noise amount:", {t: None if g is None else round(g, 1) for t, g in zip(TRY, got)})
    if want is None or any(g is None for g in got): sys.exit("no measurement; preset left as it is")
    g = np.maximum.accumulate(np.array(got)); nz = float(np.interp(want, g, TRY)) if want > g[0] else 0.0; fit = nz; nz = min(nz, cap)
    print(f"noise: was {base.get('noise', 0):.4f}, matches at {fit:.4f}" + (f", capped at {cap}" if fit > cap else "") + f" -> {nz:.4f}"); base["noise"] = nz; json.dump(base, open(presetp, "w"), indent=1)
