"""Second stage, after optimise.py has fitted the horn: fit the effects (exciter, breath-opened filter, EQ, body
resonator, level range) to what is left between our horn and the recording. Every effect starts at nothing and costs
a little to use, so only what the recording asks for is switched on. Echo and reverb are not fitted (a mix hides them).
Also measured, not fitted here: how our brightness follows the recording's level inside a held note (inside.py; fit_swell.py).
usage: python fit_fx.py RECORDING REC.json MODEL.json BEST.json WORKDIR PRESET.json [gens=40] [pop=20]   (PRESET from mkpreset.py is rewritten)"""
import sys, json, subprocess, numpy as np, soundfile as sf, cma
from concurrent.futures import ThreadPoolExecutor
import analyse as A, match as M, optimise as O, inside as I
# (key, value when the search starts = nothing, low, high, log scale, cost of full use in dB)
FX = [("enh_drive", 0.0, 0.0, 2.0, 0, .3), ("enh_drive_breath", 0.0, 0.0, 40.0, 0, .3), ("enh_wet", 0.0, 0.0, 1.5, 0, .3), ("enh_hpf_hz", 400.0, 150.0, 3000.0, 1, 0),
      ("filt_lo_hz", 20000.0, 300.0, 20000.0, 1, .3), ("filt_hi_hz", 20000.0, 2000.0, 20000.0, 1, .3), ("filt_curve", 2.0, 0.5, 4.0, 0, 0), ("filt_q", 0.707, 0.5, 2.0, 0, 0),
      ("noise", 0.0, 0.0, 0.1, 0, .2), ("res_wet", 0.0, 0.0, 0.6, 0, .2), ("res_fb", 0.35, 0.0, 0.8, 0, 0), ("dyn_db", 0.0, 0.0, 30.0, 0, .1)]
EQF = [(200, 100, 500), (600, 300, 1200), (1800, 900, 2800), (3200, 2000, 5000), (6500, 4000, 9000)]
def unit(v, lo, hi, lg): return (np.log(v / lo) / np.log(hi / lo)) if lg else (v - lo) / (hi - lo)
def value(u, lo, hi, lg): u = float(np.clip(u, 0, 1)); return float(lo * (hi / lo) ** u) if lg else lo + u * (hi - lo)
def chain(base, x):
    p = dict(base); use = 0.0
    for (k, v0, lo, hi, lg, c), u in zip(FX, x): p[k] = value(u, lo, hi, lg); use += c * abs(np.clip(u, 0, 1) - unit(v0, lo, hi, lg))
    eq = []
    for i, (f0, lo, hi) in enumerate(EQF):
        u = x[len(FX) + 3 * i:len(FX) + 3 * i + 3]; g = value(u[1], -12, 12, 0); eq.append([value(u[0], lo, hi, 1), g, value(u[2], 0.4, 3.0, 1)]); use += 0.03 * abs(g)
    p["eq"] = eq; p["filt_hi_hz"] = max(p["filt_hi_hz"], p["filt_lo_hz"]); return p, use
if __name__ == "__main__":
    recording, recp, model, bestp, W, presetp = sys.argv[1:7]; o = dict(a.split("=") for a in sys.argv[7:]); gens, pop = int(o.get("gens", 40)), int(o.get("pop", 20))
    rec = json.load(open(recp)); J = O.Job(recording, rec, model, W, float(o.get("secs", 22)), int(o.get("low", 49)), int(o.get("high", 80))); J.voicing = json.load(open(presetp)).get("model", {}).get("note_voicing"); m, b = J.build(np.array(json.load(open(bestp))["x"])); ev = J.events(b)
    json.dump(m, open(W + "/fx_model.json", "w")); json.dump(ev, open(W + "/fx_ev.json", "w")); base = json.load(open(presetp)); known = M.known(J.sub, ev)
    on = J.rec_f0 > 0; med = np.median(J.rec_lev[on]); rec_dyn = float(J.rec_lev[on & (J.rec_lev > med)].mean() - J.rec_lev[on & (J.rec_lev <= med)].mean())
    x, fs = sf.read(recording); x = x.mean(1) if x.ndim > 1 else x; Xr, dfr = A.frames(x[int(J.t0 * fs):int((J.t0 + float(o.get("secs", 22))) * fs)], fs); kr = min(len(Xr), J.n); rec_in = I.slope(Xr[:kr], dfr, J.rec_f0[:kr], known, J.rec_lev[:kr])
    print(f"inside held notes the recording's brightness follows its level by {rec_in[0]:.2f} dB per dB (r {rec_in[1]:.2f}, {rec_in[2]} frames)", flush=True); w_in = 0.0        # measured and printed only: no effect fitted here can follow it; fit_swell.py sets the one that can
    def run(x, tag):
        p, use = chain(base, x); p["enabled"] = True; cp, wp = f"{W}/fx{tag}.json", f"{W}/fx{tag}.wav"; json.dump({**p, "echo_mix": 0.0, "rev_mix": 0.0}, open(cp, "w"))
        try: subprocess.run([M.RT + "/target/release/replay", W + "/fx_model.json", W + "/fx_ev.json", wp, "--chain", cp, "--volume", "0.5"] + M.SIZE, check=True, capture_output=True, timeout=120)
        except Exception: return 60.0, {}
        y, fs = sf.read(wp); X, df = A.frames(y, fs); f0, lev = A.follow(X, df, known[:len(X)]); k = min(len(f0), J.n); f0, lev = f0[:k], lev[:k]
        if not np.isfinite(y).all() or (f0 > 0).sum() < 20: return 50.0, {}
        d = O.dist(O.envelopes(X[:k], df, np.where(J.rec_f0[:k] > 0, f0, 0.0), J.rec_lev[:k]), J.target, J.bands)
        both = (f0 > 0) & on[:k]; hi = both & (J.rec_lev[:k] > med); lo = both & (J.rec_lev[:k] <= med); dyn = float(lev[hi].mean() - lev[lo].mean()) if hi.any() and lo.any() else 0.0
        clip = float(np.abs(y).max()) > 0.98; ins = I.slope(X[:k], df, f0, known, lev)[0]
        return d + 0.25 * abs(dyn - rec_dyn) + w_in * abs(ins - rec_in[0]) + use + 10 * clip, dict(dist=d, dyn=dyn, rec_dyn=rec_dyn, inside=ins, rec_inside=rec_in[0], use=use)
    x0 = np.array([unit(v0, lo, hi, lg) for _, v0, lo, hi, lg, _ in FX] + [u for f0, lo, hi in EQF for u in (unit(f0, lo, hi, 1), 0.5, unit(1.0, 0.4, 3.0, 1))])
    c0, i0 = run(x0, "base"); print(f"horn alone: cost {c0:.2f} {({k: round(v, 2) for k, v in i0.items()})}", flush=True); best = (c0, x0, i0)
    es = cma.CMAEvolutionStrategy(x0, 0.15, dict(bounds=[0, 1], popsize=pop, verbose=-9, seed=1))
    with ThreadPoolExecutor(10) as ex:
        for g in range(gens):
            xs = es.ask(); rs = list(ex.map(lambda a: run(a[1], a[0]), enumerate(xs))); es.tell(xs, [r[0] for r in rs]); j = int(np.argmin([r[0] for r in rs]))
            if rs[j][0] < best[0]: best = (rs[j][0], np.array(xs[j]), rs[j][1])
            if g % 5 == 4 or g == gens - 1: print(f"gen {g}: best {best[0]:.2f} {({k: round(v, 2) for k, v in best[2].items()})}", flush=True)
    p, _ = chain(base, best[1]); json.dump(p, open(presetp, "w"), indent=1)
    print("effects:", {k: round(p[k], 3 if p[k] < 10 else 0) for k, *_ in FX}); print("eq:", [[round(f), round(g, 1), round(q, 2)] for f, g, q in p["eq"]])
