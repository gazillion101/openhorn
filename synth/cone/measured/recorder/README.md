# Recorders: sources and what is ours

Built by `../mkrim.py` (kinds `recorder` and `ganassi`), tuned and voiced by `../voice_rim.py`; the models are
`rt/recorder_v1.json` and `rt/ganassi_v1.json`.

## Instruments
- Baroque alto in F: the Johann Poerschmann alto of the Danish Music Museum, Copenhagen (CL 417), measured and drawn by
  Ture Bergstroem in 1997: the bore every 10 mm, the eight holes, the window (11 mm wide, cut-up 4.1 mm). The museum's
  drawing may not be published without its permission: the dimensions we use are typed into `../mkrim.py`, the drawing
  and our notes of it are not in this repository.
- Renaissance alto in G: the alto SAM 135 of the Kunsthistorisches Museum, Vienna (the "Ganassi" type: a wide bore that
  flares at the foot), measured by Adrian Brown in 2000 (adrianbrown.org, his copyright): bore, holes, window (13.6 mm
  wide, cut-up 5.4 mm). Likewise only the dimensions we use are in `../mkrim.py`. The original stands near G sharp at
  a' = 440.
- Fingering charts (`fingering_*.json`): the standard baroque (English) chart as given by Dolmetsch, read from
  Wikipedia (CC BY-SA 4.0); P. Bolton's chart for a Ganassi alto in G and Ganassi's own (1535) as he combines them.
- Blowing pressures and jet numbers from the literature: `blowing_and_jet_parameters.json`.

## Ours
- The rules (spec/WxControl.agda, to confirm): the charts as fingerings; the baroque alto up to F6 only (higher notes
  need the bell stopped on the knee); the first fingering where a chart gives two.
- Hole diameters as the mean of the two printed; undercutting left out; the wall (the holes' depth) found by playing.
- The window as an embouchure hole one cell from the block: its area, its acoustic length (8 mm) and how far a pinched
  thumb hole is open (0.25), found by playing. The jet is the flute's, at the fixed distance of the cut-up.
- The tuning table: baroque up to 121 cents, renaissance up to 122 (it stands a semitone high, as the original).

## Playing test (four breaths, every note)
Baroque alto: 100 of 100 in the right register, within 6 cents. Renaissance alto: 72 of 88: its lowest note and
C sharp 6, E flat 6 and E6 do not speak in the right register; the upper register needs four times the lower's pressure.
Neither has been compared with the played pitches on the measurement sheets or with a recording.
