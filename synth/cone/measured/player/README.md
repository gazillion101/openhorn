# Fitting the player to a horn

Scripts that work on a horn file (`rt/*.json`) through the engine's own tools. Build those first
(`cd rt && cargo build --release`); run the scripts with the synth environment's Python from any directory.
Temporary files go to a temporary directory.

| Script | What it does |
|---|---|
| `horn.py` | Shared helpers: the start check (`speaks`), held-note renders (`replay`), spectra |
| `pitch.py MODEL...` | Cents of every note at a medium and a loud breath |
| `blow.py MODEL OUT_DIR LIPS PRESSURES GAMMAS` | Sweep reed softness and blowing pressure by the start check |
| `voice.py MODEL OUT` | Per-note embouchure for every note that starts wrong |
| `purity.py MODEL [FIRST LAST]` | Whether each held note is one clean tone |
| `palm.py MODEL OUT NOTES` | Embouchure and lip place for single notes, by purity then starts |
| `vents.py MODEL RADIUS SPLITS NECKS FACTORS BODIES` | Place the two register vents by starts and tuning |
| `tone.py MODEL...` | An alto's harmonics against the Iowa recordings (`synth/cone/targets2.json`) |

The order used on the horns of 2026-12-13: geometry (`../sealed/`), `vents.py`, `blow.py`, `voice.py`, then
`pitch.py`, `purity.py` (and `palm.py` where a note is not clean). The numbers these gave are in the horn
files' notes and in the top README.

`../sealed/` holds the geometry audit against the measured soprano and tenor; those scripts run from
`synth/cone/measured` with `PYTHONPATH=..:.` and read the calibration files there. `synth/cone/reed_bar.py` is
the static bending-bar reed (not in the engine).
