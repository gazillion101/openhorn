# Concert flute in C

The tube and the tone holes are the measured geometry of one modern open-hole flute with a C foot, from
**P. Dickens, "Flute acoustics: measurement, modelling and design", PhD thesis, University of New South Wales, 2007**
(http://hdl.handle.net/1959.4/40607), appendix B. The dimensions we use are re-typed in `../mkflute.py` (positions are
our sums of his segment lengths); his files are not copied here. The thesis is published under CC BY-NC-ND 3.0 AU;
we use measured dimensions with credit, as for the other instruments. With thanks.

Also used, as guidance and not as data files:
- J. Coltman, "Designing the scale of the Boehm flute" (Woodwind Quarterly, 1994): the acoustic length of an open hole
  under its pad.
- The jet-drive model of Verge, Fabre and others as printed in S. Terrien et al., arXiv:1402.3143.
- N. Fletcher, "Acoustical correlates of flute performance technique" (JASA 1975): blowing pressure about 0.8 Pa per Hz.
- Dickens again for the player: a quarter of the embouchure hole under the lip, and a load outside the hole that grows
  with the note played.

What is ours, and therefore our error if it is wrong:
- 13 of the flute's 16 holes, one per semitone opened from the foot upward (spec/WxControl.agda); the two trill holes
  and the duplicate G sharp are left out; the second octave is the first overblown; no third-octave fingerings;
- the head as a straight taper (his model of it), the tuning slide closed;
- one acoustic length for every open hole with its pad (10 mm) and for every closed one (1.5 mm);
- the embouchure hole's lengths (8.4 mm, plus 4 mm outside times the factor that grows with the note);
- air at 30 degrees along the whole tube;
- every number of the jet and the player (`../flute_settings_v1.json`): lip slit 0.64 mm by 10 mm, the jet aimed 2
  degrees into the hole and crossing in 0.17 of the note's period, blowing pressure 400 Pa at A4, 1.65 times that in
  the second register, and less on the lowest notes. These are the player's settings (Params::jet), sliders in the app;
- the listener stands 60 degrees off the tube's axis. Square to the tube the embouchure hole and the first open hole
  are equally far away and the even harmonics, which leave them in opposite phase, cancel: the flute then has a
  clarinet's spectrum. Every opening's sound, the embouchure hole's included, is heard after its own travel time;
- the jet stops amplifying fast disturbances (two first-order sections at 0.2 x jet speed / jet height): without this
  the model whistles on high resonances. This stands in for the real jet's instability falling off with frequency.

The jet exists only in the Rust engine (`rt/src/engine.rs`); the Python reference (`synth/cone/alto.py`) has no jet.

Playing test (`../mkflute.py`, `../voice_flute.py`, `../voice_flute2.py`, `../flute_diag.py`): of 26 notes, C4 to
C sharp 6, at four breaths, 101 of 104 speak in the right register when tongued (C4 and C sharp 4 are silent at the
softest breath; D5 drops an octave at the fullest); 17 of 18 octave slurs and 7 of 8 step slurs into the second
register land there. Tuning is within 23 cents (the low register up to 15 flat, the second up to 23 sharp) and hardly
moves with breath. Loudness also changes little with breath, about 2 dB from soft to full.

Loudness across the range: as first built the lowest notes were about 22 dB under the highest at one breath. The
player now opens the lips wider (`widen` 1.5) and draws them back (`reach` 1.0) for notes below A4, which gains about
6 dB at the bottom, and a level balance that is not physics (`balance` 1.1: output times (440 / frequency) to that
power) takes the rest down to about 8 dB from C4 to C sharp 6. The second harmonic is
10 to 20 dB under the fundamental, the third lower.

## Second voicing (`rt/flute_v2.json`, `../mkflute2.py`), 2026-12-17
Owner: "our flute sucks. VL70m flutes from Matt Traum are way better", and two recordings of a played flute (not in the
repository). The tube and holes are the first model's; the jet, the player and the output are set against the
recordings. Medians over a chromatic scale C4 to C7 through the Room preset's chain, dB under the fundamental:

| | recordings | first voicing | second |
|---|---|---|---|
| lowest octave: 2nd, 3rd, 4th harmonic | 0, -5, -15 | -11, -14, -8 | -6, -24, -13 |
| upper registers: 2nd, 3rd, 4th | -14, -20, -32 | -22, -17, -35 | -16, -14 to -23, -33 to -42 |
| level, upper registers over the lowest octave | 12 dB | 4 dB | 10 dB |
| start (to 90 %), C4, G4, D5, A5, E6, ms | | 54, 193, 140, 192, 91 | 61, 149, 121, 102, 63 |

Every note C4 to C7 speaks in its register from silence at a soft, a medium and a hard breath. A held note moves a few cents with the breath. What is changed and why is in the script. Ours, to confirm: all of
it, above all the embouchure hole's loss (vena 0.3), D5 blown softer than its neighbours, and the level balance.

Not right yet: the lowest octave is too pure (its 3rd harmonic 19 dB under the recordings') and 10 to 25 cents flat
(blown softer, so that it does not overblow); D5 slurred up from D4 stays on D4; the band from 2 to 6 kHz is about
10 dB over the recordings', above 6 kHz the presets' breath noise (0.04) stands in. The presets Round and Clear belong
to the first voicing (its player and jet) and are no longer in the app. The recorders' jet smoothing (`smooth`) breaks
this flute's upper registers and is not used.
