"""Compare a live take: VL (line-in) vs our model (output monitor), segmented by the recorded MIDI.
usage: analyse.py TAKE_PREFIX"""
import sys, json, numpy as np, soundfile as sf
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1])); sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "cone"))
import features as fe
T = sys.argv[1]
ev = json.load(open(T + "_midi.json"))
vl, fs = sf.read(T + "_vl.wav"); vl = vl.mean(1); mo, _ = sf.read(T + "_model.wav"); mo = mo.mean(1)
mf = lambda m: 440 * 2 ** ((m - 69) / 12)
# breath curve and note list from MIDI
bt = np.array([e[0] for e in ev if e[1] & 0xF0 == 0xB0 and e[2] == 2]); bv = np.array([e[3] for e in ev if e[1] & 0xF0 == 0xB0 and e[2] == 2])
ons = [(e[0], e[2]) for e in ev if e[1] & 0xF0 == 0x90 and e[3] > 0]
bends = [e for e in ev if e[1] & 0xF0 == 0xE0]
print(f"{len(ev)} MIDI events: {len(ons)} note-ons, {len(bt)} breath, {len(bends)} lip; notes {min(n for _, n in ons)}-{max(n for _, n in ons)}; breath max {bv.max()}")
if bends: bb = [(e[3] * 128 + e[2] - 8192) for e in bends]; print(f"lip range {min(bb)} .. {max(bb)}")
# align audio to MIDI: correlate breath with the RMS envelope
def env(x): 
    h = fs // 100; n = len(x) // h; return np.sqrt((x[:n * h].reshape(n, h) ** 2).mean(1))
grid = np.arange(0, 90, 0.01); br = np.interp(grid, bt, bv, left=0, right=0)
def lag(x):
    e = env(x)[:len(grid)]; e = e / (e.max() + 1e-9); b = br[:len(e)] / 127; best = (-1, 0)
    for L in range(-50, 200):                      # audio is later than MIDI by L*10 ms
        c = np.corrcoef(np.roll(e, -L)[200:-200], b[200:-200])[0, 1]
        if c > best[0]: best = (c, L)
    return best[1] * 0.01, best[0]
lv, cv = lag(vl); lm, cm = lag(mo)
print(f"audio lag vs MIDI: VL {lv:+.2f}s (corr {cv:.2f}), model {lm:+.2f}s (corr {cm:.2f}); peaks VL {20*np.log10(abs(vl).max()+1e-9):.1f} dBFS, model {20*np.log10(abs(mo).max()+1e-9):.1f} dBFS")
def analyse(x, a, b, f_exp):
    seg = x[int(a * fs):int(b * fs)]
    if len(seg) < fs * 0.12 or np.sqrt((seg ** 2).mean()) < 1e-4: return None
    S = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 17)); f = np.fft.rfftfreq(1 << 17, 1 / fs)
    # which octave? strongest harmonic-sum among f_exp * 2^k
    best = None
    for k in (-2, -1, 0, 1, 2):
        f0 = f_exp * 2 ** k; b_ = (f > f0 * 0.94) & (f < f0 * 1.06)
        if not b_.any(): continue
        f1 = f[b_][np.argmax(S[b_])]; hs = sum(S[(f > h * f1 * 0.97) & (f < h * f1 * 1.03)].max() for h in range(1, 7) if h * f1 < fs / 2.2)
        sub = S[(f > f1 * 0.47) & (f < f1 * 0.53)].max()          # energy at half -> really an octave lower
        if best is None or hs > best[0] * 1.15: best = (hs, k, f1, sub)
    _, k, f1, _ = best
    H = np.array([S[(f > h * f1 * 0.97) & (f < h * f1 * 1.03)].max() for h in range(1, 21) if h * f1 < 16000]); H = 20 * np.log10(H / H.max() + 1e-9)
    band = (f > 60) & (f < 16000); cen = (f[band] * S[band] ** 2).sum() / (S[band] ** 2).sum()
    return dict(oct=k, cents=1200 * np.log2(f1 / (f_exp * 2 ** k)), H=H, cen=cen, rms=20 * np.log10(np.sqrt((seg ** 2).mean())))
rows = []
for i, (t, n) in enumerate(ons):
    t2 = ons[i + 1][0] if i + 1 < len(ons) else t + 2.0
    a, b = t + 0.08, min(t2, t + 1.5) - 0.02
    bm = br[int(a * 100):int(b * 100)]
    if b - a < 0.15 or len(bm) == 0 or bm.mean() < 25: continue
    rv = analyse(vl, a + lv, b + lv, mf(n)); rm = analyse(mo, a + lm, b + lm, mf(n))
    rows.append((n, float(bm.mean()), rv, rm))
print(f"{len(rows)} sustained notes analysed")
# 1. octave / pitch errors of the model, by note
import collections
bad = collections.defaultdict(list)
for n, b, rv, rm in rows:
    if rm is None: bad[n].append("silent")
    elif rm["oct"] != 0: bad[n].append(f"oct{rm['oct']:+d}")
    elif abs(rm["cents"]) > 40: bad[n].append(f"{rm['cents']:+.0f}c")
    else: bad[n].append("ok")
vc=[rv["cents"] for n,b,rv,rm in rows if rv and rv["oct"]==0]; mc=[rm["cents"] for n,b,rv,rm in rows if rm and rm["oct"]==0]
print(f"\nmedian pitch offset: VL {np.median(vc):+.0f} c (spread {np.percentile(vc,10):+.0f}..{np.percentile(vc,90):+.0f}), model {np.median(mc):+.0f} c (spread {np.percentile(mc,10):+.0f}..{np.percentile(mc,90):+.0f})")
print("MODEL pitch by note (ok / problems):")
for n in sorted(bad):
    c = collections.Counter(bad[n]); print(f"  {n:3d}: " + ", ".join(f"{k}×{v}" for k, v in c.most_common()))
# 2. timbre: average harmonic profile and brightness, notes where both sound
both = [(n, b, rv, rm) for n, b, rv, rm in rows if rv and rm and rm["oct"] == 0]
def avgH(key, sel):
    L = min(len(r[key]["H"]) for r in sel); return np.mean([r[key]["H"][:L] for r in sel], 0)
sel = [dict(v=rv, m=rm) for n, b, rv, rm in both if 55 <= n <= 72]
if sel:
    print(f"\nAverage harmonic levels (dB re strongest), {len(sel)} notes in 55-72:")
    print("  harmonic", " ".join(f"{h:4d}" for h in range(1, 17)))
    print("  VL      ", " ".join(f"{x:4.0f}" for x in avgH("v", sel)[:16]))
    print("  model   ", " ".join(f"{x:4.0f}" for x in avgH("m", sel)[:16]))
    print(f"  brightness (spectral centroid): VL {np.mean([s['v']['cen'] for s in sel]):.0f} Hz, model {np.mean([s['m']['cen'] for s in sel]):.0f} Hz")
# 3. response to breath: brightness and level vs breath
for name, key in (("VL", 2), ("model", 3)):
    pts = [(r[1], r[key]["cen"], r[key]["rms"]) for r in rows if r[key] and (key == 2 or r[key]["oct"] == 0)]
    if len(pts) > 5:
        pts = np.array(pts); lo = pts[pts[:, 0] < np.percentile(pts[:, 0], 33)]; hi = pts[pts[:, 0] > np.percentile(pts[:, 0], 67)]
        print(f"{name}: soft notes (breath {lo[:,0].mean():.0f}) centroid {lo[:,1].mean():.0f} Hz level {lo[:,2].mean():.1f} dB | hard notes (breath {hi[:,0].mean():.0f}) centroid {hi[:,1].mean():.0f} Hz level {hi[:,2].mean():.1f} dB")
