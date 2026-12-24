# Kaval and ney: sources and what is ours

Two flutes blown across the rim. Built by `../mkrim.py`, tuned and voiced by `../voice_rim.py`; the models are
`rt/kaval_v1.json` and `rt/ney_v1.json`. The JSON files here are our notes of the published numbers (read 2026-12-06),
each with its citation and address. None of the sources states a licence: we use the numbers, not their text or figures.

## Kaval in D
- Hole places: M. Slama's table for a D kaval of plastic pipe, which agrees with D. W. Papuga's within 3 mm a hole
  (`kaval_body_slama.json`, `kaval_body_papuga.json`). 635 mm long, a 16 mm cylinder, every hole 8 mm. These are
  makers' tables, not a measured wooden kaval: none is published.
- The four bottom holes that are never fingered are always open. The lowest two are at one place and are in the file
  as one hole of twice the area.
- Fingering: J. Snider's chart (`kaval_fingering_snider.json`).

## Persian ney in C
- Length 560 mm, 19 mm inside at the top, 14 mm at the bottom, six holes of 9 mm and their places: the C row of
  K. van den Doel's table of 21 cane neys (`ney_persian_body_vandendoel.json`).
- Fingering and the half holes: his playing-technique page (`ney_persian_fingering_blown_end.json`).

## Ours
- The rules (spec/WxControl.agda, to confirm): notes between the holes with a half-open hole; the two notes above all
  holes open with the lip; the second register an octave up by the jet; the ney's second hole as E natural.
- The ney's bore between its ends (a straight taper). The cane's nodes are left out: their size is not published.
- The blown end: nobody has published the opening the lips leave, the jet's length or the blowing pressure. In the model
  it is a hole one cell from the closed top: kaval 0.225 of the bore's area and 11.5 mm long, ney 0.3 and 22 mm (the
  ney is played between the teeth, which lowers it by about a semitone). Both found by playing, for the tuning.
- The wall (the holes' depth): kaval 1.3 mm, ney 4 mm; a half hole: kaval 0.35 open, ney 0.5. Found by playing.
- Jet and player: the flute's, with the jet's travel shortened for the kaval and more pressure in the ney's second
  register.
- The tuning table: after the above, each note is still up to 52 cents (kaval) or 91 cents (ney, its half-hole notes)
  off; the table makes the engine play each note that much the other way.

## Playing test
Kaval: all 24 notes (D4 to C sharp 6) at four breaths in the right register, within 5 cents. Ney: 95 of 96 (one top note
drops an octave at the softest breath), within 5 cents. Neither has been compared with a recording of the instrument.

## Not read
Oktav, Tan and Basaran 2026 (Acta Acustica 10:52, 26 Turkish neys); Tupanjanin and others 2023 (seven kavals);
Mohammady Talvar and others 2016 (a Persian ney's input impedance). All three were blocked to us.

## Quena in G (`rt/quena_v1.json`)

Not a measured instrument: no quena is published with its bore and hole places. Typical sizes, and ours (2026-12-10):
an 18.5 mm cylinder, six finger holes (from the bottom 10, 11, 8, 10, 10, 10 mm) and a thumb hole of 9 mm, wall 2.25 mm.
The length (405 mm) and the hole places (330, 290, 272, 237, 206, 179 and 170 mm from the notch; the model's grid is
4 mm) were found by playing the model until the holes opened in order sound G major, each within 11 cents; the tuning
table takes the rest. The notch is in the model as the kaval's rim opening with the flute's jet. The second register
is up to 130 cents flat before the table (notes 85 to 89). Notes 80 to 82 and 89 to 91 have their own lip setting
(`note_voicing`), without which they jump a register at some breaths. Played at breaths 35 to 127 every note 67 to 91
sounds its pitch within 8 cents, except 89, which falls an octave at breath 35 and below.
`mkrim.py quena`, `voice_rim.py quena`.

## Siku, the Andean pan flute (`rt/siku_v1.json`)

Not a measured instrument. Typical sizes, and ours (2026-12-10): the pipe of the lowest key, E4, a 12 mm cylinder
250 mm long, stopped at the far end, cane 1 mm thick. Every key from 64 to 88 has its own pipe: the engine stops the
far end and scales this one pipe to the key's note (spec/WxControl.agda: `overtone` 1, `stopped`, `scaled`), so all
keys behave alike. The opening the lips leave at the top is half the bore's area with an acoustic length of 12 mm
(at 9 mm one attack in a few hundred jumped to the pipe's next resonance, a twelfth up); blowing pressure 350 Pa, jet
noise 0.06 (breath noise 26 to 35 dB under the tone); the jet and the player are otherwise the quena's.
`fundamental_hz` (633.8) is twice the note the unscaled stopped pipe sounds, found by playing.
Between 60 and 115 Pa the model whistles the pipe's next resonance, louder than the note. The breath curve therefore
starts at 150 Pa with the first breath (`b_thr`, `g_thr`), and the presets' level table makes the soft end soft.
Played with attacks of 4 to 300 ms, in both the double and the single precision build: every key sounds its own note
at breaths 2 to 127 (1125 notes, none wrong); against the tempered note -3 cents at breath 40, -1 at 60, 0 at 80,
+2 at 100, +3 at 127; flat below (-7 at 25, -15 at 10). No tuning table. It has no chiff of its own beyond the jet's
start, and has not been compared with a recording.
`mksiku.py`.
