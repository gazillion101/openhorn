//! The engine for the browser demo (docs/): a plain C interface, no bindings generator.
//! The page hands over the model and chain as JSON text, forwards raw MIDI bytes (from WebMIDI or from its on-screen
//! keyboard, which speaks the same three messages a wind controller sends), and asks for blocks of stereo samples.
//! MIDI is decoded here by the same rules as the native programs (control.rs, spec/WxControl.agda), not in JavaScript.
use crate::chain::ChainParams;
use crate::control::{decode, fingered, Event};
use crate::engine::Model;
use crate::voice::Voice;

pub struct Demo {
    voice: Voice,
    state: Option<u8>,
    key: Option<u8>,
    breath: f64,
    lip: f64,
    transpose: i32,
    volume: f64,
    bare: bool,
    chain: ChainParams,
    out: Vec<f32>,
}

/// Room for the page to write `n` bytes (JSON text) or read samples; freed with `oh_free`.
#[no_mangle]
pub extern "C" fn oh_alloc(n: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(n.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// # Safety
/// `p`, `n` as given by and to `oh_alloc`.
#[no_mangle]
pub unsafe extern "C" fn oh_free(p: *mut u8, n: usize) {
    drop(Vec::from_raw_parts(p, 0, n.max(1)));
}

/// A new instrument from model JSON and chain JSON (an empty chain text means the built-in default). Null if either
/// does not parse or the instrument is not valid (spec/HornFile.agda, spec/Strings.agda).
/// # Safety
/// The pointers must hold `ml` and `cl` bytes of UTF-8.
#[no_mangle]
pub unsafe extern "C" fn oh_new(m: *const u8, ml: usize, c: *const u8, cl: usize) -> *mut Demo {
    // Model::parse: a horn file, or a string instrument's (which gives only its strings and body), checked as the app checks it
    let model: Model = match std::str::from_utf8(std::slice::from_raw_parts(m, ml)).ok().and_then(|t| Model::parse(t, "instrument").ok()) {
        Some(x) => x,
        None => return std::ptr::null_mut(),
    };
    let chain: ChainParams = if cl == 0 {
        ChainParams::default()
    } else {
        match std::str::from_utf8(std::slice::from_raw_parts(c, cl)).ok().and_then(|t| serde_json::from_str(t).ok()) {
            Some(x) => x,
            None => return std::ptr::null_mut(),
        }
    };
    Box::into_raw(Box::new(Demo { voice: Voice::new(&model, 3.0, 2.0, ChainParams { match_bare: true, ..chain.clone() }), state: None, key: None, breath: 0.0, lip: 0.0, transpose: 0, volume: 1.0, bare: false, chain, out: Vec::new() }))
}

/// Free an instrument made by `oh_new` (the page switches instruments by making a new one).
/// # Safety
/// `d` from `oh_new`, not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn oh_drop(d: *mut Demo) {
    if !d.is_null() {
        drop(Box::from_raw(d));
    }
}

/// One MIDI message (status and two data bytes), from a controller or from the page's own keyboard.
/// # Safety
/// `d` from `oh_new`.
#[no_mangle]
pub unsafe extern "C" fn oh_midi(d: *mut Demo, status: u32, d1: u32, d2: u32) {
    let d = &mut *d;
    let ev = decode(status as u8, d1 as u8, d2 as u8);
    d.state = fingered(d.state, ev);
    match ev {
        Event::Breath(v) => d.breath = v as f64 / 127.0,
        Event::Bend(v) => d.lip = v as f64 / 8192.0,
        Event::NoteOn { .. } => d.key = d.state,
        Event::NoteOff { .. } | Event::Ignored => {}
    }
}

/// Settings: transposition in semitones (written to sounding), horn size in semitones (0 = alto; +7 soprano, -5 tenor),
/// volume, and flags: bit 0 bypasses effects, EQ and room; bit 1 switches the fine-tuning overlay on.
/// # Safety
/// `d` from `oh_new`.
#[no_mangle]
pub unsafe extern "C" fn oh_set(d: *mut Demo, transpose: i32, size: i32, volume: f64, bare: u32) {
    let d = &mut *d;
    d.transpose = transpose;
    d.voice.size = size;
    d.volume = volume;
    d.voice.fine = bare & 2 != 0;          // bit 1: the fine-tuning overlay
    let bare = bare & 1;
    if (bare != 0) != d.bare {
        d.bare = bare != 0;
        let mut c = d.chain.clone();
        c.enabled = !d.bare;
        c.match_bare = true;
        d.voice.chain.set_params(c);
    }
}

/// Render `frames` stereo frames at 48 kHz; returns a pointer to `2 * frames` interleaved f32 samples, valid until the next call.
/// # Safety
/// `d` from `oh_new`.
#[no_mangle]
pub unsafe extern "C" fn oh_render(d: *mut Demo, frames: usize) -> *const f32 {
    let d = &mut *d;
    d.voice.set_note(d.key.map(|k| (k as i32 + d.transpose).clamp(0, 127) as u8));
    d.out.clear();
    for _ in 0..frames {
        let (l, r) = d.voice.sample_stereo(d.breath, d.lip);
        d.out.push((l * d.volume).tanh() as f32);
        d.out.push((r * d.volume).tanh() as f32);
    }
    d.out.as_ptr()
}
