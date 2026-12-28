"""Fit the instrument to a recording note by note: optimise.py with another measure of distance.

optimise.py compares the long-term envelope by third octaves, pooled over the whole line. On a flute that cannot tell
the second harmonic of a low note from the fundamental of a note an octave up: both fall in the same band. Two fits of
the ney to recordings of Persian neys (2026-12-26) came out close by that measure (2.8 and 3.3 dB) and wrong register
by register: a low register with the octave 16 dB too strong, a top register 12 dB too pure, the air 14 to 28 dB too
low. Here the distance is read where the difference is: for the notes of the line, two semitones to a group, the level
of harmonics 2 to 6 against the fundamental and the floor between the harmonics against the harmonics (300 Hz to
8 kHz), each the median over the frames where that note sounds; the distance is the rms of the differences in dB over
the groups both have. A note that has not left the octave below (sound at half the note's pitch and at one and a half
times it) would pass as air by that: it is kept out of the floor and counted on its own, against the fundamental, where
ours has more of it than the recording. The search, its other costs (the notes speak, in tune, nothing clips, the rest of the horn still
plays) and its output are optimise.py's; the jet's turbulence may go much higher than there (a ney's air).
The recording's floor holds its room as well as the breath. Ours, to confirm: the measure and its weights.

usage: python fit_harm.py RECORDING REC.json MODEL.json WORKDIR OUT.json [gens=40] [pop=20] [secs=22] [low=] [high=]"""
import sys, json, time, numpy as np, cma
from concurrent.futures import ThreadPoolExecutor
import optimise as O
KS = (2, 3, 4, 5, 6); MIN_FRAMES = 6; W_NOISE = 1.5; W_SUB = 1.5; W_H2 = 1.5; LIMIT = 30.0
def profile(X, df, f0):
    """-> {group of notes: [dB of harmonics 2..6 against the fundamental, dB of the octave below against the
    fundamental, dB of the floor against the harmonics]}."""
    rows = {}; f = np.arange(X.shape[1]) * df; band = (f > 300) & (f < 8000)
    for i in np.nonzero(f0 > 0)[0]:
        P = X[i] ** 2; g = int(round((69 + 12 * np.log2(f0[i] / 440)) / 2))
        def at(k):
            b = int(round(k * f0[i] / df)); return P[b - 1:b + 2].sum() if 1 <= b < len(P) - 1 else 0.0
        h1 = at(1)
        if h1 <= 0: continue
        H = np.zeros(len(P), bool); U = np.zeros(len(P), bool); k = 1
        while k * f0[i] < 8000: H |= np.abs(f - k * f0[i]) < 0.08 * f0[i] + 25; U |= np.abs(f - (k - 0.5) * f0[i]) < max(0.04 * f0[i], 2.5 * df); k += 1
        rows.setdefault(g, []).append([10 * np.log10(at(k) / h1 + 1e-12) if k * f0[i] < 9000 else np.nan for k in KS] + [10 * np.log10((at(0.5) + at(1.5)) / h1 + 1e-6), 10 * np.log10(P[band & ~H & ~U].sum() / (P[band & H].sum() + 1e-20) + 1e-12)])
    return {g: np.nanmedian(np.array(r), axis=0) for g, r in rows.items() if len(r) >= MIN_FRAMES}
def envelopes(X, df, f0, lev): return [profile(X, df, f0)]
def dist(e, r, bands):
    ours, theirs = e[0], r[0]; d = []
    for g in theirs:
        if g not in ours: continue
        v = np.clip(ours[g] - theirs[g], -LIMIT, LIMIT); v[-1] *= W_NOISE; v[0] *= W_H2; v[-2] = W_SUB * max(0.0, v[-2]); d += [x for x in v if np.isfinite(x)]
    # a group of the recording's that ours does not sound at all counts as far off
    d += [LIMIT] * ((len(KS) + 2) * sum(1 for g in theirs if g not in ours))
    return float(np.sqrt(np.mean(np.square(d)))) if len(d) > 6 else 40.0
O.envelopes, O.dist = envelopes, dist
O.JET_SPACE = [("noise", "j", .3, 40) if k == "noise" else (k, w, lo, hi) for k, w, lo, hi in O.JET_SPACE]
# The mouth around the blown end (Jet::mouth_v; a model file that has it): its volume, the opening under the lip, the
# tongue's channel, how far the jet's thickness follows its speed, and the embouchure hole's own length ("e"), which
# the mouth takes part of. `gust`: how the jet's turbulence grows with its speed.
MOUTH_SPACE = [("mouth_v", "j", .3, 3), ("mouth_a", "j", .5, 2.5), ("mouth_l", "j", .5, 2), ("channel", "j", .3, 3), ("swell", "J", 0.0, 1.2), ("gust", "J", 0.0, 4.0), ("elen", "e", .6, 1.3)]
_build = O.Job.build
def build(s, x):
    m, b = _build(s, x)
    if "elen" in b: m["embouchure"]["length"] *= b.pop("elen")
    return m, b
O.Job.build = build
def with_mouth(): O.JET_SPACE = O.JET_SPACE + MOUTH_SPACE
if __name__ == "__main__":
    recording, recp, model, W, outp = sys.argv[1:6]; o = dict(a.split("=") for a in sys.argv[6:]); low, high = int(o.get("low", 49)), int(o.get("high", 80)); gens, pop, secs = int(o.get("gens", 40)), int(o.get("pop", 20)), float(o.get("secs", 22))
    if json.load(open(model))["params"]["jet"].get("mouth_v", 0) > 0: with_mouth()
    J = O.Job(recording, json.load(open(recp)), model, W, secs, low, high); x0 = O.start(O.SPACE, J.model)
    t = time.time(); c0, i0 = J.run(x0, "base"); print(f"stretch from {J.t0:.1f} s, {secs:.0f} s; one render {time.time() - t:.1f} s; as built: cost {c0:.2f} {i0}", flush=True)
    es = cma.CMAEvolutionStrategy(np.clip(x0, 0.001, 0.999), float(o.get("sigma", 0.15)), dict(bounds=[0, 1], popsize=pop, verbose=-9, seed=1)); best = (c0, x0, i0)
    with ThreadPoolExecutor(10) as ex:
        for g in range(gens):
            xs = es.ask(); rs = list(ex.map(lambda a: J.run(a[1], a[0]), enumerate(xs))); es.tell(xs, [r[0] for r in rs]); j = int(np.argmin([r[0] for r in rs]))
            if rs[j][0] < best[0]: best = (rs[j][0], np.array(xs[j]), rs[j][1])
            print(f"gen {g}: best {best[0]:.2f} {({k: round(v, 3) for k, v in best[2].items()})}", flush=True)
            json.dump(dict(x=list(map(float, best[1])), cost=best[0], info=best[2], factors={k: O.factor(w, lo, hi, v) for (k, w, lo, hi), v in zip(O.SPACE, best[1])}), open(outp, "w"), indent=1)
