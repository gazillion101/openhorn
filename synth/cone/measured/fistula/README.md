# Flûtiau bourru (a fictitious instrument)

In the app's menu under its French name (owner, 2026-12-06: "Call it in french"); `fistula` in the spec and the code.

The *flûtiau bourru* of Boris Vian's story "L'Écrevisse", in Natalya Mavlevich's Russian translation «гнус фистула»
(owner, 2026-12-06). The story names the instrument and says it is hard to play; it gives no construction. Everything
below is therefore ours, to confirm.

## What we built
- A small duct pipe, a soprano in C: the voiced baroque alto recorder model (`rt/recorder_v1.json`, see
  `../recorder/README.md`) with every dimension two thirds. The engine's grid draws a pipe that short too coarsely, so
  the file keeps the alto's tube and says `oversize` 7: the engine plays it 7 semitones faster, which is the same
  thing. Fingering: the baroque recorder's chart (spec/WxControl.agda, `fistula`).
- The gruff voice: a buzzing membrane over a side hole a little below the window, as on a Chinese dizi (`Membrane` in
  `rt/src/engine.rs`). It is a mass on a spring that stiffens as it stretches; the bore's pressure moves it, it takes
  air from the bore and is heard like any other opening. Values, at the alto's size: hole radius 5 mm, 40 mm from
  the window, own resonance 1800 Hz with quality factor 20, 0.003 kg/m^2, stiffness doubled at 20 micrometres.

## Playing test (`mkfistula.py`, four breaths, 25 notes C5 to C7)
Right note 92 of 100 with the membrane (98 of 100 without). The upper harmonics (5th to 12th) rise from about -55 to
-65 dB under the fundamental to -7 to -25 dB. In tune through the tuning table, measured again with the membrane on.
The alto recorder file's output low-pass (1.5 kHz, inherited from the saxophone) hid the buzz (owner, 2026-12-06:
"I don't hear the membraine buzz"); this horn has it at 9 kHz.

## Not done
Nothing from the story's detail is modelled (the B flat that takes a stretch of two centimetres, the trills). Whether
"gruff" should be more than a buzz (a rattle against a stop, a growl) is open: nobody has heard this yet.
