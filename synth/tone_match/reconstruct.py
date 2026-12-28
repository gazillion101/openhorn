"""A recording played back on our horn: the line's notes and the player's breath are read from the recording, written
as MIDI (notes and controller 2, as a wind controller sends them), played through the engine, and the two compared
(character.py). match.py's line does the same more coarsely (the breath every 43 ms, never under 60 while a note
sounds, every note started at once at 70), which is enough for the long-term envelope and not for how notes start
and end.

The breath: the level of the line's harmonics every 11 ms (a 21 ms window), from where a note rises out of 20 dB under
its own level to where it has fallen back there, or to the next note where they join. The level is turned into breath
by the horn's own curve: one note of the line is played at steps of breath and its level read, so that a note 10 dB
under the loud notes of the recording gets the breath at which our horn is 10 dB under its level at breath 118.
While the tracker hears the note, the breath stays at or over the least at which the horn speaks.
Limits: the notes are the tracker's (analyse.py); a band in the recording is in the level; the player's lip, tongue and
throat are not read, only the level. Ours, to confirm (2026-12-27): all of it.

usage: python reconstruct.py RECORDING MODEL.json OUTDIR [PRESET.json] [lo=95] [hi=900]
writes OUTDIR/take.json (for replay), take.mid, ours.wav, and prints character.py's table, the recording first."""
import sys, os, json, struct, subprocess, numpy as np, soundfile as sf
import analyse as A, match as M, character as C
from compare import as_app
NF, HF, STEP, TOP = C.NF, C.HF, 4, 118
def curve(model, note, W, chain):
    """-> (breaths, dB against the level at TOP): the horn's level on one note at steps of breath."""
    bs = [20, 28, 36, 44, 52, 60, 70, 80, 90, 100, 110, TOP, 127]; ev = []; t = 0.2
    for b in bs: ev += [[t, 0xB0, 2, b], [t, 0x90, note, 100], [t + 0.7, 0xB0, 2, 0], [t + 0.72, 0x80, note, 0]]; t += 1.0
    json.dump(ev, open(W + "/curve.json", "w")); M.render(model, W + "/curve.json", chain, W + "/curve.wav"); x, fs = sf.read(W + "/curve.wav"); x = x.mean(1) if x.ndim > 1 else x
    L = np.array([10 * np.log10((x[int((0.2 + i + 0.35) * fs):int((0.2 + i + 0.68) * fs)] ** 2).mean() + 1e-12) for i in range(len(bs))])
    return np.array(bs, float), L - L[bs.index(TOP)]
def take(path, lo, hi):
    """-> (notes [(start s, end s, midi)], breath [(s, dB against the loud notes)], joined flags)."""
    x, fs = sf.read(path); x = x.mean(1) if x.ndim > 1 else x; X, df = A.frames(x, fs); f0, _ = A.track(X, df, lo, hi); notes = C.notes_of(f0)
    w = np.hanning(NF); nf = 1 + (len(x) - NF) // HF; dff = fs / NF; Y = np.abs(np.fft.rfft(np.stack([x[i * HF:i * HF + NF] * w for i in range(nf)]), axis=1)) ** 2; pad = int(0.2 * fs / HF)
    hs = []; span = []
    for a, b, f in notes:
        ks = np.arange(1, int(8000 / f) + 1); kb = np.round(ks * f / dff).astype(int); kb = kb[kb < Y.shape[1] - 1]
        t0 = max(0, int((a * A.HOP + A.N / 2 - NF / 2) / HF)); t1 = min(nf - 1, max(t0 + 1, int((b * A.HOP + A.N / 2 - NF / 2) / HF)))
        ta, tb = max(0, t0 - pad), min(nf, t1 + pad); h = np.zeros(nf); h[ta:tb] = (Y[ta:tb][:, kb - 1] + Y[ta:tb][:, kb] + Y[ta:tb][:, kb + 1]).sum(1); hs.append(h); span.append([t0, t1, float(np.median(h[t0:t1]))])
    ends = []
    for k, (t0, t1, L) in enumerate(span):
        stop = span[k + 1][0] if k + 1 < len(span) else nf - 1; e = t1
        while e < min(stop, t1 + pad) and hs[k][e] > 0.01 * L: e += 1
        ends.append(e)
    starts = []; joined = []
    for k, (t0, t1, L) in enumerate(span):
        stop = ends[k - 1] if k else 0; s = t0
        while s > max(stop, t0 - pad) and hs[k][s - 1] > 0.01 * L: s -= 1
        starts.append(s); joined.append(k > 0 and s <= stop)
    top = np.percentile(np.concatenate([hs[k][span[k][0]:span[k][1]] for k in range(len(span))]), 95); sec = lambda i: (i * HF + NF / 2) / fs; out = []; br = []
    for k, (a, b, f) in enumerate(notes):
        out.append((sec(starts[k]), sec(ends[k]), int(round(69 + 12 * np.log2(f / 440)))))
        br.append([(sec(i), float(10 * np.log10(hs[k][i] / top + 1e-9)), span[k][0] <= i < span[k][1]) for i in range(starts[k], ends[k] + 1, STEP)])
    return out, br, joined
def events(notes, br, joined, bs, L):
    """MIDI as a wind controller sends it: the breath first, then the note; joined notes change under the breath."""
    Lm = np.maximum.accumulate(L); speaks = int(np.argmax(Lm > Lm.max() - 45)); b0, l0 = bs[speaks], Lm[speaks]
    def breath(d, held):
        b = float(np.interp(d, Lm[speaks:], bs[speaks:])) if d >= l0 else b0 * max(0.0, 1 - (l0 - d) / 15)
        return int(np.clip(max(b, b0) if held else b, 0, 127))
    ev = []
    for k, (s, e, n) in enumerate(notes):
        vals = [(t, breath(d, held)) for t, d, held in br[k]]
        if joined[k]: ev += [[s, 0x90, n, 100], [s + 0.001, 0x80, notes[k - 1][2], 0]]
        else: ev += [[s, 0xB0, 2, max(1, vals[0][1])], [s + 0.0005, 0x90, n, 100]]
        ev += [[t + 0.001, 0xB0, 2, max(1, v)] for t, v in vals[1:]]
        if not (k + 1 < len(notes) and joined[k + 1]): ev += [[e + 0.002, 0xB0, 2, 0], [e + 0.02, 0x80, n, 0]]
    return sorted(ev, key=lambda x: x[0])
def write_mid(ev, path):
    """A standard MIDI file, one track, 960 ticks to the second (120 to the minute, 480 to the quarter note)."""
    d = b""; last = 0
    def var(v):
        out = [v & 127]; v >>= 7
        while v: out.append((v & 127) | 128); v >>= 7
        return bytes(reversed(out))
    for t, st, a, b in ev:
        tick = int(round(t * 960)); d += var(max(0, tick - last)) + bytes([int(st), int(a), int(b)]); last = max(last, tick)
    d = b"\x00\xff\x51\x03\x07\xa1\x20" + d + b"\x00\xff\x2f\x00"
    open(path, "wb").write(b"MThd" + struct.pack(">IHHH", 6, 0, 1, 480) + b"MTrk" + struct.pack(">I", len(d)) + d)
if __name__ == "__main__":
    o = dict(a.split("=", 1) for a in sys.argv[1:] if "=" in a); args = [a for a in sys.argv[1:] if "=" not in a]; recording, modelp, W = args[:3]; presetp = args[3] if len(args) > 3 else None
    lo, hi = float(o.get("lo", 95)), float(o.get("hi", 900)); os.makedirs(W, exist_ok=True); model = modelp
    if presetp: json.dump(as_app(json.load(open(modelp)), json.load(open(presetp))), open(W + "/model.json", "w")); model = W + "/model.json"
    # no preset: the horn alone, every effect off. (Without a chain the offline player takes the default one, whose
    # filter opens with the breath from 350 Hz: soft notes come out dull, which is the effects' doing and not the horn's.)
    chain = presetp
    if not chain: chain = W + "/bare.json"; json.dump({**json.load(open(os.path.join(M.RT, "presets/01_alto_1.json"))), "enabled": False, "gain": 1.0}, open(chain, "w"))
    notes, br, joined = take(recording, lo, hi); mid = int(np.median([n for _, _, n in notes]))
    bs, L = curve(model, mid, W, chain); ev = events(notes, br, joined, bs, L); json.dump(ev, open(W + "/take.json", "w")); write_mid(ev, W + "/take.mid")
    print(f"{len(notes)} notes, {sum(joined)} joined to the one before; the horn's level on note {mid} by breath: " + " ".join(f"{int(b)}:{l:.0f}" for b, l in zip(bs, L)))
    subprocess.run([M.RT + "/target/release/replay", model, W + "/take.json", W + "/ours.wav"] + ["--chain", chain, "--dry"] + M.SIZE, check=True, capture_output=True)
    subprocess.run([sys.executable, os.path.join(os.path.dirname(os.path.abspath(__file__)), "character.py"), recording, W + "/ours.wav", f"lo={lo}", f"hi={hi}", "json=" + W + "/character.json"], check=True)
