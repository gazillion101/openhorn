"""Search the per-note embouchure of presets again (embouchure.py), the rest of each preset left as it is.
usage: python revoice.py MODEL.json LOW HIGH PRESET.json ...      (presets are rewritten; OH_SIZE as in match.py)"""
import sys, json, tempfile
import embouchure as E, compare as C
if __name__ == "__main__":
    m0 = json.load(open(sys.argv[1])); low, high = int(sys.argv[2]), int(sys.argv[3])
    for pp in sys.argv[4:]:
        with tempfile.TemporaryDirectory() as W:
            p = json.load(open(pp)); old = (p.get("model") or {}).get("note_voicing") or []; m = C.as_app(m0, p); m["note_voicing"] = old
            was = E.play(m, list(range(low, high + 1)), W, "was", (json.dump({"enabled": False, "gain": 1.0}, open(W + "/b.json", "w")), W + "/b.json")[1])
            print(pp.split("/")[-1] + f": with the table it has, {sum(v[0] for v in was.values())} of {(high - low + 1) * len(E.CCS)}", flush=True)
            table, base, after = E.fit(m, low, high, W, log=lambda x: print("   " + x, flush=True))
            if sum(v[0] for v in after.values()) > sum(v[0] for v in was.values()): p.setdefault("model", {})["note_voicing"] = table; json.dump(p, open(pp, "w"), indent=1); print("   table replaced", flush=True)
            else: print("   no better: left as it was", flush=True)
