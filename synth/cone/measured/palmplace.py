"""Place a real-keywork tenor's palm-key holes on the measured tenor (unsw_keys.py): each palm note's played
resonance (the second, with the neck vent open; reed sealed, 24.5 C) where the measurement has it for written D6 to
F sharp 6. The holes keep their diameters to within 15 %. usage: palmplace.py MODEL.json OUT.json [PASSES]"""
import sys, json, numpy as np
import unsw_keys as U
m = json.load(open(sys.argv[1])); H = m['holes']; P = int(sys.argv[3]) if len(sys.argv) > 3 else 2


def err(mm, k):                                  # k: 0..4, written D6..F#6 (rows 27..31); cents of the played resonance
    return U.rows(mm, [27 + k])[0][2][1][0]


for p in range(P):
    for k in range(len(H) - 15):
        j = 15 + k; r0 = H[j]['radius']
        lo = H[j + 1]['node'] + 1 if j + 1 < len(H) else 20; hi = H[j - 1]['node'] - 1
        best = None
        for n in range(max(lo, H[j]['node'] - 6), min(hi, H[j]['node'] + 6) + 1):
            t = json.loads(json.dumps(m)); t['holes'][j]['node'] = n; e = err(t, k)
            if np.isfinite(e) and (best is None or abs(e) < abs(best[1])): best = (n, e)
        H[j]['node'] = best[0]
        a, b = 0.85 * r0, 1.15 * r0
        def at(r): t = json.loads(json.dumps(m)); t['holes'][j]['radius'] = r; return err(t, k)
        ea, eb = at(a), at(b)
        if ea * eb < 0:
            for _ in range(6):
                c = (a + b) / 2; ec = at(c)
                if ec * ea > 0: a, ea = c, ec
                else: b, eb = c, ec
            H[j]['radius'] = (a + b) / 2
        print(f'pass {p} palm hole {k}: node {best[0]}, dia {2e3 * H[j]["radius"]:.1f} mm (was {2e3 * r0:.1f}), {best[1]:+.0f} c at the old size', flush=True)
json.dump(m, open(sys.argv[2], 'w'), indent=1)
