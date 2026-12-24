"""Write the browser demo's instrument list (docs/instruments.json) and one model and one chain file per instrument
(docs/i/), from the same built-in horns and presets the native application has. Each instrument gets the preset
named "Room" made for it, if there is one (its effects chain, and its tuning and per-note voicing merged into the
model, as the application does); otherwise the default chain. A string instrument gets the effects the application
plays it with plain. The list is in the order of the application's menu, by family.
usage: python tools/web_instruments.py     (after cargo build --release --features single --target-dir target-single --bin plainchain, in rt/)"""
import json, os, re, subprocess, sys
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); RT = os.path.join(ROOT, "rt"); DOCS = os.path.join(ROOT, "docs")
sys.path.insert(0, os.path.join(ROOT, "synth", "tone_match"))
from compare import as_app
def committed(path): return subprocess.run(["git", "show", "HEAD:" + path], cwd=ROOT, capture_output=True, text=True).stdout
# the instruments and their families as the app has them (rt/src/bank.rs: HORNS, FAMILIES, PRESETS)
bank = committed("rt/src/bank.rs")
built = re.findall(r'\("([^"]+)", "([a-z0-9]+)", include_str!\("\.\./([a-z0-9_]+\.json)"\), (-?\d+)\)', bank)
FAMILY = {i: fam for fam, ids in re.findall(r'\("([^"]+)", &\[([^\]]*)\]\)', bank) for i in re.findall(r'"([a-z0-9]+)"', ids)}
ORDER = [i for _, ids in re.findall(r'\("([^"]+)", &\[([^\]]*)\]\)', bank) for i in re.findall(r'"([a-z0-9]+)"', ids)]
built.sort(key=lambda b: ORDER.index(b[1]) if b[1] in ORDER else len(ORDER))
presets = {f: json.loads(committed("rt/presets/" + f)) for f in sorted(subprocess.run(["git", "ls-tree", "--name-only", "HEAD", "rt/presets/"], cwd=ROOT, capture_output=True, text=True).stdout.split()) for f in [os.path.basename(f)] if f.endswith(".json") and ('presets/' + f + '"') in bank}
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
    elif "bowed" in m:
        # a string instrument has no presets: the effects the app gives it plain (bank::plain_chain), not the saxophone's
        chain = subprocess.run([os.path.join(RT, "target-single", "release", "plainchain"), iid], capture_output=True, text=True, check=True).stdout
        open(os.path.join(DOCS, "i", iid + ".chain.json"), "w").write(chain); entry["chain"] = "i/" + iid + ".chain.json"
        entry["size"] = 0
    json.dump(m, open(os.path.join(DOCS, "i", iid + ".json"), "w")); entry["model"] = "i/" + iid + ".json"
    out.append(entry)
json.dump(out, open(os.path.join(DOCS, "instruments.json"), "w"), indent=1)
print(len(out), "instruments:", ", ".join(e["name"] for e in out))
