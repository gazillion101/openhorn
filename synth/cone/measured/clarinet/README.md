# Measured clarinet (B flat)

Published measurements of two real clarinets, re-typed by us from the arXiv copies (read December 2026), with thanks:

- `bore_debut2005.json`, `holes_debut2005.json`: V. Debut, J. Kergomard, F. Laloë, "Analysis and optimisation of the
  tuning of the twelfths for a clarinet resonator", arXiv:physics/0309051 (Applied Acoustics 66, 2005), table 3:
  bore diameter from the reed tip to the end of the bell, and the 24 holes, of one instrument.
- `holes_moers2011.json`, `fingering_moers2011.json`: E. Moers, J. Kergomard, "On the cutoff frequency of clarinet-like
  instruments. Geometrical versus acoustical regularity", arXiv:1101.4742, tables 1 and 2: place, radius, chimney
  height and bore radius at each of the 24 holes of another instrument, and the first open hole of each note.

The model (`../mkclarinet.py`, `../voice_clarinet.py`, `../clarinet_model.py` → `../clarinet_geom_v1.json`,
`rt/clarinet_v1.json`) uses the first paper's bore and the second's hole sizes. It is not a copy of either instrument
and is not named after one.

What is ours, and therefore our error if it is wrong:
- one hole per semitone, opened from the bell upward (spec/WxControl.agda): 18 of the 24 holes (numbers 1–8, 10, 11,
  12, 14, 16, 17, 18, 20, 21, 23), no cross or forked fingerings, no altissimo fingerings;
- the holes' places: the tuner starts at the measured places and moves each hole (up to about 1 cm, the top one 2.7 cm)
  until its note is in tune by playing; sizes stay near the measured ones;
- one chimney height for every hole (9 mm acoustic length open, 7 mm closed);
- the mouthpiece: a duct of about 10.5 cc ending on the barrel's diameter at 89 mm (cylinder then cone, after the model
  in M. van Walstijn's thesis, Edinburgh 2002), narrowed under the reed; not a measured interior;
- the register vent: the measured place moved about 6 mm up and the radius reduced for our shorter chimney, by search
  on which notes speak;
- the air temperature (32 °C) as the one calibration of the lowest note;
- the reed and player: the alto's, made narrower (13 mm), closer to the lay and more damped until every note speaks in
  its register; not fitted to recordings.

Playing test (`clarinet_model.py`): all 33 notes, sounding D3 to B flat 5, speak in the right register at four breaths.
Pitch falls with breath, from about +20 cents very soft to −20 very loud; the top note is 17 to 42 cents flat.
