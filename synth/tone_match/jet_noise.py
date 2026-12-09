"""Breath noise of a flute-like horn (kaval, ney, fujara, recorder), set from a recording: the jet's own turbulence
(params.jet.noise, which the tube colours) is moved until the noise between our harmonics stands as far under the
harmonics as the recording's does (300 Hz to 8 kHz, median over the frames where the line sounds). The fit of the tone
does not see noise, and the effects' hiss has one fixed colour (owner, 2026-12-09: "kaval always has breath noise").
usage: python jet_noise.py RECORDING REC.json MODEL.json LOW HIGH PRESET.json     (PRESET is rewritten; OH_SIZE as in match.py)"""
import sys, json, subprocess, tempfile, numpy as np, soundfile as sf
import analyse as A, match as M, compare as C
def floor(X, df, f0):
    out = []
    for i in np.nonzero(f0 > 0)[0]:
        P = X[i] ** 2; f = np.arange(len(P)) * df; H = np.zeros(len(P), bool); k = 1
        while k * f0[i] < 8000: H |= np.abs(f - k * f0[i]) < max(0.06 * f0[i], 2.5 * df); k += 1
        band = (f > 300) & (f < 8000); out.append(10 * np.log10(P[band & ~H].sum() / (P[band & H].sum() + 1e-20) + 1e-12))
    return float(np.median(out)) if out else float("nan")
def ours(m0, p, notes, W):
    m = C.as_app(m0, p); ev = []; t = 0.2
    for n in notes: ev += [[t, 0x90, n, 100], [t, 0xB0, 2, 87], [t + 0.9, 0xB0, 2, 0], [t + 0.95, 0x80, n, 0]]; t += 1.2
    json.dump(m, open(W + "/m.json", "w")); json.dump(ev, open(W + "/e.json", "w")); json.dump({**p, "echo_mix": 0.0, "rev_mix": 0.0}, open(W + "/c.json", "w"))
    subprocess.run([M.RT + "/target/release/replay", W + "/m.json", W + "/e.json", W + "/o.wav", "--chain", W + "/c.json", "--volume", "0.5"] + M.SIZE, check=True, capture_output=True)
    y, fs = sf.read(W + "/o.wav"); X, df = A.frames(y, fs); hop = fs / (len(y) / len(X)); f0 = np.zeros(len(X)); t = 0.2
    for n in notes: f0[int((t + 0.3) * hop):int((t + 0.85) * hop)] = 440 * 2 ** ((n - 69) / 12); t += 1.2
    return floor(X, df, f0)
if __name__ == "__main__":
    rec, recp, mp, low, high, pp = sys.argv[1:7]; low, high = int(low), int(high); W = tempfile.mkdtemp(); m0 = json.load(open(mp)); p = json.load(open(pp))
    y, fs = sf.read(rec); X, df = A.frames(y, fs); f0 = np.array(json.load(open(recp))["f0"])[:len(X)]; want = floor(X, df, f0)
    notes = list(range(low, high + 1, 3)); jet = p.setdefault("params", {}).setdefault("jet", {}); n0 = jet.get("noise", m0["params"]["jet"]["noise"]); was = ours(m0, p, notes, W)
    lo, hi = 0.002, 0.6; best = (abs(was - want), n0, was)
    for _ in range(9):
        x = float(np.sqrt(lo * hi)); jet["noise"] = x; got = ours(m0, p, notes, W)
        if abs(got - want) < best[0]: best = (abs(got - want), x, got)
        if got < want: lo = x
        else: hi = x
    jet["noise"] = best[1]; json.dump(p, open(pp, "w"), indent=1)
    print(f"{pp.split('/')[-1]}: recording's noise {want:.1f} dB under its harmonics; ours was {was:.1f} at jet noise {n0:.3g}, now {best[2]:.1f} at {best[1]:.3g}")
