"""Quick try: a real conical bore + reed, time domain (no VL).
Bore: Webster horn equation on a staggered finite-difference grid (pressure at nodes, volume flow between),
cross-section S(x) from the true geometry. Mouthpiece = a lumped volume replacing the missing cone apex.
Reed: one-mass oscillator closing against the lay (stiff contact), Bernoulli flow through the slit.
Bell: open end (p = 0 after an end correction); sound = d(flow out)/dt. Wall losses ~ 1/radius.
No tone holes yet: each note is a cone cut to length (a "fingering" by length)."""
import numpy as np, numba

RHO, C = 1.2, 343.0


@numba.njit(cache=True)
def run(S_p, S_u, sig, dx, dt, V0, pm, H, w, wr, qr, pM, Rr=0.0, Lr=0.0):
    N = len(S_p) - 1; n = len(pm)
    p = np.zeros(N + 1); u = np.zeros(N); y = 0.0; v = 0.0
    out = np.zeros(n); pmp = np.zeros(n); yy = np.zeros(n); ulast = 0.0; uL = 0.0
    mu = pM / H / wr ** 2                       # reed mass per area, from closing pressure pM = K H
    for k in range(n):
        # reed (y > 0 closes the channel); contact with the lay when y > H
        dp = pm[k] - p[0]
        f = dp / mu - qr * wr * v - wr ** 2 * y
        if y > H: f -= 100.0 * wr ** 2 * (y - H)
        v += dt * f; y += dt * v
        h = H - y
        ur = 0.0
        if h > 0.0:
            ur = w * h * np.sqrt(2.0 * abs(dp) / RHO) * (1.0 if dp >= 0 else -1.0)
        # flow between nodes
        for i in range(N):
            u[i] = (u[i] * (1.0 - 0.5 * dt * sig[i]) - dt * S_u[i] / (RHO * dx) * (p[i + 1] - p[i])) / (1.0 + 0.5 * dt * sig[i])
        # pressures: mouthpiece node carries the mouthpiece volume; open end held at 0
        p[0] += dt * RHO * C ** 2 / V0 * (ur - u[0])
        for i in range(1, N):
            p[i] -= dt * RHO * C ** 2 / (S_p[i] * dx) * (u[i] - u[i - 1])
        if Rr > 0.0:   # bell radiation: R (radiates, high f) in parallel with L (end mass, reflects low f)
            kk = dt * RHO * C ** 2 / (S_p[N] * dx / 2)    # resistor term implicit (its time constant < dt)
            p[N] = (p[N] + kk * (u[N - 1] - uL)) / (1.0 + kk / Rr)
            uL += dt * p[N] / Lr
            uo = uL + p[N] / Rr
        else:
            p[N] = 0.0; uo = u[N - 1]
        out[k] = (uo - ulast) / dt; ulast = uo
        pmp[k] = p[0]; yy[k] = y
    return out, pmp, yy


def bore(kind, L_full, r0=6e-3, tan_t=0.032, fs=96000, rad=True):
    """kind 'cone': truncated cone whose missing apex (length r0/tan) is replaced by an equal mouthpiece volume.
    kind 'cyl': cylinder of radius 7.3 mm (clarinet-like), same physical length, small mouthpiece volume."""
    dt = 1 / fs; dx = C * dt / 0.9
    if kind == "cone":
        x0 = r0 / tan_t; L = L_full - x0; Vmp = np.pi * r0 ** 2 * x0 / 3
        r = lambda x: r0 + tan_t * x
    else:
        L = L_full; Vmp = 2e-6; r = lambda x: 7.3e-3 + 0 * x
    if not rad: L -= 0.6 * r(L)                       # open-end correction (the radiation mass does it otherwise)
    N = int(L / dx); xs = np.arange(N + 1) * dx; xh = (np.arange(N) + 0.5) * dx
    S_p, S_u = np.pi * r(xs) ** 2, np.pi * r(xh) ** 2
    sig = 0.25 / r(xh)                                # wall loss rate (1/s), boundary-layer scaling ~ 1/r
    V0 = Vmp + S_p[0] * dx / 2
    a = r(L); Se = np.pi * a ** 2
    rr = (RHO * C / Se, RHO * 0.61 * a / Se) if rad else (0.0, 0.0)
    return (S_p, S_u, sig, dx, dt, V0), rr


def play(kind, f_target, gamma, dur=1.5, fs=96000, H=0.5e-3, w=12e-3, fr=1800.0, qr=0.5, pM=3500.0, rad=True):
    L_full = C / (2 * f_target) if kind == "cone" else C / (4 * f_target)
    (S_p, S_u, sig, dx, dt, V0), (Rr, Lr) = bore(kind, L_full, fs=fs, rad=rad)
    n = int((dur + 0.3) * fs); t = np.arange(n) / fs
    env = np.clip(t / 0.03, 0, 1) * np.clip((dur - t) / 0.05, 0, 1)
    out, pmp, yy = run(S_p, S_u, sig, dx, dt, V0, gamma * pM * env, H, w, 2 * np.pi * fr, qr, pM, Rr, Lr)
    return out, pmp, fs


def analyse(x, fs):
    seg = x[int(0.6 * fs):int(1.4 * fs)]
    if np.abs(seg).max() < 1e-9: return None
    seg = seg - seg.mean(); ac = np.correlate(seg[:8000], seg[:16000], "valid")[:8001] if False else None
    S = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 19)); f = np.fft.rfftfreq(1 << 19, 1 / fs)
    # f0: strongest of the lowest peaks via harmonic sum
    cand = np.arange(60, 1000, 0.5); hs = [sum(S[np.searchsorted(f, h * c)] for h in range(1, 6)) for c in cand]
    f0 = cand[int(np.argmax(hs))]
    # refine
    b = (f > f0 * 0.97) & (f < f0 * 1.03); f0 = f[b][np.argmax(S[b])]
    H = [S[(f > h * f0 * 0.98) & (f < h * f0 * 1.02)].max() for h in range(1, 9)]
    H = 20 * np.log10(np.array(H) / max(H[0], 1e-20))
    return f0, H
