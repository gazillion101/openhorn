{-# OPTIONS --safe #-}
-- Bowed string instruments in the real-time prototype (rt/, Rust): which string plays a note, where it is stopped,
-- how a key outside the range is played, and which string files are accepted. Implemented by rt/src/control.rs (`string_place`, `strings_valid`).
--
-- Owner, 2026-12-22: "let's add strings. Violin, viola, chello, contrabas"; "bowed strings, obviously". The owner
-- agreed the same day to: the fingered note picks the string and the place on it by itself.
--
-- Ours, to confirm (2026-12-22):
--  * Tunings, as sounding MIDI notes, lowest string first: violin 55 62 69 76 (G3 D4 A4 E5); viola 48 55 62 69
--    (C3 G3 D4 A4); cello 36 43 50 57 (C2 G2 D3 A3); double bass 28 33 38 43 (E1 A1 D2 G2, the orchestra tuning;
--    these are the notes it sounds, an octave below the written ones).
--  * A note is played on the highest string whose open note is not above it: the lowest position, and an open
--    string wherever there is one.
--  * Range: from the lowest open string to two octaves above the highest open string.
--
-- Owner, 2026-12-23, on a key outside the range (until then it was played whole octaves higher or lower, as a horn
-- does): "going high in octave intentionally is a bad idea. Just scale."
--
-- Ours, to confirm (2026-12-23), our reading of "just scale":
--  * The note sounding is always the key pressed. A key below the range is played on the lowest string, open, the
--    string scaled longer by the semitones missing (`below`); a key above the range on the highest string at its
--    two-octave stop, the string scaled shorter by the semitones beyond (`above`). The instrument's body is not scaled.
--  * The stop is the number of semitones above the open string (0: the open string).
--  * A string file is accepted when it has exactly the instrument's strings, lowest first, each naming the open
--    note of the tuning above. (A five-string bass, the solo tuning and scordatura are not accepted yet.)
module Strings where

open import Data.Bool.Base using (Bool; true; false; if_then_else_; _∧_; not)
open import Data.List.Base using (List; []; _∷_)
open import Data.Nat.Base using (ℕ; zero; suc; _+_; _∸_; _⊓_; _<ᵇ_; _≡ᵇ_)
open import Relation.Binary.PropositionalEquality using (_≡_; refl)

data Bowed : Set where
  violin viola cello bass : Bowed

allBowed : List Bowed
allBowed = violin ∷ viola ∷ cello ∷ bass ∷ []

-- Open strings, lowest first.
tuning : Bowed → List ℕ
tuning violin = 55 ∷ 62 ∷ 69 ∷ 76 ∷ []
tuning viola  = 48 ∷ 55 ∷ 62 ∷ 69 ∷ []
tuning cello  = 36 ∷ 43 ∷ 50 ∷ 57 ∷ []
tuning bass   = 28 ∷ 33 ∷ 38 ∷ 43 ∷ []

lowest : Bowed → ℕ
lowest violin = 55
lowest viola  = 48
lowest cello  = 36
lowest bass   = 28

highestOpen : Bowed → ℕ
highestOpen violin = 76
highestOpen viola  = 69
highestOpen cello  = 57
highestOpen bass   = 43

top : Bowed → ℕ
top b = highestOpen b + 24

-- The note that sounds for a key: the key itself.
sounding : Bowed → ℕ → ℕ
sounding b n = n

-- By how many semitones the lowest string is scaled longer, the highest shorter, for a key outside the range.
below : Bowed → ℕ → ℕ
below b n = lowest b ∸ n

above : Bowed → ℕ → ℕ
above b n = n ∸ top b

-- How many of the open notes are not above n.
notAbove : List ℕ → ℕ → ℕ
notAbove []       n = 0
notAbove (o ∷ os) n = if n <ᵇ o then notAbove os n else suc (notAbove os n)

nth : List ℕ → ℕ → ℕ
nth []       i       = 0
nth (x ∷ r) zero    = x
nth (x ∷ r) (suc i) = nth r i

-- The string that plays a key (0: the lowest string) and the stop on it in semitones.
stringFor : Bowed → ℕ → ℕ
stringFor b n = notAbove (tuning b) n ∸ 1

stop : Bowed → ℕ → ℕ
stop b n = (n ⊓ top b) ∸ nth (tuning b) (stringFor b n)

-- A string file: the open notes it names, lowest string first.
sameList : List ℕ → List ℕ → Bool
sameList []       []       = true
sameList []       (y ∷ ys) = false
sameList (x ∷ xs) []       = false
sameList (x ∷ xs) (y ∷ ys) = (x ≡ᵇ y) ∧ sameList xs ys

stringsOk : Bowed → List ℕ → Bool
stringsOk b opens = sameList (tuning b) opens

------------------------------------------------------------------------
-- Checks

-- Open strings are played open, on their own string.
opens-open : (stringFor violin 76 ≡ᵇ 3) ∧ (stop violin 76 ≡ᵇ 0) ∧ (stringFor cello 36 ≡ᵇ 0) ∧ (stop cello 36 ≡ᵇ 0)
           ∧ (stringFor bass 33 ≡ᵇ 1) ∧ (stop bass 33 ≡ᵇ 0) ∧ (stringFor viola 62 ≡ᵇ 2) ∧ (stop viola 62 ≡ᵇ 0) ≡ true
opens-open = refl

-- The note under an open string is on the string below it, a fourth or a fifth up that string.
below-open : (stringFor violin 61 ≡ᵇ 0) ∧ (stop violin 61 ≡ᵇ 6) ∧ (stringFor bass 32 ≡ᵇ 0) ∧ (stop bass 32 ≡ᵇ 4) ≡ true
below-open = refl

-- Out of range: the key still sounds; the lowest string open and scaled longer, the highest at two octaves and scaled
-- shorter. In range nothing is scaled.
scaled : (sounding cello 24 ≡ᵇ 24) ∧ (stringFor cello 24 ≡ᵇ 0) ∧ (stop cello 24 ≡ᵇ 0) ∧ (below cello 24 ≡ᵇ 12) ∧ (above cello 24 ≡ᵇ 0)
       ∧ (stringFor cello 81 ≡ᵇ 3) ∧ (stop cello 81 ≡ᵇ 24) ∧ (above cello 81 ≡ᵇ 0) ∧ (below cello 81 ≡ᵇ 0)
       ∧ (stringFor cello 84 ≡ᵇ 3) ∧ (stop cello 84 ≡ᵇ 24) ∧ (above cello 84 ≡ᵇ 3)
       ∧ (below violin 50 ≡ᵇ 5) ∧ (stringFor violin 50 ≡ᵇ 0) ∧ (stop violin 50 ≡ᵇ 0) ∧ (below violin 55 ≡ᵇ 0)
       ∧ (stop violin 127 ≡ᵇ 24) ∧ (above violin 127 ≡ᵇ 27) ∧ (below bass 0 ≡ᵇ 28) ≡ true
scaled = refl

files : stringsOk cello (36 ∷ 43 ∷ 50 ∷ 57 ∷ []) ∧ not (stringsOk cello (36 ∷ 43 ∷ 50 ∷ [])) ∧ not (stringsOk cello (48 ∷ 55 ∷ 62 ∷ 69 ∷ []))
      ∧ not (stringsOk bass (28 ∷ 33 ∷ 38 ∷ 43 ∷ 48 ∷ [])) ≡ true
files = refl
