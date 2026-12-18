# Recorders: sources and what is ours

Built by `../mkrim.py` (kinds `recorder` and `ganassi`), tuned and voiced by `../voice_rim.py`: `rt/recorder_v1.json`
and `rt/ganassi_v1.json`. The baroque alto in the app is the second model, `rt/recorder_v2.json`, built by
`../mkrecorder.py` (below; owner, 2026-12-17: "Yes I do want to replace"). The first is kept: the flûtiau bourru is
made from it. Its presets (`presets/*_recorder_1..11.json`: its tuning table, player and jet) are no longer in the app.

## Instruments
- Baroque alto in F: the Johann Poerschmann alto of the Danish Music Museum, Copenhagen (CL 417), measured and drawn by
  Ture Bergstroem in 1997: the bore every 10 mm, the eight holes, the window (11 mm wide, cut-up 4.1 mm). The museum's
  drawing may not be published without its permission: the dimensions we use are typed into `../mkrim.py`, the drawing
  and our notes of it are not in this repository.
- Renaissance alto in G: the alto SAM 135 of the Kunsthistorisches Museum, Vienna (the "Ganassi" type: a wide bore that
  flares at the foot), measured by Adrian Brown in 2000 (adrianbrown.org, his copyright): bore, holes, window (13.6 mm
  wide, cut-up 5.4 mm). Likewise only the dimensions we use are in `../mkrim.py`. The original stands near G sharp at
  a' = 440.
- Fingering charts (`fingering_*.json`): the standard baroque (English) chart as given by Dolmetsch, read from
  Wikipedia (CC BY-SA 4.0); P. Bolton's chart for a Ganassi alto in G and Ganassi's own (1535) as he combines them.
- Blowing pressures and jet numbers from the literature: `blowing_and_jet_parameters.json`.

## Ours
- The rules (spec/WxControl.agda, to confirm): the charts as fingerings; the baroque alto up to F6 only (higher notes
  need the bell stopped on the knee); the first fingering where a chart gives two.
- Hole diameters as the mean of the two printed; undercutting left out; the wall (the holes' depth) found by playing.
- The window as an embouchure hole one cell from the block: its area, its acoustic length (8 mm) and how far a pinched
  thumb hole is open (0.25), found by playing. The jet is the flute's, at the fixed distance of the cut-up.
- The tuning table: baroque up to 121 cents, renaissance up to 122 (it stands a semitone high, as the original).

## Playing test (four breaths, every note)
Baroque alto: 100 of 100 in the right register, within 6 cents. Renaissance alto: 72 of 88: its lowest note and
C sharp 6, E flat 6 and E6 do not speak in the right register; the upper register needs four times the lower's pressure.
Neither has been compared with the played pitches on the measurement sheets or with a recording.

## Second model of the baroque alto (`rt/recorder_v2.json`, `../mkrecorder.py`)
The first model reached a' = 440 by a window with too short an acoustic length and a tuning table. The original stands
at a' = 415 (Bergstroem's sheet gives its cents against 415). The second model is the original with every length times
2^(-1/12), as a maker's copy at 440 is: bore, holes, wall, window, windway. The holes are tuned as a maker tunes a copy. The tuning table has one entry, E6: its fingering
sounds a fourth low on this model (the pipe has a stronger resonance there; no hole size, pinch or jet setting changed
that, and it reaches E6 only at twice its pressure), so the note is that sound moved up 451 cents (owner, 2026-12-17:
"If we can't play those notes, let's transpose or use a tuning table").

What is drawn: the bore, the holes' places and diameters, the window (10.9 by 4.1 mm), the windway's height at its exit
(0.6 mm). The museum's tuning sheet (wind pressure and cents for each note, f' to d''') was the first check: with one
size factor for all holes the model stood within 20 cents (scatter) of the sheet, G4 58 cents above it.

Ours, to confirm (2026-12-17):
- Fitted to the sheet within limits: the holes' depth (4.5 mm, at its limit), their acoustic size (1.107 x the drawn
  diameter; the drawing says all holes are undercut), the air (22 C, at its limit).
- Then each hole's size again (0.70 to 1.08, the lowest hole at its limit of 0.70) and the window's acoustic length
  (8.34 mm), so that F4 to D6 stand in tune at a medium breath: mean 0, scatter 13 cents, largest F4 +29 (the original's
  F4 is +27 on the sheet), C5 -28, G sharp 4 -22.
- The jet (engine.rs `Jet`): the edge 0.025 mm off the jet's middle (it sets the even harmonics; see Tone below); `delta` 2.25; the wave on the jet averaged over
  its transit (`smooth`); the gain rising with the frequency (`growth` 0.178 with `steep` 4, after the rising growth
  rate measured by de la Cuadra); the wave's speed half the jet's (`conv` 0.5; the published models have 0.4); the
  windway's air inertia (`channel`, 27 mm) and the jet's own flow (`flow`).
- A pinched thumb hole as a narrow slit with its own friction (`part_loss`).
- The player: 150 Pa at A4, rising with the note's frequency to the power 1.35 (110 Pa at F4, 714 Pa at F6; the sheet
  has 118 and 471: the model's top notes need half as much pressure again as the original's); the breath moves it
  only from 0.85 to 1.03 times that (more, and F4 and F sharp 4 break). A held note moves 10 cents or less with the
  breath.

Played from silence at three breaths every note F4 to F6 speaks in its register (E6 by the tuning table). Starts (10 ms breath rise): 8 to 15 periods from F4 to A5, 15 to 27 up to D6; a real alto about 12.

Not right yet: after a slurred leap down of an octave or more (C6 to C5, F5 to F4, D6 to D5) the low note stays in the
upper register. With the wave slower (`conv` 0.42) those are right but C sharp 6 to F6 stay in the lower register; no
setting of the jet does both, so the fault is taken to be in how the two registers of the pipe compare. E6 slurred from F6 or from E5
lands on another of its resonances. The holes
stand on the engine's 4 mm grid. Not compared with a recording. The app's recorder presets belong to the first model
(its tuning table, its pressure and jet) and must not be applied to this one.

Tone (2026-12-17): against a recording of a baroque alto playing a chromatic scale (the owner's, not in the repository),
medians over the scale, dB under the fundamental, the model through the recorder presets' chain (no enhancer):
2nd -36 (model -35), 3rd -22 (-23), 4th -45 (-46), 5th -28 (-33), 6th -42 (-51). The edge's offset from the jet's
middle sets the even harmonics (none at 0; -28 dB at 0.05 mm). The app's presets for this model (`presets/10*_recorder_*`:
Room, Hall, Alto, Soprano, Tenor; the sizes are the horn resized, the tenor without the E6 entry, which its size does
not need at a medium breath) are the first model's chains without its tuning table and player; without a preset the app plays any horn
through the default chain, which is the saxophone's (an enhancer), and a recorder does not sound like one through it.
Level and air (same recording): the model's upper octave stood 8 dB louder against the lower than the recording's
(F4 to D6 within about 3 dB there), which the owner heard as a harsh second register; the jet's `balance` (a level
factor, not physics) is 1.93 for it. The recording has 15 to 30 dB more above 6 kHz than the model alone: the presets'
breath noise (0.07) brings the bands from 6 to 16 kHz to within a few dB of it.

## Second model of the renaissance alto (`rt/ganassi_v2.json`, `../mkrecorder.py`)
Owner, 2026-12-17: "Renaissance is the older wide bore instrument. Clean the menu. Build it from scratch." Built as the
baroque alto's second model: SAM 135 as measured (bore, holes, window 13.6 by 5.4 mm), every length times 2^(1/12), a
copy in G at a' = 440 of an original that stands near a' = 466. No tuning table.

Ours, to confirm (2026-12-17):
- The holes' acoustic size (1.107 x, as the baroque alto's) and depth (4 mm), each hole's size again (two rounds of
  fitting; the products are in the script, 0.94 to 1.39) and the window's acoustic length (6.07 mm), set so that G4 to
  C6 stand in tune at a medium breath. No tuning sheet of the original was used: none is to hand.
- The windway (1 mm high at its exit, 27 mm for its air's inertia) and the edge's offset (0.04 mm).
- B flat 5: the fork with the thumb hole and the first hole open (spec/WxControl.agda, to confirm), blown 1.4 times
  as hard as its neighbours (`note_voicing`); Bolton's fingering sounds a ninth low on the model.
- The player: 190 Pa at A4, power 1.35, the breath from 0.85 to 1.03 of that.
- The jet drives less and the window loses more than the baroque alto's (`growth` 0.12, `delta` 1.5, `vena` 0.4), for
  the tone.
- The engine's `thumb_open` (a pinched thumb hole's opening apart from a half-covered finger hole's) was added for
  this model and is not used in the end: both are 0.25.

Played from silence at three breaths every note G4 to E6 speaks in its register, within about 25 cents (mean +8); a
slurred scale G4 to C6 and back is clean; a held note moves about 10 cents with the breath above the pp point. The
notes above C6 are the folded ones (the top stays 84): the chart's own fingerings for 85 to 88 sound a ninth low.

Tone, against a recording of a renaissance recorder playing a piece (the owner's, not in the repository; medians, dB
under the fundamental): 2nd -29 (model -25), 3rd -22 (-17), 4th -38 (-41), 5th -36 (-38), 6th -44 (-43). Starts at a
medium breath: G4 about 125 ms, D5 70 ms, A5 75 ms. The presets (`presets/11*_ganassi_*`: Room, Hall, Alto, Soprano,
Tenor) are the clean chain with breath noise; the first model's presets (its tuning table, player and jet) are no
longer in the app. Slurred leaps and soft-breath behaviour have not been tested as far as the baroque alto's.
