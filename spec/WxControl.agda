{-# OPTIONS --safe #-}
-- Control rules for the real-time prototype (rt/, Rust): what a MIDI message from the WX5 means,
-- and which tone holes a note opens on the cone alto model (synth/cone/alto.py: 15 holes, concert
-- MIDI 49 = all closed … 64 = all 15 open).
-- Implemented by rt/src/control.rs.
--
-- MIDI (channel ignored): 9n k v (v > 0) note on; 9n k 0 and 8n k v note off; Bn 02 v breath;
-- En l m pitch bend = m·128 + l − 8192 (the WX5 lip sensor); everything else is ignored.
--
-- Ours, to confirm (owner, 2026-12-02):
--  * Registers. First register: notes 49–64, one fingering each (holes = note − 49).
--  * Size. "WX5 covers 7 octaves": a note outside the horn's range is played on the same horn scaled by whole
--    octaves (the model's clock runs 2^oct times faster): `place` gives the note on the horn and oct.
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
module WxControl where

open import Data.Bool.Base using (Bool; true; false; if_then_else_; _∧_)
open import Data.Integer.Base as ℤ using (ℤ; +_)
open import Data.Nat.Base using (ℕ; zero; suc; _+_; _∸_; _*_; _<ᵇ_; _≡ᵇ_; _/_; _%_)

lowNote firstTop : ℕ
lowNote  = 49
firstTop = 64      -- top of the first register

-- The top note of a horn with this many tone holes (15 without palm keys: 76; 20 with all five: 81).
topNote : (toneHoles : ℕ) → ℕ
topNote h = 61 + h

-- Octaves a note must come down (fuel 11 covers 0 … 127), at most 2.
downs : (highNote : ℕ) → ℕ → ℕ → ℕ
downs highNote zero    n = 0
downs highNote (suc k) n = if highNote <ᵇ n then suc (downs highNote k (n ∸ 12)) else 0

-- Octaves a note must go up, at most 3.
ups : ℕ → ℕ → ℕ
ups zero    n = 0
ups (suc k) n = if n <ᵇ lowNote then suc (ups k (n + 12)) else 0

maxDown maxUp : ℕ
maxDown = 2        -- horn at most 4× smaller (oct = +2)
maxUp   = 3        -- horn at most 8× larger  (oct = −3)

record Place : Set where
  constructor place′
  field
    onHorn : ℕ     -- the note fingered on the horn, lowNote … highNote when oct is not at its limit
    oct    : ℤ     -- size: the horn is scaled to sound 2^oct times higher

open import Data.Nat.Base using (_⊓_)

place : (highNote : ℕ) → ℕ → Place
place highNote n =
  let d = downs highNote 11 n ⊓ maxDown
      u = ups 11 n ⊓ maxUp
  in if highNote <ᵇ n then place′ (foldInto (n ∸ d * 12)) (+ d)
     else if n <ᵇ lowNote then place′ (foldInto (n + u * 12)) (ℤ.- (+ u))
     else place′ n (+ 0)
  where
    -- past the size limit: keep folding by octaves so the fingering is still valid
    fd : ℕ → ℕ → ℕ
    fd zero    m = m
    fd (suc k) m = if highNote <ᵇ m then fd k (m ∸ 12) else m
    fu : ℕ → ℕ → ℕ
    fu zero    m = m
    fu (suc k) m = if m <ᵇ lowNote then fu k (m + 12) else m
    foldInto : ℕ → ℕ
    foldInto m = fu 11 (fd 11 m)

-- On the horn: open tone holes (from the bell) and whether a register vent is open.
holes : ℕ → ℕ
holes m = if firstTop <ᵇ m then m ∸ 61 else m ∸ lowNote

vent : ℕ → Bool
vent m = firstTop <ᵇ m

-- Which vent (its place in the file, from 0): the one with the highest first note not above the note.
open import Data.List.Base using (List; []; _∷_)
open import Data.Maybe.Base using (Maybe; just; nothing)
open import Data.Product.Base using (_×_; _,_; proj₁)

ventOf : (firstNotes : List ℕ) → (onHorn : ℕ) → Maybe ℕ
ventOf vs m = if vent m then Data.Maybe.Base.map proj₁ (go 0 nothing vs) else nothing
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

decode : (status d1 d2 : ℕ) → Event
decode s d1 d2 =
  let kind = s / 16 in
  if kind ≡ᵇ 9 then (if d2 ≡ᵇ 0 then noteOff d1 else noteOn d1 d2)
  else if kind ≡ᵇ 8 then noteOff d1
  else if (kind ≡ᵇ 11) ∧ (d1 ≡ᵇ 2) then breath d2
  else if kind ≡ᵇ 14 then bend ((+ (d2 * 128 + d1)) ℤ.- (+ 8192))
  else ignored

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

-- Every MIDI note lands on a note the horn has, without palm keys (top 76) and with all five (top 81).
inRange : (top : ℕ) → Bool
inRange top = and (map (λ n → not (Place.onHorn (place top n) <ᵇ lowNote) ∧ not (top <ᵇ Place.onHorn (place top n))) (upTo 128))

place-in-range : inRange (topNote 15) ∧ inRange (topNote 20) ≡ true
place-in-range = refl

-- A note the horn has is played as itself, at normal size.
place-fixed : and (map (λ k → Place.onHorn (place (topNote 15) (lowNote + k)) ≡ᵇ (lowNote + k)) (upTo 28))
            ∧ and (map (λ k → Place.onHorn (place (topNote 20) (lowNote + k)) ≡ᵇ (lowNote + k)) (upTo 33)) ≡ true
place-fixed = refl

-- Within the size limits the sounding pitch is the key pressed: onHorn + 12·oct = n (for 13 … 97).
place-pitch : and (map (λ k → (let n = 13 + k ; pl = place (topNote 15) n in ℤ._≤ᵇ_ (+ n) ((+ Place.onHorn pl) ℤ.+ (+ 12) ℤ.* Place.oct pl) ∧ ℤ._≤ᵇ_ ((+ Place.onHorn pl) ℤ.+ (+ 12) ℤ.* Place.oct pl) (+ n))) (upTo 85)) ≡ true
place-pitch = refl

-- The top note opens every tone hole the horn has.
top-opens-all : (holes (topNote 15) ≡ᵇ 15) ∧ (holes (topNote 20) ≡ᵇ 20) ≡ true
top-opens-all = refl

-- Two vents as on a real saxophone (from 65 and from 71): the body vent up to 70, the neck vent from 71; none below 65.
two-vents : ventOf (65 ∷ 71 ∷ []) 64 ≡ nothing
two-vents = refl

two-vents-body : ventOf (65 ∷ 71 ∷ []) 70 ≡ just 0
two-vents-body = refl

two-vents-neck : ventOf (65 ∷ 71 ∷ []) 81 ≡ just 1
two-vents-neck = refl

-- An older file with a vent for every note from 65 to 73: each note its own, the last one for the notes above.
nine-vents : ventOf (65 ∷ 66 ∷ 67 ∷ 68 ∷ 69 ∷ 70 ∷ 71 ∷ 72 ∷ 73 ∷ []) 68 ≡ just 3
nine-vents = refl

nine-vents-above : ventOf (65 ∷ 66 ∷ 67 ∷ 68 ∷ 69 ∷ 70 ∷ 71 ∷ 72 ∷ 73 ∷ []) 76 ≡ just 8
nine-vents-above = refl
