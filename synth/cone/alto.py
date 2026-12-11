"""Alto sax physical model, v1: one conical body with tone holes, reed + lay, bell and hole radiation.
- Bore: Webster equation, staggered finite differences (pressure at nodes, volume flow between).
- Losses: a/r (flat) + b/r * spatial diffusion of flow (grows ~f^2); the optimiser blends them.
- Tone holes: open = air mass (inertance) at its node, radiating; closed = extra volume at its node.
- Bell: radiation R (escape, high f) parallel L (end mass, low f). Sound = d/dt of all radiated flows.
- Tuning: input impedance of the same discretised bore by transfer matrices; holes placed and sized so the
  first impedance peak lands on each note of the first register (concert Db3 = written low Bb .. E4 = C#5).
Not a copy of any maker's horn: generic proportions (cone angle, hole/bore ratio, chimney height)."""
import numpy as np, numba

RHO, C = 1.2, 343.0
FS = 96000
DT = 1 / FS
DX = C * DT / 0.9
R0, TAN = 6.0e-3, 0.032                       # bore radius at the mouthpiece end, cone half-angle tangent
X0 = R0 / TAN                                 # missing apex length
VMP = np.pi * R0 ** 2 * X0 / 3                # mouthpiece volume = volume of the missing apex
T_HOLE = 4.0e-3                               # chimney height
APEX_Q = 30.0                                 # damping of the cone-tip resonances in the mouthpiece model
FIRST = list(range(49, 65))
# boundary-layer wall loss ~ sqrt(f)/r as 5 relaxation sections (fit to 0.0203 sqrt(f) over 60 Hz-8 kHz, <14 % error)
WK = 2 * np.pi * np.array([60., 250., 1000., 4000., 12000.])
CK = np.array([0.2588, 0.0897, 0.5224, 0.5058, 1.8241])                   # MIDI concert Db3 .. E4: bell note + 15 holes


PITCH = 0          # semitones this horn sounds above the alto with the same fingering (spec/HornFile.agda; soprano 7, tenor -5)


def midi_f(m): return 440.0 * 2 ** ((m - 69 + PITCH) / 12)


BORE = (R0, TAN, T_HOLE)                    # default bore: (radius at the mouthpiece end, cone tangent, chimney height)


# A bore is either the tuple above (a straight cone) or a dict: {"profile": [[x, r], ...] (metres from the mouthpiece end,
# piecewise linear, continued with its last slope), "t_hole": chimney height, optional "x0", "vmp"}: any shape of tube.
# x0 and vmp describe the mouthpiece: the length and volume of the cone tip it stands for (default: the tip of the first section).
def radius(x, bore=BORE):
    if isinstance(bore, dict):
        P = np.asarray(bore["profile"], float); xs, rs = P[:, 0], P[:, 1]; x = np.asarray(x, float)
        r = np.interp(x, xs, rs); sl = (rs[-1] - rs[-2]) / (xs[-1] - xs[-2])
        return np.where(x > xs[-1], rs[-1] + sl * (x - xs[-1]), r)
    return bore[0] + bore[1] * x


def mouthpiece(bore):
    """-> (x0, vmp, chimney height)"""
    if isinstance(bore, dict):
        P = bore["profile"]
        if "x0" in bore: x0 = bore["x0"]
        elif P[1][1] > P[0][1]: x0 = P[0][1] * (P[1][0] - P[0][0]) / (P[1][1] - P[0][1])
        else: raise ValueError("the bore does not widen at the mouthpiece end: give the mouthpiece's x0 (and vmp)")
        return x0, bore.get("vmp", np.pi * P[0][1] ** 2 * x0 / 3), bore["t_hole"]
    x0 = bore[0] / bore[1]; return x0, np.pi * bore[0] ** 2 * x0 / 3, bore[2]


def air(bore):
    """Speed of sound and density of the air in the bore at its temperature ("air_c" degrees Celsius in a bore dict;
    20 degrees otherwise: C and RHO). spec/HornFile.agda accepts 0 to 45 degrees. The cell length DX does not change."""
    k = (273.15 + (bore.get("air_c", 20.0) if isinstance(bore, dict) else 20.0)) / 293.15
    return C * np.sqrt(k), RHO * (1.0 / k)


def end_corr(bore):
    """Bell end correction as a fraction of the end radius ("end_corr" in a bore dict; 0.61, a plain pipe end, otherwise).
    spec/HornFile.agda accepts 0.05 to 1."""
    return bore.get("end_corr", 0.61) if isinstance(bore, dict) else 0.61


def listen_delays(bore, hnode, N):
    """Travel-time delays (samples) to a distant listener for each hole and, last, the bell: "listen" in a bore dict is
    the listener's direction in degrees from the bore's axis (0 = looking back along the tube from beyond the bell).
    None at 90 degrees or when not given: everything is heard at once. spec/HornFile.agda accepts 0 to 180."""
    deg = bore.get("listen", 90.0) if isinstance(bore, dict) else 90.0
    if deg == 90.0: return None
    cs = np.cos(deg * np.pi / 180.0); xs = np.array([k * DX * cs for k in list(hnode) + [N]])
    return (max(N * DX * cs, 0.0) - xs) / air(bore)[0] / DT      # the end of the bore nearest the listener arrives first


def reed_span(bore):
    """Cells from the tip that the reed spans ("reed_span" in a bore dict; 1, a point reed, otherwise). spec/HornFile.agda."""
    return int(bore.get("reed_span", 1)) if isinstance(bore, dict) else 1


def closed_chimney(bore):
    """Height of the air column a closed tone hole adds to the bore. "t_hole" is the acoustic length of an open hole
    (chimney plus the end correction of the pad standing over it); a closed hole holds only the chimney itself: "t_closed"."""
    return bore.get("t_closed", bore["t_hole"]) if isinstance(bore, dict) else bore[2]


def bore_arrays(bore, N):
    """Radii at the N + 1 nodes and the N cell centres. For a cone: exactly the formulas the engines always used."""
    if isinstance(bore, dict):
        rp = np.asarray(radius(np.arange(N + 1) * DX, bore), float); xh = (np.arange(N) + 0.5) * DX; rh = np.asarray(radius(xh, bore), float)
        # "bends": [[x_from, x_to, centre-line radius of the bend], ...]. In a bent duct the air moves as if it had less
        # inertia (it favours the inside of the curve) while the volume stays: inertance times B^2 / (2 (1 - sqrt(1 - B^2))),
        # B = bore radius / bend radius (Nederveen). The engines take inertance from the cell radii and volume from the node
        # radii, so only the cell radii change.
        for x1, x2, R in bore.get("bends", []):
            m = (xh >= x1) & (xh <= x2); B = np.minimum(rh[m] / R, 0.95)
            rh[m] = rh[m] / np.sqrt(B ** 2 / (2 * (1 - np.sqrt(1 - B ** 2))))
        return rp, rh
    return bore[0] + bore[1] * (np.arange(N + 1) * DX), bore[0] + bore[1] * ((np.arange(N) + 0.5) * DX)


# ---------------------------------------------------------------- impedance (for tuning)
def y_mouthpiece(w, apex=0, bore=BORE):
    """Admittance of the mouthpiece. apex = 0: a plain volume equal to the missing cone tip (right only at low frequency).
    apex = n: the missing tip itself, as its first n resonances (n pi c / X0) plus the remaining volume; with this the
    truncated cone keeps the resonances of a complete cone, so octaves and twelfths stay aligned for every fingering."""
    x0, vmp, _ = mouthpiece(bore)
    Y = 0.0; used = 0.0
    for n in range(1, apex + 1):
        Vn = vmp * 6 / (np.pi ** 2 * n ** 2); used += Vn; wn = n * np.pi * C / x0
        Y = Y + 1j * w * Vn / (RHO * C ** 2) / (1 - (w / wn) ** 2 + 1j * w / (wn * APEX_Q))
    return Y + 1j * w * (vmp - used) / (RHO * C ** 2)


@numba.njit(cache=True)
def _zin(freqs, N, nodes, bs, opens, apex, rhs, a, x0, vmp, th, tc, c, rho, ec):
    nf = len(freqs); Z = np.empty(nf, np.complex128)
    hole = np.full(N + 1, -1, np.int64)
    for j in range(len(nodes)): hole[nodes[j]] = j
    Se = np.pi * a ** 2; R = rho * c / Se; L = rho * ec * a / Se
    for q in range(nf):
        f = freqs[q]; w = 2 * np.pi * f; fr_ = max(f, 1.0); sq = np.sqrt(fr_)
        z = 1j * w * L * R / (R + 1j * w * L)
        for i in range(N - 1, -1, -1):          # cell i spans node i .. i+1
            rh = rhs[i]
            k = w / c * (1 + 1.65e-3 / (rh * sq)) - 1j * 2.96e-5 * sq / rh          # Keefe approx.
            Zc = rho * c / (np.pi * rh ** 2); cs = np.cos(k * DX); sn = np.sin(k * DX)
            z = (z * cs + 1j * Zc * sn) / (1j * z * sn / Zc + cs)
            j = hole[i]
            if j >= 0:                           # shunt at node i
                Sh = np.pi * bs[j] ** 2
                Y = 1 / (1j * w * rho * (th + 1.4 * bs[j]) / Sh) if opens[j] else 1j * w * Sh * tc / (rho * c ** 2)
                z = 1 / (1 / z + Y)
        Y = 0j; used = 0.0                       # mouthpiece (y_mouthpiece)
        for n in range(1, apex + 1):
            Vn = vmp * 6 / (np.pi ** 2 * n ** 2); used += Vn; wn = n * np.pi * c / x0
            Y += 1j * w * Vn / (rho * c ** 2) / (1 - (w / wn) ** 2 + 1j * w / (wn * APEX_Q))
        Y += 1j * w * (vmp - used) / (rho * c ** 2)
        Z[q] = 1 / (1 / z + Y)
    return Z


def zin(freqs, N, holes, n_open, a_lo=0.25, apex=0, bore=BORE):
    """Input impedance of the discretised bore with N cells; holes = list of (node, b); the lowest n_open open."""
    nodes = np.array([nd for nd, _ in holes], np.int64); bs = np.array([b for _, b in holes], np.float64)
    opens = np.arange(len(holes)) >= len(holes) - n_open
    if len(nodes) and (nodes.min() < 0 or nodes.max() > N): raise ValueError("hole outside the bore")
    rp, rh = bore_arrays(bore, N); x0, vmp, th = mouthpiece(bore)
    return _zin(np.asarray(freqs, np.float64), N, nodes, bs, opens, apex, rh, rp[N], x0, vmp, th, closed_chimney(bore), *air(bore), end_corr(bore))


def peaks2(N, holes, n_open, f_guess, apex=0, bore=BORE):
    """first two impedance peaks at/above ~0.8 f_guess."""
    f = np.linspace(0.75 * f_guess, 2.4 * f_guess, 1400); z = np.abs(zin(f, N, holes, n_open, apex=apex, bore=bore))
    pk = [i for i in range(1, len(f) - 1) if z[i] > z[i - 1] and z[i] > z[i + 1] and z[i] > 0.05 * z.max()]
    return [f[i] for i in pk[:2]], [z[i] for i in pk[:2]]


def peak(N, holes, n_open, f_guess, apex=0, bore=BORE, n1=600):
    f = np.linspace(0.7 * f_guess, 1.35 * f_guess, n1); z = np.abs(zin(f, N, holes, n_open, apex=apex, bore=bore))
    i = int(np.argmax(z)); lo, hi = f[max(i - 1, 0)], f[min(i + 1, len(f) - 1)]
    f2 = np.linspace(lo, hi, 200 if n1 == 600 else 60); return f2[int(np.argmax(np.abs(zin(f2, N, holes, n_open, apex=apex, bore=bore))))]


def tune(ratio=0.7, passes=3, verbose=False, align=True, apex=0, bmin=0.25, span=25, bmax=0.98, bore=BORE, quick=False, length=None, calibrate=("end_corr", "vmp"), radii=None, start=None, voicing=None):
    """quick: coarser impedance sweeps and bisection (a few cents; for geometry searches).
    length (m): the tube is that long and is not cut; the lowest note is brought to pitch by the bell end correction
    and, if that is not enough, by the mouthpiece volume (bore must be a dict; its "end_corr" / "vmp" are updated).
    radii: the 15 hole radii of a real instrument, bell upward (m): each hole goes where the radius it needs to be in
    tune is closest to its real one (instead of where the octave is best aligned); bmin / bmax still bound it.
    calibrate: which of the two may move, in order; ("vmp",) leaves the bell alone and tunes as a player does on the cork.
    Bell length for Db3, then holes bottom-up; holes listed from the bell end upward (holes[-1] = highest)."""
    holes = []                                  # bell-end first; list order in zin: lowest n_open are the LAST? -> keep explicit
    n1 = 150 if quick else 600
    X0 = mouthpiece(bore)[0]; radius = lambda x: float(globals()["radius"](x, bore))
    N = int((C / (2 * midi_f(FIRST[0])) - X0) / DX)
    order = [tuple(o) for o in start] if start else []   # holes from bell upward; start: a horn's holes to begin from (their closed chimneys then count from the first pass)
    for p in range(passes):
        have = p > 0 or bool(start)
        def H(n_open):                          # holes as (node,b), open = the n_open lowest (closest to the bell)
            return [(nd, b) for nd, b in order][::-1], n_open
        # bell note, all holes closed
        if length is not None:
            N = int(round(length / DX)); t0 = midi_f(FIRST[0]) * (2 ** (voicing[0] / 1200) if voicing is not None else 1.0)   # the bell note is voiced too (by what calibrates it)
            def fbell(key, v):
                bore[key] = v; return peak(N, H(0)[0], 0, t0, apex, bore, n1)
            def solve(key, lo, hi, up=False):     # the note rises as the value falls (up: as it rises, the air temperature)
                if (fbell(key, lo) < t0) != up: bore[key] = lo; return False
                if (fbell(key, hi) > t0) != up: bore[key] = hi; return False
                for _ in range(20):
                    v = (lo + hi) / 2
                    if (fbell(key, v) > t0) != up: lo = v
                    else: hi = v
                bore[key] = (lo + hi) / 2; return True
            if p == 0: vmp0 = bore["vmp"]
            done = False
            for key in calibrate:                 # in the order given; the next one only if the one before runs out of range
                done = solve(key, 0.05, 1.0) if key == "end_corr" else solve(key, 0.0, 45.0, up=True) if key == "air_c" else solve("vmp", 0.3 * vmp0, 2.0 * vmp0)
                if done: break
            if not done: raise ValueError("this tube cannot be brought to its lowest note with " + " or ".join(calibrate))
        for _ in range(60 if length is None else 0):
            hs, _ = H(0); f = peak(N, hs, 0, midi_f(FIRST[0]), apex, bore, n1)
            if abs(1200 * np.log2(f / midi_f(FIRST[0]))) < 2: break
            N += 1 if f > midi_f(FIRST[0]) else -1
        new = []
        for k, m in enumerate(FIRST[1:], start=1):
            target = midi_f(m) * (2 ** (voicing[k] / 1200) if voicing is not None else 1.0); prev = new[-1][0] if new else N   # voicing: cents each hole's resonance is set off its note, so that the note plays in tune
            cur = order[k - 1] if have else None
            def pitch(node, b):
                trial = new + [(node, b)] + (order[k:] if have else [])
                hs = trial[::-1]; return peak(N, hs, k, target, apex, bore, n1)
            # node: walk up from the previous hole until the pitch passes the target with the nominal radius
            node = (cur[0] if cur else prev - 2)
            while node > 10 and pitch(node, ratio * radius(node * DX)) < target: node -= 1
            while node < prev - 1 and pitch(node + 1, ratio * radius((node + 1) * DX)) >= target: node += 1
            def fit_b(nd):                        # radius bisection at node nd -> f1 on target
                lo, hi = bmin * radius(nd * DX), bmax * radius(nd * DX)
                if pitch(nd, lo) > target or pitch(nd, hi) < target: return None
                for _ in range(12 if quick else 22):
                    b = (lo + hi) / 2
                    if pitch(nd, b) > target: hi = b
                    else: lo = b
                return (lo + hi) / 2
            if radii is not None:                 # a real instrument's hole sizes: only the place is ours to find
                best = None
                for nd in range(max(node - 25, 12), min(node + span, prev - 1)):
                    b = fit_b(nd)
                    if b is not None and (best is None or abs(b - radii[k - 1]) < best[0]): best = (abs(b - radii[k - 1]), nd, b)
                new.append((best[1], best[2]) if best else (node, fit_b(node)))
            elif align:                           # second condition: octave resonance at 2:1 (makers' alignment)
                best = None
                for nd in range(max(node - 25, 12), min(node + span, prev - 1)):
                    b = fit_b(nd)
                    if b is None: continue
                    trial = new + [(nd, b)] + (order[k:] if have else [])
                    fs2, _ = peaks2(N, trial[::-1], k, target, apex, bore)
                    if len(fs2) < 2: continue
                    e = abs(1200 * np.log2(fs2[1] / fs2[0] / 2))
                    if best is None or e < best[0]: best = (e, nd, b)
                new.append((best[1], best[2]) if best else (node, fit_b(node)))
            else:
                new.append((node, fit_b(node)))
        order = new
        if verbose:
            err = [1200 * np.log2(peak(N, order[::-1], k, midi_f(m), apex, bore) / midi_f(m)) for k, m in enumerate(FIRST)]
            inh = []
            for k, m in enumerate(FIRST):
                fs2, zs = peaks2(N, order[::-1], k, midi_f(m), apex, bore)
                inh.append((1200 * np.log2(fs2[1] / fs2[0] / 2), zs[1] / zs[0]) if len(fs2) > 1 else (np.nan, np.nan))
            print(f"pass {p}: N={N} ({N * DX + X0:.3f} m full cone), max tuning error {max(map(abs, err)):.1f} c")
            print("   octave alignment (c):", " ".join(f"{a:+.0f}" for a, _ in inh))
            print("   Z2/Z1:               ", " ".join(f"{z:.2f}" for _, z in inh))
    return N, order                             # order[k] = hole opened for note FIRST[k+1] (bell upward)



def add_palm(N, order, bore, radii, apex=0, bmin=0.4, bmax=0.98, n1=600, voicing=None):
    """Palm-key holes above the 15 of the first register (spec/WxControl.agda): each adds one note on top of the second
    register, 77 upward, played with every hole below it open. A palm note is the second resonance of its fingering, so
    each hole is placed where that resonance is on the note with a radius as near the measured one as the bounds allow
    (radii: bell upward, m). Returns the longer order."""
    order = list(order)
    for j, real in enumerate(radii):
        k = len(order) + 1; target = midi_f(77 + j) * (2 ** (voicing[j] / 1200) if voicing is not None else 1.0); prev = order[-1][0]; rad = lambda nd: float(radius(nd * DX, bore))
        def pitch(nd, b): return peak(N, (order + [(nd, b)])[::-1], k, target, apex, bore, n1)
        best = None
        for nd in range(prev - 1, 8, -1):
            lo, hi = bmin * rad(nd), bmax * rad(nd)
            if pitch(nd, lo) > target: break                     # even the smallest hole here is sharp: too far up
            if pitch(nd, hi) < target: continue                  # even the largest is flat: not far enough
            for _ in range(22):
                b = (lo + hi) / 2
                if pitch(nd, b) > target: hi = b
                else: lo = b
            b = (lo + hi) / 2
            if best is None or abs(b - real) < best[0]: best = (abs(b - real), nd, b)
        if best is None: raise ValueError(f"no place for palm hole {j + 1}")
        order.append((best[1], best[2]))
    return order


# ---------------------------------------------------------------- time domain
@numba.njit(cache=True)
def run(N, hnode, hb, hopen0, pm, H, wr, qr, pM, a_lo, a_hi, wid, drive_flow=False, a_phys=0.0, sched_t=None, sched_open=None, napex=0, hole_nl=0.0, lay=0.0, rnoise=0.0, layc=0.0, rp=None, rh=None, X0=R0 / TAN, VMP=VMP, T_HOLE=T_HOLE, T_CLOSED=-1.0, c=C, rho=RHO, ec=0.61, ldel=None, rspan=1, rfrac=0.0, kc=0.0):
    """kc > 0: the reed's contact with the facing as Colinot et al. 2021 (rt Params::contact_kc), in place of lay and layc.
    drive_flow: pm is a volume flow injected at the mouthpiece (no reed) -> p[0] gives the input impedance."""
    n = len(pm); nh = len(hnode); hopen = hopen0.copy(); si = 0
    xs = np.arange(N + 1) * DX; xh = (np.arange(N) + 0.5) * DX
    if rp is None: rp = R0 + TAN * xs; rh = R0 + TAN * xh
    if T_CLOSED < 0.0: T_CLOSED = T_HOLE
    Sp = np.pi * rp ** 2; Sh = np.pi * rh ** 2
    cap = Sp * DX
    cap[0] = VMP + Sp[0] * DX / 2; cap[N] = Sp[N] * DX / 2
    # missing cone tip as its first napex resonances (see y_mouthpiece); the rest of its volume stays lumped at node 0
    aV = np.zeros(max(napex, 1)); aL = np.zeros(max(napex, 1)); aR = np.zeros(max(napex, 1)); aq = np.zeros(max(napex, 1)); ap = np.zeros(max(napex, 1))
    for m in range(napex):
        aV[m] = VMP * 6 / (np.pi ** 2 * (m + 1) ** 2); wn = (m + 1) * np.pi * c / X0
        aL[m] = rho * c * c / (wn * wn * aV[m]); aR[m] = wn * aL[m] / APEX_Q; cap[0] -= aV[m]
    Lh = np.zeros(nh); Sho = np.zeros(nh)
    for j in range(nh):
        Sho[j] = np.pi * hb[j] ** 2; Lh[j] = rho * (T_HOLE + 1.4 * hb[j]) / Sho[j]
        if not hopen[j]: cap[hnode[j]] += Sho[j] * T_CLOSED
    sig = a_lo / rh; beta = np.minimum(0.2, a_hi * 1e-3 / rh)
    a = rp[N]; Se = np.pi * a * a; Rr = rho * c / Se; Lr = rho * ec * a / Se
    p = np.zeros(N + 1); u = np.zeros(N); uo = np.zeros(N); Uh = np.zeros(nh)
    K = len(WK); z = np.zeros((K, N))
    y = 0.0; v = 0.0; uL = 0.0; last = 0.0
    rs = 12345
    out = np.zeros(n); pmp = np.zeros(n)
    # ldel: listening direction other than square-on: travel-time delay in samples of each hole and, last, of the bell
    ring = np.zeros(1); rpos = 0; nring = 0
    if ldel is not None:
        nring = int(np.floor(ldel.max())) + 3; ring = np.zeros(nring)
    mu = pM / H / wr ** 2
    kstop = 100.0                              # stiffness of the end stop, in units of the reed's own
    if lay > 0.0 or layc > 1.0: kstop = min(100.0, (1.4 / (wr * DT)) ** 2)     # kept inside what the time step can carry
    for k in range(n):
        if sched_t is not None and si < len(sched_t) and k == sched_t[si]:      # fingering change: pads open / close
            for j in range(nh):
                if sched_open[si, j] and not hopen[j]: cap[hnode[j]] -= Sho[j] * T_CLOSED
                if hopen[j] and not sched_open[si, j]: cap[hnode[j]] += Sho[j] * T_CLOSED; Uh[j] = 0.0
                hopen[j] = sched_open[si, j]
            si += 1
        if rspan == 1 and rfrac == 0.0: dp = pm[k] - p[0]            # the reed feels the pressure at the tip, or the mean over the cells it spans (spec/HornFile.agda)
        else:                                       # rfrac: the lip's place gives a span of rspan whole cells and this much of the next (rt Params::lip_pos)
            pb = 0.0
            for i in range(rspan): pb += p[i]
            dp = pm[k] - pb / rspan if rfrac == 0.0 else pm[k] - (pb + rfrac * p[rspan]) / (rspan + rfrac)
        # lay > 0: the reed rolls onto the curved facing once it is half closed (uniform beam, uniform pressure, facing of
        # constant curvature): spring force K*y up to H/2, then K*H^2/(4*gap); near full closure it continues as a straight line (end stop)
        ys = y
        if kc > 0.0: pass
        elif lay > 0.0 and y > 0.5 * H:
            gap = H - y; gm = 0.5 * H / np.sqrt(kstop)
            ys = H * H / (4.0 * gap) if gap > gm else H * H / (4.0 * gm) + kstop * (gm - gap)
        # layc > 1: the usual lumped form of the same thing for a reed that does shut: extra contact force growing with the
        # square of the travel past half closure, sized so the reed closes at layc times the linear closing pressure
        if kc == 0.0 and lay == 0.0 and layc > 1.0 and y > 0.5 * H:
            q = (min(y, H) - 0.5 * H) / (0.5 * H); ys = y + (layc - 1.0) * H * q * q
        f = dp / mu - qr * wr * v - wr * wr * ys
        if kc > 0.0:
            if y > H: f -= kc * wr * wr * (y - H) ** 2 / H
        elif lay == 0.0 and y > H: f -= kstop * wr * wr * (y - H)
        v += DT * f; y += DT * v
        h = H - y; ur = 0.0
        if drive_flow: ur = pm[k]
        elif h > 0.0: ur = wid * h * np.sqrt(2.0 * abs(dp) / rho) * (1.0 if dp >= 0 else -1.0)
        if rnoise > 0.0:                       # turbulence in the jet through the reed gap: the flow fluctuates by a fraction rnoise (rms)
            rs = (rs * 1103515245 + 12345) % 2147483648; ur *= 1.0 + rnoise * (rs / 1073741824.0 - 1.0) * 1.7320508075688772
        uo[:] = u
        for i in range(N):
            d2 = 0.0
            if i > 0 and i < N - 1: d2 = uo[i + 1] - 2 * uo[i] + uo[i - 1]
            u[i] = (uo[i] * (1 - 0.5 * DT * sig[i]) - DT * Sh[i] / (rho * DX) * (p[i + 1] - p[i])) / (1 + 0.5 * DT * sig[i]) + beta[i] * d2
            if a_phys > 0.0:                    # sqrt(f) wall loss: sum_k c_k * highpass_k(u) / r
                acc = 0.0
                for q in range(K):
                    acc += CK[q] * (uo[i] - z[q, i]); z[q, i] += DT * WK[q] * (uo[i] - z[q, i])
                u[i] -= DT * a_phys * acc / rh[i]
        rad = 0.0
        for j in range(nh):
            if hopen[j]:
                # hole_nl: jet loss at the hole, pressure drop = hole_nl * rho * v|v| (negligible in wide tone holes, large in
                # a narrow register vent; Szwarcberg et al. 2024 find it decisive for the second register)
                Uh[j] += DT * (p[hnode[j]] / Lh[j] - (a_lo / hb[j]) * Uh[j] - hole_nl * rho * Uh[j] * abs(Uh[j]) / (Sho[j] * Sho[j] * Lh[j]))
                if nring == 0: rad += Uh[j]
                else:
                    d = int(np.floor(ldel[j])); f = ldel[j] - d
                    ring[(rpos + d) % nring] += (1.0 - f) * Uh[j]; ring[(rpos + d + 1) % nring] += f * Uh[j]
        qa = 0.0
        for m in range(napex):
            aq[m] += DT * (p[0] - ap[m] - aR[m] * aq[m]) / aL[m]; ap[m] += DT * rho * c * c / aV[m] * aq[m]; qa += aq[m]
        ur0 = ur if (rspan == 1 and rfrac == 0.0) else ur / rspan if rfrac == 0.0 else ur / (rspan + rfrac)      # and its flow comes in there, evenly
        p[0] += DT * rho * c * c / cap[0] * (ur0 - u[0] - qa)
        for i in range(1, N):
            p[i] -= DT * rho * c * c / cap[i] * (u[i] - u[i - 1])
        for i in range(1, rspan):
            p[i] += DT * rho * c * c / cap[i] * ur0
        if rfrac > 0.0: p[rspan] += DT * rho * c * c / cap[rspan] * (rfrac * ur0)
        for j in range(nh):
            if hopen[j]: p[hnode[j]] -= DT * rho * c * c / cap[hnode[j]] * Uh[j]
        kk = DT * rho * c * c / cap[N]
        p[N] = (p[N] + kk * (u[N - 1] - uL)) / (1.0 + kk / Rr)
        uL += DT * p[N] / Lr
        if nring == 0: rad += uL + p[N] / Rr
        else:
            d = int(np.floor(ldel[nh])); f = ldel[nh] - d; q = uL + p[N] / Rr
            ring[(rpos + d) % nring] += (1.0 - f) * q; ring[(rpos + d + 1) % nring] += f * q
            rad = ring[rpos]; ring[rpos] = 0.0; rpos = (rpos + 1) % nring
        out[k] = (rad - last) / DT; last = rad; pmp[k] = p[0]
    return out, pmp


class Alto:
    def __init__(self, geom, apex=0, hole_nl=0.0, lay=0.0, bore=BORE):
        self.bore = bore if isinstance(bore, dict) else tuple(bore); self.N, self.order = geom; self.apex = apex; self.hole_nl = hole_nl; self.lay = lay; self.rnoise = 0.0; self.layc = 0.0; self.vents = {}   # vents: note -> (node, radius), second register
        self.hnode = np.array([nd for nd, b in self.order], np.int64)
        self.hb = np.array([b for nd, b in self.order])

    def lip(self, pos, fr, qr):
        """Where the lip presses (rt Params::lip_pos): -> reed resonance, lip damping, whole cells and fraction of the span.
        The caller scales the closing pressure and the blowing pressure by 1 / pos^2 (the reed's stiffness)."""
        sp = reed_span(self.bore)
        if pos == 1.0 or sp == 1: return fr if pos == 1.0 else fr / pos, qr if pos == 1.0 else qr / pos, sp, 0.0
        s = min(max(sp * pos, 1.0), self.N - 2.0); return fr / pos, qr / pos, int(np.floor(s)), float(s - np.floor(s))

    def note(self, midi, pm_env, H=0.5e-3, fr=1800.0, qr=0.3, pM=3500.0, a_lo=0.25, a_hi=0.5, wid=12e-3, a_phys=0.0, lip_pos=1.0):
        hnode, hb = self.hnode, self.hb
        if midi in FIRST:
            k = FIRST.index(midi)
        else:                                        # second register: fingering of the note an octave below from D up, plus its vent
            k = midi - 61; nd, b = self.vents[midi]
            hnode = np.append(hnode, np.int64(nd)); hb = np.append(hb, b)
        hopen = np.zeros(len(hnode), np.bool_); hopen[:k] = True
        if midi not in FIRST: hopen[-1] = True
        fr, qr, sp, sf = self.lip(lip_pos, fr, qr)
        return run(self.N, hnode, hb, hopen, pm_env, H, 2 * np.pi * fr, qr, pM, a_lo, a_hi, wid, False, a_phys, None, None, self.apex, self.hole_nl, self.lay, self.rnoise, self.layc, *bore_arrays(self.bore, self.N), *mouthpiece(self.bore), closed_chimney(self.bore), *air(self.bore), end_corr(self.bore), listen_delays(self.bore, hnode, self.N), sp, sf)

    def phrase(self, notes, pm_env, H=0.5e-3, fr=1800.0, qr=0.3, pM=3500.0, a_lo=0.25, a_hi=0.0, wid=12e-3, a_phys=0.0):
        """notes: [(midi, start_seconds), ...] slurred: the fingering changes at each start; breath = pm_env."""
        def fing(m):
            h = np.zeros(len(self.order), np.bool_); h[:FIRST.index(m)] = True; return h
        st = np.array([int(t * FS) for _, t in notes[1:]], np.int64); so = np.array([fing(m) for m, _ in notes[1:]])
        if len(st) == 0: st = np.zeros(0, np.int64); so = np.zeros((0, len(self.order)), np.bool_)
        return run(self.N, self.hnode, self.hb, fing(notes[0][0]), pm_env, H, 2 * np.pi * fr, qr, pM, a_lo, a_hi, wid, False, a_phys, st, so, self.apex, self.hole_nl, self.lay, self.rnoise, self.layc, *bore_arrays(self.bore, self.N), *mouthpiece(self.bore), closed_chimney(self.bore), *air(self.bore), end_corr(self.bore), listen_delays(self.bore, self.hnode, self.N), reed_span(self.bore))


if __name__ == "__main__":
    import json, time, sys
    t = time.time(); N, order = tune(verbose=True)
    print(f"tuned in {time.time() - t:.0f}s; holes (distance from mouthpiece tip of cone [m], diameter [mm]):")
    for k, (nd, b) in enumerate(order):
        print(f"  {k + 1:2d} for MIDI {FIRST[k + 1]}: x={nd * DX + X0:.3f}  d={2000 * b:.1f}  (bore d {2000 * radius(nd * DX):.1f})")
    json.dump(dict(N=N, order=[[int(a), float(b)] for a, b in order]), open(sys.argv[1] if len(sys.argv) > 1 else "cone/alto_geom.json", "w"))
