"""How long a bowed note takes to start: the time from the breath's arrival until the sound is periodic at the note
and stays so, for notes on every string at several breaths. The body is left out (the bridge force is judged).

usage: starts.py MODEL.json [name=value ...]     (name=value: bowing settings to try instead of the file's)
"""
import sys, os, json, subprocess, numpy as np
from concurrent.futures import ThreadPoolExecutor
HERE = os.path.dirname(os.path.abspath(__file__)); BOWED = HERE + "/../../rt/target-single/release/bowed"; FS = 48000

def start_ms(path, string, key, breath, work):
    out = "%s/st_%d_%d_%d_%s.f64" % (work, os.getpid(), string, key, breath)
    subprocess.run([BOWED, "voice", path, str(key), str(breath), "0", "1.2", out], capture_output=True, env=dict(os.environ, SUL=str(string)))
    x = np.fromfile(out)[:FS]; os.remove(out); f0 = 440 * 2 ** ((key - 69) / 12); per = FS / f0; W = int(max(4 * per, 0.02 * FS)); ok = []
    for i in range(0, len(x) - 2 * W, W // 2):
        y = x[i:i + 2 * W]; y = y - y.mean(); c = np.correlate(y, y, "full")[len(y) - 1:]
        if c[0] <= 1e-12: ok.append(False); continue
        k = int(per * .95) + np.argmax(c[int(per * .95):int(per * 1.05) + 2]); other = c[int(per * .2):int(per * .8)].max()
        ok.append(c[k] / c[0] > 0.85 and other < c[k])
    # the settled note's shape: in Helmholtz motion the bridge force is a sawtooth, its second harmonic half the first
    y = x[int(0.7 * FS):]; n = len(y); X = np.abs(np.fft.rfft(y * np.hanning(n))); q = FS / n
    pk = lambda h: X[int(round(h * f0 / q)) - 3:int(round(h * f0 / q)) + 4].max()
    saw = pk(2) / (pk(1) + 1e-12) < 0.8
    ok = np.array(ok); bad = np.where(~ok)[0]
    if len(bad) == 0: return 0.0, saw
    if bad[-1] >= len(ok) - 3: return 1000.0, saw
    return (bad[-1] + 1) * (W // 2) / FS * 1000, saw

def table(model, work):
    bare = json.loads(json.dumps(model)); bare["bowed"].update(body=[], direct=1.0, gain=1.0); p = "%s/st_%d.json" % (work, os.getpid()); json.dump(bare, open(p, "w"))
    opens = [s["open"] for s in model["bowed"]["strings"]]
    jobs = [(i, o + st, b) for i, o in enumerate(opens) for st in (0, 2, 4, 7, 12) for b in (0.25, 0.5, 0.75, 1.0)]
    with ThreadPoolExecutor(12) as ex: res = list(ex.map(lambda j: start_ms(p, j[0], j[1], j[2], work), jobs))
    os.remove(p); return jobs, res

if __name__ == "__main__":
    model = json.load(open(sys.argv[1])); work = os.environ.get("TMPDIR", "/tmp")
    for a in [y for x in sys.argv[2:] for y in x.split()]:
        k, v = a.split("=")
        if k.startswith("s."):                      # s.NAME=x: every string's NAME times x (an experiment on the strings themselves)
            for st in model["bowed"]["strings"]: st[k[2:]] = st[k[2:]] * float(v)
        else: model["bowed"][k] = float(v)
    jobs, res = table(model, work); opens = [s["open"] for s in model["bowed"]["strings"]]; r = np.array([x[0] for x in res]); saw = np.array([x[1] for x in res])
    per = []
    for i in range(len(opens)):
        s = np.array([j[0] == i for j in jobs]); per.append("%d: median %3.0f worst %4.0f" % (opens[i], np.median(r[s]), r[s].max()))
    print("%-40s ms to a periodic note, by string | %s | all: median %.0f, over 150 ms: %d of %d; not a sawtooth when settled: %d" % (" ".join(sys.argv[2:]) or "as in the file", " | ".join(per), np.median(r), (r > 150).sum(), len(r), (~saw).sum()), flush=True)
