"""Play the line found in a recording (analyse.py) on one of our horns through each preset, and say which preset's tone is
nearest. usage: python match.py REC.json MODEL.json WORKDIR PRESET.json ...   (prints one row per preset)"""
import sys, os, json, subprocess, numpy as np
import analyse as A
RT = os.environ.get("OPENHORN_RT") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../rt")   # OPENHORN_RT: a build not yet installed
# OH_SIZE=N in the environment: every render plays the horn scaled to N semitones against the alto (replay --size), e.g.
# the alto recorder at -5 for a tenor recorder; notes stay sounding notes. Ours, to confirm (2026-12-07).
SIZE = ["--size", os.environ["OH_SIZE"]] if "OH_SIZE" in os.environ else []
def line(a):
    """-> MIDI events [s, status, d1, d2]: the notes of the tracked line, the breath from its level."""
    f0 = np.array(a["f0"]); lev = np.array(a["level"]); dt = a["hop"] / a["fs"]; m = np.where(f0 > 0, np.round(69 + 12 * np.log2(np.maximum(f0, 1) / 440)), 0).astype(int)
    v = lev[f0 > 0]; lo, hi = np.percentile(v, 10), np.percentile(v, 95); ev = []; i = 0; on = None
    while i < len(m):
        j = i
        while j < len(m) and m[j] == m[i]: j += 1
        if m[i] and j - i >= 4:
            if on is None: ev.append([i * dt, 0xB0, 2, 70])
            ev.append([i * dt, 0x90, int(m[i]), 100])
            if on is not None and on != m[i]: ev.append([i * dt + 0.001, 0x80, int(on), 0])
            on = m[i]
            for k in range(i, j, 2): ev.append([k * dt + 0.002, 0xB0, 2, int(np.clip(70 + 50 * (lev[k] - lo) / (hi - lo), 60, 124))])
        elif on is not None and (not m[i]) and j - i >= 3:
            ev.append([i * dt, 0xB0, 2, 0]); ev.append([i * dt + 0.02, 0x80, int(on), 0]); on = None
        i = j
    ev.append([len(m) * dt, 0xB0, 2, 0]); return sorted(ev, key=lambda e: e[0])
def known(rec, ev):
    """The pitch our render plays, frame by frame (0: silent or just started)."""
    dt = rec["hop"] / rec["fs"]; out = np.zeros(len(rec["f0"]) + 64); on = 0; k = 0; since = 0
    for i in range(len(out)):
        while k < len(ev) and ev[k][0] <= i * dt:
            if ev[k][1] == 0x90: on = ev[k][2]; since = i
            if ev[k][1] == 0xB0 and ev[k][3] == 0: on = 0
            k += 1
        if on and i - since >= 2: out[i] = 440 * 2 ** ((on - 69) / 12)
    return out
def render(model, evp, chain, out):
    subprocess.run([RT + "/target/release/replay", model, evp, out] + (["--chain", chain] if chain else []) + SIZE, check=True, capture_output=True)
def distance(e1, e2, bands, lo=120, hi=9000):
    d = np.array([a - b for a, b, f in zip(e1, e2, bands) if a is not None and b is not None and lo <= f <= hi]); return float(np.sqrt(((d - d.mean()) ** 2).mean())), d - d.mean()
if __name__ == "__main__":
    rec = json.load(open(sys.argv[1])); model, W = sys.argv[2], sys.argv[3]; ev = line(rec); json.dump(ev, open(W + "/line.json", "w"))
    known = globals()['known'](rec, ev)
    print(f"line: {sum(1 for e in ev if e[1] == 0x90)} notes")
    print("recording          " + " ".join("  ." if e is None else f"{e:4.0f}" for e in rec["envelope"]) + f"   growl {rec['rough']:.2f}")
    for p in sys.argv[4:]:
        name = os.path.basename(p)[:-5]; out = f"{W}/{name}.wav"; render(model, W + "/line.json", p, out); a = A.analyse(out, known=known); json.dump(a, open(f"{W}/{name}.json", "w"))
        d, _ = distance(a["envelope"], rec["envelope"], rec["bands"]); f0 = np.array(a["f0"])
        print(f"{name:18s} " + " ".join("  ." if e is None else f"{e:4.0f}" for e in a["envelope"]) + f"   growl {a['rough']:.2f}  sounds {np.mean(f0 > 0):.0%}  distance {d:.1f} dB")
