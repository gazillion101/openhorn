"""Fit the alto model's reed / loss / breath parameters to the Iowa harmonic profiles (cone/targets.json).
Geometry is fixed (cone/alto_geom.json, or the file named by OPENHORN_GEOM; OPENHORN_FIT_OUT and OPENHORN_PROCS set output and workers). CMA-ES in a [0,1] box, population evaluated in parallel.
usage: fit.py [generations] -> cone/fit_result.json, progress on stdout."""
import os, sys, json, time, numpy as np, cma
from pathlib import Path
from multiprocessing import Pool
sys.path.insert(0, str(Path(__file__).resolve().parent))
import alto as A, spec

HERE = Path(__file__).resolve().parent
P = [  # name, lo, hi, log-scale.  Player layer per dynamic: breath g, reed opening H (lip pre-load), lip damping qr.
    ("fr", 1200., 4000., True), ("pM", 1500., 9000., True),     # reed resonance held to a realistic range
    ("a_lo", 0.01, 1.0, True), ("a_phys", 0.5, 3.0, True), ("wid", 6e-3, 16e-3, False),
    ("g_pp", 0.2, 1.5, True), ("g_mf", 0.2, 1.5, True), ("g_ff", 0.2, 1.5, True),
    ("H_pp", 0.1e-3, 1.2e-3, True), ("H_mf", 0.1e-3, 1.2e-3, True), ("H_ff", 0.1e-3, 1.2e-3, True),
    ("qr_pp", 0.05, 1.5, True), ("qr_mf", 0.05, 1.5, True), ("qr_ff", 0.05, 1.5, True)]
if os.environ.get("OPENHORN_MONO"):   # breath must push harder as it rises: g_pp <= g_mf <= g_ff (a wind controller's breath is monotonic)
    P = [x for x in P if x[0] not in ("g_pp", "g_ff", "pM")] + [("pM", 1500., 20000., True), ("g_pp_r", 0.4, 1.0, False), ("g_ff_r", 1.0, 2.5, False)]
if os.environ.get("OPENHORN_KREED"):  # physical reed: fixed stiffness K; the lip sets the opening H, so the closing pressure K * H rises as the lip loosens
    P = [x for x in P if x[0] != "pM"] + [("K", float(os.environ.get("OPENHORN_KMIN", 2.0e6)), float(os.environ.get("OPENHORN_KMAX", 4.0e7)), True)]   # OPENHORN_KMIN/KMAX: hold the stiffness to a measured range
if os.environ.get("OPENHORN_WIDE"):   # one fixed output low-pass (source size / microphone direction): corner frequency in Hz
    P = [(n, lo, 1.8e-3, lg) if n.startswith("H_") else (n, lo, hi, lg) for n, lo, hi, lg in P] + [("out_lp_hz", 800., 20000., True)]   # alto tip openings reach 1.8 mm
if os.environ.get("OPENHORN_LAYC"):   # reed that stiffens past half closure and shuts at lay_c times the linear closing pressure
    P = P + [("lay_c", 1.0, 4.0, False)]
if os.environ.get("OPENHORN_PHYS"):   # hold every parameter to what is measured on real reeds and tubes (v9 and v10 ran into unphysical corners:
    # reed resonance at 4 kHz squealing under an 800 Hz output filter, wall loss at half the theoretical value, 0.2 mm reed openings)
    B = dict(fr=(1500., 3000.), a_phys=(1.0, 2.5), out_lp_hz=(1500., 20000.), H_pp=(0.2e-3, 1.8e-3), H_mf=(0.3e-3, 1.8e-3), H_ff=(0.4e-3, 1.8e-3))
    P = [(n, *B[n], lg) if n in B else (n, lo, hi, lg) for n, lo, hi, lg in P]
if os.environ.get("OPENHORN_VOICE"):  # the player's upper-register embouchure (vented notes): breath, opening and lip damping relative to the lower register
    P = P + [("vent_g", 0.8, 1.7, False), ("vent_h", 0.4, 1.2, False), ("vent_qr", 0.7, 4.0, True)]
if os.environ.get("OPENHORN_BORE"):   # the horn joins the fit: end radius, taper, chimney height (with the pad's end correction), largest hole / bore ratio.
    # Every candidate horn gets its tone holes placed and sized by alto.tune (quick mode) before it is blown.
    P = P + [("r0", 5.8e-3, 7.5e-3, False), ("tan", 0.020, 0.034, False), ("t_hole", 4e-3, 16e-3, False), ("bmax", 0.55, 0.8, False)]
NOTES = list(range(49, 74)) if os.environ.get("OPENHORN_VENTS") else list(range(49, 65)) if os.environ.get("OPENHORN_ALL_NOTES") else [49, 52, 55, 57, 60, 62, 64]   # all 16: no note is left free to jump the octave
if os.environ.get("OPENHORN_NOTES"): NOTES = [int(x) for x in os.environ["OPENHORN_NOTES"].split(",")]   # any notes of the horn, both registers (needs OPENHORN_VENTS)
if os.environ.get("OPENHORN_QRMAX"):   # lip damping up to this (a mouthpiece modelled as a duct needs a damped reed; the old limit was 1.5)
    P = [(n, lo, float(os.environ["OPENHORN_QRMAX"]), lg) if n.startswith("qr_") else (n, lo, hi, lg) for n, lo, hi, lg in P]
DYNS = ("pp", "mf", "ff")
NH = 12
DYN_STEP = (8.0, 6.0)        # wanted level steps in dB: pp -> mf, mf -> ff (ours; the Iowa files are normalised)


def decode(z):
    z = np.clip(z, 0, 1); out = {}
    for (n, lo, hi, lg), v in zip(P, z):
        out[n] = float(np.exp(np.log(lo) + v * (np.log(hi) - np.log(lo)))) if lg else float(lo + v * (hi - lo))
    if os.environ.get("OPENHORN_LAY"): out["lay"] = 1.0
    if "g_pp_r" in out: out["g_pp"] = out["g_mf"] * out.pop("g_pp_r"); out["g_ff"] = out["g_mf"] * out.pop("g_ff_r")
    return out


_M = _T = _T2 = None
def _init():
    global _M, _T
    g = json.load(open(os.environ.get("OPENHORN_GEOM", HERE / "alto_geom.json"))); _M = A.Alto((g["N"], [tuple(x) for x in g["order"]]), g.get("apex", 0), g.get("hole_nl", 0.0), float(os.environ.get("OPENHORN_LAY", 0)), g.get("bore", A.BORE))
    _T = json.load(open(HERE / "targets.json"))
    if os.environ.get("OPENHORN_VENTS"):   # each vent names the first note it serves (spec/WxControl.agda ventOf): a note opens the one with the highest first note not above it
        vs = sorted(json.load(open(os.environ["OPENHORN_VENTS"]))["vents"], key=lambda v: v["note"])
        _M.vents = {n: [(v["node"], v["radius"]) for v in vs if v["note"] <= n][-1] for n in range(65, 62 + len(g["order"])) if vs and vs[0]["note"] <= n}
    global _T2
    _T2 = json.load(open(HERE / "targets2.json")) if os.environ.get("OPENHORN_WIDE") else None


def simulate(p, midi, dyn, dur=0.6):
    fs = A.FS; n = int(dur * fs); t = np.arange(n) / fs
    vg, vh, vq = (p.get("vent_g", 1.0), p.get("vent_h", 1.0), p.get("vent_qr", 1.0)) if midi > 64 else (1.0, 1.0, 1.0)   # as rt Player::drive_for
    Hn = p["H_" + dyn] * vh
    pM = p["K"] * Hn if "K" in p else p["pM"]     # K: reed stiffness (Pa per metre of opening), closing pressure = K * H
    lp = min(max(p.get("lip_pos", 1.0), 0.4), 1.6)
    if lp != 1.0: pM = pM / (lp * lp)             # where the lip presses: the reed's stiffness goes as 1 / free length^2 (rt Params::lip_pos)
    env = np.clip(t / 0.02, 0, 1) * p["g_" + dyn] * vg * pM
    _M.rnoise = p.get("reed_noise", float(os.environ.get("OPENHORN_RNOISE", 0.0)))   # OPENHORN_RNOISE: fit with the breath noise the player will have
    _M.layc = p.get("lay_c", 0.0)
    out, _ = _M.note(midi, env, H=Hn, fr=p["fr"], qr=p["qr_" + dyn] * vq, pM=pM, a_lo=p["a_lo"], a_hi=0.0, wid=p["wid"], a_phys=p["a_phys"], lip_pos=lp)
    return out


def clean_db(x, fs, f1):
    """Harmonic-to-rest power ratio in dB between 60 Hz and 8 kHz: high for a steady periodic tone."""
    S = np.abs(np.fft.rfft(x * np.hanning(len(x)), 1 << 18)) ** 2; f = np.fft.rfftfreq(1 << 18, 1 / fs); m = np.zeros(len(f), bool)
    for k in range(1, int(8000 / f1) + 1): m |= np.abs(f - k * f1) < max(8.0, 0.012 * k * f1)
    band = (f > 60) & (f < 8000); return 10 * np.log10(S[m & band].sum() / max(S[~m & band].sum(), 1e-30))


ATTACK_MS = dict(pp=80.0, mf=40.0, ff=40.0)   # allowed 10 -> 90 % rise; a real alto, tongued ff, takes 15-40 ms (Iowa NoVib)


def rise_ms(x, fs):
    """Time for the level to go from 10 % to 90 % of its settled value (1 ms frames, 5 ms smoothing)."""
    h = int(fs // 1000); n = len(x) // h; e = np.sqrt((x[:n * h].reshape(n, h) ** 2).mean(1)); e = np.convolve(e, np.ones(5) / 5, "same")
    st = np.median(e[300:]); a = np.nonzero(e > 0.1 * st)[0]; b = np.nonzero(e > 0.9 * st)[0]
    return float(b[0] - a[0]) if len(a) and len(b) else 600.0


def note_loss(p, midi, dyn):
    L, cents, lvl, out = note_loss0(p, midi, dyn)
    if os.environ.get("OPENHORN_ATTACK"):   # the note must speak quickly (owner: "attack feels slow", 2026-12-02)
        L += min(0.05 * max(0.0, rise_ms(out, A.FS) - ATTACK_MS[dyn]), 10.0)
    return L, cents, lvl


def wide_loss(p, midi, dyn, out):
    """Whole spectrum to 8 kHz against the real alto: harmonics weighted evenly per octave, levels floored at -60 dB;
    plus the fundamental's share, noise between the harmonics (as much as the real one, not more), pitch."""
    import targets2 as T2
    fs = A.FS; a = 1.0 - np.exp(-2 * np.pi * p["out_lp_hz"] / fs); y = np.empty_like(out); s = 0.0
    y = _lp(out, a)
    lvl = 10 * np.log10(np.mean(y[int(0.3 * fs):] ** 2) + 1e-30)
    r = T2.wide(y[int(0.3 * fs):int(0.58 * fs)], fs, A.midi_f(midi))
    if r is None: return 40.0, None, lvl, y
    f0, H, _, hnr = r; cents = 1200 * np.log2(f0 / A.midi_f(midi))
    if hnr < 0.0 or abs(cents) > 150: return 35.0, cents, lvl, y
    t = _T2[f"{midi}_{dyn}"]; tg = np.array(t["H"]); n = min(len(H), len(tg)); H = np.maximum(H[:n], -60.0); tg = np.maximum(tg[:n], -60.0)
    w = 1.0 / np.maximum(np.arange(1, n + 1), 3.0)
    share = lambda h: 10 * np.log10(10 ** (h[0] / 10) / (10 ** (h[:12] / 10)).sum())
    L = float((w * np.minimum(np.abs(H - tg), 25)).sum() / w.sum()) + 0.6 * min(abs(share(H) - share(tg)), 25)
    L += 0.3 * min(max(0.0, t["hnr"] - 3.0 - hnr), 30) + 0.1 * min(abs(cents), 100)
    return L, cents, lvl, y


@A.numba.njit(cache=True)
def _lp(x, a):
    y = np.empty_like(x); s = 0.0
    for i in range(len(x)):
        s += a * (x[i] - s); y[i] = s
    return y


def note_loss0(p, midi, dyn):
    out = simulate(p, midi, dyn); fs = A.FS
    if _T2 is not None: return wide_loss(p, midi, dyn, out)
    r = spec.harm(out[int(0.3 * fs):int(0.58 * fs)], fs, A.midi_f(midi), NH)
    lvl = 10 * np.log10(np.mean(out[int(0.3 * fs):] ** 2) + 1e-30)
    if r is None: return 40.0, None, lvl, out
    f0, H, frac = r; cents = 1200 * np.log2(f0 / A.midi_f(midi))
    if frac < 0.5 or abs(cents) > 150: return 35.0, cents, lvl, out
    tgt = np.array(_T[f"{midi}_{dyn}"]["H"][:NH])
    share = lambda h: 10 * np.log10(10 ** (h[0] / 10) / (10 ** (h / 10)).sum())   # fundamental's share of the tone
    bass = abs(share(H) - share(tgt))                                              # "not enough bass" (owner, 2026-12-02)
    L = float(np.mean(np.minimum(np.abs(H - tgt), 25))) + 0.6 * min(bass, 25)
    if os.environ.get("OPENHORN_CLEAN"):    # a steady, in-tune tone: penalise energy between the harmonics and pitch sag (v5d was rough and flat when loud)
        return L + 0.3 * min(max(0.0, 35.0 - clean_db(out[int(0.3 * fs):int(0.58 * fs)], fs, f0)), 30) + 0.1 * min(abs(cents), 100), cents, lvl, out
    return L + 0.03 * min(abs(cents), 100), cents, lvl, out


def horn(p):
    """Tune a horn for the bore in p; -> geometry dict (as in alto_geom_*.json)."""
    bore = (p["r0"], p["tan"], p["t_hole"]); bmin = p["bmax"] - 0.25
    N, order = A.tune(ratio=bmin + 0.1, apex=3, bmin=bmin, bmax=p["bmax"], bore=bore, quick=True)
    return dict(N=int(N), order=[[int(a), float(b)] for a, b in order], apex=3, hole_nl=0.5, bore=list(bore))


def loss(z):
    if os.environ.get("OPENHORN_BORE"):
        global _M
        try: g = horn(decode(z))
        except Exception: return 60.0, None
        if any(b is None for _, b in g["order"]) or len({n for n, _ in g["order"]}) < len(g["order"]): return 60.0, None
        if min(n for n, _ in g["order"]) < 2 or max(n for n, _ in g["order"]) >= g["N"]: return 60.0, None
        _M = A.Alto((g["N"], [tuple(x) for x in g["order"]]), 3, 0.5, 0.0, g["bore"])
        return loss1(z), g
    return loss1(z)


def loss1(z):
    p = decode(z); R = {(m, d): note_loss(p, m, d) for m in NOTES for d in DYNS if _T2 is None or f"{m}_{d}" in _T2}; L = float(np.mean([r[0] for r in R.values()]))
    if os.environ.get("OPENHORN_DYN"):   # blowing harder must be louder: the targets carry no level, so ask for a plain dynamic range
        for m in NOTES:
            if any((m, d) not in R for d in DYNS): continue
            up1 = R[(m, "mf")][2] - R[(m, "pp")][2]; up2 = R[(m, "ff")][2] - R[(m, "mf")][2]
            L += 0.5 * (min(abs(up1 - DYN_STEP[0]), 12) + min(abs(up2 - DYN_STEP[1]), 12)) / len(NOTES)
    return L


if __name__ == "__main__":
    gens = int(sys.argv[1]) if len(sys.argv) > 1 else 60
    x0 = np.full(len(P), 0.5); sig = 0.25
    if os.environ.get("OPENHORN_START"):   # start from given parameter values (JSON name -> value); the rest from mid-range
        st = json.load(open(os.environ["OPENHORN_START"])); sig = 0.15
        if "g_pp" in st and "g_mf" in st: st["g_pp_r"] = st["g_pp"] / st["g_mf"]; st["g_ff_r"] = st["g_ff"] / st["g_mf"]
        for i, (n, lo, hi, lg) in enumerate(P):
            if n in st: x0[i] = float(np.clip((np.log(st[n] / lo) / np.log(hi / lo)) if lg else (st[n] - lo) / (hi - lo), 0.02, 0.98))
    es = cma.CMAEvolutionStrategy(x0, sig, {"bounds": [0, 1], "popsize": 24, "seed": 3, "verbose": -9})
    best = (1e9, None); t0 = time.time()
    with Pool(int(os.environ.get("OPENHORN_PROCS", 12)), initializer=_init) as pool:
        for g in range(gens):
            X = es.ask(); F = pool.map(loss, X, 1); G = [None] * len(X)
            if os.environ.get("OPENHORN_BORE"): G = [f[1] for f in F]; F = [f[0] for f in F]
            es.tell(X, F)
            i = int(np.argmin(F))
            if F[i] < best[0]:
                best = (F[i], X[i])
                if G[i] is not None: json.dump(G[i], open(str(os.environ.get("OPENHORN_FIT_OUT", HERE / "fit_result.json")).replace(".json", "_geom.json"), "w"))
            print(f"gen {g:3d}  best {best[0]:6.2f} dB  gen-median {np.median(F):6.2f}  ({time.time() - t0:.0f}s)", flush=True)
            json.dump(dict(version="v4: sqrt(f) losses, realistic reed, bass term", loss=best[0], z=list(map(float, best[1])), params=decode(best[1])), open(os.environ.get("OPENHORN_FIT_OUT", HERE / "fit_result.json"), "w"), indent=1)
    print("best params:", json.dumps(decode(best[1]), indent=1))
