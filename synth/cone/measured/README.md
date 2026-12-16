# Measured alto saxophone bore

The bore profiles in `postma_bore/` and the tone-hole diameters in `postma_alto_holes.json` are measurements by
**M. Postma**, published on his site, http://sax.mpostma.nl/ (pages "Boringprofiel" and "Gaten", read December 2026).
His site states that its texts are free to use with credit to the source. Thank you.

- `postma_bore/*.txt`: internal diameter (mm) against distance from the neck entrance (cm) for three modern altos,
  digitised by us from his published graph. Reading error about 0.15 mm on top of his stated 0.1 mm.
- `postma_alto_holes.json`: his table of tone-hole diameters and hole/bore area ratios.

Soprano and tenor (2026-12-04), from the same site:
- `postma_bore/sop_y922.txt`, `ten_y62.txt`: one modern soprano and one modern tenor, digitised by us from his graphs
  "BoreProfile S" and "BoreProfile T" (bottom trace of each).
- Tone-hole diameters from his tables (pages "Gaten", soprano and tenor), written into `mkhorn.py`.
- `mkhorn.py` builds the horn (`soprano_geom_v1.json`, `tenor_geom_v1.json`), `mkmodel.py` the playable model
  (`rt/soprano_v*.json`, `rt/tenor_v*.json`); `synth/takes/two_vents.py` places the two register vents and measures the
  tuning table.
- Soprano, current (`soprano_geom_v2.json`, `rt/soprano_v2.json`): the geometry as read, a mouthpiece of 4 cc (a real
  soprano mouthpiece with its reed: Chen, Smith and Wolfe, Acoustics Australia 2009), and the air temperature, that
  is the speed of sound, as the one calibration: 15.3 degrees brings the lowest note to pitch. The first version (v1)
  added 2.5 cm of cone before the bell arc instead; it is kept for comparison.
- Ours for these two: the calibration just described, the
  bell arcs (the alto's, scaled), the tenor's bow (88 to 108 cm), chimney heights, and the reed and player, which are
  the alto's scaled to the horn and then adjusted for steadiness, not fitted to recordings.

What is ours, and therefore our error if it is wrong:
- the digitisation (`realbore.py` reads it: a 1 cm median of the trace, never narrowing toward the bell);
- the last 1.5 cm of bell to the rim, taken from A. Lefebvre's thesis (McGill 2010): a tangent arc of radius 17.77 mm
  whose centre is 58 mm from the axis, with wavefronts treated as spherical caps;
- the bow as a bend of 54 mm centre-line radius between 64 and 81 cm (less inertia, same volume);
- tone-hole positions, which our tools choose (`mkreal.py`; for the real-keywork horns `realkeys.py`, which takes
  the hole sizes from Postma's tables and places each hole by the played pitch). Postma measures hole positions and key
  heights but does not publish them; his hole/bore ratios are, in his words, indicative only;
- chimney heights (8 mm acoustic length open, 4 mm closed) and the two register vents (a body vent and a neck vent, as on a real
  saxophone), whose places and size are found by search (`synth/takes/two_vents.py`), not measured.

`alto_geom_v16.json` is the resulting horn; `rt/alto_v16.json` is the playable model built on it. The models are not
copies of any maker's instrument and are not named after one.
