{-# OPTIONS --safe #-}
-- Wire adapter only: one request line in, one JSON line out.
--   "ops"                       → {"ops":["checksum",...]}
--   KIND in a request is the instrument kind's place in "wx.kinds": 0 saxophone, 1 clarinet, 2 duduk, 3 flute, 4 kaval, 5 ney, 6 trumpet, 7 trombone, 8 horn, 9 tuba, 10 recorder, 11 ganassi, 12 fistula, 13 chindinkalu, 14 fujara, 15 oboe, 16 quena, 17 siku, 18 kalyuka
--   "<op> <int> <int> ..."      → {"v":N} | {"v":true|false} | {"bytes":[...]} | {"data":[...]|null}
--   anything that does not read → {"error":"Bad"}
module Oracle where

open import Data.Bool.Base using (Bool; true; false; if_then_else_)
open import Data.Char.Base using (Char)
open import Data.Integer.Base as ℤ using (ℤ; +_; -[1+_])
open import Data.List.Base as List using (List; []; _∷_; map)
open import Data.List.Membership.Propositional using (_∈_)
open import Data.List.Relation.Unary.Any using (here; there)
open import Data.Maybe.Base using (Maybe; just; nothing)
open import Data.Nat.Base using (ℕ; suc)
open import Data.Nat.Show as NatShow using (readMaybe)
open import Data.String.Base as String using (String; _++_; words; intersperse; toList; fromList)
open import Relation.Binary.PropositionalEquality using (_≡_; refl)

import Data.Integer.Show as IntShow
import Data.Nat.Show as NS

open import VlSysex
open import WxControl
import HornFile
import Strings

------------------------------------------------------------------------
-- Vocabulary

data Op : Set where
  checksumOp requestOp paramOp bulkOp dumpOp s7decOp s7encOp clampOp : Op
  wxPlaceOp wxHolesOp wxVentOp wxMidiOp wxFingeredOp wxHornOp wxAirOp wxEndOp wxListenOp wxPitchOp wxVentOfOp wxReedOp wxKindsOp wxHalfOp wxLipOp wxSlideOp wxChartOp wxOvertoneOp wxStringOp wxBowedOp : Op

opText : Op → String
opText checksumOp = "checksum"
opText requestOp  = "request"
opText paramOp    = "param"
opText bulkOp     = "bulk"
opText dumpOp     = "dump"
opText s7decOp    = "s7dec"
opText s7encOp    = "s7enc"
opText clampOp    = "clamp"
opText wxPlaceOp     = "wx.place"
opText wxHolesOp    = "wx.holes"
opText wxHalfOp     = "wx.half"
opText wxLipOp      = "wx.lip"
opText wxSlideOp    = "wx.slide"
opText wxChartOp    = "wx.chart"
opText wxOvertoneOp = "wx.overtone"
opText wxStringOp   = "wx.string"
opText wxBowedOp    = "wx.bowed"
opText wxVentOp     = "wx.vent"
opText wxMidiOp     = "wx.midi"
opText wxFingeredOp = "wx.fingered"
opText wxHornOp     = "wx.horn"
opText wxAirOp      = "wx.air"
opText wxEndOp      = "wx.end"
opText wxListenOp   = "wx.listen"
opText wxPitchOp    = "wx.pitch"
opText wxVentOfOp   = "wx.ventof"
opText wxReedOp     = "wx.reed"
opText wxKindsOp    = "wx.kinds"

opP : String → Maybe Op
opP "checksum" = just checksumOp
opP "request"  = just requestOp
opP "param"    = just paramOp
opP "bulk"     = just bulkOp
opP "dump"     = just dumpOp
opP "s7dec"    = just s7decOp
opP "s7enc"    = just s7encOp
opP "clamp"    = just clampOp
opP "wx.place"     = just wxPlaceOp
opP "wx.holes"    = just wxHolesOp
opP "wx.half"     = just wxHalfOp
opP "wx.lip"      = just wxLipOp
opP "wx.slide"    = just wxSlideOp
opP "wx.chart"    = just wxChartOp
opP "wx.overtone" = just wxOvertoneOp
opP "wx.string"   = just wxStringOp
opP "wx.bowed"    = just wxBowedOp
opP "wx.vent"     = just wxVentOp
opP "wx.midi"     = just wxMidiOp
opP "wx.fingered" = just wxFingeredOp
opP "wx.horn"     = just wxHornOp
opP "wx.air"      = just wxAirOp
opP "wx.end"      = just wxEndOp
opP "wx.listen"   = just wxListenOp
opP "wx.pitch"    = just wxPitchOp
opP "wx.ventof"   = just wxVentOfOp
opP "wx.reed"     = just wxReedOp
opP "wx.kinds"    = just wxKindsOp
opP _          = nothing

allOps : List Op
allOps = checksumOp ∷ requestOp ∷ paramOp ∷ bulkOp ∷ dumpOp ∷ s7decOp ∷ s7encOp ∷ clampOp
       ∷ wxPlaceOp ∷ wxHolesOp ∷ wxMidiOp ∷ wxFingeredOp ∷ wxVentOp ∷ wxHornOp ∷ wxAirOp ∷ wxEndOp ∷ wxListenOp ∷ wxPitchOp ∷ wxVentOfOp ∷ wxReedOp ∷ wxKindsOp ∷ wxHalfOp ∷ wxLipOp ∷ wxSlideOp ∷ wxChartOp ∷ wxOvertoneOp ∷ wxStringOp ∷ wxBowedOp ∷ []

allOps-complete : ∀ o → o ∈ allOps
allOps-complete checksumOp = here refl
allOps-complete requestOp  = there (here refl)
allOps-complete paramOp    = there (there (here refl))
allOps-complete bulkOp     = there (there (there (here refl)))
allOps-complete dumpOp     = there (there (there (there (here refl))))
allOps-complete s7decOp    = there (there (there (there (there (here refl)))))
allOps-complete s7encOp    = there (there (there (there (there (there (here refl))))))
allOps-complete clampOp    = there (there (there (there (there (there (there (here refl)))))))
allOps-complete wxPlaceOp     = there (there (there (there (there (there (there (there (here refl))))))))
allOps-complete wxHolesOp    = there (there (there (there (there (there (there (there (there (here refl)))))))))
allOps-complete wxMidiOp     = there (there (there (there (there (there (there (there (there (there (here refl))))))))))
allOps-complete wxFingeredOp = there (there (there (there (there (there (there (there (there (there (there (here refl)))))))))))
allOps-complete wxVentOp     = there (there (there (there (there (there (there (there (there (there (there (there (here refl))))))))))))
allOps-complete wxHornOp     = there (there (there (there (there (there (there (there (there (there (there (there (there (here refl)))))))))))))
allOps-complete wxAirOp      = there (there (there (there (there (there (there (there (there (there (there (there (there (there (here refl))))))))))))))
allOps-complete wxEndOp      = there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (here refl)))))))))))))))
allOps-complete wxListenOp   = there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (here refl))))))))))))))))
allOps-complete wxPitchOp    = there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (here refl)))))))))))))))))
allOps-complete wxVentOfOp   = there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (here refl))))))))))))))))))
allOps-complete wxReedOp     = there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (here refl)))))))))))))))))))
allOps-complete wxKindsOp    = there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (here refl))))))))))))))))))))
allOps-complete wxHalfOp     = there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (here refl)))))))))))))))))))))
allOps-complete wxLipOp      = there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (here refl))))))))))))))))))))))
allOps-complete wxSlideOp    = there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (here refl)))))))))))))))))))))))
allOps-complete wxChartOp    = there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (here refl))))))))))))))))))))))))
allOps-complete wxOvertoneOp = there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (here refl)))))))))))))))))))))))))
allOps-complete wxStringOp   = there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (here refl))))))))))))))))))))))))))
allOps-complete wxBowedOp    = there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (there (here refl)))))))))))))))))))))))))))

opP-opText : ∀ o → opP (opText o) ≡ just o
opP-opText checksumOp = refl
opP-opText requestOp  = refl
opP-opText paramOp    = refl
opP-opText bulkOp     = refl
opP-opText dumpOp     = refl
opP-opText s7decOp    = refl
opP-opText s7encOp    = refl
opP-opText clampOp    = refl
opP-opText wxPlaceOp     = refl
opP-opText wxHolesOp    = refl
opP-opText wxVentOp     = refl
opP-opText wxMidiOp     = refl
opP-opText wxFingeredOp = refl
opP-opText wxHornOp     = refl
opP-opText wxAirOp      = refl
opP-opText wxEndOp      = refl
opP-opText wxListenOp   = refl
opP-opText wxPitchOp    = refl
opP-opText wxVentOfOp   = refl
opP-opText wxReedOp     = refl
opP-opText wxKindsOp    = refl
opP-opText wxHalfOp     = refl
opP-opText wxLipOp      = refl
opP-opText wxSlideOp    = refl
opP-opText wxChartOp    = refl
opP-opText wxOvertoneOp = refl
opP-opText wxStringOp   = refl
opP-opText wxBowedOp    = refl

------------------------------------------------------------------------
-- Reading numbers

natP : String → Maybe ℕ
natP = readMaybe 10

intP : String → Maybe ℤ
intP s with toList s
... | '-' ∷ cs with natP (fromList cs)
...   | just 0       = just (+ 0)
...   | just (suc n) = just -[1+ n ]
...   | nothing      = nothing
intP s | _ = Data.Maybe.Base.map +_ (natP s)

natsP : List String → Maybe (List ℕ)
natsP []       = just []
natsP (w ∷ ws) with natP w | natsP ws
... | just n | just ns = just (n ∷ ns)
... | _      | _       = nothing

------------------------------------------------------------------------
-- Printing

showNat : ℕ → String
showNat = NS.show

showInt : ℤ → String
showInt = IntShow.show

jsonList : List ℕ → String
jsonList xs = "[" ++ intersperse "," (map showNat xs) ++ "]"

quoted : String → String
quoted s = "\"" ++ s ++ "\""

bad : String
bad = "{\"error\":\"Bad\"}"

vNat : ℕ → String
vNat n = "{\"v\":" ++ showNat n ++ "}"

vInt : ℤ → String
vInt z = "{\"v\":" ++ showInt z ++ "}"

bytesOut : List ℕ → String
bytesOut bs = "{\"bytes\":" ++ jsonList bs ++ "}"

------------------------------------------------------------------------
-- Instrument kinds on the wire: by name in a horn file, by place in this list in a request

allKinds : List Kind
allKinds = saxophone ∷ clarinet ∷ duduk ∷ flute ∷ kaval ∷ ney ∷ trumpet ∷ trombone ∷ horn ∷ tuba ∷ recorder ∷ ganassi ∷ fistula ∷ chindinkalu ∷ fujara ∷ oboe ∷ quena ∷ siku ∷ kalyuka ∷ []

kindText : Kind → String
kindText saxophone = "saxophone"
kindText clarinet  = "clarinet"
kindText duduk     = "duduk"
kindText flute     = "flute"
kindText kaval     = "kaval"
kindText ney       = "ney"
kindText trumpet   = "trumpet"
kindText trombone  = "trombone"
kindText horn      = "horn"
kindText tuba      = "tuba"
kindText recorder  = "recorder"
kindText ganassi   = "ganassi"
kindText fistula   = "fistula"
kindText chindinkalu = "chindinkalu"
kindText fujara      = "fujara"
kindText oboe        = "oboe"
kindText quena       = "quena"
kindText siku        = "siku"
kindText kalyuka     = "kalyuka"

bowedText : Strings.Bowed → String
bowedText Strings.violin = "violin"
bowedText Strings.viola  = "viola"
bowedText Strings.cello  = "cello"
bowedText Strings.bass   = "bass"

bowedP : ℕ → Maybe Strings.Bowed
bowedP 0 = just Strings.violin
bowedP 1 = just Strings.viola
bowedP 2 = just Strings.cello
bowedP 3 = just Strings.bass
bowedP _ = nothing

kindP : ℕ → Maybe Kind
kindP 0 = just saxophone
kindP 1 = just clarinet
kindP 2 = just duduk
kindP 3 = just flute
kindP 4 = just kaval
kindP 5 = just ney
kindP 6 = just trumpet
kindP 7 = just trombone
kindP 8 = just horn
kindP 9 = just tuba
kindP 10 = just recorder
kindP 11 = just ganassi
kindP 12 = just fistula
kindP 13 = just chindinkalu
kindP 14 = just fujara
kindP 15 = just oboe
kindP 16 = just quena
kindP 17 = just siku
kindP 18 = just kalyuka
kindP _ = nothing

------------------------------------------------------------------------
-- Evaluate

eventOut : Event → String
eventOut (noteOn k v) = "{\"ev\":\"on\",\"key\":" ++ showNat k ++ ",\"vel\":" ++ showNat v ++ "}"
eventOut (noteOff k)  = "{\"ev\":\"off\",\"key\":" ++ showNat k ++ "}"
eventOut (breath v)   = "{\"ev\":\"breath\",\"v\":" ++ showNat v ++ "}"
eventOut (bend v)     = "{\"ev\":\"bend\",\"v\":" ++ showInt v ++ "}"
eventOut ignored      = "{\"ev\":\"ignored\"}"

-- wx.fingered: fold a message sequence (s d1 d2 triples) into the fingered note: {"v":N} or {"v":null}
fingeredAll : Maybe ℕ → List ℕ → Maybe (Maybe ℕ)
fingeredAll st [] = just st
fingeredAll st (s ∷ a ∷ b ∷ rest) = fingeredAll (fingered st (decode s a b)) rest
fingeredAll _ _ = nothing

-- The breath's source by number (wx.midi's optional fourth argument).
fromP : ℕ → Maybe BreathFrom
fromP 0 = just cc2
fromP 1 = just cc11
fromP 2 = just cc7
fromP 3 = just pressure
fromP _ = nothing

midiFrom : Maybe BreathFrom → ℕ → ℕ → ℕ → String
midiFrom (just f) s a b = eventOut (decodeFrom f s a b)
midiFrom nothing  _ _ _ = bad

run : Op → List String → String
run checksumOp ws with natsP ws
... | just bs = vNat (checksum bs)
... | nothing = bad
run requestOp ws with natsP ws
... | just (d ∷ ah ∷ am ∷ al ∷ []) = bytesOut (request d ah am al)
... | _ = bad
run paramOp ws with natsP ws
... | just (d ∷ ah ∷ am ∷ al ∷ dd ∷ []) = bytesOut (paramChange d ah am al dd)
... | _ = bad
run bulkOp ws with natsP ws
... | just (d ∷ ah ∷ am ∷ al ∷ dat) = bytesOut (bulk d ah am al dat)
... | _ = bad
run dumpOp ws with natsP ws
... | just (d ∷ ah ∷ am ∷ al ∷ msg) with parseDump d ah am al msg
...   | just dat = "{\"data\":" ++ jsonList dat ++ "}"
...   | nothing  = "{\"data\":null}"
run dumpOp ws | _ = bad
run s7decOp (w ∷ []) with natP w
... | just b = vInt (decS7 b)
... | nothing = bad
run s7decOp _ = bad
run s7encOp (w ∷ []) with intP w
... | just z = vNat (encS7 z)
... | nothing = bad
run s7encOp _ = bad
run clampOp (a ∷ b ∷ c ∷ []) with intP a | intP b | intP c
... | just lo | just hi | just v = vInt (clamp lo hi v)
... | _ | _ | _ = bad
run clampOp _ = bad
-- wx.place KIND NOTE HOLES : where a MIDI note is played on a horn of this kind with HOLES tone holes
run wxPlaceOp ws with natsP ws
... | just (k ∷ n ∷ h ∷ []) with kindP k
...   | just kind = "{\"note\":" ++ showNat (Place.onHorn (place kind (topNote kind h) n)) ++ ",\"oct\":" ++ showInt (Place.oct (place kind (topNote kind h) n)) ++ ",\"down\":" ++ showNat (Place.down (place kind (topNote kind h) n)) ++ ",\"up\":" ++ showNat (Place.up (place kind (topNote kind h) n)) ++ "}"
...   | nothing   = bad
run wxPlaceOp ws | _ = bad
-- wx.vent KIND NOTE
run wxVentOp ws with natsP ws
... | just (k ∷ n ∷ []) with kindP k
...   | just kind = if vent kind n then "{\"v\":true}" else "{\"v\":false}"
...   | nothing   = bad
run wxVentOp ws | _ = bad
-- wx.half KIND NOTE
run wxHalfOp ws with natsP ws
... | just (k ∷ n ∷ []) with kindP k
...   | just kind = if half kind n then "{\"v\":true}" else "{\"v\":false}"
...   | nothing   = bad
run wxHalfOp ws | _ = bad
-- wx.chart KIND NOTE: {"closed":bits,"half":bits}, bit 0 the lowest hole
run wxChartOp ws with natsP ws
... | just (k ∷ n ∷ []) with kindP k
...   | just kind = "{\"closed\":" ++ NS.show (closed kind n) ++ ",\"half\":" ++ NS.show (halved kind n) ++ "}"
...   | nothing   = bad
-- wx.chart KIND NOTE 1: real keywork (a horn file with `keys`: "real"): {"closed":bits}
run wxChartOp ws | just (k ∷ n ∷ 1 ∷ []) with kindP k
...   | just kind = "{\"closed\":" ++ NS.show (keyed kind n) ++ "}"
...   | nothing   = bad
run wxChartOp ws | _ = bad
-- wx.overtone HARMONIC BREATH 0: {"blown":the harmonic sounding at that breath,"between":whether two sound}
-- wx.overtone KIND NOTE: {"k":multiple of half the fundamental,"stopped":bool,"scaled":bool}
run wxOvertoneOp ws with natsP ws
... | just (k ∷ n ∷ []) with kindP k
...   | just kind = "{\"k\":" ++ NS.show (overtone kind n) ++ ",\"stopped\":" ++ (if stopped kind n then "true" else "false") ++ ",\"scaled\":" ++ (if scaled kind then "true" else "false") ++ "}"
...   | nothing   = bad
run wxOvertoneOp ws | just (h ∷ b ∷ zero ∷ []) = "{\"blown\":" ++ NS.show (blown h b) ++ ",\"between\":" ++ (if between b then "true" else "false") ++ "}"
run wxOvertoneOp ws | _ = bad
-- wx.slide KIND NOTE
run wxSlideOp ws with natsP ws
... | just (k ∷ n ∷ []) with kindP k
...   | just kind = vNat (slide kind n)
...   | nothing   = bad
run wxSlideOp ws | _ = bad
-- wx.lip KIND NOTE
run wxLipOp ws with natsP ws
... | just (k ∷ n ∷ []) with kindP k
...   | just kind = vNat (lipUp kind n)
...   | nothing   = bad
run wxLipOp ws | _ = bad
-- wx.holes KIND NOTE
run wxHolesOp ws with natsP ws
... | just (k ∷ n ∷ []) with kindP k
...   | just kind = vNat (holes kind n)
...   | nothing   = bad
run wxHolesOp ws | _ = bad
-- wx.ventof KIND NOTE v1 v2 … : which vent (its place in the file) a note on the horn opens, given each vent's first note
run wxVentOfOp ws with natsP ws
... | just (k ∷ n ∷ vs) with kindP k
...   | nothing   = bad
...   | just kind with ventOf kind vs n
...     | just i  = vNat i
...     | nothing = "{\"v\":null}"
run wxVentOfOp ws | _ = bad
run wxMidiOp ws with natsP ws
... | just (s ∷ a ∷ b ∷ []) = eventOut (decode s a b)
... | just (s ∷ a ∷ b ∷ f ∷ []) = midiFrom (fromP f) s a b
... | _ = bad
run wxFingeredOp ws with natsP ws
... | nothing = bad
... | just ns with fingeredAll nothing ns
...   | just (just n) = vNat n
...   | just nothing  = "{\"v\":null}"
...   | nothing       = bad

-- wx.horn KIND CELLS NODE-RADII CELL-RADII HOLES h1 … hHOLES v1 … : is this horn file accepted?
run wxHornOp ws with natsP ws
... | just (k ∷ cells ∷ rp ∷ rh ∷ nh ∷ rest) with kindP k
...   | just kind = if HornFile.valid kind cells rp rh (List.take nh rest) (List.drop nh rest) then "{\"v\":true}" else "{\"v\":false}"
...   | nothing   = bad
run wxHornOp ws | _ = bad

-- wx.air            → the temperature (tenths of a degree C) of a horn file that gives none
-- wx.air TENTHS     → is this air temperature accepted? (a negative one does not read as a number here: the
--                     implementation refuses it before asking)
run wxAirOp [] = vNat HornFile.defaultAir
run wxAirOp (w ∷ []) with natP w
... | just t = if HornFile.airOk t then "{\"v\":true}" else "{\"v\":false}"
... | nothing = bad
run wxAirOp _ = bad

-- wx.end                → the bell end correction (thousandths of the end radius) of a horn file that gives none
-- wx.end THOUSANDTHS    → is this end correction accepted?
run wxEndOp [] = vNat HornFile.defaultEnd
run wxEndOp (w ∷ []) with natP w
... | just e = if HornFile.endOk e then "{\"v\":true}" else "{\"v\":false}"
... | nothing = bad
run wxEndOp _ = bad

-- wx.listen            → the listening direction (degrees from the bore's axis) of a horn file that gives none
-- wx.listen DEGREES    → is this listening direction accepted?
run wxListenOp [] = vNat HornFile.defaultListen
run wxListenOp (w ∷ []) with natP w
... | just d = if HornFile.listenOk d then "{\"v\":true}" else "{\"v\":false}"
... | nothing = bad
run wxListenOp _ = bad
-- wx.pitch             → the pitch against the alto (semitones) of a horn file that gives none
-- wx.pitch SEMITONES   → is a horn this many semitones above or below the alto accepted?
run wxPitchOp [] = vNat HornFile.defaultPitch
run wxPitchOp (w ∷ []) with natP w
... | just d = if HornFile.pitchOk d then "{\"v\":true}" else "{\"v\":false}"
... | nothing = bad
run wxPitchOp _ = bad
-- wx.reed              → the reed span (cells from the tip) of a horn file that gives none
-- wx.reed CELLS SPAN   → is this reed span accepted on a bore of CELLS cells?
run wxReedOp [] = vNat HornFile.defaultReedSpan
run wxReedOp ws with natsP ws
... | just (c ∷ sp ∷ []) = if HornFile.reedSpanOk c sp then "{\"v\":true}" else "{\"v\":false}"
... | _ = bad

-- wx.kinds → the instrument kinds by name, in the order a request numbers them
run wxKindsOp [] = "{\"kinds\":[" ++ intersperse "," (map (λ k → quoted (kindText k)) allKinds) ++ "]}"
run wxKindsOp _  = bad

-- wx.bowed                 → the bowed string instruments by name, in the order a request numbers them
-- wx.bowed BOWED o1 o2 …   → is a string file naming these open notes (lowest string first) accepted?
-- wx.string BOWED NOTE     → {"note":the note sounding,"string":which string (0 the lowest),"stop":semitones above the open string,"below","above":semitones the string is scaled longer, shorter}
run wxBowedOp [] = "{\"bowed\":[" ++ intersperse "," (map (λ b → quoted (bowedText b)) Strings.allBowed) ++ "]}"
run wxBowedOp ws with natsP ws
... | just (b ∷ opens) with bowedP b
...   | just bw = if Strings.stringsOk bw opens then "{\"v\":true}" else "{\"v\":false}"
...   | nothing = bad
run wxBowedOp ws | _ = bad
run wxStringOp ws with natsP ws
... | just (b ∷ n ∷ []) with bowedP b
...   | just bw = "{\"note\":" ++ showNat (Strings.sounding bw n) ++ ",\"string\":" ++ showNat (Strings.stringFor bw n) ++ ",\"stop\":" ++ showNat (Strings.stop bw n) ++ ",\"below\":" ++ showNat (Strings.below bw n) ++ ",\"above\":" ++ showNat (Strings.above bw n) ++ "}"
...   | nothing = bad
run wxStringOp ws | _ = bad

evaluate : String → String
evaluate line with words line
... | "ops" ∷ [] = "{\"ops\":[" ++ intersperse "," (map (λ o → quoted (opText o)) allOps) ++ "]}"
... | w ∷ ws with opP w
...   | just o  = run o ws
...   | nothing = bad
evaluate line | [] = bad
