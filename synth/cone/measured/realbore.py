import sys, json, numpy as np
import alto as A
def load(name, step_cm=1.0):
    P = np.array([[float(l.split()[1]), float(l.split()[2])] for l in open(__import__("pathlib").Path(__file__).resolve().parent / "postma_bore" / f"{name}.txt") if "gap" not in l and len(l.split()) == 3])
    xs = np.arange(0.5, P[:, 0].max() + 1e-9, step_cm); out = []
    for x in xs:                                   # median of the trace within half a step: removes pixel steps
        m = np.abs(P[:, 0] - x) <= step_cm / 2
        if m.any(): out.append([x / 100, np.median(P[m, 1]) / 2000])
    out = np.array(out); out[:, 1] = np.maximum.accumulate(out[:, 1])            # a bore never narrows toward the bell (reading noise)
    out[0, 0] = 0.0
    return out
if __name__ == "__main__":
    for name in ("yas62", "m6", "wo1"):
        P = load(name); L = P[-1, 0]; N = int(round(L / A.DX))
        print(name, "points", len(P), "length", round(L, 3), "m, N", N, "r0 mm", round(P[0, 1] * 1e3, 2), "end r mm", round(P[-1, 1] * 1e3, 1))
        for apex, vmp, x0 in ((0, 10.9e-6, 0.24), (0, 9.0e-6, 0.24), (0, 13e-6, 0.24), (3, 10.9e-6, 0.24), (3, 10.9e-6, 0.20)):
            b = dict(profile=P.tolist(), t_hole=8e-3, x0=x0, vmp=vmp)
            f = np.linspace(100, 700, 3000); z = np.abs(A.zin(f, N, [], 0, apex=apex, bore=b))
            pk = [i for i in range(1, len(f) - 1) if z[i] > z[i - 1] and z[i] > z[i + 1]][:4]; fs = f[pk]
            print(f"   apex {apex} vmp {vmp*1e6:4.1f} cc x0 {x0}: f1 {fs[0]:6.1f} Hz ({1200*np.log2(fs[0]/A.midi_f(49)):+5.0f} c from Db3)  octave {1200*np.log2(fs[1]/fs[0]/2):+4.0f} c  twelfth {1200*np.log2(fs[2]/fs[0]/3):+4.0f} c  Z2/Z1 {z[pk[1]]/z[pk[0]]:.2f}")
