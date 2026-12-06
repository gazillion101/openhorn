"""Set lip values in a brass model, then measure its tuning table again. usage: retune.py KIND MODEL.json key=value ..."""
import sys, json
import mkbrass as B
kind, path = sys.argv[1], sys.argv[2]; m = json.load(open(path)); sp = B.SPEC[kind]; N = list(range(sp["low"], sp["top"] + 1))
for kv in sys.argv[3:]:
    k, v = kv.split("="); m["params"]["lips"][k] = float(v)
for it in range(2):
    o = B.play(kind, m, ccs=(90,), tag="rt" + kind)
    m["tune"] = [t + (o[(n, 90)][1] if o[(n, 90)][0] == "=" else 0.0) for t, n in zip(m["tune"], N)]
ccs = (20, 50, 90, 127); o = B.play(kind, m, ccs=ccs, tag="rt" + kind); B.show(kind, o, ccs=ccs)
json.dump(m, open(path, "w"), indent=1)
