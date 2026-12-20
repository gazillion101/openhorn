"""Find a note's embouchure on the owner's own playing. For the notes qa.py found bad in a voice, every phrase of the log
holding that note is replayed (three breath strengths) with each embouchure of a grid in that note's place, and the one
with the fewest bad frames on that note is kept, if it at least halves them (and by six frames or more).

A voice with its own embouchure list (a preset fitted to a recording) is changed in its preset file; the voices without
one follow the instrument, so their notes are searched on the horn as built ("Plain") and written to the model file.
Notes outside the horn's own range are left alone: they are played on its lowest or highest fingering (WxControl place).

usage: python qa_fix.py LOG WORKDIR QA.json [--only INSTRUMENT[,..]] [--min 0.08] [--notes INSTRUMENT/VOICE/NOTE,..] [--apply]"""
import sys, os, re, json, collections
from concurrent.futures import ProcessPoolExecutor
import qa
from even import RANGE
RT = qa.RT
GRID = [(g, h, q, l) for g in (0.8, 1.0, 1.25) for h in (0.8, 1.0, 1.2) for q in (0.7, 1.0, 1.8) for l in (1.0, 1.12, 1.3)]

def score(res, key):
    f = b = h = 0
    for r in res:
        for d in r["notes"]:
            if d["key"] == key: f += d["frames"]; b += sum(d["wrong"].values()) + d["silent"]; h += d["hollow"]
    return f, b, h

if __name__ == "__main__":
    os.nice(19)
    if hasattr(os, "sched_setaffinity") and os.cpu_count() >= 24: os.sched_setaffinity(0, set(range(3, 12)) | set(range(15, 24)))
    log, work, qaf = sys.argv[1:4]; os.makedirs(work, exist_ok=True); arg = lambda k, d: sys.argv[sys.argv.index(k) + 1] if k in sys.argv else d
    only = arg("--only", None); floor = float(arg("--min", "0.08")); apply = "--apply" in sys.argv
    ins, files = qa.instruments(); names = {v["name"]: k for k, v in ins.items()}; phrases = qa.sessions(log, names)
    presets = {}                                   # (instrument, name) -> (file, dict)
    for f in files:
        p = json.load(open(f)); pi = p.get("instrument") or re.sub(r"\d+$", "", os.path.basename(f).split("_")[1]); presets.setdefault((pi, p.get("name")), (f, p))
    per = collections.defaultdict(lambda: [0, 0])
    for r in json.load(open(qaf)):
        if "error" in r: continue
        inst, name = r["label"].split(" / ", 1); own = name != "Plain" and "note_voicing" in ((presets.get((inst, name), (None, {}))[1]).get("model") or {})
        for d in r["notes"]:
            e = per[(inst, name if own else "Plain", d["note"])]; e[0] += d["frames"]; e[1] += sum(d["wrong"].values()) + d["silent"]
    todo = sorted((k for k, (f, b) in per.items() if f >= 40 and b / f > floor and k[0] in RANGE and RANGE[k[0]][0] <= k[2] <= RANGE[k[0]][0] + RANGE[k[0]][1] + 6 and (not only or k[0] in only.split(","))), key=lambda k: (k[0], k[1], k[2]))
    if "--notes" in sys.argv: todo = [(i, v, int(n)) for i, v, n in (x.split("/") for x in arg("--notes", "").split(","))]      # asked for by name: INSTRUMENT/VOICE/NOTE,...
    print(len(todo), "voice-notes to search", flush=True); models = {}
    for inst, voice, note in todo:
        mpath = ins[inst]["model"]; m0 = models.setdefault(inst, json.load(open(mpath))); tr = ins[inst]["transpose"]; pf, p = presets.get((inst, voice), (None, None)) if voice != "Plain" else (None, None)
        if p is not None and p.get("transpose") is not None: tr = p["transpose"]
        key = note - tr; hn = note - m0.get("pitch", 0); lst = (p["model"]["note_voicing"] if p else m0.get("note_voicing", []))
        cur = next((v for v in lst if v["note"] == hn), None); cur_t = (cur.get("g", 1.0), cur.get("h", 1.0), cur.get("qr", 1.0), cur.get("lip", 1.0)) if cur else (1.0, 1.0, 1.0, 1.0)
        ph = [x for x in phrases[inst] if any(k == key for _, _, k, _ in qa.notes_of(x))]
        ph = sorted(ph, key=lambda x: -sum(b - a for a, b, k, _ in qa.notes_of(x) if k == key) / (x[-1][0] + 1))[:8]
        if not ph: continue
        evp = "%s/ph_%s_%d.json" % (work, inst, key); json.dump(qa.lay(ph), open(evp, "w")); jobs = []; cands = [cur_t] + [c for c in GRID if c != cur_t]
        for i, c in enumerate(cands):
            e = {**(cur or {}), **dict(note=hn, g=c[0], h=c[1], qr=c[2], lip=c[3])}       # other keys of the entry (a soft-breath variant) stay
            if p:
                pp = json.loads(json.dumps(p)); pp["model"]["note_voicing"] = [v for v in lst if v["note"] != hn] + [e]; mp = mpath
            else:
                pp = None; m = json.loads(json.dumps(m0)); m["note_voicing"] = [v for v in lst if v["note"] != hn] + [e]; mp = "%s/m_%s_%d_%d.json" % (work, inst, hn, i); json.dump(m, open(mp, "w"))
            for s in (0.6, 1.0, 1.4): jobs.append(("%s %s %d c%d" % (inst, voice, note, i), inst, mp, pp, tr, (pp or {}).get("size"), s, evp, work))
        with ProcessPoolExecutor(16) as ex: res = list(ex.map(qa.run, jobs))
        if not p: [os.remove("%s/m_%s_%d_%d.json" % (work, inst, hn, i)) for i in range(len(cands))]
        sc = []
        for i, c in enumerate(cands):
            f, b, h = score([r for r in res[3 * i:3 * i + 3] if "error" not in r], key); sc.append((b + 0.3 * h, b, h, f, c))
        base = sc[0]; best = min(sc, key=lambda x: (x[0], sum(abs(a - b_) for a, b_ in zip(x[4], cur_t))))
        take = base[3] >= 40 and best[0] <= 0.5 * base[0] and base[0] - best[0] >= 6      # enough frames, halved, and by more than a handful
        print("%-9s %-18s note %3d (horn %d): %s bad %d hollow %d of %d  ->  %s bad %d hollow %d   %s" % (inst, voice[:18], note, hn, cur_t, base[1], base[2], base[3], best[4], best[1], best[2], "TAKEN" if take else "kept as it was"), flush=True)
        if take:
            e = {**(cur or {}), **dict(note=hn, g=best[4][0], h=best[4][1], qr=best[4][2], lip=best[4][3])}; new = sorted([v for v in lst if v["note"] != hn] + [e], key=lambda v: v["note"])
            if p:
                p["model"]["note_voicing"] = new
                if apply: json.dump(p, open(pf, "w"), indent=1)
            else:
                m0["note_voicing"] = new
                if apply: json.dump(m0, open(mpath, "w"))
