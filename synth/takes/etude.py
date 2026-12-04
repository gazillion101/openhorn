"""Etude-based design of the second register: for each vented note, contexts a player meets (cold attack, octave slur,
from the top of the low register, between neighbours) at three breath levels, replayed with small random variations.
Each occurrence of the target note is judged: wrong pitch (sustain), slow to speak (early window), octave-low component
underneath, and cents. Vents are chosen for stability; the remaining pitch error goes into a per-note tuning table.
usage: etude.py search|measure MODEL.json OUT.json
Note (2026-12-04): `search` picks a vent for every note separately, which finds large holes that each suit one note. The
current horns have two small register vents instead, placed by two_vents.py (which uses this file's etudes and cost)."""
import sys, json, subprocess, tempfile, os, numpy as np, soundfile as sf
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
RT = Path(__file__).resolve().parents[2] / "rt"; fs = 48000; DUR = 0.45; LIP = -1400
WIN = (0.84, 1.19)      # pitch search window around the expected note
SUB_MAX = 0.5          # octave-low component (relative to the note) above which the note counts as wrong
mf = lambda m: 440 * 2 ** ((m - 69) / 12)
LIPF = 2 ** (LIP / 8192 * 2 / 12)


def phrases(n, lo=65, hi=73):
    P = [[n], [n - 12, n], [61, n], [64, n]]
    if n - 1 >= lo and n + 1 <= hi: P.append([n - 1, n, n + 1, n])
    elif n + 1 <= hi: P.append([n + 1, n, n + 1, n])
    else: P.append([n - 1, n, n - 1, n])
    return P


def etude(n, rng=None, first_register=False):
    """-> (midi events, [(t_on, note)] for the judged occurrences of n)"""
    ev = []; marks = []; t = 0.05; v = LIP + 8192 + (int(rng.integers(-250, 251)) if rng is not None else 0); ev.append([0.0, 0xE0, v & 127, v >> 7])
    seqs = [[n], [n + 1, n], [n - 1, n]] if first_register else phrases(n)
    for breath in (70, 100, 127):
        b = int(np.clip(breath * (rng.uniform(0.93, 1.07) if rng is not None else 1), 1, 127))
        for seq in seqs:
            for i, m in enumerate(seq):
                tt = t + (rng.uniform(-0.004, 0.004) if rng is not None else 0)
                ev.append([tt, 0x90, m, 100])
                if i == 0: ev += [[tt + 0.004 * k, 0xB0, 2, int(b * k / 5)] for k in range(1, 6)]
                if m == n: marks.append(tt)
                t += DUR
            ev += [[t - 0.03, 0xB0, 2, 0]]; t += 0.12
    ev.sort(key=lambda e: e[0]); return ev, marks


def judge(wav, marks, n):
    x, _ = sf.read(wav); out = []; f_exp = mf(n) * LIPF
    for t in marks:
        rec = {}
        for name, a, b in (("early", t + 0.035, t + 0.12), ("sus", t + 0.14, t + DUR - 0.03)):
            seg = x[int(a * fs):int(b * fs)]
            if len(seg) < 1024 or np.sqrt((seg ** 2).mean()) < 1e-4: rec[name] = None; continue
            S = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 16)); f = np.fft.rfftfreq(1 << 16, 1 / fs)
            def band(h): 
                mm = (f > h * f_exp * WIN[0]) & (f < h * f_exp * WIN[1]); return S[mm].max(), f[mm][np.argmax(S[mm])]
            if n >= 65:      # second register: the fundamental must dominate, nothing an octave below
                pk, f1 = band(1); allmax = S[(f > 60) & (f < 4000)].max()
                # the lower register sounding underneath shows at half-integer multiples: 0.5, 1.5 and 2.5 times the note.
                # (Checking 0.5 alone missed note 66 on bore v5: its 1.5x partial was -8 dB while 0.5x was only -15 dB; owner's ear, 2026-12-02.)
                lo = max(S[(f > f1 * k * 0.97) & (f < f1 * k * 1.03)].max() for k in (0.5, 1.5, 2.5)) / pk
                rec[name] = dict(cents=1200 * np.log2(f1 / f_exp), sub=lo, weak=pk < 0.5 * allmax)
            else:            # first register: a weak fundamental is fine; wrong = jumped up (odd harmonics gone)
                H = [band(h) for h in range(1, 7)]; odd = H[0][0] + H[2][0] + H[4][0]; even = H[1][0] + H[3][0] + H[5][0]
                k = int(np.argmax([h[0] for h in H[:3]])); rec[name] = dict(cents=1200 * np.log2(H[k][1] / ((k + 1) * f_exp)), sub=0.0, weak=odd < 0.12 * even)
        out.append(rec)
    return out


def cost(recs):
    c = 0.0; cents = []
    for r in recs:
        s, e = r["sus"], r["early"]
        if s is None or s["weak"] or s["sub"] > SUB_MAX: c += 100; continue
        c += 60 * min(s["sub"], 1.0); cents.append(s["cents"])
        if e is None or e["weak"] or e["sub"] > max(SUB_MAX, 0.3): c += 30
    spread = float(np.std(cents)) if len(cents) > 2 else 50.0
    return c / max(len(recs), 1) + spread, (float(np.median(cents)) if cents else 0.0), spread


def run(model, n, K=3, first_register=False, seed=7):
    d = tempfile.mkdtemp(prefix="openhorn_et_"); mp = os.path.join(d, "m.json"); json.dump(model, open(mp, "w")); off = os.path.join(d, "off.json"); json.dump({"enabled": False}, open(off, "w"))
    recs = []
    for k in range(K):
        rng = np.random.default_rng(seed + k) if k else None
        ev, marks = etude(n, rng, first_register); mj, w = os.path.join(d, f"{k}.json"), os.path.join(d, f"{k}.wav"); json.dump(ev, open(mj, "w"))
        subprocess.run([str(RT / "target/release/replay"), mp, mj, w, "--chain", off, "--bend", "2", "--size", "0"], capture_output=True, check=True)
        recs += judge(w, marks, n)
    for f in os.listdir(d): os.remove(os.path.join(d, f))
    os.rmdir(d); return cost(recs)


if __name__ == "__main__":
    mode, model, outp = sys.argv[1], json.load(open(sys.argv[2])), sys.argv[3]
    model["tune"] = [0.0] * 25
    if mode == "search":
        for v in model["vents"]:
            n = v["note"]; sc = model["n_cells"] / 258; rs = 2 ** (-model.get("pitch", 0) / 12)     # the alto's search range, scaled to this horn
            cands = [(int(round(nd * sc)), r * rs) for nd in range(10, 124, 6) for r in (1.0e-3, 1.8e-3, 2.8e-3, 4.0e-3)]
            def try_(c):
                m = json.loads(json.dumps(model))
                for vv in m["vents"]:
                    if vv["note"] == n: vv["node"], vv["radius"] = c
                return run(m, n) + c
            with ThreadPoolExecutor(12) as ex: R = sorted(ex.map(try_, cands))
            cur = run(model, n)
            print(f"note {n}: current vent cost {cur[0]:5.1f} (median {cur[1]:+4.0f} c, spread {cur[2]:.0f}) -> best node {R[0][3]} r {R[0][4] * 1e3:.1f} mm cost {R[0][0]:5.1f} (median {R[0][1]:+4.0f} c, spread {R[0][2]:.0f}); runner-up node {R[1][3]} cost {R[1][0]:.1f}", flush=True)
            if R[0][0] < cur[0] - 1: v["node"], v["radius"] = R[0][3], R[0][4]
    # tuning table from the final horn: all notes 49..73
    def med(n): return run(model, n, K=2, first_register=n <= 64)
    with ThreadPoolExecutor(12) as ex: M = list(ex.map(med, range(49, 74)))
    model["tune"] = [round(m[1], 1) for m in M]
    print("cost per note 49..73:", " ".join(f"{m[0]:.0f}" for m in M)); print("tuning table (cents the note was off, now corrected):", model["tune"])
    json.dump(model, open(outp, "w"), indent=1)
