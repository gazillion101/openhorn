"""The oboe's tuning tables, measured by playing: `tune` (cents each note is off at a middle breath) and the fine table
(what remains at each of four breaths). usage (PYTHONPATH=..:.): python oboe_tables.py MODEL_IN.json MODEL_OUT.json"""
import json, sys, numpy as np, mkoboe as K
m = json.load(open(sys.argv[1])); CCS = (40, 70, 100, 127); N = list(K.NOTES); m["tune"] = [0.0] * len(N); m.pop("fine_cents", None); m.pop("fine_breaths", None)
for it in range(2):
    o = K.play(m, ccs=(70, 100), tag="t%d" % it); m["tune"] = [t + float(np.mean([o[(n, c)][1] for c in (70, 100) if o[(n, c)][0] == "="] or [0.0])) for t, n in zip(m["tune"], N)]
o = K.play(m, ccs=CCS, tag="tf"); m["fine_breaths"] = [c / 127 for c in CCS]; m["fine_cents"] = [[float(o[(n, c)][1]) if o[(n, c)][0] == "=" else 0.0 for n in N] for c in CCS]
print("tune", [round(t) for t in m["tune"]]); print("right note", sum(v[0] == "=" for v in o.values()), "of", len(o))
for c in CCS: print(f"  {c:3d}: " + " ".join(f"{o[(n, c)][1]:+4.0f}" if o[(n, c)][0] == "=" else f"   {o[(n, c)][0]}" for n in N))
json.dump(m, open(sys.argv[2], "w"), indent=1)
