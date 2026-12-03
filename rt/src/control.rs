//! Control rules. The rules are spec/WxControl.agda; tests/spec.rs checks this file against the oracle.

/// Operations of the spec this module implements (vocabulary handshake).
pub const OPS: [&str; 5] = ["wx.place", "wx.holes", "wx.vent", "wx.midi", "wx.fingered"];

pub const LOW_NOTE: u8 = 49;
pub const FIRST_TOP: u8 = 64;
pub const HIGH_NOTE: u8 = 73;
pub const MAX_DOWN: i32 = 2;
pub const MAX_UP: i32 = 3;

/// Where a MIDI note is played: the note fingered on the horn, and the horn's size in octaves
/// (the horn is scaled to sound 2^oct times higher).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub on_horn: u8,
    pub oct: i32,
}

pub fn place(note: u8) -> Place {
    let mut n = note as i32;
    let mut oct = 0;
    while n > HIGH_NOTE as i32 && oct < MAX_DOWN {
        n -= 12;
        oct += 1;
    }
    while n < LOW_NOTE as i32 && oct > -MAX_UP {
        n += 12;
        oct -= 1;
    }
    // past the size limit: keep folding so the fingering is valid (the pitch is then octaves off)
    while n > HIGH_NOTE as i32 {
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

/// Whether the octave vent is open for a note on the horn.
pub fn vent(on_horn: u8) -> bool {
    on_horn > FIRST_TOP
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
