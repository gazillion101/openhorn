# Matching a preset to a recording

`analyse.py RECORDING OUT.json` finds a solo wind line in a recording (a pitch track by harmonic sums) and reads its
spectral envelope on the harmonics of that line, by third octaves, which keeps most of an accompaniment out.
`match.py` plays the same line on one of our horns through each preset given and prints each one's distance from the
recording (RMS of the envelope difference, 120 Hz to 9 kHz). `fit.py` makes a new preset: it turns down the exciter and
the breath-opened filter, then fits the five EQ bands over five renders.

## Tenor 6 (after a rock tenor solo), 2026-12-06
From 83 s of a tenor solo from The Dark Side of the Moon supplied by the owner (the recording is not in the
repository). The line was found in 32% of the frames, 91 notes, concert C3 to G4 mostly. Distances: Tenor 1 12.6 dB,
Tenor 2 12.5, Tenor 3 10.7, Tenor 4 10.1, Tenor 5 11.2: all much brighter than the recording, with weak fundamentals.
The fitted preset (`rt/presets/31_tenor_6.json`, from Tenor 4): 1.2 dB. Four of its five EQ bands sit at the 12 dB limit.

Limits. The recording is a full mix: bass, guitar and keys in the same key add to the low bands, so the preset may be
darker than the saxophone alone. Only the long-term envelope is matched: not the growl (no such control in the
engine; the level's 20 to 120 Hz beating reads 0.15 in the recording, 0.13 in ours, which the band also feeds), not the
attacks, vibrato or the recording's room. Not judged by ear.

## Tenor 7 (after Sonny Rollins), 2026-12-06
From 125 s supplied by the owner (not in the repository). The first tracker found the line in 3% of it: it counted
one bin per harmonic, and a fast line smears each peak over three. It now sums the three bins; `SAL=` sets how clear
the line must be (0.6 here: 20% of the frames; the envelope is the same within 3 dB at 0.45 and with a 2048 window).
Only notes of 85 ms or longer are replayed: 132 notes, 9% of the time. Distances: Tenor 1 7.7 dB, Tenor 2 7.6,
Tenor 3 6.0, Tenor 4 5.6, Tenor 5 6.0, Tenor 6 6.7. Fitted (`rt/presets/32_tenor_7.json`, from Tenor 4): 1.4 dB.
Against the Tenor 6 recording this one has its peak at 500 to 630 Hz and 10 dB more at 1 to 2 kHz.
The same limits apply (piano, bass and drums are in the measurement; long-term envelope only; not judged by ear).
The Tenor 6 recording read again with the new tracker: the line in 51% of it instead of 32%; Tenor 6 was not refitted.

## The horn first, the effects after (owner, 2026-12-06: "that won't do... use all parameters... ideally the effects are not needed")
Tenor 6 and 7 above are EQ curves on an unchanged horn; superseded by this method, not yet redone.
`optimise.py` fits the instrument with the effects off: 24 values (reed resonance and stiffness, opening, facing, lip
position and damping, blowing pressure at three dynamics, register voicing, reed noise, hole loss, `out_lp_hz`, and how
the recording's level maps to breath), by CMA-ES, against the envelope of the soft and of the loud notes apart. The
cost also asks that the line's notes speak in tune, that every second note of the horn at three breaths still speaks
on pitch, and that nothing clips (a first run without the last two reached 3.4 dB by clipping and lost 20 notes).
`mkpreset.py` writes the preset (a preset may now carry `"model": {"out_lp_hz", "hole_nl"}` beside `"params"`) with
every effect at nothing and checks every note at six breaths. `fit_fx.py` then fits the effects to what is left: each
starts at nothing and costs a little to use; echo and reverb are left off (a mix hides the solo's tail).

### Alto 6 (after a recorded solo): `rt/presets/33_alto_6.json`
52 s supplied by the owner (not in the repository); the line in 56% of it, concert F#3 to F5.
Whole line, effects off: as built 9.5 dB, fitted horn 5.1 dB. With the fitted effects 3.9 dB (on the 22 s stretch used
for fitting, where the horn alone is 5.5): no exciter, the filter open, EQ -8 dB at 1.6 kHz and +6 dB at 3.2 kHz,
the body resonator at 0.48, 8 dB of level from the breath (the recording's loud notes are only 1.8 dB above its soft
ones: compressed). The horn moved most in the reed's resonance (x1.64), `out_lp_hz` (x1.56), the opening when loud
(x0.52), reed noise (x2.5).
Cost to the horn: notes speaking on pitch over 49..80 at six breaths 166 of 192 (as built 177): the top note 80 at
five breaths, 77 to 80 at the softest, 74 when loud. Not judged by ear. The band is in the measurement.

## Not a preset's fault: the tenor's low notes jumped register (owner, 2026-12-07)
"Sonny Rollins 54, 56 are off... thrown into the high register", from the on-screen keyboard. The preset then in
the app was the EQ-only one, so it was the horn: with an instant attack, notes 44 to 59 at five breaths with the lip
neutral and slightly bitten (1500 of 8191), 20 of 160 jumped an octave (47, 48, 51, 54, 59). `low_g` 0.8 (less
blowing pressure on the lowest notes) in `rt/tenor_v5.json`: 2 of 160 (59 at breath 60; 54 at 105 bitten), level
-1 dB, tuning unchanged (11 cents mean). The on-screen keys also bit the reed on the slightest vertical drag; the
first sixth of the drag now does nothing. Scratch test: lowreg.py (not kept).

### Tenor 6 and Tenor 7 redone the same way (2026-12-07)
Whole line, effects off: Tenor 6 as built 7.4 dB, fitted horn 6.0; Rollins 7.6 and 4.4. With the fitted effects, on the
22 s fitting stretch: Tenor 6 2.4 dB (horn alone there 5.6), Rollins 2.2 dB (horn alone there 4.3; EQ -12 dB at 1.8 kHz, +10 at 2.8 kHz, -8 at 8 kHz; 4.5 dB of level from the breath).
Tenor 6's horn explains little; the effects carry it (EQ -8 dB at 1.2 and 1.6 kHz, +10 at 3.1 kHz, the full 30 dB of
level from the breath: the recording's loud notes are 12 dB above its soft ones). Notes speaking on pitch over 44..75
at six breaths: as built 162 of 192, Tenor 6's horn 166, Rollins's 160. Fitted before `low_g` went to 0.8.
`tools/warbl_send.swift`: sends the WARBL its configuration messages (CC 102 on channel 7; 126 connect, 60 to 62 the
preset, 85 make it the power-on preset, 104 disconnect), read from the configuration tool's own script.

## Single notes get their own embouchure (owner, 2026-12-07: "67, 68 on sonny rollins don't talk properly, you need to adjust the embouchure")
On the tenor the notes at the changeover between the two register vents (sounding 64 to 68) dropped an octave on a
plain start: as built 175 of 192 starts (44..75 at six breaths) spoke on pitch, 65 at none of the six. A "repair"
search over the shared settings (optimise.py `start=`) made 68 speak, left 67 dropping, cost 2.5 dB of the match and
bent the loudness curve: not used. Each note does have a setting that works, but not the same one, so the horn file
may now carry `note_voicing`: per note on the horn, factors on blowing pressure, reed opening and lip damping
(`Model::note_voicing`, applied by the player, smoothed like the breath). `embouchure.py` fits it: a grid of 89
settings tried on the failing notes only. Tenor as built: 190 of 192 with six notes set (`rt/tenor_v5.json`).
`mkpreset.py` fits the table for each fitted horn and writes it in the preset (`"model": {"note_voicing": ...}`);
the repair stage is no longer part of the pipeline. The earlier pass/fail check in optimise.py (`scale`) cannot see an
octave drop when the lower fundamental is weak; `embouchure.py` uses an autocorrelation that can.

### The built horns' own tables (2026-12-07)
`embouchure.py` on each reed horn as built, starts speaking on pitch (every note at six breaths) before and after:
tenor 175 -> 190 of 192, alto 167 -> 190, baritone 171 -> 188, soprano 148 -> 170 (its top, 82 to 86, still fails),
clarinet 193 -> 213 of 222, oboe 141 -> 146 of 150. The tables are in the horn files.

## Brass: the start of a tongued note (owner, 2026-12-07: "pretty much all the brass the attack is wrong, like french horn")
Measured (`brass_attack.py`, and note by note with a zero-crossing pitch trace): while a note grows from nothing the
model sounds about a semitone above it (more at hard breath, with lighter lips) and snaps down when it is full; on a
horn's low notes that is 150 to 310 ms. Slacker lips at the start (`Lips::attack`) lower it a little and make the upper
notes slip to a neighbouring resonance: left off. A burst does it (`Lips::kick`): when the tongue lets go the lips are
thrown open, so the note starts near its size. Until within a quarter tone for good, mean over 8 notes and 3 breaths:
trumpet 50 -> 27 ms (kick 8), trombone 83 -> 53 (10), tuba 140 -> 82 (10), horn 218 -> 168 (14, below 330 Hz only:
above that the horn's resonances lie close and a burst sets off the wrong one; its low notes 150..310 -> 70..100 ms).
Not solved: the horn's 67 and above never settle, burst or not; the growing note is still sharp for those tens of ms.

## Breath noise (owner, 2026-12-07: "why such zero noise in the horns?!")
Cause: the costs in optimise.py and fit_fx.py read levels on the line's harmonics only, so noise is invisible to them,
and fit_fx.py's cost of use drove the chain's noise to 0.0005..0.01 (the built presets have 0.02).
`fit_noise.py` reads the floor between the harmonics (1 to 5 kHz) in the recording and in our render and matches it.
It is a weak measure: a band behind the horn raises the recording's floor (Tenor 6: matches at 0.053), a separated stem
has had its noise removed (Kenny G: 0.008), and on Rollins our render's floor is -19 dB with no noise at all (not
understood). Rule for now, ours, to confirm: noise = the match, not under the built presets' 0.02, not over 0.04.
Not looked at: the chain's noise goes with breath squared, so soft notes get almost none; a real soft sax note is the
breathiest. The horn's own reed_noise is fitted blind for the same reason (0.01 to 0.09 across the presets).

## Noise that stayed after stopping (owner, 2026-12-07)
It was the horn's own reed noise (a random part of the flow through the reed), not the effects' breath noise: with the
controller at rest a little above 0 some air still flows, and it hissed at 40 to 50 dB under a played note, for ever.
The built presets hid it (their level range turns soft breath down by 10 to 20 dB); the fitted ones have little of that
(Rollins 2 dB), and reed openings at soft breath up to twice as large. Now the reed noise is full from breath 19 of 127
up and falls with the square of the breath below (voice.rs; ours, to confirm): nothing is left at a resting breath of
0 to 3, and 53 dB or more under the note at 8. Not changed: at a resting breath of 12 and more the fitted horns begin
to sound (43 to 52 dB under), which is the horn speaking, not noise.

## Brass starts late (owner, 2026-12-07: "Starts late, attack is wrong")
The tongue held the lips shut until the mouth pressure passed a threshold that sat at breath 18 of 127 (horn 1100 Pa,
trumpet 2200). The owner plays the brass mostly at breath 20 to 50 with a slow rise: a rise to 20 over 400 ms gave
silence for 300 ms and then the whole note at once, and below 18 nothing at all. Thresholds now a little under half
(horn 500, trumpet 1000, trombone 500, tuba 400 Pa). From the breath's start to a tenth of the note's level, mean over
the range, breaths 12 to 100 and rises of 20 to 400 ms: horn 85 -> 39 ms, trumpet 85 -> 31, trombone 81 -> 35,
tuba 99 -> 43; no silent notes at breath 12 (were all). Without any tongue the start is far later (190 ms), so it stays.
Not solved: the level overshoots by 2 to 6 dB at the start (most on low notes); the pitch still takes as long to settle.

## Brass chokes on a slur (owner, 2026-12-07: "note 50 is choking on trumpet")
Not the note: the change into it. Where a slur changes the tube's length (another harmonic, other valves) the tube
jumped at once while the lips took 20 ms to move to the new note (`jet_ms`, made for the flutes' knock). In between
the lips fit neither tube, the sound collapsed by about 20 dB and grew again from nothing, a semitone sharp, for 100
to 300 ms (longest at soft breath). With the lips moving at once (jet_ms 0 for the four brass), mean over slurs of 2
to 7 semitones through the range at breaths 25, 35, 60, time under half level: trumpet 54 -> 11 ms, trombone 56 -> 14,
horn 109 -> 59, tuba 111 -> 54. Not solved: horn slurs around 60 to 63 (its unsteady top) still collapse for up to
0.6 s; and a real slur is the lips and the valve moving together over some ms, which this is not.

## Brass at soft breath wobbles; tuba too loud (owner, 2026-12-07)
With the tongue letting go earlier, breath 8 to 18 now sounds, and there the mouth pressure sat right at the lips'
threshold of oscillation: trumpet 52 to 58 half a semitone sharp with no steady pitch (16 of 66 cases, notes 52..79 at
breath 8..34). The pressure the note starts at (`g_thr`, part of pM) raised: trumpet 0.4 -> 0.5 (0 of 66), trombone
0.4 -> 0.5, horn 0.4 -> 0.6 with soft 0.62 -> 0.7 (5 -> 0 of 60). Soft is now made by the level range of the effects
more than by the lips. Tuba: 13 dB louder than the other brass through the app and clipped at every breath
(out_gain 9.67, cause not looked for); now 1.5.

## Recorders (2026-12-07)
The fit now takes horns with an air jet in place of a reed. `optimise.py` picks its parameters by the model: with
`params.jet` it searches the jet (height, length, phase, speed and growth of the disturbance, cut-off, aim, source
distance, vena contracta, turbulence, register balance), the player's pressure and crossing time, how dark the horn is
heard and the hole loss (`JET_SPACE`). The ranges are ours, to confirm.

A tenor recorder has no model of its own: `OH_SIZE=-5` in the environment makes every script play the alto recorder
scaled a fourth larger (`replay --size`), and `mkpreset.py` writes `"resize": -5` into the preset, which the app applies
as its horn size. A scaled baroque alto is not a measured tenor. Ours, to confirm.

`fit_fx.py` and `fit_noise.py` take `low=` and `high=` (they used the alto saxophone's 49..80 for every horn, so notes
above 80 of a soprano recording were left out of the effects fit).

## Brass (2026-12-07)
With `params.lips` the search is `LIPS_SPACE`: the lips (tuning, damping, mass, width, rest opening, pressure rise,
balance, brassiness) and the player's pressure; the tongue and its burst stay as built. Ranges ours, to confirm.

Brassiness (`Lips::brassy`, engine.rs `steepen`): the sound leaving the bell is moved in time by the pressure of the
forward wave at the start of the bell (a crest of p Pa arrives L (gamma + 1) p / (2 gamma P0 c) early, L the tube before
the bell). At 1, trumpet notes at four breaths gain 3 to 10 dB above 3 kHz, more the louder and the higher; the pitch
does not move. It also brightens soft notes (3 to 9 dB at breath 40), more than a played trumpet's: the model's soft
blowing pressure is about 3 kPa, a player's about 1. Left out: what steepening sends back into the tube, the wall's
losses against it, the longer tube of a valved note. Ours, to confirm.

The trumpet sample (a mellow one) settles it for now: with brassiness at 1 the trumpet as built is 14.1 dB from the
recording over its whole length (9.5 dB with none, on the fitted stretch), and the fit puts it at 0.3. The four brass
horns are built with 0.3. Ours, to confirm; the cause is most likely the model's blowing pressures, not the steepening.

Tones between the harmonics (owner, 2026-12-07: "84 on a trumpet has some weird overtones"): at brassiness 1 the steep
fronts' harmonics passed half the sampling rate and folded back; on C6 at breath 120 the energy between the harmonics
was 15 dB under them (30 dB with no brassiness). A front may now steepen 2.5 times at most and is read through four
samples: 20 dB at 1, 23.5 dB at 0.3 on that note, and within 1 dB of no brassiness on 60, 72 and 79 at 0.3.
Not gone on the top notes at loud breath.

## What the fit does not hear (2026-12-07)
Owner: the Rollins tenor is "great", the French horn "horrible ... sounds nothing like the record", "some others are
nowhere close"; the fit's distance is about the same for all of them (1.8 to 4.2 dB). `compare.py` plays a preset as
the app does and measures what the fit ignores: each harmonic note by note, the rise after a silence, the fall at a
stop, the floor between the harmonics, how the level follows the recording's. On the seventeen fitted presets none of
these separates the Rollins tenor from the horn (harmonics 9.9 dB against 7.8 dB rms; the rise and fall figures rest on
2 to 10 starts a recording and scatter). One difference is the same everywhere: a recording's notes die away in 75 to
350 ms (its room), ours in 11 to 77 ms, since fitted presets have no reverb. What the ear goes by is not measured yet.

## Loudness and the player's breath (2026-12-07)
`level.py`, after the effects fit: "breath_gain" 1.45 and "gain" for -20 dB rms at played breath 60 (see its header).
Before it the fitted presets at breath 70 lay between -12 dB (Alto 6) and -38 dB (Tenor 8). Ours, to confirm.

Oboe (owner, 2026-12-07: "60 on oboe is unstable", "increasing the lip position on the oboe stabilized the low note"):
fifteen notes at five breaths, fast and slow rises, counted in 0.1 s windows off pitch. The oboe as built: 177 of 902
at lip position 0.8, 158 at 0.92 (now built), no better above; its 79 and 81 are off in most windows at any lip
position. Oboe 1: 85 of 952 at 1.0, 50 at 1.15 (now in the preset).
