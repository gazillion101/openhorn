"""Distributed reed on a curved lay with a lip (after Darabundit-Chatziioannou-Scavone DAFx25, simplified).
Reed: tapered Euler-Bernoulli cantilever (finite elements, Hermite), clamped where the lay curve starts, free tip.
Reduced to its first modes (mass-normalised). y > 0 = toward the lay (closing).
Lay: gap g(x) = tip_opening * (x / L)^curve. Contact: one-sided Hunt-Crossley at the nodes.
Lip: one-sided viscoelastic pad over [x_lip - w_lip/2, x_lip + w_lip/2], surface pushed in by d_lip.
Knob layer mapping: reed = E (strength), tip/heel thickness + cut exponent; mouthpiece = tip opening, lay curve;
player = lip position, lip pre-load (d_lip), lip stiffness/damping, breath."""
import numpy as np
from scipy.linalg import eigh

RHO_REED = 500.0


def build(L=0.024, M=20, E=8e9, b_heel=2.0e-3, b_tip=0.12e-3, cut=1.3, width=13e-3, n_modes=6,
          tip_open=1.8e-3, curve=2.0, x_lip=0.6, w_lip=6e-3, fmax=20000.0, zeta=0.03):
    l = L / M; xm = (np.arange(M) + 0.5) * l
    b = b_tip + (b_heel - b_tip) * (1 - xm / L) ** cut               # thickness per element
    EI = E * width * b ** 3 / 12; rA = RHO_REED * width * b
    nd = 2 * (M + 1); K = np.zeros((nd, nd)); Mm = np.zeros((nd, nd))
    for e in range(M):
        k = EI[e] / l ** 3 * np.array([[12, 6 * l, -12, 6 * l], [6 * l, 4 * l * l, -6 * l, 2 * l * l],
                                       [-12, -6 * l, 12, -6 * l], [6 * l, 2 * l * l, -6 * l, 4 * l * l]])
        m = rA[e] * l / 420 * np.array([[156, 22 * l, 54, -13 * l], [22 * l, 4 * l * l, 13 * l, -3 * l * l],
                                        [54, 13 * l, 156, -22 * l], [-13 * l, -3 * l * l, -22 * l, 4 * l * l]])
        i = 2 * e; K[i:i + 4, i:i + 4] += k; Mm[i:i + 4, i:i + 4] += m
    K, Mm = K[2:, 2:], Mm[2:, 2:]                                        # clamp node 0
    w2, V = eigh(K, Mm)
    keep = [j for j in range(len(w2)) if np.sqrt(max(w2[j], 0)) / (2 * np.pi) < fmax][:n_modes]
    om = np.sqrt(w2[keep]); Phi = V[0::2, keep]                          # displacement at nodes 1..M
    x = np.arange(1, M + 1) * l
    gap = tip_open * (x / L) ** curve
    lip = ((x >= x_lip * L - w_lip / 2) & (x <= x_lip * L + w_lip / 2)).astype(float)
    # static response to uniform pressure: tip deflection per Pa (for the closing pressure)
    F = np.zeros(nd - 2); F[0::2] = width * l; ystat = np.linalg.solve(K, F)[0::2]
    return dict(om=om, zeta=np.full(len(om), zeta), Phi=np.ascontiguousarray(Phi), x=x, gap=gap, lip=lip,
                dx=l, width=width, p_close=tip_open / ystat[-1], f_modes=om / 2 / np.pi)


if __name__ == "__main__":
    for E in (4e9, 8e9, 12e9):
        r = build(E=E)
        print(f"E {E / 1e9:4.0f} GPa: modes {np.round(r['f_modes']).astype(int)} Hz, closing pressure (no lip) {r['p_close'] / 1000:.1f} kPa")
