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

## Overblowing (2026-12-06: "does fujara overblow? It must!", "overblow into not octaves")
The key sets the pipe's length and the harmonic that speaks at a middle breath (45 to 89 of 127). Blowing harder
moves the player's aim up the harmonics of that pipe one at a time (from 90, 102, 115), softer moves it down
(spec/WxControl.agda `blown`); the voice holds a harmonic 3 breath steps past a boundary. The steps are the pipe's
natural series, untempered. The chindinkalu does the same.

Test (`fujara_overblow.py`, 8 keys, 7 breaths): upward all 24 right, 2 to 9 cents sharp of the exact harmonic.
At the middle breath all 8. Downward 7 of 24: one step down mostly works from the 4th harmonic up; below that, and
at the two softest breaths, the pipe does not follow (the 1st to 3rd harmonics speak poorly in this model, and the
measurement of such quiet notes is doubtful). The playing test above (`mkfujara.py`) blows at 40, 70, 100 and 127,
so since this change only its 70 row means "the fingered note".

## Both harmonics at once (2026-12-06: "this wonderful mode when both harmonics are playing")
Within 4 breath steps of a boundary the player aims between the two neighbouring harmonics and holds both
(spec `between`). Aiming between them was not enough (one harmonic put the other out, or both stopped), nor was one
jet driven by both holds. What works, and is not physics: each held harmonic drives its own share (0.8) of the jet,
through a resonance narrow enough to keep its neighbour out (`Engine::jet_pair`). Measured: 2nd with 3rd and 6th
with 7th within 3 dB of each other; pairs with the 4th or 8th harmonic have that one 15 to 20 dB down (those
harmonics are weak on this pipe anyway). The zone is narrow: 8 breath steps of 127.

## Two harmonics only in passing (2026-12-06: "a transient. Now you are always sounding two. Not good")
The band above covered more than a third of the breath's range. Now two harmonics sound together only for a
quarter of a second after a harmonic that had sounded for 150 ms gives way to its neighbour, and while the breath
rests within 1 step of a boundary. An attack runs through the boundaries without them. `fujara_passing.py` (breath
70, then 100): one harmonic at each steady breath (the other 45 dB or more below); in the 0.3 s after the change both,
2nd/3rd and 6th/7th within 4 dB of each other.

## "Fujara does not tune at all" (owner, playing, 2026-12-06)
Tongued tests at breath 70 had hidden two faults. The overblowing boundaries (45 and 90) lay inside an ordinary
breath, so most of what was blown sounded a neighbouring, untempered harmonic. And below a breath of about 50 the
blowing pressure fell to 0.6 of its middle value, at which the pipe left the harmonic aimed at.
Now the fingered note holds from 24 to 111 of 127 and the harmonics move only at the extremes (up from 112, 119,
124; down below 24, 14, 7), and the pressure no longer falls below its middle value (`g_pp` 1; soft notes are then
no softer at the pipe). `fujara_legato.py` (44 notes slurred, four phrases): in tune (within 30 cents; nearly all
within 2) 44 of 44 at breaths 40, 50, 70 and 108, 40 of 44 at 28.
The overblowing and passing tests above were made with the old boundaries.

## Real fujara logic, the main harmonic at medium breath (owner, 2026-12-06)
"I want a real fujara logic, but with the main harmonic at medium breath. I still should be able to jump to second
and third." The breath now chooses the harmonic over its whole range, in five bands (spec `blown`): below 20 two
under the fingered harmonic, 20 to 39 one under, 40 to 84 the fingered one, 85 to 105 one above, from 106 two above.
`fujara_overblow.py` (8 keys, 7 breaths): right harmonic 48 of 56; the fingered one at 45, 62 and 80 (24 of 24,
in tune), one and two above at 95 and 118 (16 of 16, 2 to 7 cents sharp of the exact harmonic), one under at 30
(7 of 8: the 1st harmonic does not speak); at 10 the pipe hardly sounds. Legato (`fujara_legato.py`) in tune 44 of
44 at 45, 62 and 80.

## The chindinkalu "sounds more like a real fujara but at low volume" (owner, by ear, 2026-12-06)
The two models were the same pipe and jet; they differed in the low keys, which the fujara played on the 2nd and
3rd harmonics and the chindinkalu, having no notes below G4, on the 4th to 7th of a pipe twice as long. A real
fujara is played from about the 4th harmonic up. So the fujara now has the chindinkalu's range and chart (G4 to D6,
below that the pipe an octave longer), and the two are one instrument under two names until something sets them
apart. The low volume was the weak 4th and 8th harmonics (10 dB under their neighbours): a level table
(`Model::level_db`, measured by `mkfujara.py`) now brings every note to the same level, 20 of 20 within 1 dB.
`fujara_tone.py` shows what the tone contains: the note and its own harmonics; the pipe's other harmonics 50 to
70 dB below. Breath noise in the jet brings those up (at `noise` 0.15 to about -40 dB, at 0.4 to -30 dB), but 0.4
upset the pitch (legato 37 of 44), so it is 0.15 for now.
Playing test now: right note 60 of 60 (breaths 45, 62, 80); overblowing 50 of 56 (`fujara_overblow.py`).

## "Too much noise. Fujara's sound does not vary in volume that much" (owner, by ear, 2026-12-06)
The app's log of the owner's playing showed peaks of 0.07 to 0.12 at breath 56 and 0.5 at breath 90: the level
table went by the fingered note, while the breath moved the sound to other harmonics of other strengths, and the
effects add 10 dB from no breath to full. Now the table goes by the harmonic that sounds (`Model::harm_db`: every
4th harmonic gets 9 to 13 dB), and the app sets the effects' "louder with breath" to 2 dB for the fujara as built.
Measured: 20 notes at breaths 62, 95 and 118 all between -8 and -15 dB (before: -3 to -22). Breath noise back to 0.05.

## "The loudness with overblowing is way too high... cosmic, not harsh" (owner, by ear, 2026-12-06)
The renders above are made without the app's effects, and those are a saxophone's: an exciter whose drive rises
with the breath (to 40), a low-pass the breath opens from 350 Hz to 18 kHz, and an EQ with +6 and +7 dB at 3.2 and
6.5 kHz. Overblowing means a hard breath, so it met all three. In the app the fujara and the chindinkalu, as built,
now get no exciter, a filter that hardly moves (5 to 6.5 kHz), a flat EQ, 2 dB of level from the breath, and a
large room (reverb 0.4 of size 0.9, a soft echo). Not measured: the effects are not in the offline test.

## Not done
The fujara's own voice: its breathy rustle, the rozfuk (the burst of high overtones falling at the start of a
phrase), the three holes. Real dimensions. Nothing heard yet.
