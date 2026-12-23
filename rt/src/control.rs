//! Control rules. The rules are spec/WxControl.agda and spec/HornFile.agda; tests/spec.rs checks this file against the oracle.

/// Operations of the spec this module implements (vocabulary handshake).
pub const OPS: [&str; 20] = ["wx.string", "wx.bowed", "wx.overtone", "wx.kinds", "wx.place", "wx.holes", "wx.half", "wx.lip", "wx.slide", "wx.chart", "wx.vent", "wx.ventof", "wx.midi", "wx.fingered", "wx.horn", "wx.air", "wx.end", "wx.listen", "wx.pitch", "wx.reed"];

/// The kinds of instrument (spec/WxControl.agda `Kind`). A horn file names its kind; one that names none is a saxophone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Saxophone,
    Clarinet,
    Duduk,
    Flute,
    Kaval,
    Ney,
    Trumpet,
    Trombone,
    Horn,
    Tuba,
    Recorder,
    Ganassi,
    Fistula,
    Chindinkalu,
    Fujara,
    Oboe,
    Quena,
    Siku,
    Kalyuka,
}

/// Every kind, in the order the oracle numbers them ("wx.kinds"), with its name in a horn file.
pub const KINDS: [(Kind, &str); 19] = [(Kind::Saxophone, "saxophone"), (Kind::Clarinet, "clarinet"), (Kind::Duduk, "duduk"), (Kind::Flute, "flute"), (Kind::Kaval, "kaval"), (Kind::Ney, "ney"), (Kind::Trumpet, "trumpet"), (Kind::Trombone, "trombone"), (Kind::Horn, "horn"), (Kind::Tuba, "tuba"), (Kind::Recorder, "recorder"), (Kind::Ganassi, "ganassi"), (Kind::Fistula, "fistula"), (Kind::Chindinkalu, "chindinkalu"), (Kind::Fujara, "fujara"), (Kind::Oboe, "oboe"), (Kind::Quena, "quena"), (Kind::Siku, "siku"), (Kind::Kalyuka, "kalyuka")];

impl Kind {
    /// Lowest note on the horn, all holes closed.
    pub fn low_note(self) -> u8 {
        match self {
            Kind::Saxophone => 49,
            Kind::Clarinet => 50,
            Kind::Oboe => 58,
            Kind::Duduk => 54,
            Kind::Flute => 60,
            Kind::Kaval => 62,
            Kind::Ney => 60,
            Kind::Quena => 67,
            Kind::Siku => 64,
            Kind::Kalyuka => 55,
            Kind::Trumpet => 52,
            Kind::Trombone => 40,
            Kind::Horn => 35,
            Kind::Tuba => 28,
            Kind::Recorder => 65,
            Kind::Ganassi => 67,
            Kind::Fistula => 65,
            Kind::Chindinkalu => 67,
            Kind::Fujara => 67,
        }
    }
    /// Top note of the first register.
    pub fn first_top(self) -> u8 {
        match self {
            Kind::Saxophone => 64,
            Kind::Clarinet => 68,
            Kind::Oboe => 73,
            Kind::Duduk => 71,
            Kind::Flute => 73,
            Kind::Kaval => 73,
            Kind::Ney => 71,
            Kind::Quena => 79,
            Kind::Siku => 88,
            Kind::Kalyuka => 79,
            Kind::Trumpet => 86,
            Kind::Trombone => 74,
            Kind::Horn => 77,
            Kind::Tuba => 58,
            Kind::Recorder => 80,
            Kind::Ganassi => 82,
            Kind::Fistula => 80,
            Kind::Chindinkalu => 86,
            Kind::Fujara => 86,
        }
    }
    /// Semitones the second register sounds above the first with the same fingering: an octave, or a twelfth.
    pub fn register(self) -> u8 {
        match self {
            Kind::Saxophone => 12,
            Kind::Clarinet => 19,
            Kind::Oboe => 12,
            Kind::Duduk | Kind::Flute | Kind::Kaval | Kind::Ney | Kind::Quena | Kind::Siku | Kind::Kalyuka | Kind::Trumpet | Kind::Trombone | Kind::Horn | Kind::Tuba | Kind::Recorder | Kind::Ganassi | Kind::Fistula | Kind::Chindinkalu | Kind::Fujara => 12,
        }
    }
    /// Tone holes of the first register: one per semitone above the lowest note, but a kaval has 11 (its bottom holes
    /// as 3, then 8 finger holes) and a ney 6.
    pub fn tone_holes(self) -> usize {
        match self {
            Kind::Saxophone | Kind::Clarinet | Kind::Oboe | Kind::Duduk | Kind::Flute => (self.first_top() - self.low_note()) as usize,
            Kind::Kaval => 11,
            Kind::Ney => 6,
            Kind::Quena => 7,
            Kind::Siku | Kind::Kalyuka => 0,
            Kind::Trumpet | Kind::Trombone | Kind::Horn | Kind::Tuba | Kind::Chindinkalu | Kind::Fujara => 0,
            Kind::Recorder | Kind::Ganassi | Kind::Fistula => 8,
        }
    }
    /// Blown with a jet of air across a hole or a rim, not with a reed. Not a rule of the spec: it chooses the
    /// player's controls and the words in the window.
    pub fn brass(self) -> bool {
        self.second_partial() > 0
    }
    /// Brass: the second partial of the open tube, sounding (spec `secondPartial`); 0 for the other kinds.
    pub fn second_partial(self) -> u8 {
        match self {
            Kind::Saxophone | Kind::Clarinet | Kind::Oboe | Kind::Duduk | Kind::Flute | Kind::Kaval | Kind::Ney | Kind::Quena | Kind::Siku | Kind::Kalyuka | Kind::Recorder | Kind::Ganassi | Kind::Fistula | Kind::Chindinkalu | Kind::Fujara => 0,
            Kind::Trumpet => 58,
            Kind::Trombone => 46,
            Kind::Horn => 41,
            Kind::Tuba => 34,
        }
    }
    pub fn jet(self) -> bool {
        matches!(self, Kind::Flute | Kind::Kaval | Kind::Ney | Kind::Quena | Kind::Siku | Kind::Kalyuka | Kind::Recorder | Kind::Ganassi | Kind::Fistula | Kind::Chindinkalu | Kind::Fujara)
    }
    /// How many more holes a horn may have above those (a saxophone's palm keys).
    pub fn palm_holes(self) -> usize {
        match self {
            Kind::Saxophone => 5,
            Kind::Clarinet | Kind::Oboe | Kind::Duduk | Kind::Flute | Kind::Kaval | Kind::Ney | Kind::Quena | Kind::Siku | Kind::Kalyuka | Kind::Trumpet | Kind::Trombone | Kind::Horn | Kind::Tuba | Kind::Recorder | Kind::Ganassi | Kind::Fistula | Kind::Chindinkalu | Kind::Fujara => 0,
        }
    }
    /// Its place in `KINDS`, as the oracle numbers kinds.
    pub fn code(self) -> usize {
        match self {
            Kind::Saxophone => 0,
            Kind::Clarinet => 1,
            Kind::Oboe => 15,
            Kind::Duduk => 2,
            Kind::Flute => 3,
            Kind::Kaval => 4,
            Kind::Ney => 5,
            Kind::Trumpet => 6,
            Kind::Trombone => 7,
            Kind::Horn => 8,
            Kind::Tuba => 9,
            Kind::Recorder => 10,
            Kind::Ganassi => 11,
            Kind::Fistula => 12,
            Kind::Chindinkalu => 13,
            Kind::Fujara => 14,
            Kind::Quena => 16,
            Kind::Siku => 17,
            Kind::Kalyuka => 18,
        }
    }
    /// Is this note on the horn a palm-key note (a saxophone's notes above its second register)? Not a rule of the
    /// spec: it only chooses the player's embouchure (Params::lip_palm).
    pub fn palm(self, on_horn: u8) -> bool {
        match self {
            Kind::Saxophone => on_horn > 76,
            Kind::Clarinet | Kind::Oboe | Kind::Duduk | Kind::Flute | Kind::Kaval | Kind::Ney | Kind::Quena | Kind::Siku | Kind::Kalyuka | Kind::Trumpet | Kind::Trombone | Kind::Horn | Kind::Tuba | Kind::Recorder | Kind::Ganassi | Kind::Fistula | Kind::Chindinkalu | Kind::Fujara => false,
        }
    }
}

/// The top note of a horn with this many tone holes (spec/WxControl.agda `topNote`). Saxophone: 76 without palm keys,
/// 81 with five. Clarinet: 82, the top of its second register.
pub fn top_note(kind: Kind, tone_holes: usize) -> u8 {
    match kind {
        Kind::Saxophone => (61 + tone_holes) as u8,
        Kind::Clarinet => 82,
        Kind::Oboe => 82,
        Kind::Duduk => 71,
        Kind::Flute => 85,
        Kind::Kaval => 85,
        Kind::Ney => 83,
        Kind::Quena => 91,
        Kind::Siku => 88,
        Kind::Kalyuka => 79,
        Kind::Trumpet => 86,
        Kind::Trombone => 74,
        Kind::Horn => 77,
        Kind::Tuba => 58,
        Kind::Recorder => 89,
        Kind::Ganassi => 84,
        Kind::Fistula => 89,
        Kind::Chindinkalu => 86,
        Kind::Fujara => 86,
    }
}
pub const MAX_DOWN: i32 = 2;
pub const MAX_UP: i32 = 3;

/// Where a MIDI note is played: the note fingered on the horn, and the horn's size in octaves
/// (the horn is scaled to sound 2^oct times higher).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub on_horn: u8,
    pub oct: i32,
    /// Semitones the horn is made larger still, for a note under its lowest (spec `Place.down`).
    pub down: u8,
    /// Semitones the horn is made smaller, for a note above its top on the kinds that do not fold (spec `Place.up`).
    pub up: u8,
}

/// `top`: the horn's top note (`top_note`).
pub fn place(kind: Kind, note: u8, top: u8) -> Place {
    let low = kind.low_note() as i32;
    let mut n = note as i32;
    // under the lowest note: its fingering, on a horn made larger by the semitones missing (at most 8 times; spec `place`)
    if n < low && kind != Kind::Fujara { return Place { on_horn: low as u8, oct: 0, down: (low - n).min(MAX_UP * 12) as u8, up: 0 } }
    // above the top note, on the kinds whose top note carries it: its fingering, on a horn made smaller by the semitones missing (at most 4 times)
    if n > top as i32 && !folds_above(kind) { return Place { on_horn: top, oct: 0, down: 0, up: (n - top as i32).min(MAX_DOWN * 12) as u8 } }
    let mut oct = 0;
    while n > top as i32 && oct < MAX_DOWN {
        n -= 12;
        oct += 1;
    }
    // the fujara keeps the octaves under its lowest key (spec `foldsUnder`)
    while n < low && oct > -MAX_UP {
        n += 12;
        oct -= 1;
    }
    // past the size limit: keep folding so the fingering is valid (the pitch is then octaves off)
    while n > top as i32 {
        n -= 12;
    }
    while n < low {
        n += 12;
    }
    Place { on_horn: n as u8, oct, down: 0, up: 0 }
}

/// Does a note above the top note come from a lower fingering on a horn octaves smaller (spec `foldsAbove`)? The
/// others keep the top note's fingering on a horn a few semitones smaller.
pub fn folds_above(kind: Kind) -> bool {
    !matches!(kind, Kind::Flute | Kind::Kaval | Kind::Ney | Kind::Quena | Kind::Recorder | Kind::Ganassi | Kind::Clarinet | Kind::Trumpet)
}

/// Open tone holes (counted from the bell) for a note on the horn: in the second register, those of the note one
/// register interval below.
pub fn holes(kind: Kind, on_horn: u8) -> usize {
    let s = step(kind, on_horn);
    match kind {
        Kind::Saxophone | Kind::Clarinet | Kind::Oboe | Kind::Duduk | Kind::Flute => s,
        Kind::Kaval => if s < 2 { 3 } else { (s + 2).min(11) },
        Kind::Ney => [0, 0, 1, 1, 2, 3, 4, 5, 5].get(s).copied().unwrap_or(6),
        Kind::Quena => [0, 0, 1, 1, 2, 3, 3, 4, 4, 5, 5, 6].get(s).copied().unwrap_or(7),
        Kind::Siku | Kind::Kalyuka | Kind::Trumpet | Kind::Trombone | Kind::Horn | Kind::Tuba | Kind::Recorder | Kind::Ganassi | Kind::Fistula | Kind::Chindinkalu | Kind::Fujara => 0,
    }
}

/// Semitones above the lowest note, in the first register (spec `step`).
fn step(kind: Kind, on_horn: u8) -> usize {
    if on_horn > kind.first_top() { on_horn.saturating_sub(kind.low_note() + kind.register()) as usize } else { on_horn.saturating_sub(kind.low_note()) as usize }
}

/// Whether the next hole above the open ones is half open (spec `half`): a kaval's and a ney's notes between the holes.
pub fn half(kind: Kind, on_horn: u8) -> bool {
    let s = step(kind, on_horn);
    match kind {
        Kind::Saxophone | Kind::Clarinet | Kind::Oboe | Kind::Duduk | Kind::Flute => false,
        Kind::Kaval => s == 1,
        Kind::Ney => s == 1 || s == 3 || s == 8,
        Kind::Quena => matches!(s, 1 | 3 | 6 | 8 | 10),
        Kind::Siku | Kind::Kalyuka | Kind::Trumpet | Kind::Trombone | Kind::Horn | Kind::Tuba | Kind::Recorder | Kind::Ganassi | Kind::Fistula | Kind::Chindinkalu | Kind::Fujara => false,
    }
}

/// Semitones the lip bends the note up from its fingering (spec `lipUp`): a kaval's and a ney's notes above all holes open.
pub fn lip_up(kind: Kind, on_horn: u8) -> u8 {
    match kind {
        Kind::Saxophone | Kind::Clarinet | Kind::Oboe | Kind::Duduk | Kind::Flute | Kind::Trumpet | Kind::Trombone | Kind::Horn | Kind::Tuba | Kind::Recorder | Kind::Ganassi | Kind::Fistula | Kind::Chindinkalu | Kind::Fujara => 0,
        Kind::Kaval | Kind::Ney => step(kind, on_horn).saturating_sub(9) as u8,
        Kind::Quena | Kind::Siku | Kind::Kalyuka => 0,
    }
}

/// Brass: semitones the valves or the slide lengthen the tube for a note on the horn, 0 to 6 (spec `slide`): the
/// least that brings the note onto a usable partial. 0 for the other kinds.
pub fn slide(kind: Kind, on_horn: u8) -> u8 {
    let p2 = kind.second_partial() as u32;
    if p2 == 0 { return 0 }
    (0..7u32).find(|p| { let n = on_horn as u32 + p; n >= p2 && [0, 7, 12, 16, 19, 24, 26, 28, 31, 35, 36].contains(&(n - p2)) }).unwrap_or(0) as u8
}

/// Overtone instruments (spec `overtone`): which multiple of half the pipe's fundamental a note on the horn sounds;
/// an odd one needs the far end stopped (`stopped`). 0 for the other kinds.
pub fn overtone(kind: Kind, on_horn: u8) -> u8 {
    const FUJARA: [u8; 20] = [8, 8, 10, 10, 10, 10, 12, 12, 12, 14, 14, 16, 16, 16, 18, 20, 20, 22, 22, 24];
    const CHINDINKALU: [u8; 20] = [8, 8, 10, 10, 10, 10, 12, 12, 12, 14, 14, 16, 16, 16, 18, 20, 20, 22, 22, 24];
    match kind {
        Kind::Chindinkalu => CHINDINKALU.get((on_horn as usize).saturating_sub(kind.low_note() as usize)).copied().unwrap_or(0),
        Kind::Fujara => FUJARA.get((on_horn as usize).saturating_sub(kind.low_note() as usize)).copied().unwrap_or(0),
        Kind::Siku => if (on_horn as usize).saturating_sub(kind.low_note() as usize) < 25 { 1 } else { 0 },       // a stopped pipe for every key: its own lowest note
        Kind::Kalyuka => if (on_horn as usize).saturating_sub(kind.low_note() as usize) < 25 { 2 } else { 0 },    // an open pipe for every key: its own lowest note
        Kind::Saxophone | Kind::Clarinet | Kind::Oboe | Kind::Duduk | Kind::Flute | Kind::Kaval | Kind::Ney | Kind::Quena | Kind::Trumpet | Kind::Trombone | Kind::Horn | Kind::Tuba | Kind::Recorder | Kind::Ganassi | Kind::Fistula => 0,
    }
}

/// Overblowing a scaled overtone flute (spec `blown`): the harmonic sounding when harmonic `h` is fingered at breath `b`
/// (0 to 127): the pipe's next harmonics one at a time when blown harder, the ones below when blown softer.
pub fn blown(h: u32, b: u32) -> u32 {
    match b {
        0..=19 => h.saturating_sub(2).max(1),
        20..=39 => h.saturating_sub(1).max(1),
        40..=84 => h,
        85..=105 => h + 1,
        _ => h + 2,
    }
}

/// Between two harmonics (spec `between`): within 1 breath step of a boundary of `blown` both neighbours sound.
pub fn between(b: u32) -> bool {
    [20u32, 40, 85, 106].iter().any(|t| b + 1 >= *t && b <= *t + 1)
}

/// Whether the pipe's length is changed so that the overtone sounds the tempered note (spec `scaled`).
pub fn scaled(kind: Kind) -> bool {
    matches!(kind, Kind::Fujara | Kind::Chindinkalu | Kind::Siku | Kind::Kalyuka)
}

/// The far end stopped, by a finger or for good as a pan flute's pipes are (spec `stopped`).
pub fn stopped(kind: Kind, on_horn: u8) -> bool {
    overtone(kind, on_horn) % 2 == 1
}

/// Whether a register vent is open for a note on the horn.
pub fn vent(kind: Kind, on_horn: u8) -> bool {
    on_horn > kind.first_top()
}

/// Which vent a note on the horn opens (spec/WxControl.agda `ventOf`): each vent names the first note it serves; the
/// one with the highest first note not above the note, the first in the file if two name the same.
pub fn vent_of(kind: Kind, first_notes: &[u8], on_horn: u8) -> Option<usize> {
    if !vent(kind, on_horn) {
        return None;
    }
    let mut best: Option<(usize, u8)> = None;
    for (i, v) in first_notes.iter().enumerate() {
        if *v <= on_horn && best.map_or(true, |(_, w)| w < *v) {
            best = Some((i, *v));
        }
    }
    best.map(|b| b.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    NoteOn { key: u8, vel: u8 },
    NoteOff { key: u8 },
    Breath(u8),
    Bend(i16),
    Ignored,
}

/// Where the breath comes from (spec `BreathFrom`): a WX5 sends controller 2; other wind controllers send expression
/// (controller 11), volume (controller 7) or channel pressure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreathFrom { Cc2, Cc11, Cc7, Pressure }
impl BreathFrom {
    pub const ALL: [BreathFrom; 4] = [BreathFrom::Cc2, BreathFrom::Cc11, BreathFrom::Cc7, BreathFrom::Pressure];
    /// Is this message (its kind, the status's upper half, and first data byte) the breath? (spec `isBreath`)
    pub fn is_breath(self, kind: u8, d1: u8) -> bool {
        match self {
            BreathFrom::Cc2 => kind == 11 && d1 == 2,
            BreathFrom::Cc11 => kind == 11 && d1 == 11,
            BreathFrom::Cc7 => kind == 11 && d1 == 7,
            BreathFrom::Pressure => kind == 13,
        }
    }
}

/// Decode one MIDI message (channel ignored), the breath read from `from` (spec `decodeFrom`). A channel-pressure
/// message has one data byte: give it as d1 (d2 is not looked at).
pub fn decode_from(from: BreathFrom, status: u8, d1: u8, d2: u8) -> Event {
    let kind = status >> 4;
    match kind {
        9 if d2 == 0 => Event::NoteOff { key: d1 },
        9 => Event::NoteOn { key: d1, vel: d2 },
        8 => Event::NoteOff { key: d1 },
        _ if from.is_breath(kind, d1) => Event::Breath(if kind == 13 { d1 } else { d2 }),
        14 => Event::Bend(((d2 as i32) * 128 + d1 as i32 - 8192) as i16),
        _ => Event::Ignored,
    }
}

/// Decode one 3-byte MIDI message as a WX5 sends it: breath on controller 2 (spec `decode`).
pub fn decode(status: u8, d1: u8, d2: u8) -> Event { decode_from(BreathFrom::Cc2, status, d1, d2) }

/// The fingered note after an event: it follows the last note-on; nothing else moves the keys.
pub fn fingered(state: Option<u8>, ev: Event) -> Option<u8> {
    match ev {
        Event::NoteOn { key, .. } => Some(key),
        Event::NoteOff { .. } | Event::Breath(_) | Event::Bend(_) | Event::Ignored => state,
    }
}

/// Is this horn file accepted (spec/HornFile.agda `valid`)? Positions are cell numbers, 0 at the mouthpiece end.
/// `node_radii` and `cell_radii` are the lengths of the bore's radius tables, both 0 for a cone.
pub fn horn_valid(kind: Kind, cells: usize, node_radii: usize, cell_radii: usize, holes: &[usize], vents: &[usize]) -> bool {
    let in_bore = |p: &usize| 0 < *p && *p < cells;
    let profile_ok = (node_radii == 0 && cell_radii == 0) || (node_radii == cells + 1 && cell_radii == cells);
    cells > 1
        && profile_ok
        && (kind.tone_holes()..=kind.tone_holes() + kind.palm_holes()).contains(&holes.len())
        && holes.iter().all(in_bore)
        && holes.windows(2).all(|w| w[1] < w[0])
        && vents.iter().all(in_bore)
}

/// Air temperature of a horn file that gives none, in tenths of a degree Celsius (spec/HornFile.agda `defaultAir`).
pub const DEFAULT_AIR: i64 = 200;
pub const MAX_AIR: i64 = 450;

/// Is this air temperature (tenths of a degree Celsius) accepted (spec/HornFile.agda `airOk`; the spec counts in
/// naturals, so anything below zero is refused here)?
pub fn air_valid(tenths: i64) -> bool {
    (0..=MAX_AIR).contains(&tenths)
}

/// Bell end correction of a horn file that gives none, in thousandths of the end radius (spec/HornFile.agda `defaultEnd`).
pub const DEFAULT_END: i64 = 610;
pub const MIN_END: i64 = 50;
pub const MAX_END: i64 = 1000;

/// Is this bell end correction (thousandths of the end radius) accepted (spec/HornFile.agda `endOk`)?
pub fn end_valid(thousandths: i64) -> bool {
    (MIN_END..=MAX_END).contains(&thousandths)
}

/// Listening direction of a horn file that gives none, in degrees from the bore's axis (spec/HornFile.agda `defaultListen`).
/// Cells from the tip that the reed spans, when a horn file gives none (spec/HornFile.agda `defaultReedSpan`): a point reed.
pub const DEFAULT_REED_SPAN: usize = 1;

/// Is this reed span accepted on a bore of `cells` cells (spec/HornFile.agda `reedSpanOk`)?
pub fn reed_span_valid(cells: usize, span: usize) -> bool {
    0 < span && span < cells
}

pub const DEFAULT_PITCH: i64 = 0;
pub const MAX_PITCH: i64 = 24;

/// Is a horn sounding this many semitones above (+) or below (-) the alto accepted (spec/HornFile.agda `pitchOk`)?
pub fn pitch_valid(semitones: i64) -> bool {
    semitones.abs() <= MAX_PITCH
}

pub const DEFAULT_LISTEN: i64 = 90;
pub const MAX_LISTEN: i64 = 180;

/// Is this listening direction (whole degrees) accepted (spec/HornFile.agda `listenOk`)?
pub fn listen_valid(degrees: i64) -> bool {
    (0..=MAX_LISTEN).contains(&degrees)
}

/// A saxophone's real keywork (spec `keyed`, Oracle "wx.chart KIND NOTE 1"): the closed tone holes for a note on the horn, as
/// bits counted from the bell (bits 0-14 the 15 tone holes, 15-19 the palm keys). For a horn file with `keys`: "real";
/// 0 for the other kinds.
pub fn keyed(kind: Kind, on_horn: u8) -> u32 {
    const SAX: [u32; 21] = [1048575, 1048574, 1048572, 1048568, 1048564, 1048548, 1048532, 1048468, 1048404, 1048084, 1047572, 1047060, 1045012, 1040916, 1038868, 1016340, 983572, 918036, 786964, 524820, 532];
    match kind {
        Kind::Saxophone => SAX.get(step(kind, on_horn)).copied().unwrap_or(0),
        Kind::Recorder | Kind::Ganassi | Kind::Fistula | Kind::Clarinet | Kind::Oboe | Kind::Duduk | Kind::Flute | Kind::Kaval | Kind::Ney | Kind::Quena | Kind::Siku | Kind::Kalyuka | Kind::Trumpet | Kind::Trombone | Kind::Horn | Kind::Tuba | Kind::Chindinkalu | Kind::Fujara => 0,
    }
}

/// Recorders: the fingering chart (spec `closed`, `halved`): which holes are closed and which half closed for a note on
/// the horn, as bits counted from the foot (bit 0 the lowest hole, bit 7 the thumb hole). None for the other kinds,
/// whose holes open in order (`holes`).
pub fn chart(kind: Kind, on_horn: u8) -> Option<(u8, u8)> {
    const RECORDER: [(u8, u8); 25] = [(255, 0), (254, 1), (254, 0), (252, 2), (252, 0), (251, 0), (246, 0), (240, 0), (236, 2), (224, 0), (216, 0), (192, 0), (160, 0), (96, 0), (32, 0), (62, 0), (124, 128), (122, 128), (116, 128), (112, 128), (104, 128), (96, 128), (110, 128), (108, 128), (76, 128)];
    const GANASSI: [(u8, u8); 22] = [(255, 0), (254, 1), (254, 0), (252, 2), (252, 0), (250, 0), (247, 0), (240, 0), (236, 0), (224, 0), (216, 0), (192, 0), (160, 0), (96, 0), (32, 0), (62, 0), (124, 128), (120, 130), (116, 130), (112, 128), (104, 128), (96, 128)];
    let t: &[(u8, u8)] = match kind {
        Kind::Recorder => &RECORDER,
        Kind::Ganassi => &GANASSI,
        Kind::Fistula => &RECORDER,
        Kind::Saxophone | Kind::Clarinet | Kind::Oboe | Kind::Duduk | Kind::Flute | Kind::Kaval | Kind::Ney | Kind::Quena | Kind::Siku | Kind::Kalyuka | Kind::Trumpet | Kind::Trombone | Kind::Horn | Kind::Tuba | Kind::Chindinkalu | Kind::Fujara => return None,
    };
    Some(t.get(on_horn.saturating_sub(kind.low_note()) as usize).copied().unwrap_or((0, 0)))
}

/// The bowed string instruments (spec/Strings.agda `Bowed`), in the order the oracle numbers them ("wx.bowed").
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Bowed { Violin, Viola, Cello, Bass }

pub const BOWED: [(Bowed, &str); 4] = [(Bowed::Violin, "violin"), (Bowed::Viola, "viola"), (Bowed::Cello, "cello"), (Bowed::Bass, "bass")];

impl Bowed {
    /// The open strings as sounding MIDI notes, lowest first (spec `tuning`).
    pub fn tuning(self) -> [u8; 4] {
        match self {
            Bowed::Violin => [55, 62, 69, 76],
            Bowed::Viola => [48, 55, 62, 69],
            Bowed::Cello => [36, 43, 50, 57],
            Bowed::Bass => [28, 33, 38, 43],
        }
    }
    pub fn code(self) -> usize { BOWED.iter().position(|b| b.0 == self).unwrap() }
}

/// Where a key is played on a bowed instrument (spec `sounding`, `stringFor`, `stop`, `below`, `above`): the note
/// sounding (the key), the string (0: the lowest), the stop in semitones above the open string, and by how many
/// semitones the string is scaled for a key outside the range (negative: longer, the lowest string; positive: shorter,
/// the highest).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StringPlace {
    pub note: u8,
    pub string: usize,
    pub stop: u8,
    pub scale: i32,
}

pub fn string_place(b: Bowed, key: u8) -> StringPlace {
    let t = b.tuning();
    let (low, top, n) = (t[0] as i32, t[3] as i32 + 24, key as i32);
    let string = t.iter().filter(|o| **o as i32 <= n).count().max(1) - 1;
    StringPlace { note: key, string, stop: (n.min(top) - t[string] as i32).max(0) as u8, scale: if n < low { n - low } else { (n - top).max(0) } }
}

/// Is a string file naming these open notes, lowest string first, accepted (spec `stringsOk`)?
pub fn strings_valid(b: Bowed, opens: &[u8]) -> bool { opens == b.tuning() }
