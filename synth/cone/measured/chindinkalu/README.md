# Chindinkalu flute (a fictitious instrument)

Droopy McCool's instrument in the Star Wars films. The sources say only that it is a long straight pipe made from
a hollowed plant stalk, the longest wind instrument of its band. Owner's choices (2026-12-06): an overtone
instrument; each fingered note sounds the nearest natural overtone; blown through a duct, like a fujara; a low G
pipe with the melody from G4 to D6. Everything else is ours, to confirm.

## What we built (`mkchindinkalu.py`)
- A cylinder 28 mm wide and 1.72 m long without finger holes (the owner chose "about 1.2 m, low G"; those two do
  not go together, a low G pipe is this long, and we kept the G and the range). A window 14 by 6 mm at the top.
- The far end is open, or stopped by a finger (`Engine::set_stop`). Open, the pipe sounds the multiples of its
  fundamental (97.9 Hz as the tube sounds it); stopped, the odd multiples of half of it. The chart in
  spec/WxControl.agda (`overtone`) names, for each note from G4 to D6, the nearest of these.
- The notes are the pipe's own, not tempered and not corrected: no tuning table.

## The jet (new in the engine, `Jet::lag`, `Jet::hp`)
An overtone flute chooses its note by how hard it is blown. Three things were needed for the model to do that:
- the blowing pressure rises with the square of the note's frequency (`rise` 2), so the jet's speed follows the note;
- the jet amplifies slow waves less (`hp`: two high-pass poles that follow the jet's speed), as a real jet does;
  without it a hard-blown pipe fell back to a low overtone;
- the player's crossing time allows for a fixed delay in the loop (`lag`, 0.12 ms, found by playing) and for the
  delay of the jet's own filters.
Not physics: the window's length follows the note as a flute player's lip does (a real duct is fixed), and the breath
changes the pressure by only a tenth either way, so that the fingered note, not the breath, chooses the overtone.
A level balance (`balance` 2) evens out the loudness, which otherwise rises about 20 dB from G4 to D6.

## Second pass (2026-12-06, after playing: "hardly playable")
Which overtone spoke depended on small details of the attack. The player now holds the overtone aimed at with a
resonance on the jet's wave (`Jet::focus` 6, not physics; see `../fujara/README.md`); the jet's own filters (`hp`,
`cut`) are off again, and the breath changes the pressure from 0.6 to 1.5 times.

## Playing test (four breaths, 20 notes)
Right overtone 79 of 80 (before: 70); the miss is the top note at the softest breath. Stopped notes sound 3 to 16
cents above the exact multiple (a stopped end has no end correction), open ones within 6 cents up to the 16th.

## Third pass (2026-12-06: "yeah better do a fujara scheme")
The natural-overtone reading above is dropped. The chindinkalu now plays by the fujara's scheme
(`../fujara/README.md`): the end always open, every note from G4 to D6 on the nearest harmonic, the pipe's length
changed to bring it in tune. Its file is written by `mkfujara.py ... kind=chindinkalu` (the fujara's pipe and tuning
table from G4 up); `mkchindinkalu.py` remains for the pipe and jet, and its own playing test is of the old scheme.
So for now it is the fujara's upper two and a half octaves under another name. Playing test: as the fujara, 126 of
128 over G3 to D6, the two misses the top two notes at the softest breath.

## Not done
Breath choosing the overtone, as on the real thing. The lowest overtones (below the 4th harmonic). Nothing heard yet.
