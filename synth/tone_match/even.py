"""Make every voice of the app equally loud (owner, 2026-12-19: "both alto and tenor are quiet relative to soprano. Our
instruments somehow should be levelised"). level.py gave recording-fitted presets one rms level, which a high instrument
carries louder to the ear than a low one, and the horns as built ("Plain") and the hand-made presets were never levelled.
The rule (Ours, to confirm, 2026-12-19): five notes over the instrument's range, held at a played breath of 60 (times the
preset's breath_gain), room and echo off, as the app plays them; their A-weighted level, averaged in dB, is TARGET for
every voice, lower where the loudest breath would pass PEAK. PEAK is taken before the app's limiter (the output is
tanh(volume x sound), volume 3 as the app starts): at 0.33 the loudest breath just reaches the limiter's knee. The first
version let it reach 0.9 after the limiter at volume 1, which at volume 3 is flat against it: a voice raised that far
lost its dynamics (owner, 2026-12-19, on the tenor's Rock, raised 10.8 dB: "more expressive before"). A preset's "gain" carries it; for Plain, the dB to add are
written to rt/plain_levels.json, which the app applies to the chain Plain gets.
usage: python even.py [apply]        (without `apply` it only measures)"""
import sys, os, re, json, glob, subprocess, tempfile, numpy as np, soundfile as sf
from concurrent.futures import ProcessPoolExecutor
import compare as C
RT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "rt"); TARGET, PEAK, BREATH = -27.0, 0.33, 60
# sounding range played for the measurement: lowest note and how many semitones up
RANGE = dict(soprano=(56, 31), alto=(49, 31), tenor=(44, 31), baritone=(37, 31), clarinet=(50, 36), oboe=(58, 24), duduk=(54, 15), flute=(60, 30), kaval=(62, 23),
             ney=(60, 23), quena=(67, 24), siku=(64, 24), recorder=(65, 24), ganassi=(67, 20), trumpet=(52, 34), trombone=(40, 34), horn=(35, 42), tuba=(28, 30))
def aweight(x, fs):
    f = np.fft.rfftfreq(len(x), 1 / fs) + 1e-9
    a = (12194 ** 2 * f ** 4) / ((f ** 2 + 20.6 ** 2) * np.sqrt((f ** 2 + 107.7 ** 2) * (f ** 2 + 737.9 ** 2)) * (f ** 2 + 12194 ** 2)) * 1.2589
    return np.fft.irfft(np.fft.rfft(x) * a, len(x))
def measure(a):
    """-> (A-weighted dB at the played breath, peak at full breath) of one voice: (instrument id, model file, chain dict)"""
    inst, model, p = a; lo, span = RANGE[inst]; notes = [lo + round(span * q) for q in (0.15, 0.35, 0.5, 0.65, 0.85)]; bg = p.get("breath_gain", 1.0)
    with tempfile.TemporaryDirectory() as W:
        ev = []; t = 0.2; want = []
        for c in (int(min(127, BREATH * bg)), 127):
            for n in notes: ev += [[t, 0x90, n, 100], [t, 0xB0, 2, c], [t + 0.7, 0xB0, 2, 0], [t + 0.72, 0x80, n, 0]]; want.append((t, c)); t += 0.9
        json.dump(C.as_app(json.load(open(model)), p), open(W + "/m.json", "w")); json.dump(ev, open(W + "/e.json", "w")); json.dump({**p, "echo_mix": 0.0, "rev_mix": 0.0}, open(W + "/c.json", "w"))
        subprocess.run([RT + "/target/release/replay", W + "/m.json", W + "/e.json", W + "/o.wav", "--chain", W + "/c.json", "--volume", "0.05"], check=True, capture_output=True)
        y, fs = sf.read(W + "/o.wav", dtype="float64"); y = (y.mean(1) if y.ndim > 1 else y) * 20.0; ya = aweight(y, fs)      # played quietly and scaled back: the sound before the app's limiter (tanh of volume x sound)
    L = [20 * np.log10(np.sqrt((ya[int((t + 0.3) * fs):int((t + 0.68) * fs)] ** 2).mean()) + 1e-9) for t, c in want if c != 127 or BREATH * bg >= 127][:5]
    return float(np.mean(L)), float(np.abs(y).max())
if __name__ == "__main__":
    os.nice(19)
    if hasattr(os, "sched_setaffinity") and os.cpu_count() >= 24: os.sched_setaffinity(0, set(range(3, 12)) | set(range(15, 24)))
    gui = open(RT + "/src/bin/gui.rs").read(); models = dict((i, RT + "/" + f) for i, f in re.findall(r'built_in\("[^"]*", "([a-z0-9]+)", include_str!\("../../([a-z0-9_]+\.json)"\)', gui))
    files = [RT + "/presets/" + f for f in re.findall(r'include_str!\("../../presets/([0-9a-z_]+\.json)"\)', gui)]; base = json.load(open(RT + "/chain.json"))
    voices = []                                    # (label, instrument, preset path or None, chain)
    for f in files:
        p = json.load(open(f))
        if p.get("instrument") in RANGE: voices.append((os.path.basename(f), p["instrument"], f, p))
    for inst in RANGE:                             # Plain: the Room preset's chain without its room where there is one, else the chain the app starts with (gui.rs choose)
        if inst == "soprano": continue             # the soprano is offered through its presets only
        room = next((v[3] for v in voices if v[1] == inst and v[2] and v[3].get("name") == "Room"), None)
        if room is None: voices.append(("Plain " + inst, inst, None, {k: v for k, v in base.items() if k not in ("params", "model", "breath_gain", "name", "instrument")}))      # with a Room preset, Plain follows that preset's gain
    with ProcessPoolExecutor(9) as ex: res = list(ex.map(measure, [(v[1], models[v[1]], v[3]) for v in voices]))
    plain = {}
    for (label, inst, f, p), (L, pk) in sorted(zip(voices, res), key=lambda r: (r[0][1], r[0][0])):
        g = min(10 ** ((TARGET - L) / 20), PEAK / pk); print("%-10s %-24s %-18s %6.1f dBA, peak at full breath %.2f; %+5.1f dB" % (inst, label, str(p.get("name", ""))[:18], L, pk, 20 * np.log10(g)), flush=True)
        if "apply" in sys.argv[1:]:
            if f: q = json.load(open(f)); q["gain"] = q.get("gain", 1.0) * g; json.dump(q, open(f, "w"), indent=1)
            else: plain[inst] = round(20 * np.log10(g), 2)
    if plain:
        json.dump(plain, open(RT + "/plain_levels.json", "w"), indent=1)             # measured on the chain the app starts with, so these replace what was there
