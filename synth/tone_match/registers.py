"""Register faults of a tenor preset, note by note, and per-note embouchures that mend them.
From the repository root: registers.py WORKDIR PRESET OUT LO HI [check]   (HORN=rt/tenor_v14.json)
For each note: slurs into it and tongued starts at four breaths, read for falls (L), jumps to the upper register (U)
and mixtures (m). With "check" it only prints; otherwise a note that fails gets the brightest embouchure of a grid that
holds, and the preset is written to OUT without its fine-tuning table (make that again with intune.py)."""
import os, sys, json, subprocess, itertools, numpy as np, soundfile as sf
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0, "synth/tone_match")
from compare import as_app
S, presetp, outp, lo, hi = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5]); W = S + "/gf"; os.makedirs(W, exist_ok=True); mode = sys.argv[6] if len(sys.argv) > 6 else "fix"
BS = [34, 45, 70, 100]; FROM = [-12, -7, -4, -2, -1, 2, 5, 7, 9]
m0 = json.load(open(os.environ.get("HORN", "rt/tenor_v14.json"))); p0 = json.load(open(presetp)); bg = p0.get("breath_gain", 1.0); PITCH = m0.get("pitch", 0)
def state(s, fs, f):
    if (s ** 2).mean() < 1e-7: return "q", -60
    Q = np.abs(np.fft.rfft(s * np.hanning(len(s)), 1 << 16)); fr = np.fft.rfftfreq(1 << 16, 1 / fs); pk = lambda c: Q[(fr > c * 0.965) & (fr < c * 1.035)].max()
    odd = max(pk(f), pk(3 * f), pk(5 * f)); even = max(pk(2 * f), pk(4 * f)); sub = max(pk(0.5 * f), pk(1.5 * f), pk(2.5 * f)) / max(odd, even)
    br = 10 * np.log10((Q[fr > 2000] ** 2).sum() / (Q ** 2).sum())
    return ("L" if sub > 0.7 else "m" if sub > 0.12 else "U" if odd < 0.06 * even else "."), br
def run(n, voicing, tag):
    p = json.loads(json.dumps(p0)); p["model"]["note_voicing"] = voicing; mp = "%s/%s_m.json" % (W, tag); json.dump(as_app(m0, p), open(mp, "w")); ev = []; t = 0.2; f = 440 * 2 ** ((n - 69) / 12); at = []
    for b in BS:
        for d in FROM: ev += [[t, 0xB0, 2, min(127, int(b * bg))], [t, 0x90, n + d, 100], [t + 0.45, 0x90, n, 100], [t + 0.46, 0x80, n + d, 0], [t + 1.1, 0xB0, 2, 0], [t + 1.12, 0x80, n, 0]]; at.append(t + 0.45); t += 1.35
        ev += [[t, 0xB0, 2, min(127, int(b * bg))], [t, 0x90, n, 100], [t + 0.65, 0xB0, 2, 0], [t + 0.67, 0x80, n, 0]]; at.append(t); t += 0.9
    e = "%s/%s_e.json" % (W, tag); w = "%s/%s.wav" % (W, tag); json.dump(ev, open(e, "w")); subprocess.run(["rt/target/release/replay", mp, e, w, "--chain", presetp, "--dry"], check=True, capture_output=True)
    x, fs = sf.read(w); x = x.mean(1) if x.ndim > 1 else x; out = []; br = []
    for a in at:
        s1, _ = state(x[int((a + 0.08) * fs):int((a + 0.28) * fs)], fs, f); s2, b2 = state(x[int((a + 0.35) * fs):int((a + 0.6) * fs)], fs, f); out.append(s1 + s2); br.append(b2)
    bad = sum((o[0] != ".") + 2 * (o[1] != ".") for o in out); return bad, float(np.mean(br)), out
base = p0["model"]["note_voicing"]
def with_entry(n, e): return sorted([x for x in base if x["note"] != n - PITCH] + ([dict(note=n - PITCH, **e)] if e else []), key=lambda x: x["note"])
notes = list(range(lo, hi + 1))
with ThreadPoolExecutor(8) as ex: first = list(ex.map(lambda n: run(n, base, "b%d" % n), notes))
for n, (bad, br, out) in zip(notes, first): print("%d  bad %2d  bright %5.1f  %s" % (n, bad, br, " ".join(out)), flush=True)
if mode == "check": sys.exit()
GRID = [dict(g=g, h=h, qr=qr, lip=lip) for g in (0.8, 1.0, 1.25) for h in (0.7, 0.85, 1.0) for qr in (1.0, 1.5) for lip in (0.9, 1.0, 1.12, 1.25)]
new = list(base)
for n, (bad, br, out) in zip(notes, first):
    if bad == 0: continue
    with ThreadPoolExecutor(8) as ex: res = list(ex.map(lambda ie: run(n, with_entry(n, ie[1]), "g%d_%d" % (n, ie[0])), enumerate(GRID)))
    best = min(r[0] for r in res); ok = [(r, e) for r, e in zip(res, GRID) if r[0] <= best + 1]; r, e = max(ok, key=lambda re: re[0][1])
    if best < bad: new = sorted([x for x in new if x["note"] != n - PITCH] + [dict(note=n - PITCH, **e)], key=lambda x: x["note"])
    print("note %d: bad %d (bright %.1f) -> %d (bright %.1f) with %s%s; %d settings reach it" % (n, bad, br, r[0], r[1], e, "" if best < bad else "  NOT TAKEN", len(ok)), flush=True)
p0["model"]["note_voicing"] = new; p0["model"].pop("fine_cents", None); p0["model"].pop("fine_breaths", None); json.dump(p0, open(outp, "w"), indent=1)
