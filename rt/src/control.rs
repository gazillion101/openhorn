//! Control rules. The rules are spec/WxControl.agda and spec/HornFile.agda; tests/spec.rs checks this file against the oracle.

/// Operations of the spec this module implements (vocabulary handshake).
pub const OPS: [&str; 12] = ["wx.place", "wx.holes", "wx.vent", "wx.ventof", "wx.midi", "wx.fingered", "wx.horn", "wx.air", "wx.end", "wx.listen", "wx.pitch", "wx.reed"];

pub const LOW_NOTE: u8 = 49;
pub const FIRST_TOP: u8 = 64;
/// Tone holes of the first register, and how many palm-key holes a horn may have above them.
pub const TONE_HOLES: usize = 15;
pub const PALM_HOLES: usize = 5;

/// The top note of a horn with this many tone holes (spec/WxControl.agda `topNote`): 76 without palm keys, 81 with five.
pub fn top_note(tone_holes: usize) -> u8 {
    (61 + tone_holes) as u8
}
pub const MAX_DOWN: i32 = 2;
pub const MAX_UP: i32 = 3;

/// Where a MIDI note is played: the note fingered on the horn, and the horn's size in octaves
/// (the horn is scaled to sound 2^oct times higher).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub on_horn: u8,
    pub oct: i32,
}

/// `top`: the horn's top note (`top_note`).
pub fn place(note: u8, top: u8) -> Place {
    let mut n = note as i32;
    let mut oct = 0;
    while n > top as i32 && oct < MAX_DOWN {
        n -= 12;
        oct += 1;
    }
    while n < LOW_NOTE as i32 && oct > -MAX_UP {
        n += 12;
        oct -= 1;
    }
    // past the size limit: keep folding so the fingering is valid (the pitch is then octaves off)
    while n > top as i32 {
        n -= 12;
    }
    while n < LOW_NOTE as i32 {
        n += 12;
    }
    Place { on_horn: n as u8, oct }
}

/// Open tone holes (counted from the bell) for a note on the horn.
pub fn holes(on_horn: u8) -> usize {
    if on_horn > FIRST_TOP { (on_horn - 61) as usize } else { on_horn.saturating_sub(LOW_NOTE) as usize }
}

/// Whether a register vent is open for a note on the horn.
pub fn vent(on_horn: u8) -> bool {
    on_horn > FIRST_TOP
}

/// Which vent a note on the horn opens (spec/WxControl.agda `ventOf`): each vent names the first note it serves; the
/// one with the highest first note not above the note, the first in the file if two name the same.
pub fn vent_of(first_notes: &[u8], on_horn: u8) -> Option<usize> {
    if !vent(on_horn) {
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

/// Decode one 3-byte MIDI message (channel ignored).
pub fn decode(status: u8, d1: u8, d2: u8) -> Event {
    match status >> 4 {
        9 if d2 == 0 => Event::NoteOff { key: d1 },
        9 => Event::NoteOn { key: d1, vel: d2 },
        8 => Event::NoteOff { key: d1 },
        11 if d1 == 2 => Event::Breath(d2),
        14 => Event::Bend(((d2 as i32) * 128 + d1 as i32 - 8192) as i16),
        _ => Event::Ignored,
    }
}

/// The fingered note after an event: it follows the last note-on; nothing else moves the keys.
pub fn fingered(state: Option<u8>, ev: Event) -> Option<u8> {
    match ev {
        Event::NoteOn { key, .. } => Some(key),
        Event::NoteOff { .. } | Event::Breath(_) | Event::Bend(_) | Event::Ignored => state,
    }
}

/// Is this horn file accepted (spec/HornFile.agda `valid`)? Positions are cell numbers, 0 at the mouthpiece end.
/// `node_radii` and `cell_radii` are the lengths of the bore's radius tables, both 0 for a cone.
pub fn horn_valid(cells: usize, node_radii: usize, cell_radii: usize, holes: &[usize], vents: &[usize]) -> bool {
    let in_bore = |p: &usize| 0 < *p && *p < cells;
    let profile_ok = (node_radii == 0 && cell_radii == 0) || (node_radii == cells + 1 && cell_radii == cells);
    cells > 1
        && profile_ok
        && (TONE_HOLES..=TONE_HOLES + PALM_HOLES).contains(&holes.len())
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
