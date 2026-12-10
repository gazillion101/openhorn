"""A siku (Andean pan flute): the model file, and its playing test.
The file holds one pipe, that of the lowest key (E4): typical sizes, not a measured instrument (mkrim.py SPEC). Every
key has its own pipe (spec/WxControl.agda: `overtone` 1, `stopped`, `scaled`): the engine stops the far end and scales
this pipe to the key's note, so all 25 keys behave alike.
  ours   the pipe (a 12 mm cylinder 250 mm long, cane 1 mm), the opening the lips leave at the top (half the bore's
         area) and its acoustic length (12 mm, at which the pipe never jumped to its next resonance in the test below),
         blowing pressure 350 Pa (420 Pa at full breath), jet noise 0.06; the jet and the player are otherwise the
         quena's. The breath curve starts high (150 Pa from breath 1 of 127): between 60 and 115 Pa the model whistles
         the pipe's next resonance, a twelfth up and louder than the note, and a straight curve held it there at
         breaths 10 to 17, and a curve starting at breath 5 at breaths 2 to 4.
  fundamental_hz  twice the note the stopped pipe sounds unscaled (316.9 Hz), found by playing: the engine counts in
         halves of the open pipe's fundamental.
usage (from synth/cone/measured, PYTHONPATH=..): python mksiku.py MODEL_OUT.json
OPENHORN_RT: another rt folder whose target/release/replay plays (a build not yet installed)."""
import sys, json, os, subprocess, numpy as np, soundfile as sf
import mkrim as R, clarinet_model as M
if os.environ.get("OPENHORN_RT"): M.RT = os.environ["OPENHORN_RT"]
def make(f0=633.8, wall=1.0e-3, open_part=0.5, emb_len=12.0e-3, pM=350.0, noise=0.06, b_thr=0.008, g_thr=0.43):
    base = json.load(open(os.path.join(M.HERE, "../../../rt/quena_v1.json"))); base.pop("note_voicing", None)
    m = R.rim("siku", base, wall=wall, open_part=open_part, emb_len=emb_len, lip_len=0.0, pM=pM, noise=noise)
    m.pop("half_open", None); m["fundamental_hz"] = f0; m["params"].update(b_thr=b_thr, g_thr=g_thr)
    m["note"] = R.SPEC["siku"]["note"] + "Blown across the open top: an air jet (jet-drive model). The opening at the top and its length, the jet, the player, the breath curve (150 Pa from the first breath: below that the model whistles a twelfth up) and the breath noise are ours. fundamental_hz is twice the note the stopped pipe sounds. synth/cone/measured/mksiku.py."
    return m
def test(m, ccs=(2, 10, 25, 40, 60, 80, 100, 109, 127), notes=range(64, 89), attacks=(0.004, 0.02, 0.06, 0.15, 0.3)):
    """Every key tongued fast and slow at each breath: how many do not sound their own note (within 70 cents, early and late in the note), and the cents of the rest."""
    W = M.S; json.dump(m, open(W + "/sk.json", "w")); ev = []; marks = []; t = 0.3
    for at in attacks:
        for cc in ccs:
            for n in notes:
                ev.append([t, 0x90, n, 100]); ev += [[t + at * i / 10, 0xB0, 2, int(cc * i / 10)] for i in range(11)]
                ev += [[t + 0.7, 0xB0, 2, 0], [t + 0.72, 0x80, n, 0]]; marks.append((t, n, cc, at)); t += 0.95
    json.dump(ev, open(W + "/sk_ev.json", "w"))
    subprocess.run([M.RT + "/target/release/replay", W + "/sk.json", W + "/sk_ev.json", W + "/sk.wav", "--chain", W + "/nochain.json", "--size", "0"], check=True, capture_output=True)
    x, fs = sf.read(W + "/sk.wav"); bad = []; cs = {}
    for t0, n, cc, at in marks:
        f = 440 * 2 ** ((n - 69) / 12); wrong = False
        for a, b in ((at + 0.12, at + 0.3), (0.45, 0.68)):
            s = x[int((t0 + a) * fs):int((t0 + b) * fs)]
            if np.sqrt((s ** 2).mean()) < 1e-3: wrong = True; continue
            c = 1200 * np.log2(M.f0(s, fs, f * 0.28, f * 3.6) / f)
            if abs(c) > 70: wrong = True
            else: cs.setdefault((n, cc), []).append(c)
        if wrong: bad.append((n, cc, at))
    print("not its own note:", len(bad), "of", len(marks), bad[:30])
    for cc in ccs: print(f"  breath {cc:3d}, cents by key: " + " ".join(f"{np.mean(cs[(n, cc)]):+3.0f}" if (n, cc) in cs else "  -" for n in notes))
    return bad, cs
if __name__ == "__main__":
    m = make(); test(m); json.dump(m, open(sys.argv[1], "w"), indent=1)
