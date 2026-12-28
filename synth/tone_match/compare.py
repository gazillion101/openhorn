"""What the fit does not look at. A preset plays the recording's line as the app plays it, and the two are compared on:
harmonics (each harmonic's level, note by note, not the band average the fit uses), how a note starts after a silence
(10 to 90 % rise) and stops (90 to 10 % fall), the floor between the harmonics, and how the level follows the
recording's. The recording's room is in its numbers; ours is rendered without echo and reverb.
usage: python compare.py RECORDING REC.json MODEL.json BEST.json WORKDIR PRESET.json [secs=22] [low=49] [high=80]"""
import sys, json, subprocess, numpy as np, soundfile as sf
import analyse as A, match as M, optimise as O, fit_noise as N
def as_app(m0, p):
    """The horn as the app builds it from a preset (bank.rs with_setup, preset_params, preset_model)."""
    m = json.loads(json.dumps(m0)); r = 2 ** (m0.get("pitch", 0) / 12)
    su = (m0.get("setups") or {}).get(p.get("setup") or "")      # the horn's named setup the preset is played on (bank.rs with_setup): in the horn's own units
    if su:
        for k, v in (su.get("params") or {}).items():
            if isinstance(v, dict): m["params"].setdefault(k, {}).update(v)
            else: m["params"][k] = v
        for k in ("out_lp_hz", "hole_nl", "note_voicing", "tune", "fine_breaths", "fine_cents"):
            if k in (su.get("model") or {}): m[k] = su["model"][k]
    for k, v in (p.get("params") or {}).items():
        if isinstance(v, dict): m["params"].setdefault(k, {}).update(v)      # a saved preset carries every instrument's groups
        else: m["params"][k] = v / r if (k.startswith("H_") or k == "wid") else v * r if k in ("fr", "k_reed") else v
    for k in ("out_lp_hz", "hole_nl", "note_voicing", "tune", "fine_breaths", "fine_cents"):
        if k in (p.get("model") or {}): m[k] = p["model"][k]
    if "embouchure_length" in (p.get("model") or {}) and m.get("embouchure"): m["embouchure"]["length"] *= min(max(p["model"]["embouchure_length"], 0.5), 1.5)      # bank.rs preset_model
    return m
def harmonics(X, df, f0, K=10):
    out = np.full((len(X), K), np.nan)
    for i in np.nonzero(f0)[0]:
        b = np.round(np.arange(1, K + 1) * f0[i] / df).astype(int); b = b[b < X.shape[1] - 1]
        a = np.maximum(X[i, b], np.maximum(X[i, b - 1], X[i, b + 1])); out[i, :len(b)] = 20 * np.log10(a / (np.sqrt((a ** 2).sum()) + 1e-20) + 1e-9)
    return out
def edges(x, fs, times, rise):
    k = int(fs * 0.004); e = np.sqrt(np.convolve(x ** 2, np.ones(k) / k, "same")); out = []
    for t in times:
        if rise:
            seg = e[int(max(0, t - 0.06) * fs):int((t + 0.4) * fs)]
            if len(seg) < int(0.3 * fs): continue
            st = np.median(seg[int(0.25 * fs):]); 
            if st < 1e-4 or seg[:int(0.02 * fs)].mean() > 0.3 * st: continue
            out.append((np.argmax(seg > 0.9 * st) - np.argmax(seg > 0.1 * st)) / fs * 1000)
        else:
            seg = e[int(max(0, t - 0.12) * fs):int((t + 0.5) * fs)]; st = np.median(seg[:int(0.08 * fs)])
            if st < 1e-4 or len(seg) < int(0.5 * fs): continue
            tail = seg[int(0.08 * fs):]; a, b = np.argmax(tail < 0.9 * st), np.argmax(tail < 0.1 * st)
            if b > a: out.append((b - a) / fs * 1000)
    return (float(np.median(out)), len(out)) if out else (None, 0)
def compare(recording, recp, model, bestp, W, presetp, secs=22.0, low=49, high=80):
    rec = json.load(open(recp)); J = O.Job(recording, rec, model, W, secs, low, high); p = json.load(open(presetp)); _, b = J.build(np.array(json.load(open(bestp))["x"])); ev = J.events(b)
    m = as_app(json.load(open(model)), p); json.dump(m, open(W + "/cmp_m.json", "w")); json.dump(ev, open(W + "/cmp_ev.json", "w")); json.dump({**p, "enabled": True, "echo_mix": 0.0, "rev_mix": 0.0}, open(W + "/cmp_c.json", "w"))
    subprocess.run([M.RT + "/target/release/replay", W + "/cmp_m.json", W + "/cmp_ev.json", W + "/cmp.wav", "--chain", W + "/cmp_c.json", "--volume", "0.5"] + M.SIZE, check=True, capture_output=True)
    y, fs = sf.read(W + "/cmp.wav"); y = y.mean(1) if y.ndim > 1 else y; x, _ = sf.read(recording); x = x.mean(1) if x.ndim > 1 else x; x = x[int(J.t0 * fs):int((J.t0 + secs) * fs)]
    Y, df = A.frames(y, fs); Xr, _ = A.frames(x, fs); known = M.known(J.sub, ev); k = min(len(Y), len(Xr), J.n); f0, lev = A.follow(Y, df, known[:len(Y)]); f0, lev = f0[:k], lev[:k]; rf0, rlev = J.rec_f0[:k], J.rec_lev[:k]
    both = (f0 > 0) & (rf0 > 0); Hr, Ho = harmonics(Xr[:k], df, np.where(both, rf0, 0)), harmonics(Y[:k], df, np.where(both, f0, 0))
    d = Hr - Ho; w = Hr > -30; hd = float(np.sqrt(np.nanmean(np.where(w, d, np.nan) ** 2)))
    per = [float(np.nanmean(np.where(w[:, h], d[:, h], np.nan))) if w[:, h].sum() > 20 else None for h in range(Hr.shape[1])]
    # phrase starts and stops, as the line has them
    stops = [e[0] for e in ev if e[1] == 0xB0 and e[3] == 0]; st = [e[0] for e in ev if e[1] == 0x90]; starts = [st[0]] + [min([t for t in st if t >= s - 0.03], default=None) for s in stops]; starts = sorted(set(t for t in starts if t is not None))
    out = dict(dist=float(O.dist(O.envelopes(Y[:k], df, np.where(rf0 > 0, f0, 0.0), rlev), J.target, J.bands)), harmonics=hd, per_harmonic=per, rise_rec=edges(x, fs, starts, True), rise_ours=edges(y, fs, starts, True), fall_rec=edges(x, fs, stops, False), fall_ours=edges(y, fs, stops, False),
               floor_rec=N.floor(Xr[:k], df, rf0), floor_ours=N.floor(Y[:k], df, f0), follow=float(np.corrcoef(lev[both], rlev[both])[0, 1]) if both.sum() > 20 else None, frames=int(both.sum()), notes=sorted(set(int(e[2]) for e in ev if e[1] == 0x90)))
    return out
if __name__ == "__main__":
    o = dict(a.split("=") for a in sys.argv[7:]); r = compare(*sys.argv[1:7], float(o.get("secs", 22)), int(o.get("low", 49)), int(o.get("high", 80))); print(json.dumps(r))
