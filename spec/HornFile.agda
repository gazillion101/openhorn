{-# OPTIONS --safe #-}
-- Which horn (model) files the engine accepts: the shape of the air column as counts and positions.
-- Positions are cell numbers along the bore, 0 at the mouthpiece end, `cells` at the bell end.
-- Implemented by rt/src/control.rs (`horn_valid`), called by `Model::load` in rt/src/engine.rs.
--
-- Ours, to confirm (2026-12-03):
--  * A horn has at least 2 cells.
--  * It has exactly one tone hole per semitone of the first register above its lowest note
--    (WxControl: firstTop − lowNote = 15), listed from the bell upward: positions strictly decreasing.
--  * Every tone hole and every octave vent lies inside the bore: 0 < position < cells.
--    Vents may share a position (each vented note names its own vent; only one is open at a time).
--  * The bore is either a cone (no radius table: both lengths 0) or a free profile with a radius at each of the
--    cells + 1 nodes and at each of the cells cell centres.
-- Not decided here: limits on radii, hole sizes, the mouthpiece; the engine takes what the file says.
module HornFile where

open import Data.Bool.Base using (Bool; true; false; _∧_; _∨_)
open import Data.Bool.ListAction using (all)
open import Data.List.Base using (List; []; _∷_; length)
open import Data.Nat.Base using (ℕ; zero; suc; _∸_; _<ᵇ_; _≡ᵇ_)
open import WxControl using (lowNote; firstTop)

toneHoles : ℕ
toneHoles = firstTop ∸ lowNote

inBore : (cells position : ℕ) → Bool
inBore cells p = (0 <ᵇ p) ∧ (p <ᵇ cells)

-- From the bell upward: each hole nearer the mouthpiece than the one before.
descending : List ℕ → Bool
descending []          = true
descending (x ∷ [])    = true
descending (x ∷ y ∷ r) = (y <ᵇ x) ∧ descending (y ∷ r)

profileOk : (cells nodeRadii cellRadii : ℕ) → Bool
profileOk cells rp rh = ((rp ≡ᵇ 0) ∧ (rh ≡ᵇ 0)) ∨ ((rp ≡ᵇ suc cells) ∧ (rh ≡ᵇ cells))

valid : (cells nodeRadii cellRadii : ℕ) (holes vents : List ℕ) → Bool
valid cells rp rh hs vs =
  (1 <ᵇ cells) ∧ profileOk cells rp rh ∧ (length hs ≡ᵇ toneHoles)
  ∧ all (inBore cells) hs ∧ descending hs ∧ all (inBore cells) vs

-- Proved by computation.
open import Relation.Binary.PropositionalEquality using (_≡_; refl)

toneHoles-15 : toneHoles ≡ 15
toneHoles-15 = refl

-- The v14 horn (cone, 233 cells) is accepted.
v14-valid : valid 233 0 0 (201 ∷ 186 ∷ 173 ∷ 160 ∷ 151 ∷ 142 ∷ 130 ∷ 121 ∷ 111 ∷ 102 ∷ 93 ∷ 85 ∷ 77 ∷ 69 ∷ 61 ∷ [])
                  (51 ∷ 46 ∷ 58 ∷ 42 ∷ 46 ∷ 32 ∷ 22 ∷ 21 ∷ 15 ∷ []) ≡ true
v14-valid = refl

-- Two holes at one place, a hole at the bell end, a radius table of the wrong length: rejected.
same-place-rejected : valid 20 0 0 (15 ∷ 14 ∷ 13 ∷ 12 ∷ 11 ∷ 10 ∷ 9 ∷ 8 ∷ 7 ∷ 6 ∷ 5 ∷ 4 ∷ 3 ∷ 2 ∷ 2 ∷ []) [] ≡ false
same-place-rejected = refl

at-bell-rejected : valid 20 0 0 (20 ∷ 14 ∷ 13 ∷ 12 ∷ 11 ∷ 10 ∷ 9 ∷ 8 ∷ 7 ∷ 6 ∷ 5 ∷ 4 ∷ 3 ∷ 2 ∷ 1 ∷ []) [] ≡ false
at-bell-rejected = refl

short-table-rejected : valid 20 20 20 (15 ∷ 14 ∷ 13 ∷ 12 ∷ 11 ∷ 10 ∷ 9 ∷ 8 ∷ 7 ∷ 6 ∷ 5 ∷ 4 ∷ 3 ∷ 2 ∷ 1 ∷ []) [] ≡ false
short-table-rejected = refl
