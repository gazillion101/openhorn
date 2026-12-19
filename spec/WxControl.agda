{-# OPTIONS --safe #-}
-- Control rules for the real-time prototype (rt/, Rust): what a MIDI message from the WX5 means,
-- and which tone holes a note opens on the cone alto model (synth/cone/alto.py: 15 holes, concert
-- MIDI 49 = all closed … 64 = all 15 open).
-- Implemented by rt/src/control.rs.
--
-- MIDI (channel ignored): 9n k v (v > 0) note on; 9n k 0 and 8n k v note off; Bn 02 v breath (or another source,
-- see `BreathFrom`);
-- En l m pitch bend = m·128 + l − 8192 (the WX5 lip sensor); everything else is ignored.
--
-- Ours, to confirm (owner, 2026-12-02):
--  * Registers. First register: notes 49–64, one fingering each (holes = note − 49).
--  * Size. "WX5 covers 7 octaves": a note above the horn's range is played on the same horn scaled by whole
--    octaves (the model's clock runs 2^oct times faster): `place` gives the note on the horn and oct. (A note under
--    the range: see `place`, 2026-12-19.)
--    oct is limited to −3 … +2 (compute cost); beyond that the note sounds octaves away from the key.
--  * Fingering follows the last note-on. A note-off does not move the keys; breath alone gates the sound.
--
-- As on a real saxophone (owner, 2026-12-04: "match the physics of the real instrument without hacks"; confirmed by the
-- owner the same day):
--  * Second register: from note 65 up, the fingering of the note an octave below with a register vent open, as far
--    as the first register's fingerings go: 65–76 (written D5 to C sharp 6 on an alto). It ended at 73 before, a
--    limit left from the straight-cone horns.
--  * Palm keys: a horn may have up to 5 more tone holes above the 15 of the first register. Each adds one note on
--    top, fingered with every hole below it open and the register vent open: up to 81 (written F sharp 6). So the
--    open holes of any note above 64 are note − 61, and the horn's top note is 61 + its number of tone holes.
--  * Register vents: a horn file gives each vent the first note it serves. A note above 64 opens the vent with the
--    highest first note not above it (the first such vent in the file if two name the same note), and no other.
--    A real saxophone has two: a body vent from written D5 and a neck vent from A5. Older horn files name a vent
--    for every note from 65 to 73: each still serves its note, and the last one serves the notes above.
--
-- Real keywork (owner, 2026-12-14: "I want to stick with the real fingering. At this point we're producing a real horn
-- model. No hacks."). A horn file that says so (`keys`: "real") is fingered as a saxophone is built, not with one
-- more hole open for each semitone: `keyed` gives, for a note on the horn, which tone holes are closed (Oracle:
-- "wx.chart KIND NOTE 1"). The registers, the vents and the range are as above. Horn files that do not say so keep
-- the rule above (holes = note - 49), and so do the other kinds.
-- The keywork is matched to what M. Postma publishes (owner, 2026-12-14: "do match the keywork to the published";
-- http://sax.mpostma.nl/, pages "Names and numbers", "Tone holes" and the introduction to "Tone holes; diameters,
-- ratios"; hole numbers are his, from the bell upward):
--  * "the hole which plays (written) B flat - B is hole no 1 and the hole which plays (high) E - F is hole no 22 ...
--    The hole which in history came last (F - F sharp) is hole no 25": the holes open in his order, and the palm keys
--    open 19, 20, 21, 22, 25 one after another.
--  * "Tone holes 3, 5 and 11 are closed tone holes" ("the standard closed keys"): low C sharp, E flat and G sharp
--    stand closed and open only for their own note. Hole 4 is "closed by what is commonly called the low-C key".
--  * F sharp is a fork: "To a lesser extend the same holds true for tone hole 9 and F sharp": hole 9 open, the F
--    hole (7) closed below it, the hole that plays F sharp - G (10) closed above it.
--  * "The octave of C2/C3 in the 0,2 fingering is a cross fingering too: only hole no. 17 is opened; the next two
--    down the line are closed": C is the middle finger alone, 17 open over closed 15 and 14, the small hole 18
--    ("hole no 18 (C sharp) is a small one") closed above it.
--  * His tables name the keys of the upper stack: 12 is finger 3, 14 finger 2, 15 the bis pad ("P"), 17 finger 1;
--    8, 13 and 16 are the side keys Tf, Ta and Tc ("Ta now operates the key to (the parallel) tone hole 13").
-- Ours, to confirm (2026-12-14), where he does not say:
--  * One fingering for each note, so the side keys' holes 8, 13 and 16 are left out and the horn's 15 tone holes are
--    his 1-7, 9-12, 14, 15, 17 and 18 (bits 0-14), then the palm keys' 19-22 and 25 (bits 15-19).
--  * B flat is the bis fingering (the A hole 14 open, the bis hole 15 closed), not the side key; B opens 15.
--  * For A and below, finger 2 also holds the bis hole 15 closed, and for B finger 1 holds the small hole 18 closed
--    (otherwise A would sound B flat and B would sound C sharp); C sharp has 14, 15, 17 and 18 all open.
--
-- Confirmed by the owner (2026-12-06: "rules are fine"): a second kind of instrument, the clarinet (owner, the same
-- day: "add a new instrument - a clarinet"). A horn file says which kind it is; one that does not is a saxophone, and every rule above is unchanged
-- for it. What differs on a clarinet (a cylinder closed at the reed: it overblows a twelfth, not an octave):
--  * Notes on the horn are the sounding notes of a clarinet in B flat. Lowest note 50 (written E3), all holes closed.
--  * First register (chalumeau): 50–68 (written E3 to B flat 4), one fingering each, holes = note − 50: 18 tone holes
--    opened one after another from the bell, the throat notes included. A real clarinet has more holes than that and
--    some forked fingerings; here, as on our saxophones, each semitone has one hole.
--  * Second register (clarion): from 69 up, the fingering of the note a twelfth (19 semitones) below with the register
--    vent open: 69–82 (written B4 to C6), so holes = note − 69. The top note is 82 however the horn is built.
--  * Above 82 (the altissimo, which a real clarinet plays on its fifth resonance with other fingerings) and below 50
--    the note is played on the horn scaled by whole octaves, as on the saxophone. Not decided: real altissimo fingerings.
--  * No palm keys: a clarinet has exactly 18 tone holes (HornFile).
--
-- A third kind, the duduk (owner, 2026-12-06: "let's add a duduk"; "One register, others just transpose. We want the full
-- range but baseline is one octave"):
--  * One register. No register vent is ever opened, and no note is played on a higher resonance.
--  * The horn has one octave; every note outside it is played on the horn scaled by whole octaves, as on the other kinds.
-- Ours, to confirm (2026-12-06), the reading of "one octave":
--  * Notes on the horn are the sounding notes of a duduk in A. Lowest note 54 (F sharp 3), all holes closed; a tone
--    hole per semitone, holes = note − 54. A real duduk has eight finger holes and a thumb hole on a diatonic scale,
--    plays the semitones between by half-covering, and reaches A4 by the fingers and B4 with the lips; here, as on
--    our other horns, each semitone has its own hole.
-- The horn's own range is the real instrument's (owner, 2026-12-09: "we want all 7 octaves to be playable but the real
-- instrument range to be good"; recordings of three duduks reach 70 to 73). Ours, to confirm (2026-12-09): the top
-- note is 71 (B4), so 17 tone holes; it was 66 (F sharp 4, 12 holes: "baseline is one octave"). Notes outside 54 to 71
-- are still played on the horn scaled by whole octaves.
--
-- A fourth kind, the flute (owner, 2026-12-06: "let's do classic flute now"). Ours, to confirm (2026-12-06):
--  * Notes on the horn are those of a concert flute in C with a C foot. Lowest note 60 (C4), all holes closed.
--  * First register: 60–73 (C4 to C sharp 5), one fingering each, holes = note − 60: 13 tone holes, one per semitone.
--  * Second register: 74–85 (D5 to C sharp 6), the fingering of the note an octave below, overblown: holes = note − 72.
--    A flute has no register vent; the player's jet selects the register. `vent` is still true for these notes: it
--    tells the player which register is meant, and no vent hole is opened (a flute file lists none).
--  * The top note is 85. Above it (the third octave, which a real flute plays with other fingerings) and below 60 the
--    note is played on the horn scaled by whole octaves, as on the other kinds. Not decided: third-octave fingerings.
--
-- Two rim-blown flutes, the kaval and the ney (owner, 2026-12-06: "research kaval and ney", then "го"; asked how
-- the notes between the holes are played: "Half-open hole"; which registers: "Octave registers, like the flute").
-- Ours, to confirm (2026-12-06):
--  * Kaval in D. Lowest note 62 (D4), its 8 finger holes closed. The file's holes, from the bottom: the unfingered
--    bottom holes as 3 (the lowest pair counts as one), always open, then the 8 finger holes: 11 in all. D sharp (63)
--    has no hole of its own: the lowest finger hole is half open. B (71) is all holes open.
--  * Ney in C (Persian). Lowest note 60, its 6 holes closed. D 1 hole open, E 2, F 3, F sharp 4, G 5, A (69) all 6.
--    C sharp, E flat and A flat have the next hole half open. The second hole is taken as E natural, not E koron.
--  * Both: the notes of the first register above all holes open (kaval 72, 73; ney 70, 71) are that fingering with
--    the lip bending up 1 or 2 semitones (`lipUp`), as a ney player bends the top note. The second register is the
--    first an octave up by the jet alone (`vent` flags it, as for the flute; no vent hole). Top note: kaval 85,
--    ney 83. Beyond that the horn is scaled by octaves. Not decided: the registers at the twelfth and above.
--
-- A notch flute, the quena (owner, 2026-12-10: "quena - a common one"). Ours, to confirm (2026-12-10):
--  * Quena in G. Lowest note 67 (G4), its 7 holes closed (6 finger holes and the thumb hole, the highest). The holes
--    opened in order give G major: A 1 hole open, B 2, C 3, D 4, E 5, F sharp 6, and G (79) all 7, the thumb hole too.
--    G sharp, B flat, C sharp, E flat and F have the next hole half open, as on the kaval and the ney. No lip bend.
--  * The first register so runs 67 to 79, one note more than an octave. The second register is the first an octave
--    up by the jet alone (`vent` flags it; no vent hole): 80 (G sharp 5, the half hole) to 91 (G6, all holes open).
--    Top note 91; beyond, the horn is scaled by octaves. Not decided: the third register's own fingerings.
--
-- A pan flute, the Andean siku or zampoña (owner, 2026-12-10: "pan flute", "Pan - andean"). Ours, to confirm (2026-12-10):
--  * `siku`: a row of pipes stopped at the far end, each blown across its open top; no tone holes, no vent, no half
--    hole, no lip bend. We give it one pipe for every key (chromatic; a real siku is diatonic, in two rows shared by
--    two players, which is not modelled). Own range 64 (E4) to 88 (E6); outside it the horn is scaled by octaves, as
--    for the other kinds.
--  * No new rule: it is an overtone flute by the rules below. Every note of its range is the 1st multiple of half
--    the open pipe's fundamental (`overtone` 1), which is the lowest note of the pipe with its far end stopped
--    (`stopped`, now used: an odd multiple), and the pipe's length is set by the key so that this note is in tune
--    (`scaled`). The harmonic's number is 0 (half of 1, rounded down), so `blown` does not apply: the breath changes
--    no register in the rule. What a real stopped pipe does when overblown (its twelfth) is not decided.
--
-- A set of kalyukas (калюки; owner, 2026-12-09: "we can also create a pan flute of kalyukas", "imagine you have 2
-- octaves of kaljukas, the rest is transposed", "and on quiet it should be just playable on base fewquencies"; 2026-12-10:
-- "kalyuka set is a different one" from the siku). Ours, to confirm (2026-12-10):
--  * `kalyuka`: a row of long open pipes without holes, each blown across its sharpened top edge. One pipe for every
--    key (chromatic) over two octaves, its own range 55 (G3) to 79 (G5); outside it the horn is scaled by octaves.
--    No tone holes, no vent, no half hole, no lip bend; the far end is open.
--  * No new rule: an overtone flute by the rules below. Every note of its range is the 2nd multiple of half the open
--    pipe's fundamental (`overtone` 2: the open pipe's own lowest note, not `stopped`), with the pipe's length set by
--    the key (`scaled`). Its horn file says `free_blow` 1 (the fourth reading, below): quiet breath sounds the pipe's
--    own note, the key's, and more breath walks up the open pipe's harmonics by the pipe and the jet themselves, so
--    `blown` and `between` are not used. A file without `free_blow` would get the bands of `blown` around harmonic 1.
--
-- The brass (owner, 2026-12-06: "let's start building the brass section: trumpet, trombone, french horn, tuba",
-- then "build me a draft"). Ours, to confirm (2026-12-06):
--  * No tone holes and no vent. The lips choose a resonance (a partial) of the tube; valves or the slide lengthen the
--    tube by 0 to 6 semitones (`slide`). A note is played on the nearest usable partial at or above it, with the tube
--    lengthened by the difference: the standard fingering and position charts. Usable partials: 2, 3, 4, 5, 6, 8, 9,
--    10, 12, 15, 16 (0, 7, 12, 16, 19, 24, 26, 28, 31, 35, 36 semitones above the second); the flat 7th, 11th, 13th
--    and 14th are not used, nor the pedal (first) partial.
--  * Notes are sounding pitch. Second partial of the open tube: trumpet in B flat 58, tenor trombone 46, horn in F
--    41 (the F side only; no B flat side), tuba in B flat 34. Lowest note: 6 semitones below that. Top note:
--    trumpet 86, trombone 74, horn 77, tuba 58. Outside, the horn is scaled by octaves as for the other kinds.
--  * Not decided: valve combinations as such (only their sum is used; no tuning error of combined valves), the
--    horn's B flat side, a trombone's F attachment, a fourth valve.
--
-- Recorders (owner, 2026-12-06: "proceed with baroque and renessaince recorders, too"). Ours, to confirm (2026-12-06):
--  * `recorder`: a baroque alto in F, lowest note 65 (F4), 8 holes (7 and the thumb hole). `ganassi`: a renaissance
--    alto in G, lowest note 67 (G4), 8 holes.
--  * Fingerings are a chart, not holes opened in order: for each note which holes are closed (`closed`) and which
--    half closed (`halved`), as numbers whose bits are the holes counted from the foot (bit 0 the lowest hole,
--    bit 7 the thumb hole). `holes` is 0 and not used for these kinds.
--    Baroque: the standard (English) chart as given by Dolmetsch, F4 to F6 (the notes above need the bell stopped
--    on the knee). Renaissance: P. Bolton's chart for a Ganassi alto in G, its first fingering where it gives two,
--    G4 to D6, then E flat 6 and E6 from Ganassi's own chart (1535).
--  * `vent` flags the notes with the thumb hole pinched (from 81 on the baroque alto, 83 on the Ganassi): the player
--    blows for the upper register. No vent hole. Top note: 89 and 84; beyond, the horn is scaled by octaves.
--    The renaissance alto's top was 88 until 2026-12-09: on our bore the chart's fingerings for 85, 87 and 88 never
--    sound their note at any blowing (owner: "80, 81 in reneissance are off by an octave", on the tenor). Ours, to
--    confirm (2026-12-09): top 84; 85 and above are played an octave lower on the horn an octave smaller.
--    Ours, to confirm (2026-12-17; owner: "Build it from scratch", the renaissance recorder's second model): B flat 5
--    (82) is the fork with the thumb hole and the first hole open (62, the baroque chart's fingering for its tenth),
--    since Bolton's (the thumb pinched, the sixth hole half closed) sounds a ninth low on the model; the thumb is
--    pinched from 83. The top stays 84: 85 to 88 do not sound with the chart's fingerings on the second model either.
-- Gnus fistula (owner, 2026-12-06: "let's add a hypothetical acoustic instrument gnus fistula"; the flutiau bourru of
-- B. Vian's story L'Ecrevisse, in N. Mavlevich's Russian "гнус фистула"). The story gives no construction.
-- Ours, to confirm (2026-12-06):
--  * `fistula`: a small duct pipe with 8 holes, fingered exactly as the baroque recorder (`recorder`): the same
--    chart, lowest note on the horn 65, thumb pinched from 81, top note 89. It is a soprano in C: its horn file
--    gives the size (HornFile: pitch 7, so the lowest note sounds C5). Its gruff voice is a buzzing membrane over a
--    side hole, which is the horn file's matter, not a fingering rule.
-- Chindinkalu flute (owner, 2026-12-06: "let's make Chindinkalu flute an overtone instrument"; a fictitious
-- instrument of the Star Wars films, of which only "a long straight pipe" is told). Owner's choices (2026-12-06):
-- each fingered note sounds the nearest natural overtone; blown through a duct, like a fujara; a low G pipe with
-- the melody from G4 to D6. Ours, to confirm (2026-12-06):
--  * First reading (natural overtones, a stoppable end, untempered) played badly: owner, 2026-12-06, "hardly
--    playable", then "yeah better do a fujara scheme". So `chindinkalu` now follows the fujara's rule below over
--    its own range, 67 (G4) to 86 (D6): fundamental G2 (43), no holes, the end always open, every note on the
--    nearest harmonic (`overtone`, even numbers only) with the pipe's length changed to bring it in tune (`scaled`).
--  * `overtone` gives, for a note on the horn, which multiple of HALF the fundamental sounds; an odd number would
--    need the far end stopped (`stopped`): the siku's pipes (above); the chindinkalu, the fujara and the kalyuka never. 0 for the kinds that are not overtone flutes.
-- Fujara (owner, 2026-12-06: "Our Fujara should just be an overtone scalable thing. No good fingering exists, so
-- we should modify the length"). Ours, to confirm (2026-12-06):
--  * `fujara`: an overtone flute with a G2 (43) fundamental and no fingering: no holes are used and the end stays
--    open. Every note from 55 (G3) to 86 (D6) sounds on the harmonic of the pipe nearest to it (`overtone`: twice
--    the harmonic's number, so always even), the lower one where two are equally near, and the pipe's length is
--    changed by the remainder so that the note is in tune (`scaled`). At most 3 semitones of length either way
--    (around B3), under 1 from F sharp 5 up.
--  * A real fujara's three holes and its natural scale are not modelled. Outside 55 to 86 the horn is scaled by
--    octaves as for the other kinds.
-- Oboe (owner, 2026-12-06: "lets add oboe"). Ours, to confirm (2026-12-06):
--  * `oboe`: a narrow cone with a double reed, which overblows the octave. Lowest note B flat 3 (58); the bell note
--    and 15 holes, one per semitone, give the first register up to C sharp 5 (73); the second register, D5 (74) to
--    B flat 5 (82), is the same fingerings an octave up with an octave vent open. No half holes, no forked
--    fingerings, no third register. B5 to C sharp 6 would be second-register notes too, but our model does not
--    sound them yet, so the top is 82 and above it the horn is scaled by octaves as for the other kinds (a real
--    oboe goes on to about G6).
module WxControl where

open import Data.Bool.Base using (Bool; true; false; if_then_else_; _∧_)
open import Data.Integer.Base as ℤ using (ℤ; +_)
open import Data.Nat.Base using (ℕ; zero; suc; _+_; _∸_; _*_; _<ᵇ_; _≡ᵇ_; _/_; _%_)

-- The kinds of instrument (a horn file names one; Oracle: "wx.kinds").
data Kind : Set where
  saxophone clarinet duduk flute kaval ney trumpet trombone horn tuba recorder ganassi fistula chindinkalu fujara oboe quena siku kalyuka : Kind

lowNote firstTop register : Kind → ℕ
lowNote  saxophone = 49
lowNote  clarinet  = 50
lowNote  oboe       = 58
lowNote  quena      = 67
lowNote  siku       = 64
lowNote  kalyuka    = 55
lowNote  duduk     = 54
lowNote  flute     = 60
lowNote  kaval     = 62
lowNote  ney       = 60
lowNote  trumpet   = 52
lowNote  trombone  = 40
lowNote  horn      = 35
lowNote  tuba      = 28
lowNote  recorder  = 65
lowNote  ganassi   = 67
lowNote  fistula   = 65
lowNote  chindinkalu = 67
lowNote  fujara      = 67
firstTop saxophone = 64      -- top of the first register
firstTop clarinet  = 68
firstTop oboe       = 73
firstTop quena      = 79
firstTop siku       = 88      -- its only register: a pipe for every key
firstTop kalyuka    = 79      -- its only register: a pipe for every key
firstTop duduk     = 71      -- its only register
firstTop flute     = 73
firstTop kaval     = 73
firstTop ney       = 71
firstTop trumpet   = 86      -- brass: no second register in this sense
firstTop trombone  = 74
firstTop horn      = 77
firstTop tuba      = 58
firstTop recorder  = 80
firstTop ganassi   = 82
firstTop fistula   = 80
firstTop chindinkalu = 86
firstTop fujara      = 86
register saxophone = 12      -- semitones the second register sounds above the first with the same fingering
register clarinet  = 19
register oboe       = 12
register quena      = 12
register siku       = 12      -- never used: no note on the horn is above its first register
register kalyuka    = 12      -- never used: no note on the horn is above its first register
register duduk     = 12      -- never used: no note on the horn is above its first register
register flute     = 12
register kaval     = 12
register ney       = 12
register trumpet   = 12
register trombone  = 12
register horn      = 12
register tuba      = 12
register recorder  = 12
register ganassi   = 12
register fistula   = 12
register chindinkalu = 12
register fujara      = 12

-- The top note of a horn with this many tone holes. Saxophone: 15 without palm keys: 76; 20 with all five: 81.
-- Clarinet: 82, the top of the second register.
topNote : Kind → (toneHoles : ℕ) → ℕ
topNote saxophone h = 61 + h
topNote clarinet  h = 82
topNote oboe       h = 82
topNote quena      h = 91
topNote siku       h = 88
topNote kalyuka    h = 79
topNote duduk     h = 71
topNote flute     h = 85
topNote kaval     h = 85
topNote ney       h = 83
topNote trumpet   h = 86
topNote trombone  h = 74
topNote horn      h = 77
topNote tuba      h = 58
topNote recorder  h = 89
topNote ganassi   h = 84
topNote fistula   h = 89
topNote chindinkalu h = 86
topNote fujara      h = 86

-- Octaves a note must come down (fuel 11 covers 0 … 127), at most 2.
downs : (highNote : ℕ) → ℕ → ℕ → ℕ
downs highNote zero    n = 0
downs highNote (suc k) n = if highNote <ᵇ n then suc (downs highNote k (n ∸ 12)) else 0

-- Octaves a note must go up, at most 3.
ups : (low : ℕ) → ℕ → ℕ → ℕ
ups low zero    n = 0
ups low (suc k) n = if n <ᵇ low then suc (ups low k (n + 12)) else 0

maxDown maxUp : ℕ
maxDown = 2        -- horn at most 4× smaller (oct = +2)
maxUp   = 3        -- horn at most 8× larger  (oct = −3)

record Place : Set where
  constructor place′
  field
    onHorn : ℕ     -- the note fingered on the horn, lowNote … highNote when oct is not at its limit
    oct    : ℤ     -- size: the horn is scaled to sound 2^oct times higher
    down   : ℕ     -- size: and this many semitones lower still (a note under the horn's lowest)
    up     : ℕ     -- size: or this many semitones higher (a note above the top, on the kinds that do not fold)

open import Data.Nat.Base using (_⊓_)

-- Under the lowest note (owner, 2026-12-19, on the soprano: "56 to 55 ... the timbral change is too high", "the timbre
-- change is too abrupt"; how, he leaves to us). Ours, to confirm (2026-12-19): a note under the horn's lowest is no
-- longer folded up by octaves onto a horn made whole octaves larger (55 on a soprano was the fingering of 67 on a horn
-- twice the size: another tone from one semitone to the next). It keeps the lowest note's fingering, every hole
-- closed, and the horn is made larger by just the semitones missing (`down`), at most as large as before (8×, 36
-- semitones; under that the lowest note of the largest horn sounds). The tone then changes with the size, a little
-- with each semitone. Not the fujara (`foldsUnder`). Above the top note: see `foldsAbove`.
-- The fujara keeps the octaves under its lowest key too: its keys choose harmonics by a chart of their own (below),
-- and the low keys were set with the owner by that chart on the pipe an octave longer.
foldsUnder : Kind → Bool
foldsUnder saxophone = false
foldsUnder clarinet = false
foldsUnder duduk = false
foldsUnder flute = false
foldsUnder kaval = false
foldsUnder ney = false
foldsUnder trumpet = false
foldsUnder trombone = false
foldsUnder horn = false
foldsUnder tuba = false
foldsUnder recorder = false
foldsUnder ganassi = false
foldsUnder fistula = false
foldsUnder chindinkalu = false
foldsUnder fujara = true
foldsUnder oboe = false
foldsUnder quena = false
foldsUnder siku = false
foldsUnder kalyuka = false

-- Above the top note (owner, 2026-12-19, on a kaval in A: "transition to 81 sucks"; 81 was the first note above its
-- top and came from the fingering an octave lower on a horn half the size, 9 dB quieter). Ours, to confirm
-- (2026-12-19): on the kinds whose top note sounds as its neighbours do when played so (measured: flute, kaval, ney,
-- quena, both recorders, clarinet, trumpet), a note above the top keeps the top note's fingering and the horn is made
-- smaller by just the semitones missing (`up`), at most as small as before (4×, 24 semitones). The other kinds keep
-- the octaves (`foldsAbove`): a saxophone's and the oboe's top notes are themselves weak or wrong on our horns, and
-- the rest were not measured.
foldsAbove : Kind → Bool
foldsAbove saxophone = true
foldsAbove clarinet = false
foldsAbove duduk = true
foldsAbove flute = false
foldsAbove kaval = false
foldsAbove ney = false
foldsAbove trumpet = false
foldsAbove trombone = true
foldsAbove horn = true
foldsAbove tuba = true
foldsAbove recorder = false
foldsAbove ganassi = false
foldsAbove fistula = true
foldsAbove chindinkalu = true
foldsAbove fujara = true
foldsAbove oboe = true
foldsAbove quena = false
foldsAbove siku = true
foldsAbove kalyuka = true

place : Kind → (highNote : ℕ) → ℕ → Place
place kind highNote n =
  let d = downs highNote 11 n ⊓ maxDown
      u = ups (lowNote kind) 11 n ⊓ maxUp
  in if highNote <ᵇ n then (if foldsAbove kind then place′ (foldInto (n ∸ d * 12)) (+ d) 0 0
                            else place′ highNote (+ 0) 0 ((n ∸ highNote) ⊓ (maxDown * 12)))
     else if n <ᵇ lowNote kind then (if foldsUnder kind then place′ (foldInto (n + u * 12)) (ℤ.- (+ u)) 0 0
                                     else place′ (lowNote kind) (+ 0) ((lowNote kind ∸ n) ⊓ (maxUp * 12)) 0)
     else place′ n (+ 0) 0 0
  where
    -- past the size limit: keep folding by octaves so the fingering is still valid
    fd : ℕ → ℕ → ℕ
    fd zero    m = m
    fd (suc k) m = if highNote <ᵇ m then fd k (m ∸ 12) else m
    fu : ℕ → ℕ → ℕ
    fu zero    m = m
    fu (suc k) m = if m <ᵇ lowNote kind then fu k (m + 12) else m
    foldInto : ℕ → ℕ
    foldInto m = fu 11 (fd 11 m)

-- On the horn: open tone holes (from the bell) and whether a register vent is open.
-- Second register: the fingering of the note one register interval below (saxophone: m − 61; clarinet: m − 69).
-- A kaval and a ney have fewer holes than semitones: `rung` gives the open holes for each step of the first
-- register, `halfAt` whether the next hole is half open, `lipAt` the semitones the lip bends up.
open import Data.Bool.Base using (_∨_)

step : Kind → ℕ → ℕ      -- semitones above the lowest note, in the first register
step k m = if firstTop k <ᵇ m then m ∸ (lowNote k + register k) else m ∸ lowNote k

neyRung : ℕ → ℕ
neyRung 0 = 0
neyRung 1 = 0
neyRung 2 = 1
neyRung 3 = 1
neyRung 4 = 2
neyRung 5 = 3
neyRung 6 = 4
neyRung 7 = 5
neyRung 8 = 5
neyRung n = 6

-- A quena: G major from its holes, the thumb hole (the 7th) for the G an octave up.
quenaRung : ℕ → ℕ
quenaRung 0 = 0
quenaRung 1 = 0
quenaRung 2 = 1
quenaRung 3 = 1
quenaRung 4 = 2
quenaRung 5 = 3
quenaRung 6 = 3
quenaRung 7 = 4
quenaRung 8 = 4
quenaRung 9 = 5
quenaRung 10 = 5
quenaRung 11 = 6
quenaRung n = 7

rung : Kind → ℕ → ℕ
rung saxophone s = s
rung clarinet  s = s
rung oboe       s = s
rung quena      s = quenaRung s
rung siku       s = 0
rung kalyuka    s = 0
rung duduk     s = s
rung flute     s = s
rung kaval     s = if s <ᵇ 2 then 3 else (s + 2) ⊓ 11
rung ney       s = neyRung s
rung trumpet   s = 0
rung trombone  s = 0
rung horn      s = 0
rung tuba      s = 0
rung recorder  s = 0
rung ganassi   s = 0
rung fistula   s = 0
rung chindinkalu s = 0
rung fujara      s = 0

halfAt : Kind → ℕ → Bool
halfAt saxophone s = false
halfAt clarinet  s = false
halfAt oboe       s = false
halfAt quena      s = (s ≡ᵇ 1) ∨ (s ≡ᵇ 3) ∨ (s ≡ᵇ 6) ∨ (s ≡ᵇ 8) ∨ (s ≡ᵇ 10)
halfAt siku       s = false
halfAt kalyuka    s = false
halfAt duduk     s = false
halfAt flute     s = false
halfAt kaval     s = s ≡ᵇ 1
halfAt ney       s = (s ≡ᵇ 1) ∨ (s ≡ᵇ 3) ∨ (s ≡ᵇ 8)
halfAt trumpet   s = false
halfAt trombone  s = false
halfAt horn      s = false
halfAt tuba      s = false
halfAt recorder  s = false
halfAt ganassi   s = false
halfAt fistula   s = false
halfAt chindinkalu s = false
halfAt fujara      s = false

lipAt : Kind → ℕ → ℕ
lipAt saxophone s = 0
lipAt clarinet  s = 0
lipAt oboe       s = 0
lipAt quena      s = 0
lipAt siku       s = 0
lipAt kalyuka    s = 0
lipAt duduk     s = 0
lipAt flute     s = 0
lipAt kaval     s = s ∸ 9
lipAt ney       s = s ∸ 9
lipAt trumpet   s = 0
lipAt trombone  s = 0
lipAt horn      s = 0
lipAt tuba      s = 0
lipAt recorder  s = 0
lipAt ganassi   s = 0
lipAt fistula   s = 0
lipAt chindinkalu s = 0
lipAt fujara      s = 0

holes : Kind → ℕ → ℕ
holes k m = rung k (step k m)

-- The next hole above the open ones is half open (Oracle: "wx.half").
half : Kind → ℕ → Bool
half k m = halfAt k (step k m)

-- Semitones the lip bends the note up from its fingering (Oracle: "wx.lip").
lipUp : Kind → ℕ → ℕ
lipUp k m = lipAt k (step k m)

vent : Kind → ℕ → Bool
vent k m = firstTop k <ᵇ m

-- Which vent (its place in the file, from 0): the one with the highest first note not above the note.
open import Data.List.Base using (List; []; _∷_)
open import Data.Maybe.Base using (Maybe; just; nothing)
open import Data.Product.Base using (_×_; _,_; proj₁)

ventOf : Kind → (firstNotes : List ℕ) → (onHorn : ℕ) → Maybe ℕ
ventOf kind vs m = if vent kind m then Data.Maybe.Base.map proj₁ (go 0 nothing vs) else nothing
  where
    better : ℕ → ℕ → Maybe (ℕ × ℕ) → Maybe (ℕ × ℕ)
    better i v nothing        = just (i , v)
    better i v (just (j , w)) = if w <ᵇ v then just (i , v) else just (j , w)
    go : ℕ → Maybe (ℕ × ℕ) → List ℕ → Maybe (ℕ × ℕ)
    go i best []       = best
    go i best (v ∷ r) = go (suc i) (if m <ᵇ v then best else better i v best) r

data Event : Set where
  noteOn  : (key vel : ℕ) → Event
  noteOff : (key : ℕ) → Event
  breath  : (value : ℕ) → Event
  bend    : (value : ℤ) → Event
  ignored : Event

-- Where the breath comes from (owner, 2026-12-19, for wind controllers other than the WX5: "this must be
-- configurable, and perhaps asked at onboarding"). Ours, to confirm (2026-12-19):
--  * Four sources: the breath controller (Bn 02 v, what a WX5 sends and what `decode` reads), expression (Bn 0B v),
--    volume (Bn 07 v), and channel pressure (Dn v, "aftertouch").
--  * One source at a time. The other three are ignored, not added.
--  * A channel-pressure message has one data byte, the pressure; it is given as d1, and d2 is not looked at.
--  * Notes and pitch bend mean the same whatever the source.
data BreathFrom : Set where
  cc2 cc11 cc7 pressure : BreathFrom

isBreath : BreathFrom → (kind d1 : ℕ) → Bool
isBreath cc2      kind d1 = (kind ≡ᵇ 11) ∧ (d1 ≡ᵇ 2)
isBreath cc11     kind d1 = (kind ≡ᵇ 11) ∧ (d1 ≡ᵇ 11)
isBreath cc7      kind d1 = (kind ≡ᵇ 11) ∧ (d1 ≡ᵇ 7)
isBreath pressure kind d1 = kind ≡ᵇ 13

decodeFrom : BreathFrom → (status d1 d2 : ℕ) → Event
decodeFrom from s d1 d2 =
  let kind = s / 16 in
  if kind ≡ᵇ 9 then (if d2 ≡ᵇ 0 then noteOff d1 else noteOn d1 d2)
  else if kind ≡ᵇ 8 then noteOff d1
  else if isBreath from kind d1 then breath (if kind ≡ᵇ 13 then d1 else d2)
  else if kind ≡ᵇ 14 then bend ((+ (d2 * 128 + d1)) ℤ.- (+ 8192))
  else ignored

-- The WX5's reading: breath from the breath controller.
decode : (status d1 d2 : ℕ) → Event
decode = decodeFrom cc2

-- The fingered note after an event (nothing before the first note-on).

fingered : Maybe ℕ → Event → Maybe ℕ
fingered _ (noteOn k _) = just k
fingered s (noteOff _)  = s
fingered s (breath _)   = s
fingered s (bend _)     = s
fingered s ignored      = s

-- Proved by computation.
open import Data.List.Base using (map; upTo)
open import Data.Bool.ListAction using (and)
open import Data.Bool.Base using (not)
open import Relation.Binary.PropositionalEquality using (_≡_; refl)

-- Every MIDI note lands on a note the horn has: a saxophone without palm keys (top 76) and with all five (top 81),
-- and a clarinet (50 to 82).
inRange : Kind → (top : ℕ) → Bool
inRange kind top = and (map (λ n → not (Place.onHorn (place kind top n) <ᵇ lowNote kind) ∧ not (top <ᵇ Place.onHorn (place kind top n))) (upTo 128))

place-in-range : inRange saxophone (topNote saxophone 15) ∧ inRange saxophone (topNote saxophone 20) ∧ inRange clarinet (topNote clarinet 18) ≡ true
place-in-range = refl

-- A note the horn has is played as itself, at normal size.
fixedOn : Kind → (top count : ℕ) → Bool
fixedOn kind top count = and (map (λ k → Place.onHorn (place kind top (lowNote kind + k)) ≡ᵇ (lowNote kind + k)) (upTo count))

place-fixed : fixedOn saxophone (topNote saxophone 15) 28 ∧ fixedOn saxophone (topNote saxophone 20) 33 ∧ fixedOn clarinet (topNote clarinet 18) 33 ≡ true
place-fixed = refl

-- Within the size limits the sounding pitch is the key pressed: onHorn + 12·oct − down + up = n (saxophone: 13 … 97; clarinet: 14 … 103).
pitchKept : Kind → (top from count : ℕ) → Bool
pitchKept kind top from count = and (map (λ k → (let n = from + k ; pl = place kind top n in ℤ._≤ᵇ_ (+ n) ((+ Place.onHorn pl) ℤ.+ (+ 12) ℤ.* Place.oct pl ℤ.- (+ Place.down pl) ℤ.+ (+ Place.up pl)) ∧ ℤ._≤ᵇ_ ((+ Place.onHorn pl) ℤ.+ (+ 12) ℤ.* Place.oct pl ℤ.- (+ Place.down pl) ℤ.+ (+ Place.up pl)) (+ n))) (upTo count))

place-pitch : pitchKept saxophone (topNote saxophone 15) 13 85 ∧ pitchKept clarinet (topNote clarinet 18) 14 90 ≡ true
place-pitch = refl

-- The top note opens every tone hole a saxophone has.
top-opens-all : (holes saxophone (topNote saxophone 15) ≡ᵇ 15) ∧ (holes saxophone (topNote saxophone 20) ≡ᵇ 20) ≡ true
top-opens-all = refl

-- Clarinet: the top of the first register opens all 18 holes; the second register starts with all closed and the vent
-- open, a twelfth above the lowest note, and ends with 13 open.
clarinet-registers : (holes clarinet 50 ≡ᵇ 0) ∧ (holes clarinet 68 ≡ᵇ 18) ∧ not (vent clarinet 68)
                   ∧ (holes clarinet 69 ≡ᵇ 0) ∧ vent clarinet 69 ∧ (holes clarinet 82 ≡ᵇ 13) ≡ true
clarinet-registers = refl

-- Oboe: 15 holes in the first register, the second an octave above with the vent.
oboe-registers : (holes oboe 58 ≡ᵇ 0) ∧ (holes oboe 73 ≡ᵇ 15) ∧ not (vent oboe 73) ∧ (holes oboe 74 ≡ᵇ 4) ∧ vent oboe 74 ∧ (holes oboe 82 ≡ᵇ 12)
               ∧ inRange oboe 82 ∧ (Place.onHorn (place oboe 82 83) ≡ᵇ 71) ≡ true
oboe-registers = refl

-- One semitone above the clarinet's top note: the top note's fingering on a horn one semitone smaller. One
-- semitone under its lowest: the lowest note's fingering on a horn one semitone larger.
clarinet-above : (Place.onHorn (place clarinet 82 83) ≡ᵇ 82) ∧ (Place.up (place clarinet 82 83) ≡ᵇ 1) ∧ (Place.onHorn (place clarinet 82 49) ≡ᵇ 50) ∧ (Place.down (place clarinet 82 49) ≡ᵇ 1) ≡ true
clarinet-above = refl

-- A duduk: every MIDI note lands on its one octave, no note opens a vent, the pitch is the key pressed over the same
-- span of sizes (18 … 90), and the top note opens all 17 holes.
duduk-one-register : inRange duduk (topNote duduk 17) ∧ pitchKept duduk (topNote duduk 17) 18 73
                   ∧ (holes duduk 54 ≡ᵇ 0) ∧ (holes duduk 71 ≡ᵇ 17) ∧ not (vent duduk 71) ≡ true
duduk-one-register = refl

duduk-above : (Place.onHorn (place duduk 71 72) ≡ᵇ 60) ∧ (Place.onHorn (place duduk 71 53) ≡ᵇ 54) ∧ (Place.down (place duduk 71 53) ≡ᵇ 1) ≡ true
duduk-above = refl

duduk-no-vent : ventOf duduk (55 ∷ []) 71 ≡ nothing
duduk-no-vent = refl

-- A flute: every MIDI note lands on 60 … 85; the second register repeats the first an octave up, by the jet alone.
flute-registers : inRange flute (topNote flute 13) ∧ pitchKept flute (topNote flute 13) 24 85
                ∧ (holes flute 73 ≡ᵇ 13) ∧ not (vent flute 73) ∧ (holes flute 74 ≡ᵇ 2) ∧ vent flute 74 ∧ (holes flute 85 ≡ᵇ 13) ≡ true
flute-registers = refl

flute-no-vent-hole : ventOf flute [] 80 ≡ nothing
flute-no-vent-hole = refl

-- A kaval: D4 with only the bottom holes open, D sharp by a half hole, B all open, C and C sharp by the lip.
kaval-notes : inRange kaval (topNote kaval 11) ∧ pitchKept kaval (topNote kaval 11) 26 84
            ∧ (holes kaval 62 ≡ᵇ 3) ∧ not (half kaval 62) ∧ (holes kaval 63 ≡ᵇ 3) ∧ half kaval 63 ∧ (holes kaval 64 ≡ᵇ 4)
            ∧ (holes kaval 71 ≡ᵇ 11) ∧ (lipUp kaval 71 ≡ᵇ 0) ∧ (holes kaval 73 ≡ᵇ 11) ∧ (lipUp kaval 73 ≡ᵇ 2)
            ∧ (holes kaval 74 ≡ᵇ 3) ∧ vent kaval 74 ∧ not (vent kaval 73) ∧ (holes kaval 85 ≡ᵇ 11) ≡ true
kaval-notes = refl

-- A ney: C4 all closed, A4 all six open, the notes between the holes by a half hole, B flat and B by the lip.
ney-notes : inRange ney (topNote ney 6) ∧ pitchKept ney (topNote ney 6) 24 84
          ∧ (holes ney 60 ≡ᵇ 0) ∧ half ney 61 ∧ (holes ney 62 ≡ᵇ 1) ∧ half ney 63 ∧ (holes ney 64 ≡ᵇ 2) ∧ not (half ney 64)
          ∧ (holes ney 67 ≡ᵇ 5) ∧ half ney 68 ∧ (holes ney 69 ≡ᵇ 6) ∧ (lipUp ney 69 ≡ᵇ 0) ∧ (lipUp ney 70 ≡ᵇ 1) ∧ (lipUp ney 71 ≡ᵇ 2)
          ∧ (holes ney 72 ≡ᵇ 0) ∧ vent ney 72 ∧ (holes ney 83 ≡ᵇ 6) ∧ (lipUp ney 83 ≡ᵇ 2) ≡ true
ney-notes = refl

-- A quena: G4 all closed, G major by the holes, the notes between by a half hole, G5 with the thumb hole, then the
-- second register from G sharp 5 (the lowest hole half open, overblown) to G6 with all holes open.
quena-notes : inRange quena (topNote quena 7) ∧ pitchKept quena (topNote quena 7) 31 84
            ∧ (holes quena 67 ≡ᵇ 0) ∧ not (half quena 67) ∧ half quena 68 ∧ (holes quena 69 ≡ᵇ 1) ∧ half quena 70 ∧ (holes quena 71 ≡ᵇ 2)
            ∧ (holes quena 72 ≡ᵇ 3) ∧ not (half quena 72) ∧ half quena 73 ∧ (holes quena 74 ≡ᵇ 4) ∧ (holes quena 76 ≡ᵇ 5) ∧ half quena 77
            ∧ (holes quena 78 ≡ᵇ 6) ∧ (holes quena 79 ≡ᵇ 7) ∧ not (vent quena 79) ∧ (lipUp quena 79 ≡ᵇ 0)
            ∧ vent quena 80 ∧ (holes quena 80 ≡ᵇ 0) ∧ half quena 80 ∧ (holes quena 81 ≡ᵇ 1) ∧ (holes quena 91 ≡ᵇ 7) ≡ true
quena-notes = refl

-- Brass: the second partial of the open tube (the others: 0, not used).
secondPartial : Kind → ℕ
secondPartial saxophone = 0
secondPartial clarinet  = 0
secondPartial oboe       = 0
secondPartial quena      = 0
secondPartial siku       = 0
secondPartial kalyuka    = 0
secondPartial duduk     = 0
secondPartial flute     = 0
secondPartial kaval     = 0
secondPartial ney       = 0
secondPartial trumpet   = 58
secondPartial trombone  = 46
secondPartial horn      = 41
secondPartial tuba      = 34
secondPartial recorder  = 0
secondPartial ganassi   = 0
secondPartial fistula   = 0
secondPartial chindinkalu = 0
secondPartial fujara      = 0

brass : Kind → Bool
brass k = 0 <ᵇ secondPartial k

-- Is a note this many semitones above the second partial a usable partial of the tube?
usable : ℕ → Bool
usable d = (d ≡ᵇ 0) ∨ (d ≡ᵇ 7) ∨ (d ≡ᵇ 12) ∨ (d ≡ᵇ 16) ∨ (d ≡ᵇ 19) ∨ (d ≡ᵇ 24) ∨ (d ≡ᵇ 26) ∨ (d ≡ᵇ 28) ∨ (d ≡ᵇ 31) ∨ (d ≡ᵇ 35) ∨ (d ≡ᵇ 36)

-- Semitones the valves or the slide lengthen the tube for a note on the horn, 0 to 6 (Oracle: "wx.slide"): the
-- least that brings the note onto a usable partial. 0 for the other kinds, and for a note no partial reaches.
slide : Kind → ℕ → ℕ
slide k m = if brass k then go 7 0 else 0
  where
    go : ℕ → ℕ → ℕ
    go zero    p = 0
    go (suc f) p = if not ((m + p) <ᵇ secondPartial k) ∧ usable ((m + p) ∸ secondPartial k) then p else go f (suc p)

-- Every note of a brass instrument's range is on a usable partial after its slide, with the slide at most 6.
reached : Kind → ℕ → Bool
reached k m = usable ((m + slide k m) ∸ secondPartial k) ∧ not ((m + slide k m) <ᵇ secondPartial k) ∧ (slide k m <ᵇ 7)

brass-chart : and (map (reached trumpet) (map (λ i → 52 + i) (upTo 35))) ∧ and (map (reached trombone) (map (λ i → 40 + i) (upTo 35)))
            ∧ and (map (reached horn) (map (λ i → 35 + i) (upTo 43))) ∧ and (map (reached tuba) (map (λ i → 28 + i) (upTo 31)))
            ∧ (slide trumpet 58 ≡ᵇ 0) ∧ (slide trumpet 52 ≡ᵇ 6) ∧ (slide trumpet 69 ≡ᵇ 1) ∧ (slide trumpet 72 ≡ᵇ 2) ∧ (slide trumpet 71 ≡ᵇ 3)
            ∧ (slide trombone 45 ≡ᵇ 1) ∧ (slide trombone 40 ≡ᵇ 6) ∧ (slide flute 61 ≡ᵇ 0)
            ∧ (holes trumpet 70 ≡ᵇ 0) ∧ not (vent trumpet 86) ∧ not (half tuba 40) ≡ true
brass-chart = refl

brass-range : inRange trumpet 86 ∧ pitchKept trumpet 86 16 94 ∧ inRange trombone 74 ∧ pitchKept trombone 74 4 94
            ∧ inRange horn 77 ∧ pitchKept horn 77 0 101 ∧ inRange tuba 58 ∧ pitchKept tuba 58 0 82 ≡ true
brass-range = refl

-- Recorders: the fingering chart, one entry for each note from the lowest (Oracle: "wx.chart").
nth : List ℕ → ℕ → ℕ
nth []       i       = 0
nth (x ∷ r) zero    = x
nth (x ∷ r) (suc i) = nth r i

closedChart halvedChart : Kind → List ℕ
closedChart saxophone = []
closedChart clarinet  = []
closedChart oboe       = []
closedChart quena      = []
closedChart siku       = []
closedChart kalyuka    = []
closedChart duduk     = []
closedChart flute     = []
closedChart kaval     = []
closedChart ney       = []
closedChart trumpet   = []
closedChart trombone  = []
closedChart horn      = []
closedChart tuba      = []
closedChart recorder  = 255 ∷ 254 ∷ 254 ∷ 252 ∷ 252 ∷ 251 ∷ 246 ∷ 240 ∷ 236 ∷ 224 ∷ 216 ∷ 192 ∷ 160 ∷ 96 ∷ 32 ∷ 62 ∷ 124 ∷ 122 ∷ 116 ∷ 112 ∷ 104 ∷ 96 ∷ 110 ∷ 108 ∷ 76 ∷ []
closedChart ganassi   = 255 ∷ 254 ∷ 254 ∷ 252 ∷ 252 ∷ 250 ∷ 247 ∷ 240 ∷ 236 ∷ 224 ∷ 216 ∷ 192 ∷ 160 ∷ 96 ∷ 32 ∷ 62 ∷ 124 ∷ 120 ∷ 116 ∷ 112 ∷ 104 ∷ 96 ∷ []
closedChart fistula   = 255 ∷ 254 ∷ 254 ∷ 252 ∷ 252 ∷ 251 ∷ 246 ∷ 240 ∷ 236 ∷ 224 ∷ 216 ∷ 192 ∷ 160 ∷ 96 ∷ 32 ∷ 62 ∷ 124 ∷ 122 ∷ 116 ∷ 112 ∷ 104 ∷ 96 ∷ 110 ∷ 108 ∷ 76 ∷ []
closedChart chindinkalu = []
closedChart fujara      = []
halvedChart saxophone = []
halvedChart clarinet  = []
halvedChart oboe       = []
halvedChart quena      = []
halvedChart siku       = []
halvedChart kalyuka    = []
halvedChart duduk     = []
halvedChart flute     = []
halvedChart kaval     = []
halvedChart ney       = []
halvedChart trumpet   = []
halvedChart trombone  = []
halvedChart horn      = []
halvedChart tuba      = []
halvedChart recorder  = 0 ∷ 1 ∷ 0 ∷ 2 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 2 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 128 ∷ 128 ∷ 128 ∷ 128 ∷ 128 ∷ 128 ∷ 128 ∷ 128 ∷ 128 ∷ []
halvedChart ganassi   = 0 ∷ 1 ∷ 0 ∷ 2 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 128 ∷ 130 ∷ 130 ∷ 128 ∷ 128 ∷ 128 ∷ []
halvedChart fistula   = 0 ∷ 1 ∷ 0 ∷ 2 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 2 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 0 ∷ 128 ∷ 128 ∷ 128 ∷ 128 ∷ 128 ∷ 128 ∷ 128 ∷ 128 ∷ 128 ∷ []
halvedChart chindinkalu = []
halvedChart fujara      = []

closed halved : Kind → ℕ → ℕ
closed k m = nth (closedChart k) (m ∸ lowNote k)
halved k m = nth (halvedChart k) (m ∸ lowNote k)

-- A saxophone's real keywork: the closed tone holes for each step of the register (written B flat to C sharp, then
-- the five palm keys), bit 0 the hole nearest the bell. The second register has the first's fingerings (`step`).
keysChart : Kind → List ℕ
keysChart saxophone = 1048575 ∷ 1048574 ∷ 1048572 ∷ 1048568 ∷ 1048564 ∷ 1048548 ∷ 1048532 ∷ 1048468 ∷ 1048404 ∷ 1048084 ∷ 1047572 ∷ 1047060 ∷ 1045012 ∷ 1040916 ∷ 1038868 ∷ 1016340 ∷ 983572 ∷ 918036 ∷ 786964 ∷ 524820 ∷ 532 ∷ []
keysChart clarinet    = []
keysChart oboe        = []
keysChart quena       = []
keysChart siku        = []
keysChart kalyuka     = []
keysChart duduk       = []
keysChart flute       = []
keysChart kaval       = []
keysChart ney         = []
keysChart trumpet     = []
keysChart trombone    = []
keysChart horn        = []
keysChart tuba        = []
keysChart recorder    = []
keysChart ganassi     = []
keysChart fistula     = []
keysChart chindinkalu = []
keysChart fujara      = []

keyed : Kind → ℕ → ℕ
keyed k m = nth (keysChart k) (step k m)

-- Low B flat (49): all 20 closed. D (53): the two lowest and the fourth open, low C sharp's hole closed. F sharp (57): the
-- fork. C (63): hole 17 open over closed 14 and 15. C sharp (64): only C sharp's, E flat's and G sharp's holes and the
-- palm keys closed. D an octave up (65) is fingered as 53. The top palm key (81) leaves only those three closed.
sax-keys : (keyed saxophone 49 ≡ᵇ 1048575) ∧ (keyed saxophone 53 ≡ᵇ 1048564) ∧ (keyed saxophone 57 ≡ᵇ 1048404)
         ∧ (keyed saxophone 63 ≡ᵇ 1038868) ∧ (keyed saxophone 64 ≡ᵇ 1016340) ∧ (keyed saxophone 65 ≡ᵇ 1048564)
         ∧ (keyed saxophone 77 ≡ᵇ 983572) ∧ (keyed saxophone 81 ≡ᵇ 532) ∧ (keyed clarinet 60 ≡ᵇ 0)
         ∧ (Data.List.Base.length (keysChart saxophone) ≡ᵇ 21) ≡ true
sax-keys = refl

-- Baroque alto: F4 all closed (255); G4 the lowest hole open; B flat a fork; A5 the thumb pinched; every note of the
-- range has an entry. Ganassi alto: G4 all closed, A5 only the second hole closed.
recorder-chart : (closed recorder 65 ≡ᵇ 255) ∧ (halved recorder 65 ≡ᵇ 0) ∧ (closed recorder 66 ≡ᵇ 254) ∧ (halved recorder 66 ≡ᵇ 1)
               ∧ (closed recorder 67 ≡ᵇ 254) ∧ (closed recorder 70 ≡ᵇ 251) ∧ (closed recorder 81 ≡ᵇ 124) ∧ (halved recorder 81 ≡ᵇ 128)
               ∧ (Data.List.Base.length (closedChart recorder) ≡ᵇ 25) ∧ (Data.List.Base.length (halvedChart recorder) ≡ᵇ 25) ∧ (Data.List.Base.length (closedChart ganassi) ≡ᵇ 22) ∧ (Data.List.Base.length (halvedChart ganassi) ≡ᵇ 22)
               ∧ (closed ganassi 67 ≡ᵇ 255) ∧ (closed ganassi 81 ≡ᵇ 32) ∧ (closed flute 60 ≡ᵇ 0)
               ∧ not (vent recorder 80) ∧ vent recorder 81 ∧ not (vent ganassi 82) ∧ vent ganassi 83 ∧ (closed ganassi 82 ≡ᵇ 62) ∧ (holes recorder 70 ≡ᵇ 0) ∧ (slide ganassi 70 ≡ᵇ 0)
               ∧ inRange recorder 89 ∧ pitchKept recorder 89 29 85 ∧ inRange ganassi 88 ∧ pitchKept ganassi 88 31 82 ≡ true
recorder-chart = refl

-- Overtone instruments: which multiple of half the fundamental a note on the horn sounds (0: not such a kind).
overtoneChart : Kind → List ℕ
overtoneChart saxophone   = []
overtoneChart clarinet    = []
overtoneChart oboe         = []
overtoneChart quena        = []
overtoneChart siku         = 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ 1 ∷ []    -- 64 to 88: the stopped pipe's own lowest note
overtoneChart kalyuka      = 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ 2 ∷ []    -- 55 to 79: the open pipe's own lowest note
overtoneChart duduk       = []
overtoneChart flute       = []
overtoneChart kaval       = []
overtoneChart ney         = []
overtoneChart trumpet     = []
overtoneChart trombone    = []
overtoneChart horn        = []
overtoneChart tuba        = []
overtoneChart recorder    = []
overtoneChart ganassi     = []
overtoneChart fistula     = []
overtoneChart chindinkalu = 8 ∷ 8 ∷ 10 ∷ 10 ∷ 10 ∷ 10 ∷ 12 ∷ 12 ∷ 12 ∷ 14 ∷ 14 ∷ 16 ∷ 16 ∷ 16 ∷ 18 ∷ 20 ∷ 20 ∷ 22 ∷ 22 ∷ 24 ∷ []
overtoneChart fujara      = 8 ∷ 8 ∷ 10 ∷ 10 ∷ 10 ∷ 10 ∷ 12 ∷ 12 ∷ 12 ∷ 14 ∷ 14 ∷ 16 ∷ 16 ∷ 16 ∷ 18 ∷ 20 ∷ 20 ∷ 22 ∷ 22 ∷ 24 ∷ []

overtone : Kind → ℕ → ℕ
overtone k m = nth (overtoneChart k) (m ∸ lowNote k)

-- The far end stopped by a finger: the odd multiples.
stopped : Kind → ℕ → Bool
stopped k m = (overtone k m) % 2 ≡ᵇ 1

-- Whether the pipe's length is changed so that the overtone sounds the tempered note (the fujara and the chindinkalu as we play them; the siku, whose every key has a pipe of its own length), or
-- the overtone sounds as the pipe gives it (no kind now).
scaled : Kind → Bool
scaled saxophone   = false
scaled clarinet    = false
scaled oboe         = false
scaled quena        = false
scaled siku         = true
scaled kalyuka      = true
scaled duduk       = false
scaled flute       = false
scaled kaval       = false
scaled ney         = false
scaled trumpet     = false
scaled trombone    = false
scaled horn        = false
scaled tuba        = false
scaled recorder    = false
scaled ganassi     = false
scaled fistula     = false
scaled chindinkalu = true
scaled fujara      = true

-- Fujara: G3 on the 2nd harmonic, G4 on the 4th, A4 on the 5th (lengthened), D6 on the 12th; never stopped.
fujara-chart : (Place.onHorn (place fujara 86 55) ≡ᵇ 67) ∧ (overtone fujara 67 ≡ᵇ 8) ∧ (overtone fujara 69 ≡ᵇ 10) ∧ (overtone fujara 86 ≡ᵇ 24) ∧ not (stopped fujara 69)
             ∧ (Data.List.Base.length (overtoneChart fujara) ≡ᵇ 20) ∧ scaled fujara ∧ scaled chindinkalu ∧ not (scaled flute) ∧ not (vent fujara 86) ∧ inRange fujara 86 ∧ (holes fujara 70 ≡ᵇ 0) ≡ true
fujara-chart = refl

-- G4 is the 4th harmonic of the open pipe, A4 the 9th multiple with the end stopped, G5 the 8th harmonic, D6 the 12th.
chindinkalu-chart : (overtone chindinkalu 67 ≡ᵇ 8) ∧ not (stopped chindinkalu 67) ∧ (overtone chindinkalu 69 ≡ᵇ 10) ∧ not (stopped chindinkalu 69)
                  ∧ (overtone chindinkalu 79 ≡ᵇ 16) ∧ (overtone chindinkalu 86 ≡ᵇ 24) ∧ (Data.List.Base.length (overtoneChart chindinkalu) ≡ᵇ 20)
                  ∧ (overtone flute 70 ≡ᵇ 0) ∧ not (stopped flute 70) ∧ not (vent chindinkalu 86) ∧ inRange chindinkalu 86 ∧ (holes chindinkalu 70 ≡ᵇ 0) ≡ true
chindinkalu-chart = refl

-- A siku: every key from E4 to E6 its own stopped pipe (the 1st multiple, so the harmonic's number is 0 and the breath
-- chooses nothing), no hole, no half hole, no vent; E3 is played an octave lower on the pipe of E4.
siku-notes : inRange siku (topNote siku 0) ∧ pitchKept siku (topNote siku 0) 28 84
           ∧ (overtone siku 64 ≡ᵇ 1) ∧ (overtone siku 88 ≡ᵇ 1) ∧ stopped siku 64 ∧ stopped siku 76 ∧ stopped siku 88 ∧ scaled siku
           ∧ (Data.List.Base.length (overtoneChart siku) ≡ᵇ 25) ∧ (overtone siku 64 / 2 ≡ᵇ 0)
           ∧ (holes siku 64 ≡ᵇ 0) ∧ (holes siku 88 ≡ᵇ 0) ∧ not (half siku 70) ∧ not (vent siku 88) ∧ (lipUp siku 88 ≡ᵇ 0)
           ∧ (Place.onHorn (place siku 88 52) ≡ᵇ 64) ∧ (Place.onHorn (place siku 88 89) ≡ᵇ 77) ∧ not (stopped quena 70) ≡ true
siku-notes = refl

-- A set of kalyukas: every key from G3 to G5 its own open pipe (the 2nd multiple: the open pipe's own note), no hole,
-- no half hole, no vent; G2 is played an octave lower on the pipe of G3, A5 an octave higher on the pipe of A4.
kalyuka-notes : inRange kalyuka (topNote kalyuka 0) ∧ pitchKept kalyuka (topNote kalyuka 0) 19 84
              ∧ (overtone kalyuka 55 ≡ᵇ 2) ∧ (overtone kalyuka 79 ≡ᵇ 2) ∧ not (stopped kalyuka 55) ∧ not (stopped kalyuka 67) ∧ scaled kalyuka
              ∧ (Data.List.Base.length (overtoneChart kalyuka) ≡ᵇ 25) ∧ (overtone kalyuka 67 / 2 ≡ᵇ 1)
              ∧ (holes kalyuka 55 ≡ᵇ 0) ∧ (holes kalyuka 79 ≡ᵇ 0) ∧ not (half kalyuka 60) ∧ not (vent kalyuka 79) ∧ (lipUp kalyuka 79 ≡ᵇ 0)
              ∧ (Place.onHorn (place kalyuka 79 43) ≡ᵇ 55) ∧ (Place.onHorn (place kalyuka 79 81) ≡ᵇ 69) ≡ true
kalyuka-notes = refl

-- Overblowing (owner, 2026-12-06: "does fujara overblow? It must!", "overblow into not octaves"). Ours, to confirm
-- (2026-12-06): on a scaled overtone flute the key sets the pipe's length and the harmonic that speaks over the
-- playing range of the breath (24 to 111 of 127); only blowing very hard moves up the harmonics of that pipe, one
-- at a time (from 112, 119, 124), and very softly moves down (below 24, 14, 7), never below the 1st. (First
-- thresholds, 45 and 90: the owner, playing, "fujara does not tune at all": an ordinary breath was already overblown.) So the steps are the pipe's natural series
-- (from the 4th harmonic: a major third, a fifth, a flat seventh above), not octaves. `blown h b`: the harmonic
-- sounding when harmonic `h` is fingered at breath `b`. The other kinds do not overblow by this rule.
atLeast1 : ℕ → ℕ
atLeast1 zero    = 1
atLeast1 (suc n) = suc n

blown : ℕ → ℕ → ℕ
blown h b = if b <ᵇ 20 then atLeast1 (h ∸ 2) else if b <ᵇ 40 then atLeast1 (h ∸ 1)
            else if b <ᵇ 85 then h else if b <ᵇ 106 then h + 1 else h + 2

blown-ex : (blown 4 60 ≡ᵇ 4) ∧ (blown 4 40 ≡ᵇ 4) ∧ (blown 4 84 ≡ᵇ 4) ∧ (blown 4 85 ≡ᵇ 5) ∧ (blown 4 105 ≡ᵇ 5) ∧ (blown 4 127 ≡ᵇ 6) ∧ (blown 4 30 ≡ᵇ 3) ∧ (blown 2 0 ≡ᵇ 1) ∧ (blown 12 120 ≡ᵇ 14) ≡ true
blown-ex = refl

-- Both harmonics at once (owner, 2026-12-06: "real fujara has this wonderful mode when both harmonics are playing";
-- then, of a first version with a wide band: "I expect double harmonics to show up at a certain blowing pressure, a
-- transient. Now you are always sounding two. Not good"). Ours, to confirm (2026-12-06): two neighbouring harmonics
-- sound together only in passing. While the breath rests within 1 step of a boundary of `blown` (`between`) they
-- are `blown h (b ∸ 2)` and `blown h (b + 2)`; and for a quarter of a second after a harmonic that had sounded for
-- 150 ms gives way to its neighbour, the old and the new one (timing: the player's, not a rule here). An attack,
-- which runs through the boundaries faster than that, has none.
near : ℕ → ℕ → Bool
near t b = (t <ᵇ b + 2) ∧ (b <ᵇ t + 2)

between : ℕ → Bool
between b = near 20 b ∨ near 40 b ∨ near 85 b ∨ near 106 b

between-ex : not (between 83) ∧ between 84 ∧ between 85 ∧ between 86 ∧ not (between 87) ∧ not (between 60) ∧ between 19 ∧ not (between 127) ≡ true
between-ex = refl

-- Third reading of the boundaries (owner, 2026-12-06: "I want a real fujara logic, but with the main harmonic at
-- medium breath. I still should be able to jump to second and third"). Ours, to confirm (2026-12-06): the breath
-- chooses the harmonic over its whole range, in five bands: below 20 two harmonics under the fingered one, 20 to 39
-- one under, 40 to 84 the fingered one (in tune), 85 to 105 one above, from 106 two above. This replaces the
-- numbers in the notes above.

-- Fourth reading (owner, 2026-12-09: "fujara still does not play like the real thing. The real thing is
-- controllable, you can select the dominant harmonic and between them there is beautiful cosmic sound"). Ours, to
-- confirm (2026-12-09): on a horn file that says `free_blow`, `blown` and `between` are not used at all. The breath
-- sets only the speed of the air in the duct, and which harmonic speaks, and what sounds between two of them, is
-- what the pipe and the jet do. The key sets the pipe's length: `free_blow` names the harmonic of the pipe that is
-- the key's note (a fujara: the one a medium breath sounds; a set of kalyukas, owner, 2026-12-09: "imagine you
-- have 2 octaves of kaljukas, the rest is transposed ... on quiet it should be just playable on base frequencies":
-- 1, the pipe's own note: the kind `kalyuka`, 2026-12-10, above). Files without it keep the bands above.
--
-- Fujara's range (owner, 2026-12-06, comparing the two by ear: "the chindinkalu sounds more like a real fujara").
-- Ours, to confirm (2026-12-06): the difference was the low keys, which the fujara played on the 2nd and 3rd
-- harmonics of its pipe and the chindinkalu, having no notes below 67, on the 4th to 7th of a pipe twice as long
-- (the octave scaling of `place`). A real fujara is played from the 4th harmonic up. So the fujara's own notes are
-- now 67 to 86 as well, with the same chart; below 67 the pipe is scaled an octave.

-- Gnus fistula: the baroque chart.
fistula-chart : (closed fistula 65 ≡ᵇ 255) ∧ (closed fistula 67 ≡ᵇ 254) ∧ (closed fistula 81 ≡ᵇ 124) ∧ (halved fistula 81 ≡ᵇ 128)
              ∧ (Data.List.Base.length (closedChart fistula) ≡ᵇ 25) ∧ (Data.List.Base.length (halvedChart fistula) ≡ᵇ 25)
              ∧ not (vent fistula 80) ∧ vent fistula 81 ∧ inRange fistula 89 ∧ (holes fistula 70 ≡ᵇ 0) ≡ true
fistula-chart = refl

-- The other kinds have neither half holes nor a bending lip.
plain-kinds : not (half flute 61) ∧ (lipUp flute 73 ≡ᵇ 0) ∧ not (half saxophone 50) ∧ (lipUp clarinet 82 ≡ᵇ 0) ∧ (lipUp duduk 71 ≡ᵇ 0) ≡ true
plain-kinds = refl

-- Two vents as on a real saxophone (from 65 and from 71): the body vent up to 70, the neck vent from 71; none below 65.
two-vents : ventOf saxophone (65 ∷ 71 ∷ []) 64 ≡ nothing
two-vents = refl

two-vents-body : ventOf saxophone (65 ∷ 71 ∷ []) 70 ≡ just 0
two-vents-body = refl

two-vents-neck : ventOf saxophone (65 ∷ 71 ∷ []) 81 ≡ just 1
two-vents-neck = refl

-- An older file with a vent for every note from 65 to 73: each note its own, the last one for the notes above.
nine-vents : ventOf saxophone (65 ∷ 66 ∷ 67 ∷ 68 ∷ 69 ∷ 70 ∷ 71 ∷ 72 ∷ 73 ∷ []) 68 ≡ just 3
nine-vents = refl

nine-vents-above : ventOf saxophone (65 ∷ 66 ∷ 67 ∷ 68 ∷ 69 ∷ 70 ∷ 71 ∷ 72 ∷ 73 ∷ []) 76 ≡ just 8
nine-vents-above = refl

-- A clarinet's one register vent (from 69): shut in the first register, open through the second.
clarinet-vent : ventOf clarinet (69 ∷ []) 68 ≡ nothing
clarinet-vent = refl

clarinet-vent-open : ventOf clarinet (69 ∷ []) 82 ≡ just 0
clarinet-vent-open = refl
