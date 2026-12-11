"""A reference: the saxophone model of Colinot, Vergez, Guillemain and Doc, "Multistability of saxophone oscillation
regimes and its influence on sound production", Acta Acustica 5, 33 (2021), rebuilt from the paper, to check our
engine's reed against a published model on the same resonator.

Model (their eqs. 4-13, dimensionless: p = p^/pM, u = Zc u^/pM, x = x^/H, closed at x = -1):
    x''/wr^2 + qr/wr x' + x = p - gamma + Kc min(x + 1, 0)^2
    u = zeta max(x + 1, 0) sign(gamma - p) sqrt|gamma - p|          (no flow from the reed's own motion)
    p_n' - s_n p_n = C_n u,   p = 2 sum Re p_n                      (the measured input impedance, 8 modes)
Values (their Table 1): zeta 0.6, qr 1, wr 4224 rad/s, Kc 100; the resonator: their Table 2, written low D#
of an alto (heard F#3, 185 Hz). The breath rises as their eq. 17: gamma(t) = gamma_f / 2 (1 + tanh((t - 5 tau)/tau)).
They integrate at 176.4 kHz with a finite-difference scheme (their ref. 42); here the modes are advanced exactly
for a flow held linear over the step, the flow is solved implicitly with them, and the reed by semi-implicit Euler.
Their contact regularisation (eta) is left out: they note time-domain synthesis does not need it.

Checks against the paper (run as a script): the oscillation threshold on a slow rise (their H1, gamma ~ 0.4), and
the regime maps of their Fig. 6 (first register for gamma_f 0.6; mostly second register for 0.65-0.72 except for rise
times near one period of the note; first register for gamma_f 1.0-1.2 with fast rises).
usage: colinot2021.py [check|map GAMMA_LIST TAU_LIST]"""
import sys, numpy as np, numba

FS = 176400.0
C_D = np.array([176.1, 470.5, 649.4, 328.7, 541.5, 224.9, 382.2, 409.9])
S_D = np.array([-17.59 + 1195j, -35.50 + 2483j, -65.30 + 3727j, -269.34 + 4405j, -70.32 + 5153j, -166.0 + 6177j,
                -94.49 + 6749j, -116.5 + 7987j])
REED = dict(zeta=0.6, qr=1.0, wr=4224.0, kc=100.0)


@numba.njit(cache=True)
def run(C, s, gam, zeta, qr, wr, kc, fs, layc=0.0, kstop=0.0):
    """gam: blowing pressure per sample. Returns p (mouthpiece pressure, dimensionless) and x (reed).
    layc > 0 swaps their contact for our engine's (rt/src/engine.rs Voice::step, lay 0, lay_c > 1): the spring stiffens
    from half closure, by (layc - 1) q^2 with q the travel past half closure over half the opening, and past closure a
    linear stop of kstop times the reed's stiffness."""
    n = len(gam); dt = 1.0 / fs; M = len(C)
    E = np.exp(s * dt)
    # exact step of p' = s p + C u for u linear over the step: p1 = E p0 + C (a u0 + b u1)
    a = np.empty(M, np.complex128); b = np.empty(M, np.complex128)
    for k in range(M):
        z = s[k] * dt
        # with u(t) = u0 + (u1 - u0) t/dt:  int_0^dt e^{s(dt-t)} u dt = u0 I0 + (u1 - u0) I1/dt
        I0 = (E[k] - 1) / s[k]; I1 = (E[k] - 1 - z) / (s[k] * s[k])
        a[k] = I0 - I1 / dt; b[k] = I1 / dt
    B = 0.0
    for k in range(M): B += 2.0 * (C[k] * b[k]).real
    pm = np.zeros(M, np.complex128); x = 0.0; v = 0.0; u = 0.0; p = 0.0
    P = np.empty(n); X = np.empty(n)
    for i in range(n):
        g = gam[i]
        # reed, driven by the pressure of the last step
        if layc > 0.0:
            xc = -x; q = (min(xc, 1.0) - 0.5) / 0.5
            sp = xc + ((layc - 1.0) * q * q if q > 0.0 else 0.0) + (kstop * (xc - 1.0) if xc > 1.0 else 0.0)
            acc = wr * wr * (p - g + sp) - min(qr * wr, fs) * v
        else:
            c = min(x + 1.0, 0.0)
            acc = wr * wr * (p - g + kc * c * c - x) - qr * wr * v
        v += dt * acc; x += dt * v
        h = zeta * max(x + 1.0, 0.0)
        # modes without the new flow
        P0 = 0.0
        for k in range(M):
            pm[k] = E[k] * pm[k] + C[k] * a[k] * u
            P0 += 2.0 * pm[k].real
        D = g - P0
        if h <= 0.0: un = 0.0
        elif D >= 0.0: un = (-h * h * B + np.sqrt(h ** 4 * B * B + 4 * h * h * D)) / 2
        else: un = -(-h * h * B + np.sqrt(h ** 4 * B * B - 4 * h * h * D)) / 2
        for k in range(M): pm[k] += C[k] * b[k] * un
        p = P0 + B * un; u = un
        P[i] = p; X[i] = x
    return P, X


def rise(gf, tau, T):
    t = np.arange(int(T * FS)) / FS
    return gf / 2 * (1 + np.tanh((t - 5 * tau) / tau))


def regime(P, f1=1195 / (2 * np.pi)):
    """The established regime from the last 0.4 s: 'eq', 'R1', 'R2' or 'QP' (harmonic amplitudes varying)."""
    seg = P[-int(0.4 * FS):]
    if np.sqrt(np.mean((seg - seg.mean()) ** 2)) < 1e-3: return "eq"
    W = np.abs(np.fft.rfft((seg - seg.mean()) * np.hanning(len(seg)), 1 << 18)); f = np.fft.rfftfreq(1 << 18, 1 / FS)
    pk = lambda x: W[(f > x * 0.93) & (f < x * 1.07)].max()
    a1, a2, a3 = pk(f1), pk(2 * f1), pk(3 * f1)
    # quasi-periodic: the envelope of the last 0.4 s still varying
    q = [np.sqrt(np.mean(seg[j:j + 4410] ** 2)) for j in range(0, len(seg) - 4410, 4410)]
    if np.std(q) > 0.05 * np.mean(q): return "QP"
    return "R1" if (a1 > 0.2 * a2 or a3 > 0.2 * a2) else "R2"


def simulate(gf, tau, T=1.5, C=C_D, s=S_D, fs=None, **kw):
    global FS
    r = {**REED, **kw}; f0 = FS; FS = fs or FS
    try: P, X = run(C.astype(np.complex128), s, rise(gf, tau, T), r["zeta"], r["qr"], r["wr"], r["kc"], FS, r.get("layc", 0.0), r.get("kstop", 0.0))
    finally: FS = f0 if fs else FS
    return P, X


if __name__ == "__main__":
    cmd = sys.argv[1] if len(sys.argv) > 1 else "check"
    if cmd == "check":
        # the threshold on a slow rise (their Fig. 4: oscillation starts near gamma 0.45 on a 60 s ramp from 0 to 2)
        T = 20.0; g = np.linspace(0, 0.67, int(T * FS)); P, X = run(C_D.astype(np.complex128), S_D, g, 0.6, 1.0, 4224.0, 100.0, FS)
        env = np.array([np.std(P[j:j + 1764]) for j in range(0, len(P) - 1764, 1764)])
        on = np.argmax(env > 0.05); print(f"slow rise: oscillation from gamma {g[on * 1764]:.3f} (paper: H1 ~0.4, first sound ~0.45)")
        for gf in (0.6, 0.65, 0.7, 1.0, 1.1, 1.2):
            print(f"gamma_f {gf}:", " ".join(f"{tau*1e3:g}ms:{regime(simulate(gf, tau)[0])}" for tau in (1e-4, 1e-3, 3.2e-3, 5.4e-3, 1e-2, 3e-2, 1e-1)), flush=True)
    else:
        G = [float(v) for v in sys.argv[2].split(",")]; TAU = [float(v) for v in sys.argv[3].split(",")]
        for gf in G: print(gf, [regime(simulate(gf, tau)[0]) for tau in TAU], flush=True)
