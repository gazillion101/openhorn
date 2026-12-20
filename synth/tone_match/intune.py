"""Fine-tuning tables for every voice of the app (owner, 2026-12-20: "we do need some compensation code that brings
everything in tune"). The engine already has the overlay (Model::fine_breaths, fine_cents; spec/HornFile.agda): the
cents each note sounds off at each of a few breaths, which the voice takes out by resizing the horn when fine tuning is
switched on. This measures that table through the app's path for

  each horn as built        -> written to its model file
  each preset with its own reed, player or embouchure list -> written to the preset ("model": fine_breaths, fine_cents)

(the other presets play the horn as built and use its table). A note is held one second at each breath; its pitch is
read from the last half. A reading more than 150 cents off is the note in another register, not mistuning: it takes the
value of the nearest breath that held. A table is kept only if, measured again with fine tuning on, the voice is closer
to pitch than without.

usage: python intune.py WORKDIR [--only INSTRUMENT[,..]] [--apply]"""
import sys, os, re, json, subprocess
import numpy as np, soundfile as sf
from concurrent.futures import ProcessPoolExecutor
from scipy.ndimage import maximum_filter1d
import qa, compare as C
from even import RANGE
BREATHS = (0.16, 0.25, 0.36, 0.5, 0.65, 0.8, 1.0)

def measure(model, chain, tr, size, notes, tag, fine):
    json.dump(model, open(tag + "_m.json", "w")); json.dump({**chain, "rev_mix": 0.0, "echo_mix": 0.0}, open(tag + "_c.json", "w")); ev = []; t = 0.2; cs = []
    for n in notes:
        for b in BREATHS: ev += [[t, 0x90, n - tr, 100], [t + 0.01, 0xB0, 2, max(1, round(127 * b))], [t + 1.0, 0xB0, 2, 0]]; cs.append((n, b, t)); t += 1.3
    json.dump(ev, open(tag + "_e.json", "w")); cmd = [qa.REPLAY, tag + "_m.json", tag + "_e.json", tag + ".wav", "--chain", tag + "_c.json", "--volume", "3", "--bend", "1", "--transpose", str(tr)]
    if size is not None: cmd += ["--size", str(size)]
    if fine: cmd.append("--fine")
    subprocess.run(cmd, check=True, capture_output=True); y, fs = sf.read(tag + ".wav"); y = y.mean(1) if y.ndim > 1 else y
    for x in ("_m.json", "_c.json", "_e.json", ".wav"): os.remove(tag + x)
    NF = 1 << 17; fr = np.fft.rfftfreq(NF, 1 / fs); hs = np.arange(1, 9); out = {}
    def score(S, f): return (S[np.searchsorted(fr, f[:, None] * hs[None, :]).clip(0, len(S) - 1)] / np.sqrt(hs)).sum(1) - 0.5 * S[np.searchsorted(fr, f[:, None] * (hs[None, :-1] + 0.5)).clip(0, len(S) - 1)].sum(1)
    for n, b, t in cs:
        x = y[int((t + 0.5) * fs):int((t + 0.5) * fs) + 16384]
        if len(x) < 16384 or np.sqrt((x ** 2).mean()) < 1.5e-3: out[(n, b)] = None; continue
        S = maximum_filter1d(np.abs(np.fft.rfft(x * np.hanning(16384), NF)), 3); f0 = 440 * 2 ** ((n - 69) / 12)
        c = np.arange(-2000, 2001, 10.0); c0 = c[score(S, f0 * 2 ** (c / 1200)).argmax()]
        if abs(c0) > 150: out[(n, b)] = None; continue
        c = np.arange(c0 - 12, c0 + 12.5, 1.0); out[(n, b)] = float(c[score(S, f0 * 2 ** (c / 1200)).argmax()])
    return out

def table(a):
    label, inst, mpath, p, tr, size, work = a; m0 = json.load(open(mpath)); pp = json.loads(json.dumps(p)) if p else {}
    for k in ("fine_breaths", "fine_cents"): m0.pop(k, None); (pp.get("model") or {}).pop(k, None)
    lo, span = RANGE[inst]; n = max(len(m0.get("tune", [])), len((pp.get("model") or {}).get("tune", [])), span + 1); notes = list(range(lo, lo + n))
    chain = p if p else json.load(open(qa.RT + "/chain.json")); tag = "%s/t_%s" % (work, re.sub(r"\W+", "_", label))
    r = measure(C.as_app(m0, pp), chain, tr, size, notes, tag, False); rows = []
    for b in BREATHS:
        row = []
        for nn in notes:
            v = r[(nn, b)]
            if v is None:                          # the nearest breath at which this note held its register
                near = sorted((abs(BREATHS.index(b) - i), r[(nn, bb)]) for i, bb in enumerate(BREATHS) if r[(nn, bb)] is not None); v = near[0][1] if near else 0.0
            row.append(round(v, 1))
        rows.append(row)
    if p: q = json.loads(json.dumps(pp)); q.setdefault("model", {}).update(fine_breaths=list(BREATHS), fine_cents=rows); mm = C.as_app(m0, q)
    else: mm = json.loads(json.dumps(m0)); mm.update(fine_breaths=list(BREATHS), fine_cents=rows)
    r2 = measure(mm, chain, tr, size, notes, tag, True)
    a0 = [abs(v) for v in r.values() if v is not None]; a1 = [abs(v) for v in r2.values() if v is not None]
    return dict(label=label, rows=rows, before=(float(np.mean(a0)), float(np.percentile(a0, 95)), len(a0)) if a0 else None, after=(float(np.mean(a1)), float(np.percentile(a1, 95)), len(a1)) if a1 else None, cells=len(r))

if __name__ == "__main__":
    os.nice(19)
    if hasattr(os, "sched_setaffinity") and os.cpu_count() >= 24: os.sched_setaffinity(0, set(range(3, 12)) | set(range(15, 24)))
    work = sys.argv[1]; os.makedirs(work, exist_ok=True); arg = lambda k, d: sys.argv[sys.argv.index(k) + 1] if k in sys.argv else d; only = arg("--only", None); apply = "--apply" in sys.argv
    ins, files = qa.instruments(); jobs = []; where = {}
    for inst in ins:
        if inst not in RANGE or (only and inst not in only.split(",")): continue
        jobs.append(("%s / Plain" % inst, inst, ins[inst]["model"], None, ins[inst]["transpose"], None, work)); where[jobs[-1][0]] = (ins[inst]["model"], None)
        for f in files:
            p = json.load(open(f)); pi = p.get("instrument") or re.sub(r"\d+$", "", os.path.basename(f).split("_")[1])
            if pi != inst or not (p.get("params") or any(k in (p.get("model") or {}) for k in ("note_voicing", "tune"))): continue
            label = "%s / %s (%s)" % (inst, p.get("name"), os.path.basename(f)[:-5]); tr = p.get("transpose"); jobs.append((label, inst, ins[inst]["model"], p, ins[inst]["transpose"] if tr is None else tr, p.get("size"), work)); where[label] = (f, p)
    print(len(jobs), "voices", flush=True)
    with ProcessPoolExecutor(16) as ex: res = list(ex.map(table, jobs))
    print("voice | cents off, mean and 95th percentile: as it is -> with fine tuning | notes x breaths that held")
    for r in res:
        b, a = r["before"], r["after"]; ok = b and a and a[0] < 0.7 * b[0] and a[2] >= 0.95 * b[2]
        print("%-44s %5.1f %5.1f -> %5.1f %5.1f | %3d -> %3d of %3d  %s" % (r["label"][:44], *(b[:2] if b else (0, 0)), *(a[:2] if a else (0, 0)), b[2] if b else 0, a[2] if a else 0, r["cells"], "written" if ok and apply else "ok" if ok else "NOT KEPT"), flush=True)
        if ok and apply:
            f, p = where[r["label"]]
            if p is None: m = json.load(open(f)); m.update(fine_breaths=list(BREATHS), fine_cents=r["rows"]); json.dump(m, open(f, "w"))
            else: p = json.load(open(f)); p.setdefault("model", {}).update(fine_breaths=list(BREATHS), fine_cents=r["rows"]); json.dump(p, open(f, "w"), indent=1)
