"""A wide check of every voice of the app on real playing (owner, 2026-12-20: "do a massive test using my playing across
presets at different volumes and analyze the sound").

The app's log (its standard output: `midi t status d1 d2` and `instrument at T NAME preset P` lines) holds what was
played. For each instrument, phrases of that playing are chosen to cover as many keys and key changes as they can
(topped up from the tenor's where an instrument was played little); each preset of the instrument, and the horn as
built ("Plain"), then plays them offline as the app would (preset's horn, chain, transpose, size, breath sensitivity,
lip bend range 1, volume 3; room and echo off, as their tails would be judged as wrong notes), at several breath
strengths. Every 43 ms of every blown note is then judged:

  wrong     the pitch is more than 60 cents from the note asked for at the lip bend of that moment (the register it went
            to is named: octave up, octave down, twelfth, other)
  silent    nothing sounds although the breath is above 15 of 127
  hollow    the pitch is right but the fundamental lies 20 dB or more under the strongest of the first six harmonics
  slow      a note begun from silence takes more than 120 ms to reach a quarter of its level
  jump      two slurred notes at a like breath differ by more than 10 dB
  limiter   share of the time the output is flat against the app's limiter

usage: python qa.py LOG WORKDIR [--only INSTRUMENT[,..]] [--scales 0.6,1,1.4] [--seconds 90]
Writes WORKDIR/qa.json and prints the tables. The phrases (the owner's playing) stay in WORKDIR, outside the repository."""
import sys, os, re, json, glob, subprocess, collections
import numpy as np, soundfile as sf
from concurrent.futures import ProcessPoolExecutor
from scipy.ndimage import maximum_filter1d
import compare as C
RT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "rt")
REPLAY = RT + "/target-single/release/replay"

def instruments():
    gui = open(RT + "/src/bin/gui.rs").read()
    ins = {i: dict(name=n, model=RT + "/" + f, transpose=int(t)) for n, i, f, t in re.findall(r'built_in\("([^"]*)", "([a-z0-9]+)", include_str!\("../../([a-z0-9_]+\.json)"\), (-?\d+)\)', gui)}
    files = [RT + "/presets/" + f for f in re.findall(r'include_str!\("../../presets/([0-9a-z_]+\.json)"\)', gui)]
    return ins, files

def sessions(log, names):
    """-> {instrument id: [phrase]}; a phrase is a list of [t, status, d1, d2] from just before a breath to just after it"""
    by = collections.defaultdict(list); cur = None; ev = []
    def close():
        if cur and ev: by[cur].append(ev[:])
    for l in open(log, errors="ignore"):
        if l.startswith("instrument"):
            m = re.match(r"instrument at [\d.]+ (.*?) preset ", l); close(); ev = []; cur = names.get(m.group(1)) if m else None; continue
        p = l.split()
        if len(p) == 5 and p[0] == "midi":
            try: e = [float(p[1]), int(p[2]), int(p[3]), int(p[4])]
            except ValueError: continue
            if ev and e[0] < ev[-1][0]: close(); ev = []
            ev.append(e)
    close(); out = collections.defaultdict(list)
    for inst, ss in by.items():
        for ev in ss:
            key = None; bend = [0xE0, 0, 64]; br = 0; start = None; last_on = None; st = None
            for i, (t, s, a, b) in enumerate(ev):
                if s >> 4 == 9 and b > 0: key = [0x90, a, b]
                elif s >> 4 == 14: bend = [s, a, b]
                elif s >> 4 == 11 and a == 2:
                    if br == 0 and b > 0:
                        if start is not None and t - last_on > 0.6: out[inst].append(cut(ev, start, last_on, st)); start = None
                        if start is None: start = t; st = (key, bend)
                    if b == 0 and br > 0: last_on = t
                    br = b
            if start is not None and last_on is not None and last_on > start: out[inst].append(cut(ev, start, last_on, st))
    return out

def cut(ev, a, b, st):
    b = min(b, a + 14.0); ph = [[0.0, *s] for s in st if s]
    ph += [[t - a + 0.05, s, x, y] for t, s, x, y in ev if a - 0.02 <= t <= b and not (s >> 4 == 8)]
    ph.append([b - a + 0.06, 0xB0, 2, 0]); return ph

def notes_of(ph):
    """-> blown stretches of one key: (t0, t1, key, from_silence)"""
    out = []; key = None; br = 0; t0 = None; sil = True
    for t, s, a, b in ph:
        if s >> 4 == 9 and b > 0:
            if key is not None and br > 0 and t0 is not None: out.append((t0, t, key, sil)); sil = False
            key = a; t0 = t if br > 0 else None
        elif s >> 4 == 11 and a == 2:
            if br == 0 and b > 0: t0 = t; sil = True
            if br > 0 and b == 0 and t0 is not None and key is not None: out.append((t0, t, key, sil)); t0 = None
            br = b
    return out

def choose(phrases, seconds, have=None):
    """Greedy: the phrases that add the most new keys and key changes per second"""
    seen = set(have or []); picked = []; total = 0.0; pool = [(p, notes_of(p)) for p in phrases]; pool = [(p, n) for p, n in pool if n and 0.4 < p[-1][0] < 14.5]
    while pool and total < seconds:
        def gain(pn):
            p, n = pn; f = {("k", k) for _, _, k, _ in n} | {("t", a[2], b[2]) for a, b in zip(n, n[1:])} | {("s", k) for _, _, k, s in n if s}
            return (len(f - seen) + 0.5) / (p[-1][0] + 1.0), f
        best = max(pool, key=lambda pn: gain(pn)[0]); g, f = gain(best)
        pool = [x for x in pool if x is not best]; picked.append(best[0]); seen |= f; total += best[0][-1][0] + 0.5
    return picked, seen

def lay(phrases):
    ev = []; t = 0.3
    for p in phrases:
        ev += [[t + e[0], e[1], e[2], e[3]] for e in p]; t += p[-1][0] + 0.5
    return ev

def judge(y, fs, ev, transpose):
    """-> per note: dict(key, frames, wrong{}, silent, hollow, slow, level, breath, t0, sil)"""
    y = y.mean(1) if y.ndim > 1 else y; res = []; times = np.array([e[0] for e in ev]); br_t = []; bd_t = []; br = 0; bd = 0
    for t, s, a, b in ev:
        if s >> 4 == 11 and a == 2: br = b
        elif s >> 4 == 14: bd = (b << 7 | a) - 8192
        br_t.append(br); bd_t.append(bd)
    def state(t):
        i = np.searchsorted(times, t, "right") - 1
        return (br_t[i], bd_t[i]) if i >= 0 else (0, 0)
    NF = 1 << 15; fr = np.fft.rfftfreq(NF, 1 / fs); cands = np.arange(-2000, 2001, 10.0); hs = np.arange(1, 9)
    for t0, t1, key, sil in notes_of(ev):
        note = key + transpose; f0 = 440 * 2 ** ((note - 69) / 12); N = 8192 if f0 < 120 else 4096; d = dict(key=key, note=note, frames=0, wrong={}, silent=0, hollow=0, slow=0, sil=sil, t0=t0, dur=t1 - t0)
        lv = []; brs = []
        for i in range(int((t0 + 0.06) * fs), int(t1 * fs) - N, 2048):
            b, bend = state((i + N / 2) / fs)
            if b < 15: continue
            x = y[i:i + N]; d["frames"] += 1; brs.append(b); r = np.sqrt((x ** 2).mean())
            if r < 1.5e-3: d["silent"] += 1; continue
            lv.append(20 * np.log10(r)); S = maximum_filter1d(np.abs(np.fft.rfft(x * np.hanning(N), NF)), 5); fe = f0 * 2 ** (bend / 8192 / 12)
            f = fe * 2 ** (cands / 1200); sc = (S[np.searchsorted(fr, f[:, None] * hs[None, :]).clip(0, len(S) - 1)] / np.sqrt(hs)).sum(1) - 0.5 * S[np.searchsorted(fr, f[:, None] * (hs[None, :-1] + 0.5)).clip(0, len(S) - 1)].sum(1)
            c = cands[sc.argmax()]
            if abs(c) > 60:
                k = "octave up" if abs(c - 1200) < 80 else "octave down" if abs(c + 1200) < 80 else "twelfth up" if abs(c - 1902) < 80 else "fifth up" if abs(c - 702) < 80 else "flat" if -400 < c < 0 else "sharp" if 0 < c < 400 else "other"
                d["wrong"][k] = d["wrong"].get(k, 0) + 1
            else:
                ft = fe * 2 ** (c / 1200); h = S[np.searchsorted(fr, ft * hs[:6]).clip(0, len(S) - 1)]
                if h[0] < 0.1 * h.max(): d["hollow"] += 1
        if sil and brs and max(brs) >= 25 and t1 - t0 > 0.2:
            k = int(0.01 * fs); seg = y[int(t0 * fs):int(t1 * fs)]; e = np.sqrt(np.convolve(seg ** 2, np.ones(k) / k, "same")); med = np.median(e[len(e) // 2:])
            if med > 1.5e-3:
                up = np.nonzero(e > 0.25 * med)[0]; d["slow"] = int(len(up) == 0 or up[0] / fs > 0.12)
        d["level"] = float(np.median(lv)) if lv else None; d["breath"] = float(np.mean(brs)) if brs else 0.0; res.append(d)
    lim = float((np.abs(y) > 0.97).mean()); return res, lim

def run(a):
    label, inst, model, preset, transpose, size, scale, evp, work = a
    tag = "%s/r_%s_%s" % (work, re.sub(r"\W+", "_", label), scale); m0 = json.load(open(model)); p = preset or {}
    json.dump(C.as_app(m0, p), open(tag + "_m.json", "w")); json.dump({**(p if preset else json.load(open(RT + "/chain.json"))), "rev_mix": 0.0, "echo_mix": 0.0}, open(tag + "_c.json", "w"))      # room and echo off: the last note's tail would be judged as a wrong pitch
    ev = json.load(open(evp)); g = p.get("breath_gain", 1.0) * scale
    ev = [[t, s, x, (int(min(127, max(1, round(y * g)))) if y > 0 else 0) if (s >> 4 == 11 and x == 2) else y] for t, s, x, y in ev]; json.dump(ev, open(tag + "_e.json", "w"))
    cmd = [REPLAY, tag + "_m.json", tag + "_e.json", tag + ".wav", "--chain", tag + "_c.json", "--volume", "3", "--bend", "1", "--transpose", str(transpose)]
    if size is not None: cmd += ["--size", str(size)]
    if os.environ.get("QA_FINE"): cmd.append("--fine")          # with the fine-tuning overlay on (intune.py)
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0: return dict(label=label, inst=inst, scale=scale, error=r.stderr[-300:])
    y, fs = sf.read(tag + ".wav"); notes, lim = judge(y, fs, ev, transpose)
    for f in (".wav", "_m.json", "_e.json", "_c.json"): os.remove(tag + f)
    jumps = []
    for a_, b_ in zip(notes, notes[1:]):
        if not b_["sil"] and a_["level"] is not None and b_["level"] is not None and a_["dur"] > 0.15 and b_["dur"] > 0.15 and abs(a_["breath"] - b_["breath"]) < 12 and abs(a_["level"] - b_["level"]) > 10:
            jumps.append((a_["note"], b_["note"], round(b_["level"] - a_["level"], 1)))
    return dict(label=label, inst=inst, scale=scale, notes=notes, limiter=lim, jumps=jumps)

if __name__ == "__main__":
    os.nice(19)
    if hasattr(os, "sched_setaffinity") and os.cpu_count() >= 24: os.sched_setaffinity(0, set(range(3, 12)) | set(range(15, 24)))
    log, work = sys.argv[1], sys.argv[2]; os.makedirs(work, exist_ok=True); arg = lambda k, d: sys.argv[sys.argv.index(k) + 1] if k in sys.argv else d
    scales = [float(v) for v in arg("--scales", "0.6,1,1.4").split(",")]; seconds = float(arg("--seconds", "90")); only = arg("--only", None)
    ins, files = instruments(); names = {v["name"]: k for k, v in ins.items()}; ph = sessions(log, names); jobs = []; corpus = {}
    for inst in ins:
        if only and inst not in only.split(","): continue
        picked, seen = choose(ph.get(inst, []), seconds); own = sum(p[-1][0] for p in picked)
        if own < 45 and inst != "tenor":                       # played little: add the tenor's phrases (keys are fingerings, the same on every instrument)
            more, _ = choose(ph.get("tenor", []), 60 - own, seen); picked += more
        ev = lay(picked); evp = "%s/phrases_%s.json" % (work, inst); json.dump(ev, open(evp, "w")); corpus[inst] = (own, sum(p[-1][0] for p in picked), len(notes_of(ev)))
        voices = [("Plain", None)]
        for f in files:
            p = json.load(open(f)); pi = p.get("instrument") or re.sub(r"\d+$", "", os.path.basename(f).split("_")[1])
            if pi == inst:
                name = p.get("name", os.path.basename(f))
                if any(v[0] == name for v in voices): name += " (%s)" % os.path.basename(f)[:-5]       # two presets of one name
                voices.append((name, p))
        for name, p in voices:
            tr = (p or {}).get("transpose"); tr = ins[inst]["transpose"] if tr is None else tr; size = (p or {}).get("size")
            if size is None and p and p.get("resize"): size = json.load(open(ins[inst]["model"])).get("pitch", 0) + p["resize"]
            for s in scales: jobs.append(("%s / %s" % (inst, name), inst, ins[inst]["model"], p, tr, size, s, evp, work))
    print("phrases per instrument (seconds of its own playing, seconds in all, notes):"); [print("  %-10s %5.0f %5.0f %5d" % (k, *v)) for k, v in corpus.items()]
    print(len(jobs), "replays", flush=True)
    with ProcessPoolExecutor(16) as ex: res = list(ex.map(run, jobs))
    json.dump(res, open(work + "/qa.json", "w"))
    print("\nvoice, breath x | frames | wrong %  silent %  hollow % | slow starts | jumps | limiter %   (worst first)")
    rows = []
    for r in res:
        if "error" in r: print("FAILED", r["label"], r["scale"], r["error"]); continue
        n = r["notes"]; fr = sum(d["frames"] for d in n) or 1; w = sum(sum(d["wrong"].values()) for d in n); s = sum(d["silent"] for d in n); h = sum(d["hollow"] for d in n); starts = sum(1 for d in n if d["sil"]) or 1
        rows.append(((w + s) / fr + 0.3 * h / fr, "%-34s x%.1f | %5d | %5.1f %8.1f %9.1f | %3d of %3d | %3d | %5.1f" % (r["label"][:34], r["scale"], fr, 100 * w / fr, 100 * s / fr, 100 * h / fr, sum(d["slow"] for d in n), starts, len(r["jumps"]), 100 * r["limiter"])))
    for _, l in sorted(rows, reverse=True): print(l)
    print("\nworst notes (voice, sounding note: bad frames of frames, what went wrong; all breath strengths together)")
    per = collections.defaultdict(lambda: [0, 0, collections.Counter()])
    for r in res:
        for d in r.get("notes", []):
            e = per[(r["label"], d["note"])]; e[0] += d["frames"]; bad = sum(d["wrong"].values()) + d["silent"]; e[1] += bad; e[2].update(d["wrong"]); e[2]["silent"] += d["silent"]; e[2]["hollow"] += d["hollow"]
    worst = sorted(((b / f, f, b, k, c) for k, (f, b, c) in per.items() if f >= 12 and b / f > 0.15), reverse=True)
    for q, f, b, k, c in worst[:150]: print("  %-34s %3d: %4d of %4d  %s" % (k[0][:34], k[1], b, f, ", ".join("%s %d" % kv for kv in c.most_common(3) if kv[1])))
    print("\n%d voice-notes with more than 15%% bad frames" % len(worst))
