# Brass drafts: sources and what is ours

Built by `../mkbrass.py`, voiced by `../voice_brass.py` (settings found: `settings_*.json`); the models are
`rt/trumpet_v1.json`, `rt/trombone_v1.json`, `rt/horn_v1.json`, `rt/tuba_v1.json`. The JSON files here are our notes of
the published numbers (read 2026-12-06), each with its citation and address.

## Tubes
- Trumpet in B flat: the measured bore of a Yamaha trumpet, no valves pressed (E. Poirson, PhD thesis, Nantes 2005,
  table 1.1). Mouthpiece: rim 16.8 mm, throat 3.65 mm, backbore to 8.4 mm at 83.7 mm, the numbers of the profile shipped
  with OpenWInD for the same trumpet (that file is GPL; we took the three dimensions, not the table). The cup's shape is ours.
- Tenor trombone: A. Braden's 14-element template of a large-bore tenor, slide closed (PhD thesis, Edinburgh 2006,
  table 5.1). His first element, mouthpiece and leadpipe, has no inside detail: cup, throat (6.63 mm) and backbore are ours.
- Horn in F: PROVISIONAL. No measured bore of a modern horn is published. The F side's length, 3658 mm, is from Myers
  and others 2010 (an Alexander double horn), the throat 4.5 mm; the rest is typical dimensions, ours.
- Tuba in B flat: PROVISIONAL. No measured bore of any tuba is published. A nominal 18-foot tube, throat 8.84 mm; the
  rest is typical dimensions, ours.
- Each tube is scaled a few per cent in length so that the instrument as a whole is at pitch (the tuning slide).

## Rules (spec/WxControl.agda, ours, to confirm)
A note is played on the nearest usable partial at or above it, the tube lengthened by the difference, 0 to 6 semitones.
The valves or the slide are not extra tubing in this draft: the engine plays the open tube scaled longer, which moves
all its resonances together. The horn has only its F side.

## Lips
One mass on a spring that the mouth pressure pushes open into the mouthpiece (Adachi and Sato 1996; Velut and others
2017, whose trombone values are the start: opening at rest 0.5 mm, width 12 mm, 9 kg/m2, quality factor 7). The player
tunes the lips to 0.9 of the note. Ours: the lips' mass falling and the blowing pressure rising with the note, and the
values found by playing.

## Playing test (three breaths, every note)
Trumpet 105 of 105 on the right partial, trombone 105 of 105, horn 128 of 129, tuba 91 of 93 (its two lowest notes are
silent at the softest breath). In tune only through the tuning table (up to 93 cents on the trumpet's top notes, 110 on
the horn, 66 on the tuba), and at one breath: soft notes are up to 50 cents sharp on the trumpet and trombone.
The low notes are far weaker than the high ones; a level balance that is not physics (`Lips::balance`) evens it out.

## Second pass (2026-12-06, after playing: "I have to blow too hard", "attack is all wrong")
- Breath: the pressure now reaches the lips' threshold at a light breath (`g_thr` 0.40 at `b_thr` 0.06, `g_pp` 0.62);
  before, nothing sounded below about a third of the breath range.
- Attack: the tone took 150 to 350 ms to build from nothing and began up to a semitone sharp. Now a tongue
  (`Lips::tongue`) holds the lips shut until the mouth pressure passes a set value, and the lips are livelier
  (quality factor 20; trombone 12, whose top notes fail at 20). 90% of the level is reached in 30 to 90 ms on the
  trumpet, 50 to 100 on the trombone, up to 180 on the low horn and tuba. The first 20 to 50 ms are still sharp.
- Livelier lips also hold the pitch across breaths: within a few cents on trumpet and tuba at four breaths.
  Right partial: trumpet 140 of 140, trombone 140 of 140 (one top note 110 cents flat when soft), horn 170 of 172
  (five notes around its tenth partial 40 to 140 cents flat when soft), tuba 124 of 124.
- `retune_brass.py` sets lip values in a model and measures its tuning table again.

## Not done
The brassy wave steepening at loud dynamics; valve tubing and the tuning errors of valve combinations; the horn's
B flat side; a comparison with measured resonances (`impedance_peaks.json`) or with recordings.
