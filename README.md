# Openhorn

Physical models of wind instruments that you play from a wind controller, in real time: four saxophones, clarinet,
oboe, duduk, flute, kaval, ney, quena, pan flute, two recorders, a fujara, trumpet, trombone, French horn and tuba.
It began with the saxophone, which is still the most worked on. Since 0.7.0 there are also four bowed strings
(violin, viola, cello, double bass), a first try, played from the same controller: the breath is the bow.

Each instrument is simulated as an air column: its bore with the tone holes, the bell, the mouthpiece, and the reed,
the lips or the jet of air that drives it, solved sample by sample. Notes are played the way the instrument plays
them, by opening holes and blowing, so slurs, attacks, register breaks and breath noise come out of the physics
instead of being added afterwards. No samples, no oscillators.

If you know Audio Modeling's SWAM instruments or SampleModeling's: Openhorn is an open-source take on the same idea,
a wind instrument that is played, not triggered. It simulates the air column itself, and it is a research preview,
not a finished product.

**Try it in your browser: https://openhorn.pixtorium.com** (no installation; play the on-screen keyboard, or connect a
MIDI wind controller in Chrome or Edge).

**Hear it:** [a minute of the tenor saxophone](https://github.com/gazillion101/openhorn/releases/download/v0.6.0/OpenHorn-jam.mp4)
(the "Breathy" preset, played from a wind controller over a backing track; a video of the two waveforms).

**iPhone and iPad (beta):** install Apple's free [TestFlight](https://apps.apple.com/app/testflight/id899247664)
app, then open [the OpenHorn beta](https://testflight.apple.com/join/yTg7D93T) on the same device and tap Install.

**Download** (more controls and lower latency than the browser, and the plug-in for a DAW):
- **macOS, Apple silicon:** [one installer](https://github.com/gazillion101/openhorn/releases/latest/download/OpenHorn-macos-arm64.pkg) for the application and the plug-in (Audio
  Unit, VST3, CLAP). Run it; either part can be left out under Customize. In Logic the plug-in is listed as
  OpenHorn: OpenHorn.
- **Windows, 64-bit:** [one installer](https://github.com/gazillion101/openhorn/releases/latest/download/OpenHorn-windows-x64-setup.exe) for the application and the plug-in (VST3,
  CLAP). Run it; each part can be left out. The application is then in the Start menu. Windows may stop it with
  "Windows protected your PC": click **More info**, then **Run anyway**. The installer is signed (publisher: Igor
  Plotnikov); Windows shows this for any publisher it has not yet seen many downloads from.
- **Linux:** the application is built from source, below; [the plug-in](https://github.com/gazillion101/openhorn/releases/latest/download/OpenHorn-plugin-linux-x64.zip) is a zip:
  copy `OpenHorn.vst3` to `~/.vst3` and `OpenHorn.clap` to `~/.clap`.

After installing the plug-in, start your DAW (or let it scan for new plug-ins) and add OpenHorn as an instrument.
The Windows and macOS downloads are signed; the macOS one is notarized by Apple. Without an installer: the Windows
application as [one file](https://github.com/gazillion101/openhorn/releases/latest/download/OpenHorn-windows-x64.exe), and the plug-in's bundles alone, to copy by hand: [Windows](https://github.com/gazillion101/openhorn/releases/latest/download/OpenHorn-plugin-windows-x64.zip), [macOS](https://github.com/gazillion101/openhorn/releases/latest/download/OpenHorn-plugin-macos-arm64.zip).

Any MIDI wind controller or keyboard that is
plugged in is used; without one, the on-screen keyboard plays. Which MIDI input, how the controller sends its breath
(breath controller, expression, volume or channel pressure: the first start asks), the sound card and the engine's
rate are chosen on the Audio tab.
Instrument and preset are chosen from one menu: first the instrument (four saxophones, a clarinet, a duduk, a flute, a kaval, a ney, a quena, a pan flute, an oboe (provisional, `synth/cone/measured/oboe/README.md`), a baroque and a renaissance recorder, a fujara played as an overtone flute without fingering (`synth/cone/measured/fujara/README.md`), a trumpet, a trombone, a French horn and a tuba (`synth/cone/measured/brass/README.md`)), then one of its
preset tones (`rt/presets/`). Each preset is a starting position for the same controls, and every control keeps working
from it. Each instrument brings its own pages of controls (player, horn, tuning); effects, EQ, room and audio follow.

How it was built: [A physical model of saxophone](https://www.igorplotnikov.com/p/a-physical-model-of-saxophone). More writing by the author: https://igorplotnikov.com

Status: research prototype, version 0.7.0 a preview (what changed and what is still wrong: "Changes in 0.7.0" below).
The saxophones stand on measured bores (alto, the most worked on; soprano, tenor and baritone with the alto's reed
scaled to them), with two registers and palm keys, fingered as a real saxophone. The clarinet, flute, kaval, ney and
recorders are built from published measurements or makers' tables; the brass on measured tubes with lips after Adachi
and Sato; the oboe, duduk, quena and pan flute are provisional. Each instrument's own notes say what is measured and
what is ours. Playable live from any wind controller over MIDI (developed on a Yamaha WX5), or from the on-screen
keyboard with no instrument at all. It is not finished, and the known faults are listed below.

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
bell. The current model (`alto_v24`, `alto_v23` with the measured losses below) is built on the measured bore of a real alto. With the real bell, the bend of
the bow, breath-warm air and nothing calibrated, the tone holes our tuner places land within about a centimetre of
the real instrument's, and the top of the second register, which no straight cone could hold, simply plays.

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
| `synth/cone/` | Python reference of the same model (`alto.py`), and the fit of its reed, loss and bore parameters to recordings of a real alto (`fit.py`). The Rust engine is checked against it sample by sample. `measured/` holds the measured bore and the tools that turn it into a horn. |
| `synth/takes/` | Playability tests: a generated etude and replays of recorded performances, judged for wrong notes. |
| `synth/tone_match/` | Fitting a preset to a recording of a player (the recordings themselves are not in the repository), and the checks of slurs, starts and loudness across voices. |
| `rt/plugin/` | The instrument plug-in: the same voice as CLAP, and through clap-wrapper as VST3 and Audio Unit. Its window chooses the instrument and preset and shows meters and the controls (volume, transposition, breath, lip, embouchure). A preview, built by `.github/workflows/plugin.yml`. |
| `ios/` | The iPhone and iPad app (a beta on TestFlight): the same engine behind a C interface (`core/`), the screen in SwiftUI (`OpenHorn/`). |
| `synth/strings/` | The bowed strings: the tools that write the string files and fit each body to recordings. The model is `rt/src/string.rs`; its sources are listed under "Published work the model relies on". |
| `docs/` | The web demo: the same engine compiled to WebAssembly (`rt/src/web.rs`), running in an audio worklet. `docs/deploy.sh` builds and uploads it. |
| `spec/` | Rules the code must follow, written in Agda and compiled to an oracle that the tests ask (MIDI decoding, note to fingering, register and size rules). |
| `hardware/mouthpiece/` | CAD sketch of an instrumented test mouthpiece (visualisation only). |

## Run it

```
cd rt
cargo build --release --features single
./target/release/gui
```

`--features single` computes the air column in single precision: lighter, and what the released apps use. Without
it the engine is in double precision and matches the Python reference to rounding.

The GUI listens on a MIDI input if there is one (choose it on the Audio tab). Breath is read from CC 2 and the lip
from pitch bend, as a WX5 sends them, unless another breath source is chosen there. Without a controller, play the
keyboard at the bottom of the window with the mouse or the computer keys.
A MIDI keyboard plays too (`rt/src/player.rs` `Controller`, the same in the app, the plug-in and on the phone): a note
that comes with no breath is a key struck, played with a breath of its own, harder the harder it is struck; the last key
held sounds, and a key pressed before the last is let go is slurred. Pressing into the keys (channel pressure) swells the
note, the sustain pedal holds the breath (keys let go sound on, the next key is slurred), and the modulation wheel sets
the vibrato. Breath on controller 2 is always a wind controller's: from its first message the keys only finger. On the
other breath sources, which a keyboard sends too, breath that comes together with a note (within 30 ms) or with no key
sounding takes over, and a note with no breath is a key again. Or say which it is (Audio tab, "The MIDI input is played
by"; in the plug-in and on the phone, "Played by"): a keyboard, a wind controller, or found out as above.
`chain_natural.json` switches the effects off, apart from a little room reverb. `alto_v14.json` is the last
straight-cone model, for comparison.

The Python side needs `numpy`, `numba`, `cma` and `soundfile`.

## How the model was made

The tone holes of a given bore are placed and sized from its input impedance (`alto.tune`). Reed stiffness and
resonance, wall loss, the player's embouchure at three dynamics and the bore's end radius, taper and chimney height
are then fitted so that the radiated spectrum, noise level and attack time match anechoic recordings of a real
alto. The targets in `synth/cone/targets*.json` are spectra measured from the University of Iowa Musical
Instrument Samples.

## Changes in 0.7.0 (2026-12-24, a preview)

Bowed strings, a first try
- Violin, viola, cello and double bass (`rt/src/string.rs`): the string as its measured modes with stiffness and
  torsion, the bow's measured friction, a bow arm that cannot start or stop at once, and a body of resonances fitted
  to recordings (University of Iowa). The breath is the bow's speed and force.
- The key picks the string and the place on it (`spec/Strings.agda`): the highest string whose open note is not above
  the key. A key outside the instrument's range still sounds its own note, the string scaled longer or shorter.
- The app draws the instrument from above with the string, finger and bow, and its body's response with the harmonics
  of the note played.
- Violin, viola and cello sound an octave below the key a wind controller sends, the double bass two.

The plug-in
- CLAP, VST3 and, on macOS, an Audio Unit, for Windows, macOS and Linux: the app's voices in a host, played from the
  host's MIDI (notes, breath, pitch bend as the lip). Checked in Ardour (VST3, Linux) and Logic Pro (Audio Unit).
- Its own window: the instrument by family, its presets, meters for note, breath, lip and level, and the controls.
  The pictures of the app are not in it yet.

iPhone and iPad
- A first version of the app is in beta on TestFlight (link above): instruments and presets, an on-screen keyboard,
  USB and Bluetooth MIDI.

The app
- The instrument menu is ordered by family: saxophones, other reeds, flutes, end-blown flutes, recorders, brass,
  strings.
- The engine is faster (a saxophone 10 to 25 %), the sound unchanged.

Still wrong
- Strings: the double bass's two low strings are slow to speak; the tone balance has not been compared closely with
  recordings; the lip moves the bow along the string and does not bend the pitch; there are no bowing controls and no
  presets.
- The web demo plays each instrument without presets or fine tuning.
- The Linux plug-in is not signed. The faults listed under 0.6.0 remain.

## Changes in 0.6.0 (2026-12-21, a preview)

The app
- Basic and Advanced views. Basic shows the horn, tuning, EQ and room; Advanced adds the player, the effects and the
  horn's own settings. The settings wheel at the top right switches between them and opens Audio, MIDI controller
  and About as dialogs.
- Fine tuning (settings wheel): each voice carries a table of how far each note sounds off at each breath, and the
  horn is resized by that much while playing (`spec/HornFile.agda`). Held notes come within a few cents; attacks
  and slurs are not covered. `synth/tone_match/intune.py` measures the tables.
- The tuner is a meter, and breath, lip and output level are drawn as meters.

Presets and instruments
- Notes that left their register on real playing have their own embouchure: found on logged playing across all
  voices at three breath strengths (`synth/tone_match/qa.py`, `qa_fix.py`). Among them tenor sounding 55, the low
  notes of the Rock tenor, sounding 60 of the Coleman Hawkins tenor and 76 of Breathy.
- Rock tenor 6 dB louder; Coleman Hawkins tenor with less bass boost.
- One KG soprano preset, the refit.

Still wrong
- Coleman Hawkins tenor sounding 55; tenor sounding 76 at soft breath on some voices; duduk "Warm" at soft breath
  (sounding 64 to 71); the oboe's top notes; single notes of flute, ney, cornet and flugelhorn.
- The web demo plays each horn as built, without presets or fine tuning.

## Changes in 0.5.0 (2026-12-19, a preview)

The app
- A wind controller other than a WX5: the MIDI input is chosen on the Audio tab, and so is where the breath is read
  from (breath controller, expression, volume or channel pressure). The first start asks: blow, and what the
  controller sends is marked. `spec/WxControl.agda` `BreathFrom`.
- The sound card and its driver are chosen on the Audio tab.
- Volume at the top of the window, in decibels: up to 0 dB it only turns the finished sound down; above, it pushes the
  sound into the output limiter, and "limiting" shows when the limiter is at work.
- `<` and `>` beside the instrument selector step through the instrument's voices. The indicators at the top keep
  their places.
- Breath vibrato to pitch belongs to each voice (a preset's `vib`), not to the app.
- Engine rate (Audio tab): automatic, 96 kHz or 48 kHz. Automatic runs the brass at 48 kHz, where the pitch moves
  10 cents at most and the tone hardly at all, for a third of the work; the other instruments go out of tune there
  (13 to 38 cents: their tuning was made at 96 kHz) and stay at 96. The soprano cannot run at 48 kHz at all.
- The engine is lighter: the recorders take a third of what they did, the others 10 to 30 % less
  (`rt/src/bin/bench.rs` measures every instrument across its range).

Notes outside an instrument's range (`spec/WxControl.agda` `place`)
- Under the lowest note the lowest fingering is kept and the horn made larger by the semitones missing; above the top
  note of flute, kaval, ney, quena, the recorders, clarinet and trumpet the top fingering is kept on a smaller horn.
  Before, both were folded by octaves onto another fingering, with a jump in tone and level at the edge. The fujara
  and, above the top, the saxophones, oboe and the others keep the octaves.

Instruments (new files; the earlier ones are kept)
- `tenor_v14`: the tenor's reed, embouchure and sound fitted to three solo tenor recordings by how a line is played
  (attacks, the spectrum by octave and its spread, air), with register stability in the search's score. Brighter and
  more open than `tenor_v13`; the breath's air and a slow wander of pitch are part of it. Played "Plain" and "Room"
  without the saxophone's exciter and EQ; Bright, Bold, Smooth, Warm and Expressive are set again for it (each keeps
  what set it apart from the other four; ours, to confirm). The file also holds a named setup, "dark": the reed,
  mouthpiece and player of `tenor_v13` on the same tube (`"setups"` in a horn file; a preset takes one with
  `"setup": "dark"`). The presets fitted to a player (Rock, Sonny Rollins, Coleman Hawkins, Breathy) are played on it.
- `alto_v29`: note 67 no longer drops an octave when slurred to. `tenor_v13`: sounding 54 and 55 in tune (they were
  up to 53 cents flat), 47 no longer jumps up, the low notes take more mouthpiece. `clarinet_v2`: breath noise a
  quarter. `flute_v3`, `ney_v3`: half the jet noise (flute) and an even level across the register break.
- `trumpet_v3`, `trombone_v3`: lips that shut fully (see `synth/cone/measured/brass/README.md`).

Presets
- Brass, recorders, flutes, kavals, neys and quenas fitted again on the instruments as built; clarinet "Dark" and
  the quenas from the instrument up. A room on the presets that had none. Breath noise at -50 dB on the recorders.
- The loudness of the voices was evened at a medium breath where that does not push the loud end into the limiter
  (`synth/tone_match/even.py`).

Still wrong
- The tenor's low register is not as steady as a real tenor's, and its first note of the upper register (sounding
  60) loses its pitch on about a tenth of hard-blown notes. The tube matches the measured tenor; the fault is in the
  reed and player.
- Run twice as fine (192 kHz) the saxophones come out 4 to 8 cents flatter: their model depends on the time step
  more than the other instruments' do.
- The oboe's top note sounds about 800 cents flat. Soprano 85 and 86 slur badly at a hard breath on some presets.
- Presets against their recordings are matched in tone balance only: not in vibrato, attack or room.
- Windows: no ASIO driver. Nothing in this version has been played on Windows or macOS before the release.

## Known faults (models `alto_v24`, `soprano_v7`, `tenor_v7`, `baritone_v3`)

The horns have no tuning table and no per-register corrections: what you hear is the geometry, the reed and one embouchure.

- Low D and its neighbours can jump an octave on a hard attack, as on a real horn played with one fixed embouchure.
- The reed is fitted to playing, not measured. The engine passes the published start test (Colinot et al. 2021,
  below): with the published reed the tenor's lowest seven notes start in the first register 28–88 % of the time.
  But the published reed values come from one low note, and on every note they flatten the second register by
  100–200 cents against the first: octaves some 100 cents narrow, which no real horn plays. So the horns keep a reed
  fitted to playing (resonance well above the notes, a facing it wraps onto), whose octaves stay within about 10 cents.
  Measuring the reed note by note while playing is what the instrumented mouthpiece (`hardware/mouthpiece/`) is for.
- The start check (Horn tab, "Check how every note starts"; `rt/target/release/speaks HORN.json`), faults in
  ordinary playing (tongued or swelled, soft or medium breath), 2026-12-11: tenor 7 of 132 (tenor_v7; 14 on tenor_v5), alto 29 (alto_v24; 23 on alto_v23), soprano 5 of
  124 (soprano_v7, 2026-12-12; 49 on soprano_v6), baritone 13 of 128 (baritone_v3; 22 on baritone_v2, its top note late). The palm-key notes of the alto and
  soprano start late on every start.
- Reed strength (Player tab, saxophones; `speaks HORN.json --reed S`): 2 to 4, each half strength 10 % stiffer, on
  the same mouthpiece and the same breath (a breath gives the same pressure in pascals whatever the reed), the
  mouthpiece then moved on the cork to keep the horn in tune. A softer reed speaks on less air, a harder one needs
  more and is quieter at full breath; the tone hardly changes. Faults in ordinary playing at reed 2 / the horn's own /
  4, 2026-12-11: tenor (v7) 15 / 7 / 31, alto 23 / 23 / 37, soprano (v6) 41 / 49 / 63, baritone 16 / 22 / 33. Each horn's notes are voiced for its own reed, so another strength starts less cleanly
  than its own.
- Against the measured input impedance of a tenor (UNSW; `synth/cone/measured/unsw_tenor.py`), our tenor's
  resonances fall within about 10 cents of each other as measured, but stand too tall: the first 1.3-2 times the
  measured height, the third often 2-4 times. Our horn loses too little, the more so the higher the frequency, which
  makes the upper registers too easy to fall into. The engine's own impedance (`rt/target/release/zin_engine HORN.json
  N_OPEN`, a pulse of flow into the bore with the reed held shut) showed the same, more so. Two losses were missing:
  an open tone hole radiates (its end, like the bell's, a mass of air in parallel with the radiation resistance;
  `hole_rad`), and a closed hole's air is reached through a lossy throat (`closed_loss`, the loss tangent at 300 Hz).
  With both, and the wall friction x1.8, the engine's resonance heights fall within about 0.3 in log of the measured
  (0.9 before), and the low notes, with every hole closed, no longer stand out. `tenor_v7.json` is that tenor,
  voiced again: octaves -6 cents (median), 7 faults in ordinary playing. Ours, to confirm (2026-12-11): the
  closed-hole loss and the wall factor are fitted, not derived. The same losses are on the alto (`alto_v24`) and the
  baritone (`baritone_v3`), every note voiced again; the hole ends lengthen a horn, so each was warmed to stay in tune
  (tenor +2.8 C, alto +2.9, baritone +5.3), and octaves come out within about 10 cents. The presets fitted to
  recordings were fitted again on these horns. The earlier horns' files (`alto_v23`, `soprano_v6`,
  `baritone_v2`) stay in `rt/`, off the app's list.
- The soprano (`soprano_v6`) with the same losses stops sounding on its top notes (77-86 at medium breath): the reed cannot keep
  them going. Its air column is not the cause: with the mouthpiece volume in, its resonances lie within about 45
  cents of a measured soprano's (Chen, Smith and Wolfe's data) and are about as tall. The reed is: it was made as the
  alto's scaled to the horn's size, which passes too little air for a tube whose resonances are no taller than a
  tenor's. `soprano_v7`, the app's soprano, has the losses and a reed passing three times the air, with less
  lip damping and a higher reed resonance to hold the pitch at full breath, every note voiced again: 22 wrong starts
  of 465 against 161, 5 against 49 in ordinary playing; the top note (86) still starts low at soft breath. The reed's
  width is then no dimension of a real reed, only its air flow. Ours, to confirm (2026-12-12). The soprano's presets
  were fitted again on it (starts on pitch with each preset's reed: 182 to 189 of 192). (A player's airway, `tract_z`, `tract_q`, `tract_ratio`, is in the engine as
  an experiment, off in every horn.)
- The soprano's top end was wrong (found 2026-12-13; ours, to confirm). Chen, Smith and Wolfe measured their
  soprano at the mouthpiece tip with the reed removed and sealed, and their data hold no reed volume. In that state
  `soprano_v7`'s tube needs air at 12-17 degrees to reach its lowest note and its octaves are up to 100 cents too
  wide; it matched their resonances only with the 2.5 cc we had lumped at the tip as "reed compliance", which was
  standing in for missing tube. `soprano_v8` (on the app's list to try; `synth/cone/measured/sealed/`): the neck's
  cone continued 21 mm up to their 9.2 mm entrance, the mouthpiece a plain duct of their length and volume (44 mm,
  2.25 cc), no lumped volume, tone holes where their first resonances are. Sealed at 24 degrees its octaves are
  within 16 cents of theirs, with nothing fitted but the closed-hole height. All five palm keys find a place (three
  before). With `soprano_v7`'s reed and the vents placed again: 4 wrong starts of 495, none in ordinary playing (22
  of 465 and 5). Played, the first register is within about 16 cents and the second runs +42 to -19, sharp at its
  bottom as the measured instrument's octaves are; a player corrects that, ours does not yet. The reed's own give is
  now missing from the model (a lump put back flattens the top by 30-100 cents). Its presets and blowing pressure
  are not refitted. The other horns have not been audited this way yet: the tenor runs on air at 13 degrees and the
  baritone has 9 cc lumped at the tip.
- The tenor and baritone audited the same way (2026-12-13; ours, to confirm), both on the app's list to try.
  `tenor_v9`: the old tenor's octaves already agreed with the measured tenor's within 10 cents sealed, but it ran on
  air at 13 degrees to play in tune. Tone holes now sit on the measured first resonances (sealed, 24.5 degrees,
  octaves within 9 cents), with 2.8 cc of reed give (published for a tenor reed: 3.2 +- 0.5) and air at 26.5
  degrees: 63 wrong starts of 495, 7 in ordinary playing (`tenor_v8`: 50 and 7); first register +24 to -19 cents,
  second +29 to -40. `baritone_v4`: no measured baritone was found; the 9 cc lumped at the tip (the old
  calibration's limit) became 4.5 cc (a tenor reed's give scaled) with the mouthpiece at its design place on the
  cork, and the register vents are smaller (4.4 mm, was 5.9) and placed again, the neck vent from 74: 25 wrong
  starts of 480, 3 in ordinary playing (`baritone_v3`: 75 and 13); first register within 13 cents, second +22 to
  -36 (was -34 to +53). Its air still calibrates to 22 degrees: the tube as digitised is about 1 % short. The
  alto's calibration looks sane (air 28.5 degrees, 2.0 cc) and no measured alto resonances were found; unchanged.
- The rebuilt soprano and baritone with the lip on the reed (2026-12-13; ours, to confirm), on the app's list to
  try: a softer reed, closed down by the lip, blown at a player's level, every note voiced again. `soprano_v9`:
  0.28 / 0.35 / 0.49 mm of opening at 2.8 / 4.6 / 6.9 kPa (was about 10 kPa at medium breath), 1 wrong start of 495,
  none in ordinary playing. `baritone_v5`: 1.05 / 1.31 / 1.84 mm at 2.3 / 3.8 / 5.7 kPa, 16 of 480, 3 in ordinary
  playing (`baritone_v4`: 25 and 3). Tuning as before within about 10 cents. No measured blowing pressures were
  found for either: the levels are the measured tenor players' (Fuks and Sundberg), a fifth higher on the soprano.
  The register-vent test now blows a note with the horn file's own embouchure for it when the plain player fails.
- `soprano_v10` (2026-12-14; ours, to confirm; now the soprano to try): the neck vent at the radius measured on a real
  soprano (0.85 mm; Szwarcberg et al. 2025, `research/papers/`), where `soprano_v9` kept 1.40 mm because the smaller
  vent started poorly (owner: "on soprano 72 is sharp", "30+ is way too high"; 79-80 were 20-50 cents sharp). It
  started poorly because the top notes were voiced for the large vent: with the lip further in on the reed for the
  notes the neck vent serves, as a player tightens up there, 79-88 start cleanly and play within 22 cents. The body
  vent already had the measured radius and place and is unchanged. Each note's reed opening was then chosen again
  against the played pitch, with the start check and loudness as guards: 62-77 within 17 cents from a soft-medium
  breath up, 1 wrong start of 495. Left: 72, the lowest note on the body vent, is +27 to +11 cents (was +37 to +26),
  sharp as on the real instrument; 78 is 14-29 flat; 57 is +30 at soft breath. Without the vent's jet loss
  (`hole_nl`) no top note holds with a vent of either size.
- Real keywork (2026-12-14; owner: "I want to stick with the real fingering. At this point we're producing a real horn
  model. No hacks."). Until now every saxophone opened one more hole for each semitone. A horn file with `keys`:
  "real" is fingered as the instrument is built (`spec/WxControl.agda`, `keyed`; our reading of the keywork is to
  confirm): low C sharp, E flat and G sharp stand closed, F sharp and C are forks, B flat is the bis fingering, and the
  15 tone holes are M. Postma's 1-7, 9-12, 14, 15, 17 and 18. A note over a closed hole or a fork plays 20-35 cents
  below its tube resonance, so the holes are placed as a maker places them, by playing
  (`synth/cone/measured/realkeys.py`): each note in tune at a medium breath, each hole where its measured diameter is
  nearest to what that takes; notes are voiced for clean starts only. `alto_v28` and `tenor_v11` (the alto and tenor
  to try): every hole within 1.2 and 1.0 mm of the measured diameter; first register 5 and 8 cents rms (`alto_v27`
  15, `tenor_v10` 18); wrong starts in ordinary playing 4 and 11 (4 and 4), so the tenor starts less cleanly. Their
  second registers are no better than before (alto 65, 66, 72, 73, 76 beyond 20 cents; tenor 72-75 some 20-45 flat):
  the register vents are not measured ones yet. The Python reference does not finger by keywork, so it does not check
  these horns. `rt/target/release/tuning HORN.json` prints a horn's tuning as it plays.
- Register vents by the published rule (2026-12-14; ours, to confirm). A vent can now have its own acoustic length
  (`len` in a horn file's vent), and `synth/cone/measured/ventplace.py` places a vent where it leaves one note
  untouched (M. Postma: the lower vent written E, the upper C or C sharp; J. Coltman's 1977 notebook finds the same on
  a Conn alto, whose neck vent is 2.7 mm across and 6.4 mm long, 78 mm from the neck's tip). On `alto_v28` the
  upper vent's place by that rule is where the bore is 15.2 mm wide, the width Coltman measured at his vent, and the
  lower vent already stood at its place. Not yet in a horn on the list: with the neck vent at the measured size the
  alto's second register plays 15-50 cents flat on 70-74 unless the whole register is played with a tighter
  embouchure (`vent_h` 0.65; then 65-79 are within 28 cents, 72 still to 34 flat at full breath), and the top palm
  note (81) does not speak with any embouchure we tried. A mouthpiece chamber from M. Postma's Selmer S80 sketch
  (3.4 cm3 where ours has 5.0) needs the place on the cork and the reed's give calibrated together; pulled out on
  the cork alone it flattens the second register further. Both are open.
- `tenor_v12` (2026-12-16; ours, to confirm; not on the app's list): `tenor_v11` with its two register vents fitted
  to a measurement, the input impedance of a tenor saxophone with the octave key open (UNSW, `data/unsw_tenor/`;
  `synth/cone/measured/ventfit.py`). A vent can now have its own friction (`loss` in a horn file's vent, 1/s): the
  air's in a pip of its radius, sqrt(4 pi f nu) / r, about 175 /s; a vent had a tone hole's before, some 5 /s. The
  old vents (3.9 mm across, no friction to speak of) raised the low resonance 190-360 cents and did not weaken it;
  the measured horn's raise it 50-190 cents and weaken it to 0.4-0.7. Fitted: the body vent 2.0 mm across, 9.8 mm
  acoustic length, 20 mm further down; the neck vent 2.3 mm across, 7.8 mm, 36 mm further down, serving from
  written A (it served from A sharp). With them the low resonance moves and weakens as measured on written D5 to
  C sharp 6 (within 30 cents and 0.17), and on the palm notes, which were not fitted, within 22 cents and 12 %; the
  neck vent sharpens A, B flat, B, C by 31, 22, 13, 5 cents (measured 34, 22, 10, 5). As it plays: 60-67 within
  23 cents (was 24), 68-74 from 12 to 51 cents flat (was 47 sharp to 46 flat), high F sharp (76) sounds an octave
  low whatever the embouchure and high F (75) often does, 97 wrong starts of 495 (56). It fails the engine
  test of the vents (written G5 on a stepped breath does not settle), so it is not in that test's list. What still differs from the
  measurement: our played (second) resonance is a quarter weaker than measured from written G up and 10-30 cents
  flat on written B5 to E6, and the bare tube's losses fit the low notes and are a fifth too high for the high ones.
- `tenor_v10` (2026-12-13; ours, to confirm; on the app's list to try): `tenor_v9` with its register vents placed
  again by the start check and the second register's tuning (`synth/cone/measured/player/vents.py`): the neck vent
  about 22 mm further up and serving from 73, the body vent as far down. 48 wrong starts of 495, 4 in ordinary
  playing (`tenor_v9`: 63 and 7); second register +34 to -34 cents (was +29 to -40). Sweeping reed softness and
  blowing pressure again on this horn found nothing better than `tenor_v8`'s player. What is left is the lowest
  notes (44-54) jumping up when the breath rises slowly, and the top note of the second register (76) dropping.
- `alto_v25` (2026-12-13; ours, to confirm; on the app's list to try): the alto's horn unchanged, a softer reed
  closed down by the lip and blown at 2.8 / 4.6 / 6.9 kPa, every note voiced again: 15 wrong starts of 495, 1 in
  ordinary playing, where `alto_v24` has 127 and 29 by the same check. Tone against the Iowa alto about as close
  (10.4 against 10.7 dB mean harmonic error). Its top two palm notes (80, 81) carried a lower tone when held; `alto_v26` (now the entry to try) moves the lip up
  the reed on notes 78-81: they hold clean and within 11 cents; at soft breath 80 and 81 still start low for a moment
  (15 wrong starts of 495, 4 in ordinary playing).
  `alto_v27` (2026-12-14; ours, to confirm; now the entry to try): `alto_v26` fell flat as the breath rose from the
  upper first register up (owner: "74 sounds flat on alto": -10 cents soft to -50 full), its notes still carrying reed
  openings chosen for `alto_v24`'s stiffer reed. Notes 62-64 and 68-77 have their openings closed down: 62-64 and 69-77
  play within 17 cents at every breath (74: +4 to -7), loudness within 1 dB, starts as before. Left: 60 (33-51 cents
  flat, as on `alto_v24`), 53-56 and 59 (to 25 flat; a smaller opening there breaks their starts), 67 (20 sharp).
- Pad sounds (2026-12-16; ours, to confirm): a horn file's `pad_pop` is the part of the air a moving pad sweeps
  (a pad as wide as its hole, lifting 0.6 of its radius) that goes into the bore at the hole; the bore answers with
  a soft pitched pop, also when nobody blows. 0 (the default): silent pads. The four horns to try have 0.01, a pop
  some 26 to 31 dB below a medium-loud note; lift and strength are estimates, to settle by ear. The pad's own
  mechanical thump on its seat is not modelled.
- Our reeds are blown harder and stand more open than a player's: the tenor at 2.5 / 5.4 / 9.6 kPa (soft / medium /
  full breath) with some 0.4 to 2 L/s of air (static estimate), where players are measured at 2 to 6 kPa (Fuks and
  Sundberg) and have a few tenths of a litre per second. The reed itself is right: 0.30 mm2 of opening per hPa
  against about 0.24 on 24 measured tenor reeds, which rest at 18-31 mm2 without a lip and close at 6-12 kPa
  (Gazengel et al. 2025); a player's lip closes most of that. `tenor_v8` (on the app's list, to try) is that: the
  opening closed down to 0.72 / 0.90 / 1.26 mm, blown at 2.3 / 3.8 / 5.7 kPa, about 0.3 to 0.7 L/s, every note voiced
  again (the low notes take a slacker lip): 50 wrong starts of 495 against 52, 7 against 8 in ordinary playing. Its
  loud is some 3 dB nearer its soft, and the presets are still fitted on `tenor_v7`. Ours, to confirm (2026-12-13).
- A few tenor notes (45, 74-76) sometimes start wrong in ordinary playing (tongued or swelled, soft or medium breath);
  slips at full breath or on an abrupt breath step are kept as the horn's expression.
- The bottom of the tone is thinner than a real alto's (the bands below 600 Hz are 3-9 dB low).
- Soft playing is brighter and noisier than a real alto.
- Tuning is within about 16 cents on the alto and 18 on the soprano; the tenor goes up to 48 cents flat at the top of
  its second register at full breath.
- Palm keys: alto and tenor have all five and the baritone its four (its instrument has no fifth); the soprano has
  three, because its top two do not speak yet. Notes above a horn's own range are played on a scaled-down copy of it.
- Clarinet (`clarinet_v1`): one hole per semitone, no cross fingerings; its reed is the alto's adjusted until every note
  speaks, not fitted to recordings. Pitch falls with breath from about +20 to -20 cents; the top note (written C6) is 17
  to 42 cents flat. Above that it plays on a scaled-down copy of itself, not with real altissimo fingerings.
- Flute (`flute_v2`: the tube of `flute_v1`, the jet, player and output set against recordings of a played flute,
  synth/cone/measured/flute/README.md): a measured tube with an air jet instead of a reed; the jet exists only in the Rust engine. Two
  octaves from C4, within 22 cents; the third octave is the horn scaled down, not real fingerings. Loudness changes
  little with breath.
- Kaval in D (`kaval_v2`) and Persian ney in C (`ney_v2`): rim-blown flutes from makers' tables (the tubes of
  `kaval_v1` and `ney_v1`), with the jet, player and output of the flute's second voicing and tuning tables measured
  anew (synth/cone/measured/mkrim2.py). No recording of either was used. The quena is still its first model.
  They have fewer holes than semitones: the notes between are played with a half-open hole, and the two notes above
  all holes open with the lip, as the players do. Both are tuned by a table and have not been compared with recordings.
- Quena in G (`quena_v1`): a notch flute of typical sizes, not a measured one: an 18.5 mm cylinder 405 mm long, six
  finger holes and a thumb hole placed by playing the model. 67 to 91; the notes between the holes by a half hole.
- Pan flute (`siku_v1`): an Andean siku of typical sizes, not a measured one. A stopped pipe for every key from E4 to
  E6 (chromatic; a real siku is diatonic, in two rows): the file holds the E4 pipe, a 12 mm cylinder 250 mm long, and
  the engine scales it to the key. The breath changes no register.
- Recorders (`recorder_v2`, a baroque alto in F; `ganassi_v2`, a renaissance alto in G, the older wide-bore kind):
  measured originals as copies at a' = 440 (every length scaled, from 415 and from about 466), with a jet across the
  window at a fixed distance. Fingerings are a chart with forks and a pinched thumb. The holes are tuned as a maker
  tunes a copy (scatter about 13 cents), the tone set against recordings. Baroque: F4 to F6, E6 by a tuning-table
  entry. Renaissance: G4 to C6, the notes above played an octave lower on the horn an octave smaller. Soprano and
  tenor are the same horns resized. Open: after a slurred leap down of an octave or more the low note can stay in the
  upper register (synth/cone/measured/recorder/README.md).
- Brass (`trumpet_v3`, `trombone_v3`, `horn_v3`, `tuba_v3`): a tube with a mouthpiece and a player's lips (Adachi and
  Sato 1996: they swing and stretch), blown at measured pressures; the tone brightens with loudness by the wave's
  steepening in the tube. The trumpet and the trombone are on published bores; the horn and the tuba are on
  provisional tubes, since no measured bore of either is published. Valves and slide are not extra tubing: the open
  tube is played scaled longer by 0 to 6 semitones, and the lips choose the partial
  (`synth/cone/measured/brass/README.md`).
- Duduk (`duduk_v1`): provisional. Its body is from a forum post and its reed from excerpts of a paper we could not
  read; one hole per semitone over one octave, the rest of the range by scaling the horn. In tune at a middle breath,
  but the pitch falls with breath by up to 55 cents either way.
- Soprano, tenor and baritone use the alto's reed scaled to their size, then steadied; they are not fitted to
  recordings. The baritone goes to low B flat, and its mouthpiece is the tenor's design scaled up, as no measured
  baritone interior was found.
- The sound is heard from one direction (20 degrees off the bell end by default; a slider on the Horn tab). The tube is
  taken as straight for this, so the bow and the upturned bell are not followed.
- Ours, not measured: tone-hole positions (placed by voicing: each note is played and its hole moved), chimney heights,
  the two register vents, and four dimensions calibrated inside their uncertainty (neck bore scale, reed compliance,
  the mouthpiece's place on the cork, the air in a closed hole). The air temperature keeps the lowest note in tune.
- The presets' EQ was fitted on the previous horns and has not been fitted again.

## How the horns are built

Where the lip presses on the reed is part of the model (`lip_pos`, and `lip_palm` for the palm keys): it sets the
reed's free length, and with it the stiffness, the resonance, the lip's damping and the span over which the reed feels
the pressure. Moving the lip towards the tip is what makes the palm keys hold; the app's Horn tab shows the mouthpiece,
the reed and the lip.

Each horn is the digitised bore of a real instrument with a mouthpiece whose interior is part of the bore (a wedge under
the baffle, then the shank; dimensions from the Open Mouthpiece project's presets), a reed that lies over its facing, a
body vent and a neck vent, and palm-key holes. The tenor built this way reproduces the resonances measured on a real
tenor (UNSW saxophone compendium: Chen, Smith and Wolfe) to about 8 cents across its fingerings. The scripts are in
`synth/cone/measured/` (`duct.py`, `calibrate2.py`, `voice2.py`).

## The measured bore

The bore of `alto_v23` comes from measurements by **M. Postma**, published at http://sax.mpostma.nl/ and reused here
with credit, as his site allows. See `synth/cone/measured/README.md` for exactly what is his and what is ours. The
model is not a copy of any maker's instrument and is not named after one.

The clarinet's bore is from V. Debut, J. Kergomard and F. Laloë (2005) and its tone-hole sizes from E. Moers and
J. Kergomard (2011); see `synth/cone/measured/clarinet/README.md` for what is theirs and what is ours.
The duduk's sources are in `synth/cone/measured/duduk/README.md`. The flute's tube and holes are from P. Dickens' thesis
(UNSW 2007); see `synth/cone/measured/flute/README.md`. The kaval's hole places are M. Slama's and D. W. Papuga's makers' tables, the
ney's dimensions K. van den Doel's table (persianney.com); see `synth/cone/measured/rim/README.md`. The trumpet's bore is from E. Poirson's thesis (Nantes 2005), the trombone's
from A. Braden's (Edinburgh 2006); see `synth/cone/measured/brass/README.md`. The recorders are after a Poerschmann alto measured by T. Bergstroem (Danish
Music Museum) and the Vienna alto SAM 135 measured by A. Brown; see `synth/cone/measured/recorder/README.md`.

## Published work the model relies on

The model and its checks follow these papers. Each entry says what we took from it; anything not listed here is ours.

- T. Colinot, C. Vergez, P. Guillemain and J.-B. Doc, "Multistability of saxophone oscillation regimes and its
  influence on sound production", *Acta Acustica* 5, 33 (2021), doi:10.1051/aacus/2021026.
  `synth/cone/colinot2021.py` rebuilds their saxophone model (reed, contact with the facing, flow, and the 8 measured
  modes of an alto's low D♯ in their Table 2) as a reference, and checks it against their oscillation threshold and
  regime maps. Also taken: the reed's contact law (`Params::contact_kc`), the breath rise of their eq. 17 (the
  `riseT` and `rise30` starts in `synth/takes/speaks.py`), and their way of judging a horn: the share of first-register
  starts over a grid of breath, reed opening and rise time, which on the lowest seven notes of a real saxophone is
  only some 20–60 %.
- T. Colinot, P. Guillemain, C. Vergez, J.-B. Doc and P. Sanchez, "Multiple two-step oscillation regimes produced by
  the alto saxophone", *J. Acoust. Soc. Am.* 147(4), 2406–2413 (2020), doi:10.1121/10.0001109. Measured on a real
  alto's low B: the first impedance peak lower than the next three, and, as the breath rises with the embouchure held,
  first register, double two-step, then second register. Used to judge our resonators and our start checks.
- A. Muñoz Arancón, B. Gazengel, J.-P. Dalmont and E. Conan, "Estimation of saxophone reed parameters during
  playing", *J. Acoust. Soc. Am.* 139(5), 2754–2765 (2016). The reed measured while playing (resonance 672 Hz, damping
  0.88, stiffness 4.8 MPa per metre). Our engine with these values passes the published start test, but they flatten
  the second register too far to play the whole range (see Known faults); `synth/takes/fit_reed.py` tries them.
- F. Avanzini and M. van Walstijn, "Modelling the mechanical response of the reed-mouthpiece-lip system of a
  clarinet. Part I. A one-dimensional distributed model", *Acta Acustica united with Acustica* 90(3), 537–547 (2004):
  the reed growing stiffer as it wraps onto the curved facing, the idea behind our facing law (`Params::lay_c`).
- P. Gaillard, M. Koehl and B. Gazengel, review of single-reed models, *Acta Acustica* (2024),
  doi:10.1051/aacus/2024050: its tables of reed values (Table A7) are where we found the figures above.
- J.-M. Chen, J. Smith and J. Wolfe, "Saxophone acoustics: introducing a compendium of impedance and sound spectra",
  *Acoustics Australia* 37 (2009), and the UNSW saxophone pages (https://newt.phys.unsw.edu.au/music/saxophone/): the
  measured tenor and soprano resonances our horns are calibrated to, and the tenor's peak heights (read off their
  graphs) that we compared ours with.
- V. Chatziioannou, S. Schmutzhard, M. Pàmies-Vilà and A. Hofmann, "Investigating clarinet articulation using a
  physical model and an artificial blowing machine", *Acta Acustica united with Acustica* 105(4) (2019), and
  M. Pàmies-Vilà, A. Hofmann and V. Chatziioannou, "Analysis of tonguing and blowing actions during clarinet
  performance", *Frontiers in Psychology* 9 (2018): the tongue as a soft contact released over tens of milliseconds,
  and measured blowing pressures and attack times; guides the planned tongue model.
- D. H. Keefe, "Acoustical wave propagation in cylindrical ducts: transmission line parameter approximations for
  isothermal and nonisothermal boundary conditions", *J. Acoust. Soc. Am.* 75(1), 58–62 (1984): the wall losses in
  the impedance used to place and size the tone holes (`alto.zin`).

The bowed strings (`rt/src/string.rs`, `synth/strings/`):

- K. Guettler, "Some typical properties of bowed strings" (2012), knutsacoustics.com: each string's length and mass
  per length are the middle of the ranges he gives (his table carries figures from the string makers D'Addario and
  Savarez).
- G. Percival, "Physical modelling meets machine learning: performing music with a virtual string ensemble", PhD
  thesis, University of Glasgow (2013): the strings' inharmonicity and the decay of their modes are the medians he
  measured on violins, violas and cellos.
- J. Woodhouse, *Euphonics* (https://euphonics.org), chapter 9: the friction of a rosined bow as a curve with a jump
  between sticking and sliding, the twisting of a cello string under the bow, and Schelleng's limits of bow force,
  between which the bow's force is set. With it J. H. Smith and J. Woodhouse (2000) on the friction of
  rosin, read as quoted by others, and M. E. McIntyre, R. T. Schumacher and J. Woodhouse, "On the oscillations of
  musical instruments", *J. Acoust. Soc. Am.* 74(5) (1983): that the string's twisting must be modelled beside its
  sideways motion.
- E. Bavu, J. Smith and J. Wolfe, "Torsional waves in a bowed string", *Acta Acustica united with Acustica* 91 (2005):
  how fast the twisting of a double bass string dies away.
- The University of Iowa Musical Instrument Samples: each instrument's body is a set of resonances fitted to its
  bowed recordings.

We thank these authors; none of them has reviewed this project, and any error in using their work is ours.

## Spec

The rules the code must follow are written once, in Agda (`spec/`), and compiled to a small program, the oracle. The
Rust tests (`rt/tests/spec.rs`) ask the oracle and compare its answers with the engine's own, on fixed cases and on
random ones. A rule is changed in the spec first, then in the code.

| Module | What it decides | Checked against |
|---|---|---|
| `spec/WxControl.agda` | How a wind controller's MIDI is read, which note is fingered, and how a note is brought into an instrument's range | `rt/src/control.rs` |
| `spec/HornFile.agda` | Which horn files are accepted: the tone holes from the bell upward, holes and vents inside the bore, the lengths of the tables; and the fine-tuning rule | `rt/src/control.rs` (`horn_valid`) |
| `spec/Strings.agda` | The bowed strings: tunings, which string plays a key and where it is stopped, a key outside the range, which string files are accepted | `rt/src/control.rs` (`string_place`, `strings_valid`) |

`make spec-check` (inside `nix develop`) type-checks the spec, builds the oracle and runs these tests. The spec does
not cover the physics; that is checked against measurements and recordings, as described above.

`spec/VlSysex.agda` is apart from these: it describes the SysEx messages of a Yamaha VL70-m, the module the project
was first developed beside. The code that used it is not in this repository.

## Licence

Apache License 2.0, see `LICENSE`.
