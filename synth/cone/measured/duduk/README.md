# Duduk in A (provisional)

No complete measured duduk could be read. The paper that has one, J.-B. Maugeais and J.-P. Dalmont, "What makes the duduk
special", Acta Acustica 8, 60 (2024), doi 10.1051/aacus/2024037, could not be downloaded by our tools (December 2026);
the numbers below that are credited to it come from search-result excerpts and are to be checked against the paper.

- `body_hyeforum2003_*.json`: an owner's ruler measurements and a seller's figures for a duduk in A (HyeForum thread
  "Duduk", 25 November 2003, https://hyeforum.com/topic/7568-duduk/): 355 mm long, bore about 12 mm, holes about 10 mm.
- `reed_acoustics_maugeais_dalmont2024_PARTIAL.json`: reed 105 mm long, 18 mm wide at the tip, slit about 0.3 mm,
  resonance 480 Hz, stiffness 15 MPa/m, closing pressure about 4500 Pa (as excerpted, not read).
- `fingering_range.json`: range and fingering practice from several pages.

The model (`../mkduduk.py`, `../voice_duduk.py` → `../duduk_geom_v1.json`, `rt/duduk_v1.json`) uses the body length and
bore, and the reed's length, width, slit, stiffness and resonance.

What is ours, and therefore our error if it is wrong:
- 12 holes, one per semitone, over one octave (sounding F sharp 3 to F sharp 4), placed by our tuner and voiced by
  playing; a real duduk has eight finger holes and a thumb hole on a diatonic scale and half-covers for the semitones;
- the inside shape of the reed (flat at the tip, widening to the bore, 95 mm outside the body) and its volume;
- chimney heights (9 mm acoustic length open, 5.5 mm closed);
- the reed's damping and the player (the alto's), not fitted to recordings.

Playing test (`voice_duduk.py`): all 13 notes speak at three breaths. In tune within 3 cents at a middle breath; the
pitch falls with breath, about +30 to +55 cents very soft and -27 to -55 very loud, most at the top.
