{-# OPTIONS --safe #-}
-- VL70-m native SysEx (model ID 0x57), as the VL70-m manual's MIDI data
-- format section gives it, and as our unit answers (device number 16).
-- Implemented by synth/vl/vl_codec.py; used by synth/vl/vl_io.py.
--
-- Messages (bytes, F0 … F7 included):
--   dump request     F0 43 2n 57 ah am al F7
--   parameter change F0 43 1n 57 ah am al dd F7
--   bulk dump        F0 43 0n 57 bh bl ah am al data… cs F7
-- n is the device number minus one (0–15). bh bl is the data byte count
-- in two 7-bit bytes. cs makes bh + bl + address + data + cs ≡ 0 (mod 128).
--
-- Parameter values are 7-bit. Signed ones (s7) are 7-bit two's complement:
-- 0–63 are themselves, 64–127 are −64…−1.
--
-- Decided (owner, 2026-12-02): strict. A dump reply is accepted only when
-- the device byte, the address, the byte count and the checksum all match
-- (parseDump). Earlier vl_io accepted on address and checksum alone.
module VlSysex where

open import Data.Bool.Base using (Bool; true; false; _∧_; if_then_else_)
open import Data.Integer.Base as ℤ using (ℤ; +_; -[1+_]; ∣_∣)
open import Data.List.Base using (List; []; _∷_; _++_; length; drop; reverse; map; upTo)
open import Data.Bool.ListAction using (and)
open import Data.Nat.ListAction using (sum)
open import Data.Maybe.Base using (Maybe; just; nothing)
open import Data.Nat.Base using (ℕ; zero; suc; _+_; _∸_; _<ᵇ_; _≡ᵇ_; _%_; _/_; _*_)
open import Relation.Binary.PropositionalEquality using (_≡_; refl)

Bytes : Set
Bytes = List ℕ

------------------------------------------------------------------------
-- Checksum

checksum : Bytes → ℕ
checksum body = (128 ∸ (sum body % 128)) % 128

-- The count, as two 7-bit bytes (high, low).
countHi countLo : ℕ → ℕ
countHi n = (n / 128) % 128
countLo n = n % 128

------------------------------------------------------------------------
-- Messages

request : ℕ → ℕ → ℕ → ℕ → Bytes
request dev ah am al = 240 ∷ 67 ∷ (32 + dev) ∷ 87 ∷ ah ∷ am ∷ al ∷ 247 ∷ []

paramChange : ℕ → ℕ → ℕ → ℕ → ℕ → Bytes
paramChange dev ah am al dd = 240 ∷ 67 ∷ (16 + dev) ∷ 87 ∷ ah ∷ am ∷ al ∷ dd ∷ 247 ∷ []

bulkBody : ℕ → ℕ → ℕ → Bytes → Bytes
bulkBody ah am al d = countHi (length d) ∷ countLo (length d) ∷ ah ∷ am ∷ al ∷ d

bulk : ℕ → ℕ → ℕ → ℕ → Bytes → Bytes
bulk dev ah am al d = 240 ∷ 67 ∷ dev ∷ 87 ∷ bulkBody ah am al d ++ checksum (bulkBody ah am al d) ∷ 247 ∷ []

------------------------------------------------------------------------
-- Reading a dump reply: the data, or nothing when it is not the reply to
-- a request for (ah, am, al) from device dev.

last : Bytes → Maybe ℕ
last xs with reverse xs
... | []    = nothing
... | x ∷ _ = just x

dropLast : Bytes → Bytes
dropLast xs = reverse (drop 1 (reverse xs))

parseDump : ℕ → ℕ → ℕ → ℕ → Bytes → Maybe Bytes
parseDump dev ah am al (s ∷ y ∷ d ∷ mdl ∷ bh ∷ bl ∷ a ∷ m ∷ l ∷ rest) with last rest
... | nothing = nothing
... | just e =
  let body = bh ∷ bl ∷ a ∷ m ∷ l ∷ dropLast rest      -- count, address, data, cs
      dat  = dropLast (dropLast rest)
  in if (s ≡ᵇ 240) ∧ (y ≡ᵇ 67) ∧ (mdl ≡ᵇ 87) ∧ (e ≡ᵇ 247)
        ∧ (d ≡ᵇ dev) ∧ (a ≡ᵇ ah) ∧ (m ≡ᵇ am) ∧ (l ≡ᵇ al)
        ∧ ((bh * 128 + bl) ≡ᵇ length dat) ∧ ((sum body % 128) ≡ᵇ 0)
     then just dat else nothing
parseDump _ _ _ _ _ = nothing   -- shorter than a header: not a dump

------------------------------------------------------------------------
-- 7-bit signed values

decS7 : ℕ → ℤ
decS7 b = if b <ᵇ 64 then + b else ℤ._-_ (+ b) (+ 128)

encS7 : ℤ → ℕ
encS7 (+ n)      = n
encS7 -[1+ n ]   = 127 ∸ n

-- Clamp a requested value into [lo, hi] (a parameter's range, after its
-- own min/max).
clamp : ℤ → ℤ → ℤ → ℤ
clamp lo hi v = ℤ._⊔_ lo (ℤ._⊓_ hi v)

------------------------------------------------------------------------
-- Proved by computation over every 7-bit byte.

-- Reading a byte as s7 and writing it back gives the byte.
s7-roundtrip : and (map (λ b → encS7 (decS7 b) ≡ᵇ b) (upTo 128)) ≡ true
s7-roundtrip = refl

-- Every s7 value lands in −64…63.
s7-range : and (map (λ b → (ℤ._≤ᵇ_ (ℤ.- (+ 64)) (decS7 b)) ∧ ℤ._≤ᵇ_ (decS7 b) (+ 63)) (upTo 128)) ≡ true
s7-range = refl
