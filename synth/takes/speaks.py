"""Does every note speak cleanly? Each note of a horn is started three ways a player starts one: the breath stepped on (a
keyboard), tongued (the reed held shut while the breath builds, then let go: Engine::tongue_on), and a quick swell of
20 ms (a wind controller), each at three breaths. A start is wrong when, from 30 ms on, the pitch in any 20 ms window
of the first 400 ms the register below or above sounds instead (judged on the spectrum, as etude.py does), or when the
note settles in the wrong register. This is the fault the etude cost (etude.py) did not see: it looks from 35 ms on, after a ramp, and
the tenor's lowest octave-key notes spent their first 100 ms in the low register (owner, 2026-12-10: "60 on tenor
saxophone rock is off").
Ours, to confirm (2026-12-10): the three starts, the three breaths, 30 ms, 400 ms, the thresholds in judge(), and RUN:
three windows in a row (some 80 ms) in the wrong register; shorter blips are left alone.
usage: speaks.py MODEL.json LOW HIGH [PRESET.json]       prints a row per note (. = clean, letters = wrong starts)"""
import sys, json, subprocess, tempfile, os, numpy as np, soundfile as sf
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
RT = Path(__file__).resolve().parents[2] / "rt"; FS = 48000
BREATHS = (0.45, 0.7, 1.0)
STARTS = ("step", "tongue", "swell", "riseT", "rise30")
LOW_W = 0.25            # weight of a wrong start on the lowest seven notes of the range (weighted()): see the header
RUN = 3                 # windows in a row (20 ms apart) in the wrong register that make a start wrong
mf = lambda m: 440 * 2 ** ((m - 69) / 12)


def judge(seg, f0):
    """One 40 ms window against the note's frequency f0, from its periodicity (normalised autocorrelation), which does
    not depend on how strong the radiated fundamental is (a low tenor note radiates little of it): 'ok' (the sound
    repeats every period of the note), 'up' (it repeats every half or third period as well: a higher register), 'low'
    (it repeats only every two periods: the register below, or not at all: quasi-periodic), or None when too quiet.
    Ours, to confirm (2026-12-11): the thresholds (0.6 periodic, 0.9 of the note's own for a higher register).
    The spectral judge before it (judge_spectral) called the lowest tenor notes 'low' when they were right."""
    x = seg - seg.mean()
    if np.sqrt(np.mean(x ** 2)) < 1e-3: return None
    T = FS / f0
    def r(L0):
        best = -1.0
        for L in range(max(1, int(L0 * 0.97)), int(np.ceil(L0 * 1.03)) + 1):
            if L >= len(x) - 64: break
            a, b = x[:-L], x[L:]; best = max(best, float(np.dot(a, b) / np.sqrt(np.dot(a, a) * np.dot(b, b) + 1e-30)))
        return best
    rT = r(T)
    if max(r(T / 2), r(T / 3)) > 0.9 * rT and rT > 0.6: return "up"
    if rT > 0.6: return "ok"
    return "low"


def judge_spectral(seg, f0):
    """One 40 ms window against the note's frequency f0: 'ok', 'low' (the register below sounds: energy at half the note
    and its odd multiples, as etude.py judges), 'up' (a higher register: the fundamental gone, or the odd harmonics gone,
    an octave up), or None when too quiet to say."""
    S = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 15)); f = np.fft.rfftfreq(1 << 15, 1 / FS)
    pk = lambda x: S[(f > x * 0.95) & (f < x * 1.05)].max()
    H = [pk(h * f0) for h in range(1, 7)]; top = max(H)
    if top < 1e-3: return None
    sub = max(pk(k * f0) for k in (0.5, 1.5, 2.5)) / max(H[0], 1e-12)
    if sub > 0.5: return "low"
    if H[0] < 0.1 * top or (H[0] + H[2] + H[4]) < 0.12 * (H[1] + H[3] + H[5]): return "up"
    return "ok"


def events(note, start, b):
    ev = [[0.0, 0x90, note, 100]]; t = 0.1; v = lambda x: int(min(127, max(1, round(x * 127))))
    if start == "step": ev.append([t, 0xB0, 2, v(b)])
    elif start == "tongue": ev += [[t - 0.0005, 255, 1], [t, 0xB0, 2, v(b)], [t + 0.02, 255, 0]]; t += 0.02
    elif start == "swell": ev += [[t + 0.004 * k, 0xB0, 2, v(b * k / 5)] for k in range(1, 6)]
    else:
        # the breath rises as tanh, over a characteristic time of one period of the note (riseT) or 30 ms (rise30)
        # (Colinot et al. 2021, eq. 17: gamma(t) = gamma_f / 2 (1 + tanh((t - 5 tau) / tau)); judged from its midpoint)
        tau = 1 / mf(note) if start == "riseT" else 0.03; n = int(10 * tau / 0.001) + 1
        ev += [[t + 0.001 * k, 0xB0, 2, v(b / 2 * (1 + np.tanh((0.001 * k - 5 * tau) / tau)))] for k in range(n)]; t += 5 * tau
    ev.append([t + 0.7, 0xB0, 2, 0]); ev.sort(key=lambda e: e[0]); return ev, t


def one(mp, cp, note, start, b, d):
    ev, t = events(note, start, b); ep = os.path.join(d, f"e{note}{start}{b}.json"); wp = ep[:-5] + ".wav"; json.dump(ev, open(ep, "w"))
    subprocess.run([os.environ.get("OPENHORN_REPLAY", str(RT / "target/release/replay")), mp, ep, wp, "--volume", "0.5"] + (["--chain", cp] if cp else []) + (["--tongue-ms", os.environ["SPEAKS_TONGUE_MS"]] if os.environ.get("SPEAKS_TONGUE_MS") else []), check=True, capture_output=True)
    x, _ = sf.read(wp); x = x[int(t * FS):]
    f0 = mf(note)
    J = [judge(x[k * 960:k * 960 + 1920], f0) for k in range(20)]       # 20 ms hops, 40 ms windows: 0 .. 400 ms
    settled = [v for v in J[12:] if v]
    if not settled: return "silent", None
    if settled.count("ok") < len(settled) / 2: return "register", None
    seg = x[int(0.24 * FS):int(0.4 * FS)]; S = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 17)); f = np.fft.rfftfreq(1 << 17, 1 / FS)
    m = (f > f0 * 0.95) & (f < f0 * 1.05); cents = float(1200 * np.log2(f[m][np.argmax(S[m])] / f0))
    # the longest stretch in the wrong register; a window or two is the blip a real reed makes too
    run, best, kind = 0, 0, None
    for v in J[1:12]:
        run = run + 1 if v and v != "ok" else 0
        if run > best: best, kind = run, v
    return ("start-%s%d" % (kind, best) if best >= RUN else "ok"), cents


def check(model, notes, preset_chain=None):
    """-> {note: [(start, breath, verdict, cents)]}"""
    d = tempfile.mkdtemp(prefix="openhorn_sp_"); mp = os.path.join(d, "m.json"); json.dump(model, open(mp, "w")); cp = None
    if preset_chain: cp = os.path.join(d, "c.json"); json.dump({**preset_chain, "enabled": True, "echo_mix": 0.0, "rev_mix": 0.0}, open(cp, "w"))
    jobs = [(n, s, b) for n in notes for s in STARTS for b in BREATHS]
    with ThreadPoolExecutor(os.cpu_count() or 4) as ex: R = list(ex.map(lambda j: one(mp, cp, *j, d), jobs))
    out = {}
    for (n, s, b), (v, c) in zip(jobs, R): out.setdefault(n, []).append((s, b, v, c))
    return out


def wrong(res):
    return sum(1 for rows in res.values() for r in rows if r[2] != "ok")


# How much a wrong start counts: playable means ordinary playing (tongued or swelled, soft or medium breath) answers
# cleanly, while pushing the horn (full breath, an abrupt breath step, the published smooth rises) may make it slip
# now and then: the instability a player uses for expression (owner, 2026-12-11: "we do want the horn to be somewhat
# unstable, that's where the expressiveness comes from"). Ours, to confirm (2026-12-11): the weights.
def start_weight(start, b):
    if start in ("tongue", "swell"): return 1.0 if b < 0.9 else 0.5
    if start == "step": return 0.25
    return 0.5


def weighted(res, lo=None):
    """Wrong starts weighted by start_weight, and those on the lowest seven notes of the range LOW_W times that: the
    lowest fingerings of a saxophone are multistable on the real horn too (Colinot et al. 2021: 20-60 % first register
    over the player's controls, near 100 % above them)."""
    lo = min(res) if lo is None else lo
    return sum((LOW_W if n < lo + 7 else 1.0) * start_weight(r[0], r[1]) for n, rows in res.items() for r in rows if r[2] != "ok")


def clean_playing(res):
    """Wrong starts among those that must be clean (start_weight 1): tongued or swelled, soft or medium breath."""
    return sum(1 for rows in res.values() for r in rows if r[2] != "ok" and start_weight(r[0], r[1]) == 1.0)


def show(res):
    for n, rows in res.items():
        tag = " ".join(f"{s}{b}:{v}" for s, b, v, c in rows if v != "ok")
        print(f"{n:3d}  {tag or '.'}", flush=True)


if __name__ == "__main__":
    m = json.load(open(sys.argv[1])); lo, hi = int(sys.argv[2]), int(sys.argv[3]); chain = None
    if len(sys.argv) > 4:
        sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tone_match")); from compare import as_app
        p = json.load(open(sys.argv[4])); m = as_app(m, p); chain = p
    r = check(m, range(lo, hi + 1), chain); show(r); print("wrong starts:", wrong(r), "of", sum(len(v) for v in r.values()), "weighted:", weighted(r), "in ordinary playing:", clean_playing(r), "of", 4 * len(r))
