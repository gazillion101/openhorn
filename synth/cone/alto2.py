"""Alto model v2: bore of alto.py (cone, tone holes, sqrt(f) wall loss, bell/hole radiation) driven by the
distributed reed of reed.py (tapered beam modes, curved lay contact, lip pad). See those files for the physics."""
import numpy as np, numba
from alto import RHO, C, DT, DX, R0, TAN, VMP, T_HOLE, WK, CK, FIRST, FS, midi_f
import reed as R

SUB = 4                                    # reed substeps per audio sample
K_LAY = 1.0e6                              # lay contact stiffness per node (N/m^1.5)


@numba.njit(cache=True)
def run2(N, hnode, hb, hopen, pm, dlip, a_lo, a_phys, slit,
         om, zeta, Phi, gap, lip, rdx, rwid, k_lip, r_lip, sweep=1.0):
    n = len(pm); nh = len(hnode); M = Phi.shape[0]; K = Phi.shape[1]
    xs = np.arange(N + 1) * DX; xh = (np.arange(N) + 0.5) * DX
    rp = R0 + TAN * xs; rh = R0 + TAN * xh
    Sp = np.pi * rp ** 2; Sh = np.pi * rh ** 2
    cap = Sp * DX
    cap[0] = VMP + Sp[0] * DX / 2; cap[N] = Sp[N] * DX / 2
    Lh = np.zeros(nh); Sho = np.zeros(nh)
    for j in range(nh):
        Sho[j] = np.pi * hb[j] ** 2; Lh[j] = RHO * (T_HOLE + 1.4 * hb[j]) / Sho[j]
        if not hopen[j]: cap[hnode[j]] += Sho[j] * T_HOLE
    sig = a_lo / rh
    a = rp[N]; Se = np.pi * a * a; Rr = RHO * C / Se; Lr = RHO * 0.61 * a / Se
    p = np.zeros(N + 1); u = np.zeros(N); uo = np.zeros(N); Uh = np.zeros(nh)
    KL = len(WK); z = np.zeros((KL, N))
    q = np.zeros(K); qd = np.zeros(K); y = np.zeros(M); v = np.zeros(M); F = np.zeros(M)
    nlip = lip.sum(); kl = k_lip / nlip; rl = r_lip / nlip
    uL = 0.0; last = 0.0; hs = rdx / 1.0; h = DT / SUB
    out = np.zeros(n); pmp = np.zeros(n); tip = np.zeros(n)
    for k in range(n):
        dp = pm[k] - p[0]; ur = 0.0
        for s in range(SUB):
            for j in range(M):
                yy = 0.0; vv = 0.0
                for m in range(K):
                    yy += Phi[j, m] * q[m]; vv += Phi[j, m] * qd[m]
                y[j] = yy; v[j] = vv
                f = dp * rwid * rdx
                pen = yy - gap[j]
                if pen > 0.0:
                    f -= K_LAY * pen ** 1.5 * max(0.0, 1.0 + 20.0 * vv)
                if lip[j] > 0.0:
                    comp = dlip[k] - yy
                    if comp > 0.0: f += kl * comp - rl * vv
                F[j] = f
            for m in range(K):
                fm = 0.0
                for j in range(M): fm += Phi[j, m] * F[j]
                qd[m] += h * (fm - 2.0 * zeta[m] * om[m] * qd[m] - om[m] * om[m] * q[m])
                q[m] += h * qd[m]
            ht = gap[M - 1] - y[M - 1]; sw = 0.0
            for j in range(M): sw += v[j]
            us = sweep * rwid * rdx * sw               # air pushed into the mouthpiece by the moving reed
            if ht > 0.0: us += slit * ht * np.sqrt(2.0 * abs(dp) / RHO) * (1.0 if dp >= 0 else -1.0)
            ur += us / SUB
        tip[k] = gap[M - 1] - y[M - 1]
        uo[:] = u
        for i in range(N):
            u[i] = (uo[i] * (1 - 0.5 * DT * sig[i]) - DT * Sh[i] / (RHO * DX) * (p[i + 1] - p[i])) / (1 + 0.5 * DT * sig[i])
            if a_phys > 0.0:
                acc = 0.0
                for g in range(KL):
                    acc += CK[g] * (uo[i] - z[g, i]); z[g, i] += DT * WK[g] * (uo[i] - z[g, i])
                u[i] -= DT * a_phys * acc / rh[i]
        rad = 0.0
        for j in range(nh):
            if hopen[j]:
                Uh[j] += DT * (p[hnode[j]] / Lh[j] - (0.25 / hb[j]) * Uh[j])
                rad += Uh[j]
        p[0] += DT * RHO * C * C / cap[0] * (ur - u[0])
        for i in range(1, N):
            p[i] -= DT * RHO * C * C / cap[i] * (u[i] - u[i - 1])
        for j in range(nh):
            if hopen[j]: p[hnode[j]] -= DT * RHO * C * C / cap[hnode[j]] * Uh[j]
        kk = DT * RHO * C * C / cap[N]
        p[N] = (p[N] + kk * (u[N - 1] - uL)) / (1.0 + kk / Rr)
        uL += DT * p[N] / Lr
        rad += uL + p[N] / Rr
        out[k] = (rad - last) / DT; last = rad; pmp[k] = p[0]
    return out, pmp, tip


class Alto2:
    def __init__(self, geom):
        self.N, self.order = geom
        self.hnode = np.array([nd for nd, b in self.order], np.int64)
        self.hb = np.array([b for nd, b in self.order])

    def note(self, midi, pm_env, d_lip=0.6e-3, k_lip=1500.0, r_lip=1.0, a_lo=0.03, a_phys=1.0, slit=12e-3, reed=None, sweep=1.0, **reed_kw):
        """pm_env: mouth pressure (Pa) per sample. d_lip: how far the lip surface is pushed in (m), scalar or per sample."""
        r = reed or R.build(**reed_kw)
        k = FIRST.index(midi); hopen = np.zeros(len(self.order), np.bool_); hopen[:k] = True
        n = len(pm_env); dl = np.broadcast_to(np.asarray(d_lip, float), (n,)).copy()
        dl[:int(0.01 * FS)] *= np.linspace(0, 1, int(0.01 * FS))        # lip comes on over 10 ms
        return run2(self.N, self.hnode, self.hb, hopen, np.asarray(pm_env, float), dl, a_lo, a_phys, slit,
                    r["om"], r["zeta"], r["Phi"], r["gap"], r["lip"], r["dx"], r["width"], k_lip, r_lip, sweep)
