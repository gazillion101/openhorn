"""Static behaviour of the distributed reed of reed.py on a curved lay with a lip: how the tip opening closes as the
pressure difference rises. This is the curve a one-mass reed must imitate (ours closes in a straight line and then
hits a stop). Beam: tapered cantilever, finite elements; lay contact and lip as one-sided springs at the nodes.
usage: reed_static.py   -> table on stdout"""
import numpy as np
from scipy.optimize import fsolve
RHO_REED = 500.0


def beam(L=0.024, M=24, E=8e9, b_heel=2.0e-3, b_tip=0.12e-3, cut=1.3, width=13e-3):
    l = L / M; xm = (np.arange(M) + 0.5) * l; b = b_tip + (b_heel - b_tip) * (1 - xm / L) ** cut; EI = E * width * b ** 3 / 12
    nd = 2 * (M + 1); K = np.zeros((nd, nd))
    for e in range(M):
        k = EI[e] / l ** 3 * np.array([[12, 6 * l, -12, 6 * l], [6 * l, 4 * l * l, -6 * l, 2 * l * l], [-12, -6 * l, 12, -6 * l], [6 * l, 2 * l * l, -6 * l, 4 * l * l]])
        K[2 * e:2 * e + 4, 2 * e:2 * e + 4] += k
    return K[2:, 2:], np.arange(1, M + 1) * l, l, width


def tip_curve(dps, tip_open=1.8e-3, curve=2.0, L=0.024, x_lip=0.6, w_lip=6e-3, d_lip=0.0, k_lip=1500.0, **kw):
    """Tip opening (m) at each pressure difference dps (Pa). d_lip: how far the lip pad is pushed in (m); 0 = no lip."""
    K, x, l, width = beam(L=L, **kw); M = len(x); gap = tip_open * (x / L) ** curve
    lip = ((x >= x_lip * L - w_lip / 2) & (x <= x_lip * L + w_lip / 2)); kl = k_lip / max(lip.sum(), 1); KC = 2.0e5
    y = np.zeros(2 * M); out = []
    for dp in dps:
        def res(u):
            yy = u[0::2]; F = np.zeros(2 * M); F[0::2] = dp * width * l
            F[0::2] -= KC * np.maximum(yy - gap, 0.0)                       # lay pushes back
            F[0::2] += np.where(lip, kl * np.maximum(d_lip - yy, 0.0), 0.0)  # lip pushes toward the lay
            return K @ u - F
        y = fsolve(res, y, xtol=1e-10); out.append(max(gap[-1] - y[2 * M - 2], 0.0))
    return np.array(out)


if __name__ == "__main__":
    dps = np.linspace(0, 9000, 37)
    cases = {"no lip": dict(d_lip=0.0), "lip pushed in 0.3 mm": dict(d_lip=0.3e-3), "lip pushed in 0.6 mm": dict(d_lip=0.6e-3),
             "lip nearer the tip (0.75 of the facing)": dict(d_lip=0.3e-3, x_lip=0.75), "softer reed (E 5 GPa)": dict(d_lip=0.3e-3, E=5e9),
             "longer facing (28 mm)": dict(d_lip=0.3e-3, L=0.028)}
    print("tip opening in mm against pressure difference; pressure in kPa:", " ".join(f"{p / 1000:4.1f}" for p in dps[::4]))
    for name, kw in cases.items():
        h = tip_curve(dps, **kw); closed = dps[np.argmax(h < 0.02e-3)] if (h < 0.02e-3).any() else float("nan")
        half = np.interp(h[0] / 2, h[::-1], dps[::-1])
        print(f"{name:40s}", " ".join(f"{v * 1000:4.2f}" for v in h[::4]), f"| half closed at {half / 1000:.1f} kPa, shut at {closed / 1000:.1f} kPa")
