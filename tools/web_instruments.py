"""Write the browser demo's instrument list (docs/instruments.json) and one model and one chain file per instrument
(docs/i/), from the same built-in horns and presets the native application has. Each instrument gets the preset
named "Room" made for it, if there is one (its effects chain, and its tuning and per-note voicing merged into the
model, as the application does); otherwise the default chain. usage: python tools/web_instruments.py"""
import json, os, re, subprocess, sys
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); RT = os.path.join(ROOT, "rt"); DOCS = os.path.join(ROOT, "docs")
sys.path.insert(0, os.path.join(ROOT, "synth", "tone_match"))
from compare import as_app
FAMILY = {"soprano": "Saxophones", "alto": "Saxophones", "tenor": "Saxophones", "baritone": "Saxophones",
          "clarinet": "Reeds", "oboe": "Reeds", "duduk": "Reeds",
          "flute": "Flutes", "kaval": "Flutes", "ney": "Flutes", "quena": "Flutes", "siku": "Flutes", "kalyuka": "Flutes",
          "recorder": "Flutes", "ganassi": "Flutes", "fujara": "Flutes", "fistula": "Flutes", "chindinkalu": "Flutes",
          "trumpet": "Brass", "trombone": "Brass", "horn": "Brass", "tuba": "Brass"}
def committed(path): return subprocess.run(["git", "show", "HEAD:" + path], cwd=ROOT, capture_output=True, text=True).stdout
gui = committed("rt/src/bin/gui.rs")
built = re.findall(r'built_in\("([^"]+)", "([a-z0-9]+)", include_str!\("\.\./\.\./([a-z0-9_]+\.json)"\), (-?\d+)\)', gui)
presets = {f: json.loads(committed("rt/presets/" + f)) for f in sorted(subprocess.run(["git", "ls-tree", "--name-only", "HEAD", "rt/presets/"], cwd=ROOT, capture_output=True, text=True).stdout.split()) for f in [os.path.basename(f)] if f.endswith(".json") and f in gui}
os.makedirs(os.path.join(DOCS, "i"), exist_ok=True)
for f in os.listdir(os.path.join(DOCS, "i")): os.remove(os.path.join(DOCS, "i", f))
out = []
for name, iid, mfile, tr in built:
    # only horns that are committed: work in progress in the tree stays out of the published page
    if subprocess.run(["git", "ls-files", "--error-unmatch", "rt/" + mfile], cwd=ROOT, capture_output=True).returncode: continue
    m = json.loads(committed("rt/" + mfile))
    room = next((p for p in presets.values() if p.get("instrument") == iid and p.get("name") == "Room"), None)
    entry = {"name": name, "id": iid, "family": FAMILY.get(iid, "Other"), "transpose": int(tr), "size": int(m.get("pitch", 0)), "breath_gain": 1.0, "chain": None}
    if room:
        m = as_app(m, room)
        for k in ("tune",):
            if k in (room.get("model") or {}): m[k] = room["model"][k]
        entry["size"] += int(room.get("resize") or 0)
        entry["breath_gain"] = float(room.get("breath_gain") or 1.0)
        if room.get("transpose") is not None: entry["transpose"] = int(room["transpose"])
        chain = {k: v for k, v in room.items() if k not in ("name", "instrument", "transpose", "resize", "breath_gain", "params", "model")}
        json.dump(chain, open(os.path.join(DOCS, "i", iid + ".chain.json"), "w")); entry["chain"] = "i/" + iid + ".chain.json"
    json.dump(m, open(os.path.join(DOCS, "i", iid + ".json"), "w")); entry["model"] = "i/" + iid + ".json"
    out.append(entry)
json.dump(out, open(os.path.join(DOCS, "instruments.json"), "w"), indent=1)
print(len(out), "instruments:", ", ".join(e["name"] for e in out))
