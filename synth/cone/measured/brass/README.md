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

## Second models (2026-12-18, after "still not believable enough"; then the trumpet "head and shoulders better")
`../mkbrass2.py` builds `rt/trumpet_v2.json`, `trombone_v2.json`, `horn_v2.json`, `tuba_v2.json` from the first models'
tubes. `rt/src/bin/lipprobe.rs` prints what the lips do on one note (opening, time shut, flow, mouthpiece pressure).
- What was wrong, measured on the first trombone: the lips opened 7 mm, were shut 41% of the time, passed 23 l/s, and
  the mouthpiece pressure swung -38 to +43 kPa. Players: about 1 to 4 mm, shut 6 to 10%, 0.4 l/s, under 10 kPa
  (Copley and Strong 1996; Boutin and others 2015; Stevenson). The lips' values were those of artificial latex lips.
- Lips: Adachi and Sato 1996 (`Lips::swing`): they swing and stretch, Bernoulli's force acts in the opening, the moving
  lips sweep air, a spring three times their own and quality factor 0.5 when shut, mass falling as 1 over the lips'
  frequency. Their trumpet dimensions for trumpet and horn; times 1.5 on the trombone and 1.9 on the tuba (the rims'
  widths). Ours, found by search for each instrument: quality factor when open (5 to 7; theirs 3; human lips at rest
  measure 1 to 2.5, Newton 2009), the mass, the opening's corners, the rest opening, the lips' frequency against the
  note (0.99 to 1.06) and its easing with breath.
- Player: the pressure rises with the note's frequency to the power 1.1 to 1.3; it begins to sound near 5 Pa/Hz
  (measured 4 to 8, Fletcher and Tarnopolsky 1999), except the tuba at 10.8: its provisional tube's resonances are weak.
- Cups (ours): trumpet 1.44 cc (was 2.27), trombone 6.1 cc (was 8.3). With the larger ones the resonances fell away
  above 600 and 520 Hz and the top notes fell to the resonance below. Horn and tuba keep theirs.
- Brightness with loudness is now the wave's steepening in the tube (`Lips::brassy` 1.0, was 0.3; Hirschberg and
  others 1996), not the presets' swell (set to 0): on the trumpet's B flat 3 the 8th harmonic rises from 54 to 16 dB
  under the first between a soft and a full breath; on the trombone's B flat 2 from 52 to 13.
- Result: every note of all four on its own resonance from a light to a full breath; pitch across breaths within
  about 20 cents (the lowest resonance's notes up to 35); tuning tables up to 39 cents (trumpet), 50 (trombone, its
  lowest seven notes), 15 (horn), 46 (tuba). Openings 0.7 to 3 mm (tuba to 3.9).
- Open: the loud attack is fast (10 to 25 ms) and begins 60 to 250 cents sharp on low notes, no tongue is modelled; the
  level balance (`Lips::balance`, not physics) is still needed, 0.9 to 1.6; the output filter at 1500 Hz is the first
  models'; the presets that carried the first lips' values (Retro, Clear, Brilliant, Mellow, Cornet, Flugelhorn,
  Brassy, Dark) are out of the menu.

## Third pass (2026-12-18, after playing: "What is this noise?", "unpleasant noise at transition")
- A growl: tones between the harmonics, 17 to 30 dB under the note, on most notes at a middle breath (the lips' motion
  repeated every 2, 3 or 5 periods). Two causes. Adachi and Sato's shut lips turn stiff and damped at once; now they come
  to their contact spring and damping over 0.1 to 0.2 mm (`Lips::soft`, ours). And the flow through the open lips was
  computed from the cup's pressure as it stood: when that pressure came up to the mouth's, the flow changed sign at every
  step. Now it is solved together with the cup's pressure (engine.rs).
- Slurs to another resonance gave a burst of high frequencies about 24 dB under the tone: the same flow, and the lips
  jumping to the new note. The lips now move there over 2 ms (`jet_ms`); the burst is 35 to 60 dB under.
- Lips found again by a search that counts those tones, the pitch's drift with breath, silent notes and the brightness
  at full breath (values in `../mkbrass2.py`). The trombone's are 13 mm wide and its full breath is 1.8 kPa at B flat 2
  (lips open 4.6 mm; Copley and Strong measured 4.5 at most).
- Result, every note at seven breaths from 12 to 127, through the Room presets: no tone between the harmonics above
  -45 dB on any of the four; pitch across breaths within 26 cents (trumpet), 31 (trombone), 25 (horn), 39 (tuba);
  tuning tables up to 29, 41, 19 and 46 cents.

## Fourth pass (2026-12-18, after playing: "far from clean", "gets stuck on wrong notes in transitions", "cracks")
The third pass was checked on single notes from silence only. Checked now as played, each with a tool in the scratch
set that the builder's values came from: slurs (every pair 1 to 5 semitones apart at three breaths: where the pitch is
60 to 180 ms after the change, and where it ends), tongued notes as the WX5 sends them (breath up in 40 ms, down in 60:
how long the sound is off the note), stray tones on held notes.
- Slurs down across a resonance at a strong breath stayed on the upper one (trombone 22 of 486, horn 28 of 606) or
  wavered between the two for 100 ms. Heavier lips hold them: `m_hz` 0.058 (trumpet), 0.07 (trombone), 0.075 (horn),
  with the blowing pressures raised to match and the trombone's full breath lowered. Now none stuck on trumpet and
  trombone (486 each) nor on the horn's and tuba's hard sets (136 and 96); slow to settle: horn 12 of 136, tuba 15 of
  96 (the tuba's E3 to D3 takes 100 to 120 ms: its tube is long).
- Note ends rang on another resonance while the breath fell. The tongue (`Lips::tongue`, `tongue_off` 0.9) lets the
  lips go and stops them just under the pressure at which they sound. Off the note at a tongued note's end, mean per
  note: under 10 ms on all four at a breath of 40 and more.
- Note starts: off the note for 5 ms (trumpet), 8 (horn), 9 (trombone), 18 (tuba) on average. Lips that start slack and
  tighten (`Lips::attack`) made this worse and stay off.
- Speed: a note above the tuba's top is played on the tube at double speed and took 4.1 ms of a 256-sample buffer's
  5.3 ms; the sound broke up. The app is now built with the air column in single precision (`make app`): 2.4 ms.
- Open: the tuba's range (built to B flat 3; played to E4); slow slurs on horn and tuba; horn and tuba bores.

## Fifth pass (2026-12-18): what is published on horn, tuba and slurs; the horn on a measured tube
- Horn: `rt/horn_v3.json` is on the tube of an Engelbert Schmid F/B flat double horn (F side, no valves, no hand) with
  its H. Ebner mouthpiece: S. Wachter, "Untersuchungen zum Stopfen bei Hoernern", Diplomarbeit, Institut fuer Wiener
  Klangstil / IEM Graz 2008 (phaidra.kug.ac.at/o:11041). The mouthpiece is his table (Abb. 52); the tube is read off
  his figure (Abb. 88), so it is a digitisation, to about 0.5 mm in diameter. Unfitted, the engine's resonances 2 to 17
  lie within 40 cents and 4 dB of his measured ones (peaks 7 to 11: 49 to 56 MPa s/m3 against 46 to 57; the guessed
  tube had 30 to 40). With it every note speaks from the lightest breath, the top F5 too. Lips 0.09 kg Hz and a slur's
  dip in pressure (`Lips::slur_dip` 0.4 over 15 ms; players' mouthpiece pressure drops markedly in a lip slur, Logie
  2013): no slur stuck of 606; no stray tones; pitch across breaths within 26 cents; tuning table up to 28 cents.
- Tuba: a measured B flat contrabass (Besson BE994, PT-50 mouthpiece; Matteoli and others, Acta Acustica 6, 32, 2022,
  fig. 3a, read off the figure) has its resonances at 58, 85, 115, 146, 175, 203, 233, 262, 288 Hz with 29, 23.5, 25,
  25, 23.5, 18, 17, 14, 13 MPa s/m3, then 5 and less from 321 Hz on. Our guessed tube: the same frequencies within a
  few per cent, the heights 1 to 4 dB lower, and no such fall above 300 Hz.
  `rt/tuba_v3.json` is on a tube of twelve dimensions fitted to those resonances (`../mkbrass2.py`; the fit itself was
  a scratch search): 58 to 290 Hz within 20 cents and 2.1 dB. Not matched: the fall above 300 Hz (ours 9, 7, 6 MPa
  s/m3 against 5.4, 4.6, 3.5). The fitted tube keeps the valves' bore far along and opens late (50 mm across 0.8 m
  before the end), where museum tubas are wider earlier; it is a tube that sounds like the measured one, not that
  one's own. With it the tuning table is 13 cents at most (was 46) and the blowing pressure is lower (0.6 kPa at
  B flat 1 against 0.63 on weaker resonances; the lips' own threshold fell from about 0.6 to 0.5 kPa). No slur stuck
  of 96 in its hard set, no stray tones, pitch across breaths within 33 cents.
- Slurs: on a 4.4 m horn a lip slur takes 70 to 100 ms, with the sound dipping and the pitch stepping through the
  resonances between (Logie, PhD thesis, Edinburgh 2013; Logie and others, DAGA 2009); a note needs four to six round
  trips of the tube to set up (Widholm 2016). By that a tuba needs 130 to 190 ms: ours takes 100 to 120. No measured
  slurs of tuba or trombone were found. The low registers of this kind of lip model are bistable (Matteoli and others
  2021), as we saw.
- Not found: a tuba's bore as numbers; a trombone's mouthpiece and leadpipe inside; blowing pressures of low brass.

## Sixth pass (2026-12-18): against recordings; trumpet and trombone lips shut fully
- Played against recordings of six trumpets, cornet and flugelhorn included (the recordings are not in this
  repository), the trumpet had 10 to 14 dB too much at 250 to 500 Hz for its level at 1 to 2.5 kHz, at every breath:
  on B flat 3 the fundamental stood 11 dB above the second harmonic, where on a trumpet the two are about level.
- Cause: the lips' corners (`corner`, found by the first search: 0.56 mm on the trumpet) never shut, so a quarter of
  the largest flow still passed while the lips were shut, and the flow carried few harmonics (its second 23 dB under
  its first). The tube was not the cause: from the mouthpiece's pressure to the sound outside it gives 16 dB less at
  228 Hz than at 1 kHz, as a trumpet's bell does.
- `trumpet_v3`, `trombone_v3`: `corner` 0, nothing else changed. Trumpet: the first two harmonics level on B flat 3;
  2 to 4 dB nearer the recordings with no EQ; no growl, no silent note, no jump at any breath (52 to 86), no slur
  stuck or late of 960, pitch across breaths within 17 cents (was 20). Trombone: the same checks clean (900 slurs),
  a little brighter. Owner, playing both beside the earlier ones: "the try instruments are fine".
- Not carried to the horn (13 slurs down from 66 to 69 at full breath stayed on the upper resonance) nor to the tuba
  (a growl on 7 to 10 of 112 notes and breaths): both keep their open corners. Ours, open.
- `rt/src/bin/zin_engine.rs --raw` now also prints the radiated sound, for the tube's transfer from the mouthpiece.

## Not done
Valve tubing and the tuning errors of valve combinations; the horn's B flat side; measured bores for horn and tuba;
the horn and the tuba with lips that shut.
