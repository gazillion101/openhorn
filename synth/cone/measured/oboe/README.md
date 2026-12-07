# Oboe (provisional)

Owner, 2026-12-06: "lets add oboe". **No measured oboe was read**: the dimensions are typical figures for a modern
oboe from memory of the literature. A measured bore and hole table should replace them.

## What we built (`mkoboe.py`)
- Reed and staple are part of the solved bore (as the duduk's reed is): a double reed 7 mm wide with a 0.4 mm slit,
  25 mm of cane on a staple whose bore widens from 2.5 to 4.7 mm at 72 mm from the tip.
- A cone from there to 16 mm where the bell begins, then a bell flaring to 37 mm over 60 mm. The length is found so
  that B flat 3 is in tune: 627 mm from the reed's tip.
- 15 holes, one per semitone (spec/WxControl.agda: no forked fingerings, no half holes), 3 mm across at the top to
  8 mm at the bottom, placed by the tuner (alto.tune) and voiced by playing in both registers (`voice_oboe.py`).
- Two octave vents, 1.4 mm across: from D5 at about 159 mm from the tip, from A5 at about 103 mm.
- Reed and player: found by search from the clarinet's (a much narrower, stiffer reed with a higher resonance).

## Range
B flat 3 to C sharp 5 in the first register, D5 to B flat 5 in the second. B5, C6 and C sharp 6 did not sound (a
third vent helped only at soft breath), so the top is B flat 5 and higher notes are made by scaling the horn an
octave. No third register.

## Playing test (25 notes, breaths 40, 70, 100, 127)
Without tuning tables: right note 99 of 100; the pitch falls with breath, from about +15 cents at 40 to -20 at 127
(top of the second register: +50 to -60). With the tables (`oboe_tables.py`: `tune` per note, fine table per
breath) the notes are within 16 cents at the two middle breaths (up to 50 at the softest and hardest in the top of the second register), but four of 100 then jump to the upper register (E4
and E flat 4, D5 and E flat 5, each at one breath): those notes are on the edge.

## Not done
A measured instrument. The top of the range. The pitch's fall with breath (a real oboe is steadier). Its voice has
not been compared with a recording, and nothing has been heard yet.
