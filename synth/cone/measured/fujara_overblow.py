import json, numpy as np, mkfujara as F
m = json.load(open("../../../rt/fujara_v1.json")); ccs = (10, 30, 45, 62, 80, 95, 118); off = (-2, -1, 0, 0, 0, 1, 2)
notes = [55, 59, 62, 67, 69, 74, 79, 86]; o = F.play(m, ccs=ccs, tag="ob", notes=notes); ok = 0; tot = 0
print(" key harm | sounding harmonic (cents off it) at breath", ccs)
for n in notes:
    h = F.CHART[(n - 67) % 12 + (12 if n >= 79 else 0)] // 2; row = []
    for cc, d in zip(ccs, off):
        w = max(1, h + d); v = o[(n, cc)]; tot += 1
        if v[0] == "-": row.append("   -   "); continue
        r = h * 2 ** (v[1] / 1200); g = round(r); c = 1200 * np.log2(r / g) if g > 0 else 0; ok += g == w
        row.append("%2d%s%+4.0f" % (g, "=" if g == w else "!", c))
    print(" %3d %3d  | " % (n, h) + "  ".join(row))
print("right harmonic", ok, "of", tot)
