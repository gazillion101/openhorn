# Matching a preset to a recording

`analyse.py RECORDING OUT.json` finds a solo wind line in a recording (a pitch track by harmonic sums) and reads its
spectral envelope on the harmonics of that line, by third octaves, which keeps most of an accompaniment out.
`match.py` plays the same line on one of our horns through each preset given and prints each one's distance from the
recording (RMS of the envelope difference, 120 Hz to 9 kHz). `fit.py` makes a new preset: it turns down the exciter and
the breath-opened filter, then fits the five EQ bands over five renders.

## Tenor 6 (after Dick Parry), 2026-12-06
From 83 s of a tenor solo from The Dark Side of the Moon supplied by the owner (the recording is not in the
repository). The line was found in 32% of the frames, 91 notes, concert C3 to G4 mostly. Distances: Tenor 1 12.6 dB,
Tenor 2 12.5, Tenor 3 10.7, Tenor 4 10.1, Tenor 5 11.2: all much brighter than the recording, with weak fundamentals.
The fitted preset (`rt/presets/31_tenor_6.json`, from Tenor 4): 1.2 dB. Four of its five EQ bands sit at the 12 dB limit.

Limits. The recording is a full mix: bass, guitar and keys in the same key add to the low bands, so the preset may be
darker than the saxophone alone. Only the long-term envelope is matched: not the growl (no such control in the
engine; the level's 20 to 120 Hz beating reads 0.15 in the recording, 0.13 in ours, which the band also feeds), not the
attacks, vibrato or the recording's room. Not judged by ear.
