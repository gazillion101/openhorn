# Duduk in A (provisional)

No complete measured duduk could be read. The paper that has one, J.-B. Maugeais and J.-P. Dalmont, "What makes the duduk
special", Acta Acustica 8, 60 (2024), doi 10.1051/aacus/2024037, could not be downloaded by our tools (December 2026);
the numbers below that are credited to it come from search-result excerpts and are to be checked against the paper.

- `body_hyeforum2003_*.json`: an owner's ruler measurements and a seller's figures for a duduk in A (HyeForum thread
  "Duduk", 25 November 2003, https://hyeforum.com/topic/7568-duduk/): 355 mm long, bore about 12 mm, holes about 10 mm.
- `reed_acoustics_maugeais_dalmont2024_PARTIAL.json`: reed 105 mm long, 18 mm wide at the tip, slit about 0.3 mm,
  resonance 480 Hz, stiffness 15 MPa/m, closing pressure about 4500 Pa (as excerpted, not read).
- `fingering_range.json`: range and fingering practice from several pages.

The reed (owner, 2026-12-06, with a photograph and a description): not a mouthpiece with a reed on it and not two
separate blades, but one piece of cane tube, round at the end that goes into the body and pressed flat at the other,
where its two sides leave the slit; a bridle round the middle sets the opening, a cap keeps the tip flat when it is
not played. Wet, the tip stands about 2 mm open by itself; the lips cushion it and press it nearly shut.

The model (`../mkduduk.py`, `../voice_duduk.py` → `../duduk_geom_v1.json`, `rt/duduk_v1.json`) uses the bore, and the reed's length, width, slit, stiffness and resonance. The reed has no facing to
roll onto: its two sides meet and shut the slit.

What is ours, and therefore our error if it is wrong:
- 12 holes, one per semitone, over one octave (sounding F sharp 3 to F sharp 4), placed by our tuner and voiced by
  playing; a real duduk has eight finger holes and a thumb hole on a diatonic scale and half-covers for the semitones;
- the inside shape of the reed: a tube of 11.5 mm inside (half its circumference is the 18 mm of the tip) whose height
  falls evenly from round at the bridle, 55 mm from the tip, to the slit, the last 15 mm inside the body;
- the tube's sounding length: 333 mm of body, chosen for the lowest note. The measured body is 355 mm with an
  always-open tuning hole 59 mm above its end; nothing says how long that makes the tube act;
- the bridle and the 2 mm rest opening are not modelled: the slit is simply the height played;
- chimney heights (9 mm acoustic length open, 5.5 mm closed);
- the reed's damping and the player (the alto's), not fitted to recordings; the reed's resonance ended at 576 Hz in
  the search for steadiness, against the 480 Hz reported.

Playing test (`voice_duduk.py`): all 13 notes speak at three breaths. In tune within 2 cents averaged over the breaths; the
pitch falls with breath, about +20 to +50 cents very soft and -20 to -45 very loud.
