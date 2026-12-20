{-# OPTIONS --safe #-}
-- Which horn (model) files the engine accepts: the shape of the air column as counts and positions.
-- Positions are cell numbers along the bore, 0 at the mouthpiece end, `cells` at the bell end.
-- Implemented by rt/src/control.rs (`horn_valid`), called by `Model::load` in rt/src/engine.rs.
--
-- Ours, to confirm (2026-12-03):
--  * A horn has at least 2 cells.
--  * It has one tone hole per semitone of the first register above its lowest note
--    (WxControl: firstTop − lowNote = 15) and, since 2026-12-04 (confirmed by the owner), up to 5 palm-key holes
--    above those (WxControl),
--    all listed from the bell upward: positions strictly decreasing.
--  * Every tone hole and every octave vent lies inside the bore: 0 < position < cells.
--    Vents may share a position (each vented note names its own vent; only one is open at a time).
--  * The bore is either a cone (no radius table: both lengths 0) or a free profile with a radius at each of the
--    cells + 1 nodes and at each of the cells cell centres.
--  * Air temperature (2026-12-03). A horn file may give the temperature of the air in the bore; the engine takes
--    the speed of sound and the air density from it. Written here in tenths of a degree Celsius. Accepted: 0 to
--    45 degrees inclusive. A file that gives none is played at 20 degrees (all horns up to v14 were made so).
--    The file's value is rounded to the nearest tenth before it is judged.
--  * Bell end correction (2026-12-03). The open end of the bore acts as if the tube were longer by a fraction of
--    its end radius. A horn file may give that fraction, written here in thousandths. Accepted: 0.05 to 1 inclusive.
--    A file that gives none uses 0.61, the value for a plain pipe end (all horns up to v14 were made so). A flaring
--    bell needs less; until the bell is modelled as a horn, the value is calibrated on a measured instrument.
--    The file's value is rounded to the nearest thousandth before it is judged.
--  * Pitch of the horn (confirmed by the owner 2026-12-04). The fingerings are those of the alto on every horn (the same
--    15 tone holes, the same two registers), as the written notes are the same on every saxophone. A horn file may
--    say how many whole semitones above or below the alto its notes sound: a soprano 7 above, a tenor 5 below. A file
--    that gives none is an alto (0). Accepted: up to 24 semitones either way. The player's "horn size" then scales
--    this horn only by the difference between the size asked for and the horn's own pitch.
--
-- Confirmed by the owner (2026-12-04):
--  * Reed span. With the mouthpiece's interior as part of the bore, the reed is not a
--    point at the tip: it lies over the first cells of the bore (the facing). A horn file may say over how many cells,
--    counted from the tip, the reed feels the pressure and lets its flow in, evenly. Accepted: at least 1 and fewer
--    than the bore has cells. A file that gives none has a point reed at the tip (1), as every horn up to v18.
--  * Listening direction. The sound heard is what leaves each open hole and the bell,
--    each arriving after its own travel time to a distant listener. A horn file may give the listener's direction
--    as an angle from the bore's axis, in whole degrees: 0 looks back along the tube from beyond the bell, 90 is
--    square to the tube, 180 is from behind the mouthpiece. Accepted: 0 to 180 inclusive. A file that gives none is
--    heard at 90 degrees, where everything arrives at once (all horns up to v16 were made so). The bore is taken as
--    straight for this: the bow and the upturned bell are not followed. The file's value is rounded to the nearest
--    degree before it is judged.
-- Ours, to confirm (2026-12-05):
--  * Fine tuning is an overlay, not part of the horn (owner: "this is not the core, this is the overlay"). A horn file
--    may carry a table of how many cents each note sounds off at each of a few breaths, as measured on that horn. The
--    engine uses it only when the player switches fine tuning on; it is off unless asked for, and the horn's bore,
--    holes and reed are never changed by it. A table whose rows do not match its list of breaths is ignored.
--    Nothing here judges the table's numbers.
--    A preset that has its own reed and player carries its own table, measured on the horn as that preset plays it,
--    and the engine then uses that one (2026-12-20; owner: "we do need some compensation code that brings everything
--    in tune"). Whether the overlay is on from the start is the owner's to decide; it stays off unless asked for.
-- Confirmed by the owner (2026-12-06: "rules are fine"):
--  * Kind of instrument. A horn file may say it is a clarinet (WxControl.Kind); one that says nothing is a saxophone.
--    A clarinet has exactly the 18 tone holes of its first register (WxControl: 50 to 68) and no palm keys; the other
--    rules here are the same for both kinds. Its pitch (below) is counted against the clarinet in B flat, not the alto.
-- Ours, to confirm (2026-12-06):
--  * A duduk (WxControl.Kind) has exactly the 17 tone holes of its range (WxControl: 54 to 71). It needs no vent;
--    vents a file lists are judged as for the other kinds and never opened. Its pitch is counted against the duduk in A.
--  * A flute (WxControl.Kind) has exactly the 13 tone holes of its first register (WxControl: 60 to 73) and no register
--    vent. It has an embouchure hole instead of a reed: it must lie inside the bore, and is judged here as a vent is
--    (the implementation hands its place to `valid` with the vents). Its pitch is counted against the flute in C.
--  * A kaval has exactly 11 tone holes (WxControl: the bottom holes as 3, then 8 finger holes), a ney exactly 6. Both
--    are blown across the rim; the opening left by the lips is in the file as an embouchure hole and judged as the
--    flute's is. Pitch is counted against the kaval in D and the ney in C.
--  * A quena (owner, 2026-12-10; ours, to confirm 2026-12-10) has exactly 7 tone holes (WxControl: 6 finger holes and
--    the thumb hole). It is blown across a notch at the open end; the opening is in the file as an embouchure hole and
--    judged as the flute's is. Pitch is counted against the quena in G.
--  * A siku (owner, 2026-12-10; ours, to confirm 2026-12-10) has no tone holes (WxControl: a pipe for every key) and
--    no vent to open. The file holds one pipe, the one for the lowest note. It is blown across its open top; the
--    opening is in the file as an embouchure hole and judged as the flute's is. The far end is stopped: that is
--    WxControl's `stopped`, not a mark in the file. Pitch is counted against the siku whose lowest pipe is E4.
--  * A set of kalyukas (owner, 2026-12-10; ours, to confirm 2026-12-10) likewise has no tone holes and no vent; the
--    file holds the pipe of the lowest key (G3), open at the far end, blown across its top edge (an embouchure hole,
--    judged as the flute's is). Pitch is counted against the set whose lowest pipe is G3.
--  * The brass (WxControl: trumpet, trombone, horn, tuba) have no tone holes and no vents to open; vents a file
--    lists are judged as for the other kinds. Pitch is counted against the instrument in its own key.
--    The lips of a brass file may name one stretch of notes played with another lip ratio (`band`: from Hz, to Hz,
--    ratio), because the horn in F went dirty on a slurred scale from C sharp 4 to A 4 (owner, 2026-12-09: "a note
--    can be clean and then becomes dirty"). Ours, to confirm (2026-12-09): accepted when from < to, both positive,
--    and the ratio lies between 0.5 and 1.5; judged by the implementation's `Model::valid`, not yet by `valid` here.
--  * Not yet rules here (the loader checks them; ours, to confirm, 2026-12-06): a horn file may carry a buzzing
--    membrane (inside the bore, positive size and stiffness, amount 0 to 1) and an `oversize` (0 to 24 semitones:
--    the tube is drawn that much larger than the horn and played that much faster). The gnus fistula uses both.
--    An overtone flute's file gives the open pipe's fundamental in Hz (10 to 2000), which the player aims by.
--    A file may carry a per-note embouchure table, `note_voicing` (per note on the horn: factors 0.3 to 3 on blowing pressure, reed opening
--    and lip damping; owner, 2026-12-07: "67, 68 don't talk properly, you need to adjust the embouchure"). Ours, to
--    confirm (2026-12-07): that it is a table by note, in the horn's file, loader-checked like the level table.
--    An entry may also move the lip along the reed (`lip`, a factor 0.5 to 1.6 on the lip position) and may give other
--    factors for soft and for loud breath (`soft`, `loud`: pressure, opening, damping, lip), the entry's own being for
--    the middle; between them the factors go over smoothly with the breath (owner, 2026-12-09, on low notes jumping an
--    octave at medium breath and top notes dropping at soft and loud: "do it"). Ours, to confirm (2026-12-09): the
--    breaths the three stand at (soft up to 0.47 of full, middle 0.59 to 0.71, loud from 0.83).
--    A file may carry a level table (decibels per note, at most 64 entries of at most 30 dB): loader-checked too.
--  * A recorder (WxControl: recorder, ganassi, fistula) has exactly 8 tone holes, the thumb hole the last (nearest the head).
--    Its window is in the file as an embouchure hole and judged as the flute's is.
-- Not decided here: limits on radii, hole sizes, the mouthpiece; the engine takes what the file says.
-- Physics, not a rule (rt/src/engine.rs, synth/cone/alto.py): c = 343 m/s * sqrt((273.15 + T) / 293.15),
-- density = 1.2 kg/m^3 * 293.15 / (273.15 + T); the length of a cell does not change with temperature.
module HornFile where

open import Data.Bool.Base using (Bool; true; false; _∧_; _∨_; not)
open import Data.Bool.ListAction using (all)
open import Data.List.Base using (List; []; _∷_; length)
open import Data.Nat.Base using (ℕ; zero; suc; _+_; _∸_; _<ᵇ_; _≡ᵇ_)
open import WxControl using (Kind; saxophone; clarinet; duduk; flute; kaval; ney; trumpet; trombone; horn; tuba; recorder; ganassi; fistula; chindinkalu; fujara; oboe; quena; siku; kalyuka; lowNote; firstTop)

toneHoles palmHoles : Kind → ℕ
toneHoles saxophone = firstTop saxophone ∸ lowNote saxophone     -- one for each step of the first register
toneHoles clarinet  = firstTop clarinet ∸ lowNote clarinet
toneHoles oboe      = firstTop oboe ∸ lowNote oboe
toneHoles quena     = 7                                          -- G major by the holes, and the thumb hole (WxControl)
toneHoles siku      = 0                                          -- a pipe for every key, no holes (WxControl)
toneHoles kalyuka   = 0                                          -- a pipe for every key, no holes (WxControl)
toneHoles duduk     = firstTop duduk ∸ lowNote duduk
toneHoles flute     = firstTop flute ∸ lowNote flute
toneHoles kaval     = 11                                         -- fewer holes than semitones (WxControl)
toneHoles ney       = 6
toneHoles trumpet   = 0
toneHoles trombone  = 0
toneHoles horn      = 0
toneHoles tuba      = 0
toneHoles recorder  = 8
toneHoles ganassi   = 8
toneHoles fistula   = 8
toneHoles chindinkalu = 0
toneHoles fujara      = 0
palmHoles saxophone = 5                  -- at most this many more above them (WxControl: palm keys)
palmHoles clarinet  = 0
palmHoles oboe      = 0
palmHoles quena     = 0
palmHoles siku      = 0
palmHoles kalyuka   = 0
palmHoles duduk     = 0
palmHoles flute     = 0
palmHoles kaval     = 0
palmHoles ney       = 0
palmHoles trumpet   = 0
palmHoles trombone  = 0
palmHoles horn      = 0
palmHoles tuba      = 0
palmHoles recorder  = 0
palmHoles ganassi   = 0
palmHoles fistula   = 0
palmHoles chindinkalu = 0
palmHoles fujara      = 0

inBore : (cells position : ℕ) → Bool
inBore cells p = (0 <ᵇ p) ∧ (p <ᵇ cells)

-- From the bell upward: each hole nearer the mouthpiece than the one before.
descending : List ℕ → Bool
descending []          = true
descending (x ∷ [])    = true
descending (x ∷ y ∷ r) = (y <ᵇ x) ∧ descending (y ∷ r)

profileOk : (cells nodeRadii cellRadii : ℕ) → Bool
profileOk cells rp rh = ((rp ≡ᵇ 0) ∧ (rh ≡ᵇ 0)) ∨ ((rp ≡ᵇ suc cells) ∧ (rh ≡ᵇ cells))

valid : Kind → (cells nodeRadii cellRadii : ℕ) (holes vents : List ℕ) → Bool
valid k cells rp rh hs vs =
  (1 <ᵇ cells) ∧ profileOk cells rp rh ∧ not (length hs <ᵇ toneHoles k) ∧ not (toneHoles k + palmHoles k <ᵇ length hs)
  ∧ all (inBore cells) hs ∧ descending hs ∧ all (inBore cells) vs

-- Air temperature in tenths of a degree Celsius.
defaultAir maxAir : ℕ
defaultAir = 200
maxAir     = 450

airOk : (tenths : ℕ) → Bool
airOk t = not (maxAir <ᵇ t)

-- Bell end correction in thousandths of the end radius.
defaultEnd minEnd maxEnd : ℕ
defaultEnd = 610
minEnd     = 50
maxEnd     = 1000

endOk : (thousandths : ℕ) → Bool
endOk e = not (e <ᵇ minEnd) ∧ not (maxEnd <ᵇ e)

-- Listening direction in whole degrees from the bore's axis.
defaultListen maxListen : ℕ
defaultListen = 90
maxListen     = 180

listenOk : (degrees : ℕ) → Bool
listenOk d = not (maxListen <ᵇ d)

-- Cells from the tip that the reed spans.
defaultReedSpan : ℕ
defaultReedSpan = 1

reedSpanOk : (cells span : ℕ) → Bool
reedSpanOk cells s = (0 <ᵇ s) ∧ (s <ᵇ cells)

-- Pitch of the horn against the alto: how far, in whole semitones, up or down (the direction does not matter here).
defaultPitch maxPitch : ℕ
defaultPitch = 0
maxPitch     = 24

pitchOk : (semitonesEitherWay : ℕ) → Bool
pitchOk p = not (maxPitch <ᵇ p)

-- Proved by computation.
open import Relation.Binary.PropositionalEquality using (_≡_; refl)

toneHoles-15 : toneHoles saxophone ≡ 15
toneHoles-15 = refl

toneHoles-oboe : toneHoles oboe ≡ 15
toneHoles-oboe = refl

toneHoles-clarinet : toneHoles clarinet ≡ 18
toneHoles-clarinet = refl

-- A clarinet with 18 holes is accepted; one with 19 or with 15 is not.
clarinet-valid : valid clarinet 40 0 0 (38 ∷ 36 ∷ 34 ∷ 32 ∷ 30 ∷ 28 ∷ 26 ∷ 24 ∷ 22 ∷ 20 ∷ 18 ∷ 16 ∷ 14 ∷ 12 ∷ 10 ∷ 8 ∷ 6 ∷ 4 ∷ []) (3 ∷ []) ≡ true
clarinet-valid = refl

clarinet-19-rejected : valid clarinet 40 0 0 (38 ∷ 36 ∷ 34 ∷ 32 ∷ 30 ∷ 28 ∷ 26 ∷ 24 ∷ 22 ∷ 20 ∷ 18 ∷ 16 ∷ 14 ∷ 12 ∷ 10 ∷ 8 ∷ 6 ∷ 4 ∷ 2 ∷ []) [] ≡ false
clarinet-19-rejected = refl

clarinet-15-rejected : valid clarinet 20 0 0 (15 ∷ 14 ∷ 13 ∷ 12 ∷ 11 ∷ 10 ∷ 9 ∷ 8 ∷ 7 ∷ 6 ∷ 5 ∷ 4 ∷ 3 ∷ 2 ∷ 1 ∷ []) [] ≡ false
clarinet-15-rejected = refl

-- A duduk with 17 holes and no vent is accepted; one with 18 is not.
duduk-valid : valid duduk 40 0 0 (37 ∷ 35 ∷ 33 ∷ 31 ∷ 29 ∷ 27 ∷ 25 ∷ 23 ∷ 21 ∷ 19 ∷ 17 ∷ 15 ∷ 13 ∷ 11 ∷ 9 ∷ 7 ∷ 5 ∷ []) [] ≡ true
duduk-valid = refl

duduk-18-rejected : valid duduk 40 0 0 (38 ∷ 37 ∷ 35 ∷ 33 ∷ 31 ∷ 29 ∷ 27 ∷ 25 ∷ 23 ∷ 21 ∷ 19 ∷ 17 ∷ 15 ∷ 13 ∷ 11 ∷ 9 ∷ 7 ∷ 5 ∷ []) [] ≡ false
duduk-18-rejected = refl

-- A flute with 13 holes and its embouchure hole at cell 2 is accepted; with the embouchure hole at the cork it is not.
flute-valid : valid flute 40 0 0 (38 ∷ 36 ∷ 33 ∷ 30 ∷ 27 ∷ 24 ∷ 21 ∷ 18 ∷ 15 ∷ 12 ∷ 9 ∷ 6 ∷ 4 ∷ []) (2 ∷ []) ≡ true
flute-valid = refl

flute-at-cork-rejected : valid flute 40 0 0 (38 ∷ 36 ∷ 33 ∷ 30 ∷ 27 ∷ 24 ∷ 21 ∷ 18 ∷ 15 ∷ 12 ∷ 9 ∷ 6 ∷ 4 ∷ []) (0 ∷ []) ≡ false
flute-at-cork-rejected = refl

-- A ney with its 6 holes is accepted, with 7 it is not; a kaval needs its 11.
ney-valid : valid ney 40 0 0 (30 ∷ 27 ∷ 24 ∷ 22 ∷ 20 ∷ 17 ∷ []) (1 ∷ []) ∧ not (valid ney 40 0 0 (30 ∷ 27 ∷ 24 ∷ 22 ∷ 20 ∷ 17 ∷ 15 ∷ []) (1 ∷ []))
          ∧ valid kaval 40 0 0 (38 ∷ 36 ∷ 34 ∷ 30 ∷ 28 ∷ 26 ∷ 24 ∷ 22 ∷ 20 ∷ 18 ∷ 16 ∷ []) (1 ∷ []) ∧ not (valid kaval 40 0 0 (30 ∷ 27 ∷ 24 ∷ 22 ∷ 20 ∷ 17 ∷ []) (1 ∷ [])) ≡ true
ney-valid = refl

-- A quena with its 7 holes is accepted, with 6 it is not.
quena-valid : valid quena 100 0 0 (80 ∷ 72 ∷ 65 ∷ 58 ∷ 52 ∷ 46 ∷ 40 ∷ []) (1 ∷ []) ∧ not (valid quena 100 0 0 (80 ∷ 72 ∷ 65 ∷ 58 ∷ 52 ∷ 46 ∷ []) (1 ∷ [])) ≡ true
quena-valid = refl

-- A siku has no holes: a file with none and the embouchure hole at cell 1 is accepted, with one hole it is not.
siku-valid : valid siku 60 0 0 [] (1 ∷ []) ∧ not (valid siku 60 0 0 (30 ∷ []) (1 ∷ [])) ≡ true
siku-valid = refl

-- A set of kalyukas has no holes either: a file with none is accepted, with one hole it is not.
kalyuka-valid : valid kalyuka 210 0 0 [] (1 ∷ []) ∧ not (valid kalyuka 210 0 0 (100 ∷ []) (1 ∷ [])) ≡ true
kalyuka-valid = refl

-- A trumpet has no holes: a file with none is accepted, with one it is not.
brass-valid : valid trumpet 300 0 0 [] [] ∧ not (valid trumpet 300 0 0 (30 ∷ []) []) ∧ valid tuba 300 301 300 [] [] ≡ true
brass-valid = refl

-- The v14 horn (cone, 233 cells) is accepted.
v14-valid : valid saxophone 233 0 0 (201 ∷ 186 ∷ 173 ∷ 160 ∷ 151 ∷ 142 ∷ 130 ∷ 121 ∷ 111 ∷ 102 ∷ 93 ∷ 85 ∷ 77 ∷ 69 ∷ 61 ∷ [])
                  (51 ∷ 46 ∷ 58 ∷ 42 ∷ 46 ∷ 32 ∷ 22 ∷ 21 ∷ 15 ∷ []) ≡ true
v14-valid = refl

-- Two holes at one place, a hole at the bell end, a radius table of the wrong length: rejected.
same-place-rejected : valid saxophone 20 0 0 (15 ∷ 14 ∷ 13 ∷ 12 ∷ 11 ∷ 10 ∷ 9 ∷ 8 ∷ 7 ∷ 6 ∷ 5 ∷ 4 ∷ 3 ∷ 2 ∷ 2 ∷ []) [] ≡ false
same-place-rejected = refl

at-bell-rejected : valid saxophone 20 0 0 (20 ∷ 14 ∷ 13 ∷ 12 ∷ 11 ∷ 10 ∷ 9 ∷ 8 ∷ 7 ∷ 6 ∷ 5 ∷ 4 ∷ 3 ∷ 2 ∷ 1 ∷ []) [] ≡ false
at-bell-rejected = refl

short-table-rejected : valid saxophone 20 20 20 (15 ∷ 14 ∷ 13 ∷ 12 ∷ 11 ∷ 10 ∷ 9 ∷ 8 ∷ 7 ∷ 6 ∷ 5 ∷ 4 ∷ 3 ∷ 2 ∷ 1 ∷ []) [] ≡ false
short-table-rejected = refl

-- The default is itself accepted; a played horn (27 degrees) is; 45.1 degrees is not.
default-air-ok : airOk defaultAir ≡ true
default-air-ok = refl

played-air-ok : airOk 270 ≡ true
played-air-ok = refl

hot-air-rejected : airOk 451 ≡ false
hot-air-rejected = refl

default-end-ok : endOk defaultEnd ≡ true
default-end-ok = refl

no-end-rejected : endOk 49 ≡ false
no-end-rejected = refl

long-end-rejected : endOk 1001 ≡ false
long-end-rejected = refl

default-listen-ok : listenOk defaultListen ≡ true
default-listen-ok = refl

behind-listen-ok : listenOk 180 ≡ true
behind-listen-ok = refl

past-behind-rejected : listenOk 181 ≡ false
past-behind-rejected = refl

default-pitch-ok : pitchOk defaultPitch ≡ true
default-pitch-ok = refl

two-octaves-ok : pitchOk 24 ≡ true
two-octaves-ok = refl

past-two-octaves-rejected : pitchOk 25 ≡ false
past-two-octaves-rejected = refl

point-reed-ok : reedSpanOk 258 defaultReedSpan ≡ true
point-reed-ok = refl

no-reed-rejected : reedSpanOk 258 0 ≡ false
no-reed-rejected = refl

reed-over-the-whole-bore-rejected : reedSpanOk 258 258 ≡ false
reed-over-the-whole-bore-rejected = refl
