"""Record a play-along session as separate, time-stamped tracks until takes/STOP appears (or MAX seconds):
  <T>_model.wav    our synth's own stream        <T>_vl.wav   VL70-m via line-in
  <T>_backing_N.wav  every other app's stream (browser/YouTube), one file per stream as it appears
  <T>_mix.wav      everything sent to the speakers   <T>_midi.json  [seconds, status, d1, d2]
  <T>_meta.json    start time of every track, in seconds since the session start
usage: record.py [MAX_SECONDS]"""
import sys, json, time, subprocess, re, os, signal
from pathlib import Path
import mido
HERE = Path(__file__).resolve().parent; MAX = float(sys.argv[1]) if len(sys.argv) > 1 else 900
T = time.strftime("%Y%m%d_%H%M%S"); (HERE / ".last_session").write_text(T); stop = HERE / "STOP"
if stop.exists(): stop.unlink()
procs = []; meta = dict(session=T, tracks={}); t0 = time.time()
def rec(name, args):
    p = subprocess.Popen(["parec", "--rate=48000", "--channels=2", "--format=s16le", "--file-format=wav"] + args + [str(HERE / f"{T}_{name}.wav")])
    procs.append(p); meta["tracks"][name] = dict(start=round(time.time() - t0, 3), args=args)
def sink_inputs():
    out = subprocess.run(["pactl", "list", "sink-inputs"], capture_output=True, text=True).stdout; res = {}
    for blk in out.split("Sink Input #")[1:]:
        idx = int(blk.split()[0]); b = re.search(r'application.process.binary = "([^"]*)"', blk); n = re.search(r'application.name = "([^"]*)"', blk)
        res[idx] = (b.group(1) if b else "", n.group(1) if n else "")
    return res
sink = subprocess.run(["pactl", "get-default-sink"], capture_output=True, text=True).stdout.strip()
rec("vl", ["--device=alsa_input.pci-0000_0a_00.4.analog-stereo"]); rec("mix", [f"--device={sink}.monitor"])
seen = set(); nb = 0
inp = mido.open_input(next(n for n in mido.get_input_names() if "USB MIDI" in n)); ev = []; last_poll = 0
print(f"session {T}: recording. Stop with: touch {stop}", flush=True)
while time.time() - t0 < MAX and not stop.exists():
    for m in inp.iter_pending():
        if m.type != "active_sensing": ev.append([round(time.time() - t0, 4)] + m.bytes())
    if time.time() - last_poll > 0.4:
        last_poll = time.time()
        for idx, (binary, name) in sink_inputs().items():
            if idx in seen or binary == "parec" or "parec" in name.lower(): continue
            seen.add(idx)
            if binary == "gui": rec("model", [f"--monitor-stream={idx}"])
            else:
                nb += 1; rec(f"backing_{nb}", [f"--monitor-stream={idx}"]); meta["tracks"][f"backing_{nb}"]["app"] = f"{binary} / {name}"
                print(f"  +{time.time() - t0:6.1f}s backing stream from {binary} ({name})", flush=True)
    time.sleep(0.002)
for p in procs: p.send_signal(signal.SIGINT)
time.sleep(0.5)
meta["duration"] = round(time.time() - t0, 2); json.dump(ev, open(HERE / f"{T}_midi.json", "w")); json.dump(meta, open(HERE / f"{T}_meta.json", "w"), indent=1)
if stop.exists(): stop.unlink()
print(f"done: {meta['duration']} s, {len(ev)} MIDI events, tracks {list(meta['tracks'])}", flush=True)
