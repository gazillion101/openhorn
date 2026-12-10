"""A set of kalyukas (калюки): the model file, and its playing test.
The file holds one pipe, that of the lowest key (G3): typical sizes, not a measured instrument (mkrim.py SPEC). Every
key has its own open pipe (spec/WxControl.agda: `overtone` 2, not `stopped`, `scaled`), and the file says `free_blow`
1: the key's note is the pipe's own lowest note, and more breath walks up the pipe's harmonics by the pipe and the jet
themselves (the fourth reading in WxControl.agda).
  ours   the pipe (a 20 mm cylinder 860 mm long, wall 1.5 mm), the opening the lips leave at the top and its acoustic
         length, the jet (window, height, cut, growth, hp) and the breath curve, found by the search in the notes of the
         commit that added this file (soft breath holds the 1st harmonic, more breath steps up 2, 3, 4 ... without falling
         back, for fast and slow attacks); the player is otherwise the fujara's (rt/fujara_v2.json).
  fundamental_hz  the open pipe's own note unscaled, found by playing (`measure`).
usage (from synth/cone/measured, PYTHONPATH=..): python mkkalyuka.py MODEL_OUT.json
OPENHORN_RT: another rt folder whose target/release/replay plays (a build not yet installed)."""
import sys, json, os, subprocess, numpy as np, soundfile as sf
import mkrim as R, clarinet_model as M
if os.environ.get("OPENHORN_RT"): M.RT = os.environ["OPENHORN_RT"]
JET = dict(w=0.0079, h=0.0024, cut=2.19, hp=0.10, growth=0.545, noise=0.02)
def make(f0=191.0, open_part=0.5, emb_len=0.0105, pM=776.0, s0=0.15, wall=1.5e-3, p_thr=None, p_pp=None, p_mf=None, **jet):
    """The breath curve: g(x) = (s0 + (1 - s0) x)^2, flat-bottomed (pressure pM g at breath x); or, given p_thr, p_pp
    and p_mf, the pressures (Pa) at breath 0.03, 0.30 and 0.65 of the full breath, pM at the full breath."""
    j = dict(JET, **jet)
    base = json.load(open(os.path.join(M.HERE, "../../../rt/fujara_v2.json")))
    for k in ("note_voicing", "tune", "harm_db"): base.pop(k, None)
    m = R.rim("kalyuka", base, wall=wall, open_part=open_part, emb_len=emb_len, lip_len=0.0, pM=pM,
              w_min=j["w"], w_max=j["w"], h=j["h"], cut=j["cut"], hp=j["hp"], growth=j["growth"], noise=j["noise"])
    m.pop("half_open", None); m.update(fundamental_hz=f0, free_blow=1.0, jet_ms=0.0, harm_db=[])
    g = lambda x: (s0 + (1 - s0) * x) ** 2
    m["params"].update(b_thr=0.03, g_thr=g(0.03), b_pp=0.30, g_pp=g(0.30), b_mf=0.65, g_mf=g(0.65), g_ff=1.0)
    if p_thr is not None: m["params"].update(g_thr=p_thr / pM, g_pp=p_pp / pM, g_mf=p_mf / pM)
    m["note"] = R.SPEC["kalyuka"]["note"] + "Blown across the open top: an air jet (jet-drive model). The opening at the top and its length, the jet, the player and the breath curve are ours, found by playing: soft breath holds the pipe's own note, more breath walks its harmonics. fundamental_hz is the open pipe's own note. synth/cone/measured/mkkalyuka.py."
    return m
def render(m, ev, tag):
    json.dump(m, open(M.S + f"/{tag}.json", "w")); json.dump(ev, open(M.S + f"/{tag}_ev.json", "w"))
    subprocess.run([M.RT + "/target/release/replay", M.S + f"/{tag}.json", M.S + f"/{tag}_ev.json", M.S + f"/{tag}.wav", "--chain", M.S + "/nochain.json", "--size", "0"], check=True, capture_output=True)
    return sf.read(M.S + f"/{tag}.wav")
def measure(m, n=55, cc=20):
    """The pipe's own note: what key n sounds at a soft breath, brought back to the unscaled pipe."""
    x, fs = render(m, [[0.3, 0x90, n, 100], [0.31, 0xB0, 2, cc], [2.0, 0xB0, 2, 0], [2.02, 0x80, n, 0]], "kmeas")
    f = 440 * 2 ** ((n - 69) / 12); g = M.f0(x[int(1.2 * fs):int(1.9 * fs)], fs, 0.6 * f, 1.6 * f)
    return m["fundamental_hz"] * g / f
def ladder(m, notes=(55, 62, 67, 74, 79), ccs=(5, 15, 25, 35, 45, 55, 65, 75, 85, 95, 105, 115, 127), rises=(0.15, 1.5)):
    """For every key, breath and rise: the harmonic of the key's note that dominates (0: none clearly, -1: silence) and its cents."""
    ev = []; marks = []; t = 0.3
    for rise in rises:
        for n in notes:
            for cc in ccs:
                ev.append([t, 0x90, n, 100]); ev += [[t + rise * i / 20, 0xB0, 2, int(round(cc * i / 20))] for i in range(21)]
                ev += [[t + rise + 0.9, 0xB0, 2, 0], [t + rise + 0.92, 0x80, n, 0]]; marks.append((t, rise, n, cc)); t += rise + 1.2
    x, fs = render(m, ev, "klad"); out = {}
    for t0, rise, n, cc in marks:
        f = 440 * 2 ** ((n - 69) / 12); s = x[int((t0 + rise + 0.3) * fs):int((t0 + rise + 0.88) * fs)]
        if np.sqrt((s ** 2).mean()) < 3e-4: out[(rise, n, cc)] = (-1, 0.0); continue
        P = np.abs(np.fft.rfft(s * np.hanning(len(s)), 1 << 17)) ** 2; fr = np.fft.rfftfreq(1 << 17, 1 / fs)
        H = [P[(fr > f * h * 0.97) & (fr < f * h * 1.03)].sum() for h in range(1, 20)]; tot = P[fr > 40].sum() + 1e-30; k = int(np.argmax(H))
        if H[k] / tot < 0.5: out[(rise, n, cc)] = (0, 0.0); continue
        a = s[:len(s) // 2]; b = s[len(s) // 2:]; fk = f * (k + 1)
        ca, cb = (1200 * np.log2(M.f0(y, fs, fk * 0.8, fk * 1.25) / fk) for y in (a, b))
        out[(rise, n, cc)] = (k + 1, (ca + cb) / 2, abs(ca - cb))
    return out
def show(out, notes=(55, 62, 67, 74, 79), ccs=(5, 15, 25, 35, 45, 55, 65, 75, 85, 95, 105, 115, 127), rises=(0.15, 1.5)):
    print("breath:      " + " ".join(f"{c:4d}" for c in ccs))
    for rise in rises:
        for n in notes:
            print(f"rise {rise:4.2f} {n:3d} " + " ".join(f"{'-' if out[(rise, n, c)][0] < 0 else ('?' if out[(rise, n, c)][0] == 0 else out[(rise, n, c)][0]):>4}" for c in ccs))
if __name__ == "__main__":
    m = make(); f = measure(m); m = make(f0=f); print("fundamental", f, "->", measure(m))
    o = ladder(m); show(o); json.dump(m, open(sys.argv[1], "w"), indent=1)
