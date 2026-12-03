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
--  * Registers. First register: notes 49–64, one fingering each (holes = note − 49). Second register:
--    65–73, the fingering of the note an octave below plus that note's octave vent.
--  * Size. "WX5 covers 7 octaves": a note outside 49–73 is played on the same horn scaled by whole
--    octaves (the model's clock runs 2^oct times faster): `place` gives the note on the horn and oct.
--    oct is limited to −3 … +2 (compute cost); beyond that the note sounds octaves away from the key.
--  * Fingering follows the last note-on. A note-off does not move the keys; breath alone gates the sound.
module WxControl where

open import Data.Bool.Base using (Bool; true; false; if_then_else_; _∧_)
open import Data.Integer.Base as ℤ using (ℤ; +_)
open import Data.Nat.Base using (ℕ; zero; suc; _+_; _∸_; _*_; _<ᵇ_; _≡ᵇ_; _/_; _%_)

lowNote firstTop highNote : ℕ
lowNote  = 49
firstTop = 64      -- top of the first register
highNote = 73      -- top of the second register

-- Octaves a note must come down (fuel 11 covers 0 … 127), at most 2.
downs : ℕ → ℕ → ℕ
downs zero    n = 0
downs (suc k) n = if highNote <ᵇ n then suc (downs k (n ∸ 12)) else 0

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

place : ℕ → Place
place n =
  let d = downs 11 n ⊓ maxDown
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

-- On the horn: open tone holes (from the bell) and whether the octave vent is open.
holes : ℕ → ℕ
holes m = if firstTop <ᵇ m then m ∸ 61 else m ∸ lowNote

vent : ℕ → Bool
vent m = firstTop <ᵇ m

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
open import Data.Maybe.Base using (Maybe; just; nothing)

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

-- Every MIDI note lands on a note the horn has.
place-in-range : and (map (λ n → not (Place.onHorn (place n) <ᵇ lowNote) ∧ not (highNote <ᵇ Place.onHorn (place n))) (upTo 128)) ≡ true
place-in-range = refl

-- A note the horn has is played as itself, at normal size.
place-fixed : and (map (λ k → Place.onHorn (place (lowNote + k)) ≡ᵇ (lowNote + k)) (upTo 25)) ≡ true
place-fixed = refl

-- Within the size limits the sounding pitch is the key pressed: onHorn + 12·oct = n (for 13 … 97).
place-pitch : and (map (λ k → (let n = 13 + k ; pl = place n in ℤ._≤ᵇ_ (+ n) ((+ Place.onHorn pl) ℤ.+ (+ 12) ℤ.* Place.oct pl) ∧ ℤ._≤ᵇ_ ((+ Place.onHorn pl) ℤ.+ (+ 12) ℤ.* Place.oct pl) (+ n))) (upTo 85)) ≡ true
place-pitch = refl
