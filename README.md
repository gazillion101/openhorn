# Openhorn

A physical model of a saxophone that you play from a wind controller, in real time.

The horn is simulated as an air column: a conical bore with tone holes, a bell, a mouthpiece and a reed, solved
sample by sample. Notes are played the way the instrument plays them, by opening holes and blowing, so slurs,
attacks, octave breaks and breath noise come out of the physics instead of being added afterwards.

Status: research prototype. One instrument (an alto), two registers, playable live from a Yamaha WX5 over MIDI.
It is not finished, and the known faults are listed below.

## Background

Physical modelling of wind instruments reached players through Stanford. Julius Smith's digital waveguide work at
CCRMA was licensed to Yamaha in 1989, and Yamaha's development led to the VL1 in 1994 and the VL70-m module that
many wind-controller players still use. Stanford's own physical-modelling project, Sondius, started in 1993, and
in 1997 Stanford and Yamaha pooled their patents (more than 400 patents and applications) into the joint
Sondius-XG licensing programme. The early patents have since expired, and the hardware of that generation has not
been made for a long time.

A waveguide was the way to make a physical model fit the processors of the 1990s. Today a laptop can solve the air
column directly: the bore as it is shaped, every tone hole, the reed as a moving part. That is what this project
does.

It also means the horn no longer has to be simplified to fit the method. The solver works on a bore of any
profile, cell by cell, so the model can follow a real instrument: the neck's own taper, the bow, the flare of the
bell, each tone hole at its measured place and size. The current model still uses a straight cone; moving to a
realistic, freely shaped bore is the next step, and the measurements against a real alto already show where the
cone falls short.

It is written by a physicist and programmer who has played a WX5 into a VL70-m for years and wants the instrument
that should have come next: the same playing feel, a model that can be opened and understood, and controls an
ordinary player can use. The VL70-m serves here as the reference for how such an instrument responds.

Openhorn is a descendant of that work in spirit only. It shares the idea of a physical model, not the method: there
is no waveguide here, only the differential equations of the air column and the reed, solved numerically. Those
equations are physics and belong to no one. The project is independent of Yamaha and Stanford and uses none of
their code or voice data.

## What is here

| Path | What it is |
|---|---|
| `rt/` | Rust real-time engine. `play` and `gui` play live from MIDI; `render` and `replay` render offline. Model files are `rt/alto_v*.json`. |
| `synth/cone/` | Python reference of the same model (`alto.py`), and the fit of its reed, loss and bore parameters to recordings of a real alto (`fit.py`). The Rust engine is checked against it sample by sample. |
| `synth/takes/` | Playability tests: a generated etude and replays of recorded performances, judged for wrong notes. |
| `spec/` | Rules the code must follow, written in Agda and compiled to an oracle that the tests ask (MIDI decoding, note to fingering, register and size rules). |
| `hardware/mouthpiece/` | CAD sketch of an instrumented test mouthpiece (visualisation only). |

## Run it

```
cd rt
cargo build --release
./target/release/gui alto_v14.json --chain chain_natural.json
```

The GUI listens on the first MIDI input. It expects breath on CC 2 and lip on pitch bend, as a WX5 sends them.
`chain_natural.json` switches the effects off, apart from a little room reverb.

The Python side needs `numpy`, `numba`, `cma` and `soundfile`.

## How the model was made

The tone holes of a given bore are placed and sized from its input impedance (`alto.tune`). Reed stiffness and
resonance, wall loss, the player's embouchure at three dynamics and the bore's end radius, taper and chimney height
are then fitted so that the radiated spectrum, noise level and attack time match anechoic recordings of a real
alto. The targets in `synth/cone/targets*.json` are spectra measured from the University of Iowa Musical
Instrument Samples.

## Known faults (model `alto_v14`)

- The top two notes of the second register (sounding C5, C#5) can jump an octave when tongued.
- Tongued low notes (sounding D3, E3) can jump an octave.
- Soft playing is brighter than a real alto; loud playing is darker above about 1.6 kHz.
- Notes above the second register are played on a scaled-down copy of the same horn.
- The bore is a straight cone. A real saxophone is not, and the measurements show where that matters.

## Spec

`spec/VlSysex.agda` describes the SysEx framing of a Yamaha VL70-m, which the project uses as a reference device.
Its implementation is not part of this repository.

## Licence

Apache License 2.0, see `LICENSE`.
