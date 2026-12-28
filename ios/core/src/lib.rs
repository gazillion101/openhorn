//! OpenHorn behind a C interface, for an app written in another language (the iPhone and iPad app, ../OpenHorn):
//! the instruments and presets of the desktop app (rt/src/bank.rs), played as the plug-in plays them
//! (rt/src/player.rs). The header is ../OpenHorn/openhorn.h.
//!
//! Threads: `oh_app_render` belongs to the audio thread and never waits or allocates. `oh_app_midi`, `oh_app_set` and
//! `oh_app_meter` may come from any other thread. `oh_app_select` makes a voice ready, which takes a moment and
//! allocates: call it away from the audio thread and, in an app, away from the thread that draws.
use openhorn_rt::bank::{self, Bank};
use openhorn_rt::control::BreathFrom;
use openhorn_rt::player::{make, Core, Loaded, PlayedBy, Settings};
use std::cell::UnsafeCell;
use std::ffi::{c_char, CString};
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

fn the_bank() -> &'static Bank {
    static B: OnceLock<Bank> = OnceLock::new();
    B.get_or_init(|| Bank::load().expect("the built-in horns and presets"))
}

/// The instruments by family, each with its voices: {"start":voice,"families":[{"name":…,"instruments":[{"name":…,
/// "id":…,"voices":[{"voice":number,"name":preset}]}]}]}. An instrument of no family is in a last family without a name.
fn catalog() -> serde_json::Value {
    let b = the_bank();
    let instrument = |i: usize| {
        let voices: Vec<serde_json::Value> = b.voices.iter().enumerate().filter(|(_, v)| v.0 == i)
            .map(|(n, v)| serde_json::json!({ "voice": n, "name": v.1.map_or("Plain".to_string(), |p| b.presets[p].name.clone()) })).collect();
        serde_json::json!({ "name": b.horns[i].name, "id": b.horns[i].id, "voices": voices })
    };
    let mut families: Vec<serde_json::Value> = bank::FAMILIES.iter().map(|(name, ids)| {
        let ins: Vec<serde_json::Value> = ids.iter().filter_map(|id| b.horns.iter().position(|h| h.id == *id)).map(instrument).collect();
        serde_json::json!({ "name": name, "instruments": ins })
    }).collect();
    let rest: Vec<serde_json::Value> = (0..b.horns.len()).filter(|i| !bank::FAMILIES.iter().any(|f| f.1.contains(&b.horns[*i].id))).map(instrument).collect();
    if !rest.is_empty() { families.push(serde_json::json!({ "name": "", "instruments": rest })) }
    serde_json::json!({ "start": b.start(), "families": families })
}

/// Voices on their way: one made and waiting to be taken, and the one it replaced, to be dropped off the audio thread.
#[derive(Default)]
struct Slot {
    ready: Option<Loaded>,
    old: Option<Loaded>,
}

/// MIDI on its way to the audio thread: one writer at a time (`send`), one reader (the audio thread), no waiting on
/// the reader's side. A message that finds the queue full is dropped.
struct Queue {
    buf: [AtomicU32; 1024],
    head: AtomicU32,
    tail: AtomicU32,
    send: Mutex<()>,
}

impl Queue {
    fn new() -> Queue { Queue { buf: std::array::from_fn(|_| AtomicU32::new(0)), head: AtomicU32::new(0), tail: AtomicU32::new(0), send: Mutex::new(()) } }
    fn push(&self, v: u32) {
        let _one = self.send.lock().unwrap_or_else(|e| e.into_inner());
        let (h, t) = (self.head.load(Relaxed), self.tail.load(std::sync::atomic::Ordering::Acquire));
        if h.wrapping_sub(t) as usize >= self.buf.len() { return }
        self.buf[h as usize % self.buf.len()].store(v, Relaxed);
        self.head.store(h.wrapping_add(1), std::sync::atomic::Ordering::Release);
    }
    fn pop(&self) -> Option<u32> {
        let (t, h) = (self.tail.load(Relaxed), self.head.load(std::sync::atomic::Ordering::Acquire));
        if t == h { return None }
        let v = self.buf[t as usize % self.buf.len()].load(Relaxed);
        self.tail.store(t.wrapping_add(1), std::sync::atomic::Ordering::Release);
        Some(v)
    }
}

/// The controls (`oh_app_set`), in the header's order.
const N_SET: usize = 12;

fn defaults() -> [f64; N_SET] {
    let s = Settings::default();
    [s.volume_db, s.transpose as f64, s.written as u8 as f64, s.room, 0.0, s.breath_gain, s.lip as u8 as f64, s.bend_range, s.keys_breath, s.keys_vibrato, s.keys_lung, 0.0]
}

pub struct App {
    /// The audio thread's own.
    core: UnsafeCell<Core>,
    slot: Mutex<Slot>,
    queue: Queue,
    set: [AtomicU64; N_SET],
    rate: AtomicU64,
    // for a display: the key (-1: none), breath and lip as heard, the output's peak since last asked
    key: AtomicI32,
    breath: AtomicU32,
    lip: AtomicU32,
    peak: AtomicU32,
    voice: AtomicI32,
    /// The most of its time a block took to make since last asked: 1 is all the time there is before the sound breaks.
    load: AtomicU32,
    /// The time spent making sound (ns) and the frames made since the meter was last asked: their ratio is the usual load.
    busy: AtomicU64,
    made: AtomicU64,
}

// `core` is touched by the audio thread alone (oh_app_render); everything else is atomic or behind a lock
unsafe impl Sync for App {}

impl App {
    pub fn new(rate: f64) -> App {
        let d = defaults();
        App { core: UnsafeCell::new(Core::new()), slot: Mutex::new(Slot::default()), queue: Queue::new(), set: std::array::from_fn(|i| AtomicU64::new(d[i].to_bits())),
              rate: AtomicU64::new(rate.max(8000.0).to_bits()), key: AtomicI32::new(-1), breath: AtomicU32::new(0), lip: AtomicU32::new(0), peak: AtomicU32::new(0), voice: AtomicI32::new(-1), load: AtomicU32::new(0), busy: AtomicU64::new(0), made: AtomicU64::new(0) }
    }

    fn settings(&self) -> Settings {
        let v = |i: usize| f64::from_bits(self.set[i].load(Relaxed));
        let d = Settings::default();
        Settings { volume_db: v(0).clamp(-60.0, 12.0), transpose: v(1).clamp(-36.0, 36.0) as i32, written: v(2) != 0.0, room: v(3).clamp(0.0, 2.0),
                   breath_from: match v(4) as i32 { 1 => BreathFrom::Cc11, 2 => BreathFrom::Cc7, 3 => BreathFrom::Pressure, _ => BreathFrom::Cc2 },
                   breath_gain: v(5).clamp(0.25, 4.0), lip: v(6) != 0.0, bend_range: v(7).clamp(0.0, 12.0), keys_breath: v(8).clamp(10.0, 127.0), keys_vibrato: v(9).clamp(0.0, 2.0),
                   keys_lung: v(10).clamp(2.0, 20.0), played_by: match v(11) as i32 { 1 => PlayedBy::Keys, 2 => PlayedBy::Wind, _ => PlayedBy::Auto }, ..d }
    }

    /// Make a voice ready at the rate last given; the audio thread takes it at its next block.
    pub fn select(&self, which: usize) {
        let b = the_bank();
        if which >= b.voices.len() { return }
        let l = make(b, which, f64::from_bits(self.rate.load(Relaxed)));
        let mut s = self.slot.lock().unwrap_or_else(|e| e.into_inner());
        let before = s.ready.replace(l);
        let old = s.old.take();
        drop(s);
        drop(before);
        drop(old);
    }

    pub fn midi(&self, status: u8, d1: u8, d2: u8) { self.queue.push((status as u32) << 16 | (d1 as u32) << 8 | d2 as u32) }

    pub fn set(&self, what: usize, value: f64) { if what < N_SET && value.is_finite() { self.set[what].store(value.to_bits(), Relaxed) } }

    /// The audio thread: `left` and `right` filled with the next frames.
    pub fn render(&self, left: &mut [f32], right: &mut [f32]) {
        let began = std::time::Instant::now();
        // safety: the one audio thread is the only caller
        let core = unsafe { &mut *self.core.get() };
        if let Ok(mut slot) = self.slot.try_lock() {
            if slot.old.is_none() {
                if let Some(l) = slot.ready.take() {
                    core.rate = 48000.0 / l.voice.rate;
                    self.voice.store(l.which as i32, Relaxed);
                    slot.old = core.take(l);
                }
            }
        }
        let s = self.settings();
        core.settings(&s);
        while let Some(m) = self.queue.pop() { core.midi(&s, (m >> 16) as u8, (m >> 8) as u8, m as u8) }
        let mut peak = 0.0f32;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (x, y) = core.frame(&s);
            (*l, *r) = (x as f32, y as f32);
            peak = peak.max(l.abs()).max(r.abs());
        }
        let (key, breath, lip) = core.heard();
        self.key.store(key.map_or(-1, |k| k as i32), Relaxed);
        self.breath.store((breath as f32).to_bits(), Relaxed);
        self.lip.store((lip as f32).to_bits(), Relaxed);
        if peak > f32::from_bits(self.peak.load(Relaxed)) { self.peak.store(peak.to_bits(), Relaxed) }
        if !left.is_empty() {
            let took = began.elapsed();
            self.busy.fetch_add(took.as_nanos() as u64, Relaxed);
            self.made.fetch_add(left.len() as u64, Relaxed);
            let load = (took.as_secs_f64() * f64::from_bits(self.rate.load(Relaxed)) / left.len() as f64) as f32;
            if load > f32::from_bits(self.load.load(Relaxed)) { self.load.store(load.to_bits(), Relaxed) }
        }
    }

    /// For a display: the voice playing (-1: none yet), the key (-1: none), breath 0..1, lip -1..1, and the output's
    /// peak since the last call, the most of its time a block took since the last call (1: all of it), and the share of
    /// its time the engine took over all the sound made since then (0: none was made). Also lets
    /// go of a voice that was replaced.
    pub fn meter(&self) -> (i32, i32, f32, f32, f32, f32, f32) {
        if let Ok(mut slot) = self.slot.try_lock() {
            let old = slot.old.take();
            drop(slot);
            drop(old);
        }
        let (busy, made) = (self.busy.swap(0, Relaxed), self.made.swap(0, Relaxed));
        let usual = if made == 0 { 0.0 } else { (busy as f64 * 1e-9 * f64::from_bits(self.rate.load(Relaxed)) / made as f64) as f32 };
        (self.voice.load(Relaxed), self.key.load(Relaxed), f32::from_bits(self.breath.load(Relaxed)), f32::from_bits(self.lip.load(Relaxed)), f32::from_bits(self.peak.swap(0, Relaxed)), f32::from_bits(self.load.swap(0, Relaxed)), usual)
    }
}

// ---- the C interface (../OpenHorn/openhorn.h) ----

#[repr(C)]
pub struct OHMeter {
    pub voice: i32,
    pub key: i32,
    pub breath: f32,
    pub lip: f32,
    pub peak: f32,
    pub load: f32,
    pub usual: f32,
}

/// The catalog as JSON text (see `catalog`); lives as long as the program.
#[no_mangle]
pub extern "C" fn oh_catalog() -> *const c_char {
    static C: OnceLock<CString> = OnceLock::new();
    C.get_or_init(|| CString::new(catalog().to_string()).unwrap_or_default()).as_ptr()
}

#[no_mangle]
pub extern "C" fn oh_app_new(sample_rate: f64) -> *mut App { Box::into_raw(Box::new(App::new(sample_rate))) }

/// # Safety
/// `app` from `oh_app_new`, not used afterwards; the audio must have stopped.
#[no_mangle]
pub unsafe extern "C" fn oh_app_free(app: *mut App) { if !app.is_null() { drop(Box::from_raw(app)) } }

/// The sound card's rate, when it changes: the next voice selected is made for it (select the voice again).
/// # Safety
/// `app` from `oh_app_new`.
#[no_mangle]
pub unsafe extern "C" fn oh_app_set_rate(app: *const App, sample_rate: f64) { if let Some(a) = app.as_ref() { a.rate.store(sample_rate.max(8000.0).to_bits(), Relaxed) } }

/// # Safety
/// `app` from `oh_app_new`. Not on the audio thread.
#[no_mangle]
pub unsafe extern "C" fn oh_app_select(app: *const App, voice: u32) { if let Some(a) = app.as_ref() { a.select(voice as usize) } }

/// # Safety
/// `app` from `oh_app_new`.
#[no_mangle]
pub unsafe extern "C" fn oh_app_midi(app: *const App, status: u8, data1: u8, data2: u8) { if let Some(a) = app.as_ref() { a.midi(status, data1, data2) } }

/// # Safety
/// `app` from `oh_app_new`.
#[no_mangle]
pub unsafe extern "C" fn oh_app_set(app: *const App, what: u32, value: f64) { if let Some(a) = app.as_ref() { a.set(what as usize, value) } }

/// # Safety
/// `app` from `oh_app_new`; `left` and `right` each hold `frames` samples and are not the same memory. The audio thread only.
#[no_mangle]
pub unsafe extern "C" fn oh_app_render(app: *const App, left: *mut f32, right: *mut f32, frames: u32) {
    if left.is_null() || right.is_null() { return }
    let (l, r) = (std::slice::from_raw_parts_mut(left, frames as usize), std::slice::from_raw_parts_mut(right, frames as usize));
    match app.as_ref() { Some(a) => a.render(l, r), None => { l.fill(0.0); r.fill(0.0) } }
}

/// # Safety
/// `app` from `oh_app_new`; `out` a meter to fill.
#[no_mangle]
pub unsafe extern "C" fn oh_app_meter(app: *const App, out: *mut OHMeter) {
    if let (Some(a), Some(o)) = (app.as_ref(), out.as_mut()) {
        let (voice, key, breath, lip, peak, load, usual) = a.meter();
        *o = OHMeter { voice, key, breath, lip, peak, load, usual };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(x: &[f32]) -> f64 { (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt() }

    fn play(a: &App, secs: f64, rate: f64) -> Vec<f32> {
        let mut all = Vec::new();
        let (mut l, mut r) = ([0f32; 256], [0f32; 256]);
        for _ in 0..(secs * rate / 256.0) as usize {
            a.render(&mut l, &mut r);
            assert!(l.iter().chain(r.iter()).all(|v| v.is_finite()));
            all.extend_from_slice(&l);
        }
        all
    }

    #[test]
    fn the_catalog_lists_every_voice_once() {
        let c = catalog();
        let mut seen: Vec<u64> = c["families"].as_array().unwrap().iter().flat_map(|f| f["instruments"].as_array().unwrap().iter())
            .flat_map(|i| i["voices"].as_array().unwrap().iter().map(|v| v["voice"].as_u64().unwrap())).collect();
        seen.sort();
        assert_eq!(seen, (0..the_bank().voices.len() as u64).collect::<Vec<_>>());
        assert_eq!(c["start"].as_u64().unwrap() as usize, the_bank().start());
        let text = unsafe { std::ffi::CStr::from_ptr(oh_catalog()) }.to_str().unwrap();
        assert_eq!(serde_json::from_str::<serde_json::Value>(text).unwrap(), c);
    }

    #[test]
    fn a_wind_controller_plays_and_a_voice_can_be_changed_while_it_does() {
        let a = App::new(48000.0);
        assert!(rms(&play(&a, 0.1, 48000.0)) == 0.0, "silent before a voice is there");
        a.select(the_bank().start());
        a.midi(0x90, 60, 100);
        a.midi(0xB0, 2, 90);
        let x = play(&a, 1.0, 48000.0);
        assert!(rms(&x[24000..]) > 1e-3, "a blown note sounds");
        let m = a.meter();
        assert_eq!((m.0, m.1), (the_bank().start() as i32, 60));
        assert!((m.2 - 90.0 / 127.0).abs() < 1e-6 && m.4 > 0.0);
        assert!(m.5 > 0.0 && m.5 < 1.0, "a block is made in less than its own time: {}", m.5);
        assert!(m.6 > 0.0 && m.6 <= m.5, "the usual load is no more than the slowest block's: {} {}", m.6, m.5);
        let again = a.meter();
        assert_eq!((again.5, again.6), (0.0, 0.0), "both loads are since last asked");
        let cello = the_bank().find("Cello · Plain").or_else(|| (0..the_bank().voices.len()).find(|v| the_bank().name(*v).starts_with("Cello"))).expect("a cello");
        a.select(cello);
        let y = play(&a, 1.0, 48000.0);
        assert_eq!(a.meter().0, cello as i32);
        assert!(rms(&y[24000..]) > 1e-3, "the note goes on with the new voice");
        a.midi(0xB0, 2, 0);
        let z = play(&a, 3.0, 48000.0);
        assert!(rms(&z[z.len() - 4800..]) < 0.1 * rms(&y[24000..]), "without breath it falls quiet");
    }

    #[test]
    fn keys_alone_play_too_and_the_volume_turns_it_down() {
        let a = App::new(44100.0);
        a.select(the_bank().start());
        a.midi(0x90, 62, 100);
        let loud = rms(&play(&a, 1.0, 44100.0)[22050..]);
        assert!(loud > 1e-3, "a key without breath sounds");
        a.set(0, -20.0);
        let soft = rms(&play(&a, 1.0, 44100.0)[22050..]);
        assert!(soft < 0.2 * loud && soft > 0.02 * loud, "20 dB down: {soft} against {loud}");
    }
}
