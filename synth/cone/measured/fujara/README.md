# Fujara (as an overtone flute without fingering)

Owner, 2026-12-06: "Our Fujara should just be an overtone scalable thing. No good fingering exists, so we should
modify the length." So this is not a copy of a fujara's three holes and natural scale.

## What we built (`mkfujara.py`)
- The chindinkalu's pipe and jet (`mkchindinkalu.py`, `../chindinkalu/README.md`): a 28 mm cylinder 1.72 m long with
  a low G fundamental, blown through a duct. **These dimensions are provisional, not a measured fujara**; the owner
  has built one and can give real ones.
- No holes, the end always open. Every note from G3 to D6 sounds on the harmonic of the pipe nearest to it
  (spec/WxControl.agda `overtone`, `scaled`), and the pipe's length is changed by the remainder: at most 3 semitones
  either way (around B3), under 1 from F sharp 5 up. A tuning table takes the last cents.

## The player's hold on the overtone (`Jet::focus`, not physics)
Which overtone of such a pipe speaks depended on small details of the attack: the first version landed 90 of 128
notes, and the owner found the chindinkalu "hardly playable". Now a resonance at the note aimed at sits on the jet's
wave (quality factor 6): full gain and no delay at the note itself, less and out of step for its neighbours.

## Playing test (four breaths, 32 notes)
Right note 126 of 128, within 1 cent; the two misses are the top two notes at the softest breath. Levels differ by
harmonic by up to 11 dB (the 4th and 8th harmonics are the quietest); not evened out yet.

## Not done
The fujara's own voice: its breathy rustle, the rozfuk (the burst of high overtones falling at the start of a
phrase), the three holes. Real dimensions. Nothing heard yet.
