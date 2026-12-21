//! OpenHorn as an instrument plug-in. The same voice the app plays (openhorn_rt::voice, the horns and presets of
//! openhorn_rt::bank), driven by the host's MIDI: notes, breath, pitch bend as the lip. No window of its own yet: the
//! host shows the controls.
//!
//! Ours, to confirm (2026-12-21):
//! - Notes sound at concert pitch (key 60 is middle C) unless "Wind controller transposition" is on, which gives the
//!   app's (a tenor preset sounds a ninth below the key, as a tenor's written note does).
//! - The embouchure controls are factors on top of each note's own embouchure (Voice::set_auto), not in its place.
//! - A host running at another rate than 48 kHz: the pitch is right, the effects' tuning shifts by the ratio (Voice::rate).
use nih_plug::prelude::*;
use openhorn_rt::bank::{Bank, KeyPlayer, Setup};
use openhorn_rt::chain::ChainParams;
use openhorn_rt::control::{decode_from, fingered, BreathFrom, Event};
use openhorn_rt::voice::Voice;
use std::num::NonZeroU32;
use nih_plug::params::persist::PersistentField;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// The app's volume at 0 dB: up to it the finished sound is only turned down; above, it is pushed into the limiter.
const VOLUME_0DB: f64 = 3.0;

fn bank() -> &'static Bank {
    static B: OnceLock<Bank> = OnceLock::new();
    B.get_or_init(|| Bank::load().expect("the built-in horns and presets"))
}

#[derive(Enum, PartialEq, Clone, Copy)]
enum Breath {
    #[name = "Breath controller (CC 2)"]
    Cc2,
    #[name = "Expression (CC 11)"]
    Cc11,
    #[name = "Volume (CC 7)"]
    Cc7,
    #[name = "Aftertouch (channel pressure)"]
    Pressure,
}

/// The voice's name beside its number in a saved project, so that a project keeps its voice when presets are added and
/// the numbers move. What is saved follows from the number alone (and from a name read that named another voice): `idx`
/// mirrors the parameter; while the parameter still holds the number a project was saved with (`from`), the voice of
/// the saved name (`to`) plays.
struct VoiceField {
    idx: AtomicI32,
    /// A name read from a project and not yet looked up (done when the host starts the plug-in: `initialize`).
    loaded: Mutex<Option<String>>,
    from: AtomicI32,
    to: AtomicI32,
}

impl VoiceField {
    fn effective(&self, idx: i32) -> usize {
        let v = if self.from.load(Ordering::Relaxed) == idx { self.to.load(Ordering::Relaxed) } else { idx };
        (v.max(0) as usize).min(bank().voices.len() - 1)
    }
    /// The parameter moved: a number other than the saved one is meant as it is.
    fn moved(&self, idx: i32) {
        self.idx.store(idx, Ordering::Relaxed);
        if self.from.load(Ordering::Relaxed) != idx { self.from.store(-1, Ordering::Relaxed) }
    }
    /// Look up a name read from a project, now that the parameter holds the number saved with it.
    fn resolve(&self, idx: i32) {
        self.idx.store(idx, Ordering::Relaxed);
        if let Some(name) = self.loaded.lock().unwrap().take() {
            match bank().find(&name) {
                Some(v) if v as i32 != idx => { self.to.store(v as i32, Ordering::Relaxed); self.from.store(idx, Ordering::Relaxed) }
                _ => self.from.store(-1, Ordering::Relaxed),
            }
        }
    }
}

struct VoiceName(Arc<VoiceField>);

impl<'a> PersistentField<'a, String> for VoiceName {
    fn set(&self, name: String) { *self.0.loaded.lock().unwrap() = Some(name) }
    fn map<F, R>(&self, f: F) -> R where F: Fn(&String) -> R {
        let name = match &*self.0.loaded.lock().unwrap() { Some(n) => n.clone(), None => bank().name(self.0.effective(self.0.idx.load(Ordering::Relaxed))) };
        f(&name)
    }
}

#[derive(Params)]
struct HornParams {
    #[persist = "voice-name"]
    voice_name: VoiceName,
    #[id = "voice"]
    voice: IntParam,
    #[id = "volume"]
    volume: FloatParam,
    #[id = "written"]
    written: BoolParam,
    #[id = "transpose"]
    transpose: IntParam,
    #[id = "fine"]
    fine: BoolParam,
    #[id = "effects"]
    effects: BoolParam,
    #[id = "room"]
    room: FloatParam,
    #[id = "breath_from"]
    breath_from: EnumParam<Breath>,
    #[id = "breath_gain"]
    breath_gain: FloatParam,
    #[id = "lip"]
    lip: BoolParam,
    #[id = "bend_range"]
    bend_range: FloatParam,
    #[id = "emb_pressure"]
    emb_pressure: FloatParam,
    #[id = "emb_opening"]
    emb_opening: FloatParam,
    #[id = "emb_damping"]
    emb_damping: FloatParam,
    #[id = "emb_lip"]
    emb_lip: FloatParam,
    #[id = "keys_breath"]
    keys_breath: FloatParam,
    #[id = "keys_vibrato"]
    keys_vibrato: FloatParam,
    #[id = "keys_lung"]
    keys_lung: FloatParam,
}

/// A factor around 1, with 1 in the middle of the control's travel.
fn factor(name: &str, min: f32, max: f32) -> FloatParam {
    FloatParam::new(name, 1.0, FloatRange::Skewed { min, max, factor: 0.5f32.ln() / ((1.0 - min) / (max - min)).ln() })
        .with_value_to_string(Arc::new(|v| format!("{:.0} %", v * 100.0)))
        .with_string_to_value(Arc::new(percent))
}

fn percent(s: &str) -> Option<f32> { s.trim().trim_end_matches('%').trim().parse::<f32>().ok().map(|v| v / 100.0) }

impl Default for HornParams {
    fn default() -> Self {
        let n = bank().voices.len() as i32;
        let field = Arc::new(VoiceField { idx: AtomicI32::new(bank().start() as i32), loaded: Mutex::new(None), from: AtomicI32::new(-1), to: AtomicI32::new(0) });
        let moved = field.clone();
        HornParams {
            voice_name: VoiceName(field),
            voice: IntParam::new("Voice", bank().start() as i32, IntRange::Linear { min: 0, max: n - 1 })
                .with_value_to_string(Arc::new(|v| bank().name(v.max(0) as usize)))
                .with_string_to_value(Arc::new(|s| bank().find(s.trim()).map(|v| v as i32).or_else(|| s.trim().parse().ok())))
                .with_callback(Arc::new(move |v| moved.moved(v)))
                .non_automatable(),
            volume: FloatParam::new("Volume", 0.0, FloatRange::Linear { min: -40.0, max: 12.0 }).with_unit(" dB").with_value_to_string(Arc::new(|v| format!("{v:.1}"))),
            written: BoolParam::new("Wind controller transposition", false),
            transpose: IntParam::new("Transpose", 0, IntRange::Linear { min: -36, max: 36 }).with_unit(" semitones"),
            fine: BoolParam::new("Fine tuning", false),
            effects: BoolParam::new("Effects, EQ and room", true),
            room: FloatParam::new("Room", 1.0, FloatRange::Linear { min: 0.0, max: 2.0 }).with_value_to_string(Arc::new(|v| format!("{:.0} %", v * 100.0))).with_string_to_value(Arc::new(percent)),
            breath_from: EnumParam::new("Breath from", Breath::Cc2),
            breath_gain: factor("Breath sensitivity", 0.5, 2.0),
            lip: BoolParam::new("Pitch bend is the lip", true),
            bend_range: FloatParam::new("Lip bend range", 2.0, FloatRange::Linear { min: 0.0, max: 12.0 }).with_unit(" semitones").with_value_to_string(Arc::new(|v| format!("{v:.1}"))),
            emb_pressure: factor("Embouchure: blowing pressure", 0.7, 1.4),
            emb_opening: factor("Embouchure: reed opening", 0.6, 1.5),
            emb_damping: factor("Embouchure: lip damping", 0.5, 2.5),
            emb_lip: factor("Embouchure: lip position", 0.8, 1.4),
            keys_breath: FloatParam::new("Keys: breath", 90.0, FloatRange::Linear { min: 10.0, max: 127.0 }).with_value_to_string(Arc::new(|v| format!("{v:.0}"))),
            keys_vibrato: FloatParam::new("Keys: vibrato", 1.0, FloatRange::Linear { min: 0.0, max: 2.0 }).with_value_to_string(Arc::new(|v| format!("{:.0} %", v * 100.0))).with_string_to_value(Arc::new(percent)),
            keys_lung: FloatParam::new("Keys: one breath lasts", 7.0, FloatRange::Linear { min: 2.0, max: 20.0 }).with_unit(" s").with_value_to_string(Arc::new(|v| format!("{v:.1}"))),
        }
    }
}

/// A voice made ready away from the audio thread.
struct Loaded {
    which: usize,
    voice: Voice,
    setup: Setup,
}

fn make(which: usize, rate: f64) -> Loaded {
    let setup = bank().setup(which);
    let mut voice = Voice::new_at(&setup.model, 3.0, 2.0, ChainParams { match_bare: true, ..setup.chain.clone() }, setup.coarse);
    voice.set_params(&setup.params);
    voice.rate = 48000.0 / rate;
    Loaded { which, voice, setup }
}

/// Voices on their way: one made and waiting to be taken, and the one it replaced, to be dropped off the audio thread.
#[derive(Default)]
struct Slot {
    ready: Option<Loaded>,
    old: Option<Loaded>,
}

/// The controls as the host holds them, read once a block.
#[derive(Clone, Copy, PartialEq)]
struct Settings {
    volume_db: f64,
    written: bool,
    transpose: i32,
    fine: bool,
    effects: bool,
    room: f64,
    breath_from: BreathFrom,
    breath_gain: f64,
    lip: bool,
    bend_range: f64,
    emb: [f64; 4],
    keys_breath: f64,
    keys_vibrato: f64,
    keys_lung: f64,
}

impl Settings {
    fn of(p: &HornParams) -> Settings {
        Settings {
            volume_db: p.volume.value() as f64, written: p.written.value(), transpose: p.transpose.value(), fine: p.fine.value(), effects: p.effects.value(), room: p.room.value() as f64,
            breath_from: match p.breath_from.value() { Breath::Cc2 => BreathFrom::Cc2, Breath::Cc11 => BreathFrom::Cc11, Breath::Cc7 => BreathFrom::Cc7, Breath::Pressure => BreathFrom::Pressure },
            breath_gain: p.breath_gain.value() as f64, lip: p.lip.value(), bend_range: p.bend_range.value() as f64,
            emb: [p.emb_pressure.value() as f64, p.emb_opening.value() as f64, p.emb_damping.value() as f64, p.emb_lip.value() as f64],
            keys_breath: p.keys_breath.value() as f64, keys_vibrato: p.keys_vibrato.value() as f64, keys_lung: p.keys_lung.value() as f64,
        }
    }
}

/// The instrument itself, without the host: MIDI in, the voice, one frame of sound out. What the app's audio and MIDI
/// threads do (rt/src/bin/gui.rs `build_stream`, `midi_open`), for a host's rate and its events.
struct Core {
    now: Option<Loaded>,
    rate: f64,
    // the controller
    state: Option<u8>,
    key: Option<u8>,
    breath: f64,
    bend: f64,
    /// A wind controller is playing (breath has arrived); until then keys are played with a breath of their own.
    wind: bool,
    down: Vec<u8>,
    keys: bool,
    kp: KeyPlayer,
    // breath vibrato to pitch
    vb_fast: f64,
    vb_slow: f64,
    vb_on: f64,
    /// What the voice was last set to (none: to be set).
    set: Option<Settings>,
    drive: f64,
    level: f64,
}

impl Core {
    fn new() -> Core {
        Core { now: None, rate: 48000.0, state: None, key: None, breath: 0.0, bend: 0.0, wind: false, down: Vec::with_capacity(32), keys: false, kp: KeyPlayer::default(), vb_fast: 0.0, vb_slow: 0.0, vb_on: 0.0, set: None, drive: VOLUME_0DB, level: 1.0 }
    }

    /// A voice takes the place of the one playing, which is given back.
    fn take(&mut self, l: Loaded) -> Option<Loaded> {
        self.set = None;
        self.now.replace(l)
    }

    /// The controller forgotten: no key, no breath, and it is not yet known whether a wind controller plays.
    fn reset(&mut self) {
        self.state = None;
        self.key = None;
        self.breath = 0.0;
        self.bend = 0.0;
        self.wind = false;
        self.keys = false;
        self.down.clear();
        self.kp = KeyPlayer::default();
        (self.vb_fast, self.vb_slow, self.vb_on) = (0.0, 0.0, 0.0);
    }

    /// The controls, once a block.
    fn settings(&mut self, s: &Settings) {
        if self.set.as_ref() == Some(s) { return }
        let Some(l) = self.now.as_mut() else { return };
        if self.set.map_or(true, |o| (o.effects, o.room) != (s.effects, s.room)) {
            let c = &l.setup.chain;
            l.voice.chain.set_params(ChainParams { match_bare: true, enabled: s.effects, rev_mix: (c.rev_mix * s.room).min(1.0), echo_mix: (c.echo_mix * s.room).min(1.0), ..c.clone() });
        }
        l.voice.bend_range = s.bend_range;
        l.voice.size = l.setup.size;
        l.voice.fine = s.fine;
        l.voice.set_auto(s.emb[0], s.emb[1], s.emb[2]);
        l.voice.set_auto_lip(s.emb[3]);
        // up to 0 dB the finished sound is only turned down, after the limiter; above, it is pushed harder into it
        let volume = VOLUME_0DB * 10f64.powf(s.volume_db / 20.0);
        (self.drive, self.level) = if volume >= VOLUME_0DB { (volume, 1.0) } else { (VOLUME_0DB, volume / VOLUME_0DB) };
        self.set = Some(*s);
    }

    fn midi(&mut self, s: &Settings, status: u8, d1: u8, d2: u8) {
        let ev = decode_from(s.breath_from, status, d1, d2);
        self.state = fingered(self.state, ev);
        if !self.wind {
            match ev {
                Event::Breath(_) => { self.wind = true; self.keys = false }
                Event::NoteOn { .. } | Event::NoteOff { .. } => {
                    // keys without breath: the last key held sounds; velocity blows softer or harder around the keys' breath,
                    // and a slur (a key under a held one) keeps the breath
                    self.down.retain(|k| *k != d1);
                    let on = matches!(ev, Event::NoteOn { .. });
                    if on && self.down.len() < self.down.capacity() { self.down.push(d1) }
                    match self.down.last() {
                        Some(k) => {
                            if on { self.breath = (s.keys_breath * (0.45 + 0.75 * d2 as f64 / 127.0)).clamp(10.0, 127.0).floor() / 127.0 }
                            self.keys = true;
                            self.key = Some(*k);
                        }
                        None => self.breath = 0.0,
                    }
                    return;
                }
                _ => {}
            }
        }
        match ev {
            Event::Breath(v) => { self.keys = false; self.breath = v as f64 / 127.0 }
            Event::Bend(v) => self.bend = v as f64 / 8192.0,
            Event::NoteOn { .. } => { if let Some(k) = self.state { self.key = Some(k) } }
            Event::NoteOff { .. } | Event::Ignored => {}
        }
    }

    /// One frame of sound at the host's rate.
    fn frame(&mut self, s: &Settings) -> (f64, f64) {
        let Some(l) = self.now.as_mut() else { return (0.0, 0.0) };
        let dt = 1.0 / self.rate;
        let shift = if s.written { l.setup.transpose } else { 0 } + s.transpose;
        l.voice.set_note(self.key.map(|k| (k as i32 + shift).clamp(0, 127) as u8));
        let pct = l.setup.breath_pct as f64 / 100.0 * s.breath_gain;
        let raw = self.breath;
        let b = (raw * pct).min(1.0);
        let lip0 = if s.lip && l.setup.lip_on { self.bend } else { 0.0 };
        // breath vibrato to pitch: the quick part of the breath (about 3 to 8 Hz) bends the pitch, as a jaw does; held off while a note starts
        self.vb_fast += (b - self.vb_fast) * (dt / 0.015).min(1.0);
        self.vb_slow += (self.vb_fast - self.vb_slow) * (dt / 0.16).min(1.0);
        self.vb_on = if b < 0.02 { 0.0 } else { self.vb_on + dt };
        let gate = ((self.vb_on - 0.15) / 0.15).clamp(0.0, 1.0);
        let vib = l.setup.vib as f64;
        l.voice.extra = if vib == 0.0 { 0.0 } else { (gate * vib / 100.0 * (self.vb_fast - self.vb_slow) / self.vb_slow.max(0.1) / 0.1).clamp(-1.0, 1.0) };
        let (b, lip, g) = if self.keys {
            let reed = l.voice.has_tongue();
            let (kb, cents, g, t) = self.kp.step(raw, self.key.unwrap_or(60) as u32, dt, s.keys_vibrato, s.keys_lung, reed);
            l.voice.set_tongue(t);
            ((kb * pct).min(1.0), lip0 + cents / 200.0, g)
        } else {
            l.voice.set_tongue(false);
            (b, lip0, 1.0)
        };
        let (x, y) = l.voice.sample_stereo(b, lip);
        ((x * self.drive * g).tanh() * self.level, (y * self.drive * g).tanh() * self.level)
    }
}

struct OpenHorn {
    params: Arc<HornParams>,
    slot: Arc<Mutex<Slot>>,
    core: Core,
    /// The voice asked for and not yet playing.
    asked: Option<usize>,
}

impl Default for OpenHorn {
    fn default() -> Self {
        OpenHorn { params: Arc::new(HornParams::default()), slot: Arc::new(Mutex::new(Slot::default())), core: Core::new(), asked: None }
    }
}

impl OpenHorn {
    /// The voice to play for the parameter's value (VoiceField).
    fn wanted(&self) -> usize { self.params.voice_name.0.effective(self.params.voice.value()) }

    fn event(&mut self, s: &Settings, e: NoteEvent<()>) {
        let b7 = |v: f32| (v.clamp(0.0, 1.0) * 127.0).round() as u8;
        match e {
            NoteEvent::NoteOn { channel, note, velocity, .. } => self.core.midi(s, 0x90 | channel, note, b7(velocity).max(1)),
            NoteEvent::NoteOff { channel, note, .. } => self.core.midi(s, 0x80 | channel, note, 0),
            NoteEvent::MidiCC { channel, cc, value, .. } => self.core.midi(s, 0xB0 | channel, cc, b7(value)),
            NoteEvent::MidiChannelPressure { channel, pressure, .. } => self.core.midi(s, 0xD0 | channel, b7(pressure), 0),
            NoteEvent::MidiPitchBend { channel, value, .. } => {
                let v = ((value.clamp(0.0, 1.0) * 16384.0).round() as u32).min(16383);
                self.core.midi(s, 0xE0 | channel, (v & 127) as u8, (v >> 7) as u8)
            }
            _ => {}
        }
    }
}

impl Plugin for OpenHorn {
    const NAME: &'static str = "OpenHorn";
    const VENDOR: &'static str = "OpenHorn";
    const URL: &'static str = "https://github.com/gazillion101/openhorn";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout { main_input_channels: None, main_output_channels: NonZeroU32::new(2), ..AudioIOLayout::const_default() }];
    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;
    type SysExMessage = ();
    /// Make this voice ready, for this rate.
    type BackgroundTask = (usize, u32);

    fn params(&self) -> Arc<dyn Params> { self.params.clone() }

    fn task_executor(&mut self) -> TaskExecutor<Self> {
        let slot = self.slot.clone();
        Box::new(move |(which, rate)| {
            let l = make(which, rate as f64);
            let mut s = slot.lock().unwrap();
            let before = s.ready.replace(l);
            let old = s.old.take();
            drop(s);
            drop(before);
            drop(old);
        })
    }

    fn initialize(&mut self, _layout: &AudioIOLayout, config: &BufferConfig, _context: &mut impl InitContext<Self>) -> bool {
        self.core.rate = config.sample_rate as f64;
        // a saved project names its voice: the name wins over the number
        self.params.voice_name.0.resolve(self.params.voice.value());
        let which = self.wanted();
        if self.core.now.as_ref().map_or(true, |l| l.which != which || (l.voice.rate - 48000.0 / self.core.rate).abs() > 1e-12) {
            self.core.take(make(which, self.core.rate));
        }
        self.asked = None;
        true
    }

    fn reset(&mut self) { self.core.reset() }

    fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, context: &mut impl ProcessContext<Self>) -> ProcessStatus {
        // another voice asked for: made ready in the background, taken when it is there
        let want = self.wanted();
        if self.core.now.as_ref().map_or(true, |l| l.which != want) && self.asked != Some(want) {
            self.asked = Some(want);
            context.execute_background((want, self.core.rate as u32));
        }
        if self.asked.is_some() {
            if let Ok(mut slot) = self.slot.try_lock() {
                if slot.old.is_none() && slot.ready.as_ref().map_or(false, |l| l.which == want) {
                    if let Some(l) = slot.ready.take() { slot.old = self.core.take(l) }
                    self.asked = None;
                }
            }
        }
        let s = Settings::of(&self.params);
        self.core.settings(&s);
        let mut next = context.next_event();
        let out = buffer.as_slice();
        let frames = out.first().map_or(0, |c| c.len());
        for i in 0..frames {
            while let Some(e) = next {
                if e.timing() as usize > i { break }
                self.event(&s, e);
                next = context.next_event();
            }
            let (x, y) = self.core.frame(&s);
            match out.len() {
                0 => {}
                1 => out[0][i] = (0.5 * (x + y)) as f32,
                _ => { out[0][i] = x as f32; out[1][i] = y as f32; for c in out.iter_mut().skip(2) { c[i] = 0.0 } }
            }
        }
        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for OpenHorn {
    const CLAP_ID: &'static str = "com.pixtorium.openhorn";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Physical models of wind instruments, played from a wind controller or keys");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::Instrument, ClapFeature::Synthesizer, ClapFeature::Stereo];
}

nih_export_clap!(OpenHorn);
// the same plug-in as VST3 and, on macOS, as an Audio Unit (clap-wrapper onto the CLAP entry point above)
clap_wrapper::export_vst3!();
clap_wrapper::export_auv2!();

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings { volume_db: 0.0, written: false, transpose: 0, fine: false, effects: true, room: 0.0, breath_from: BreathFrom::Cc2, breath_gain: 1.0, lip: true, bend_range: 2.0, emb: [1.0; 4], keys_breath: 90.0, keys_vibrato: 0.0, keys_lung: 7.0 }
    }

    /// The pitch of the last 0.4 s, by autocorrelation, in Hz, and the level (RMS).
    fn pitch(x: &[f64], rate: f64) -> (f64, f64) {
        let x = &x[x.len() - (0.4 * rate) as usize..];
        let rms = (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt();
        let n = x.len() / 2;
        let ac = |lag: usize| (0..n).map(|i| x[i] * x[i + lag]).sum::<f64>();
        let (lo, hi) = ((rate / 1500.0) as usize, (rate / 60.0) as usize);
        let top = (lo..hi).map(ac).fold(0.0f64, f64::max);
        // the shortest lag that correlates nearly as well as the best: the period, not a multiple of it
        let lag = (lo..hi).find(|&l| ac(l) > 0.9 * top && ac(l) >= ac(l - 1) && ac(l) >= ac(l + 1)).unwrap();
        let (a, b, c) = (ac(lag - 1), ac(lag), ac(lag + 1));
        (rate / (lag as f64 + 0.5 * (a - c) / (a - 2.0 * b + c)), rms)
    }

    fn play(core: &mut Core, s: &Settings, secs: f64) -> Vec<f64> {
        core.settings(s);
        (0..(secs * core.rate) as usize).map(|_| { let (l, r) = core.frame(s); assert!(l.is_finite() && r.is_finite()); 0.5 * (l + r) }).collect()
    }

    fn core(voice: &str, rate: f64) -> Core {
        let mut c = Core::new();
        c.rate = rate;
        c.take(make(bank().find(voice).unwrap_or_else(|| panic!("no voice {voice}")), rate));
        c
    }

    fn cents(hz: f64, note: f64) -> f64 { 1200.0 * (hz / (440.0 * 2f64.powf((note - 69.0) / 12.0))).log2() }

    #[test]
    fn every_voice_has_a_name_of_its_own() {
        let b = bank();
        assert!(b.voices.len() > 100);
        for v in 0..b.voices.len() { assert_eq!(b.find(&b.name(v)), Some(v), "{}", b.name(v)) }
    }

    /// A wind controller: key and breath. Concert pitch as set; the app's transposition when asked for.
    #[test]
    fn a_wind_controller_plays_the_tenor_at_concert_pitch_or_as_written() {
        for (written, note) in [(false, 60.0), (true, 58.0)] {
            let mut c = core("Tenor saxophone: Breathy", 48000.0);
            let s = Settings { written, ..settings() };
            c.midi(&s, 0x90, 60, 100);
            c.midi(&s, 0xB0, 2, 90);
            let (hz, rms) = pitch(&play(&mut c, &s, 1.0), 48000.0);
            assert!(cents(hz, note).abs() < 40.0, "written {written}: {hz:.1} Hz");
            assert!(rms > 0.02, "written {written}: level {rms}");
            // the breath stops: silence, with the key still down
            c.midi(&s, 0xB0, 2, 0);
            let x = play(&mut c, &s, 1.0);
            assert!(x[x.len() - 4800..].iter().all(|v| v.abs() < 2e-3));
        }
    }

    /// Keys without breath sound and stop with the key; breath arriving later takes over from the keys.
    #[test]
    fn keys_play_with_a_breath_of_their_own() {
        let mut c = core("Alto saxophone: as built", 48000.0);
        let s = settings();
        c.midi(&s, 0x90, 65, 100);
        let (hz, rms) = pitch(&play(&mut c, &s, 1.0), 48000.0);
        assert!(cents(hz, 65.0).abs() < 40.0 && rms > 0.02, "{hz:.1} Hz, level {rms}");
        c.midi(&s, 0x80, 65, 0);
        let x = play(&mut c, &s, 1.0);
        assert!(x[x.len() - 4800..].iter().all(|v| v.abs() < 2e-3));
        c.midi(&s, 0xB0, 2, 80);
        assert!(c.wind && !c.keys);
    }

    /// A host at 44.1 kHz or 96 kHz: the same pitch.
    #[test]
    fn the_pitch_does_not_follow_the_hosts_rate() {
        for rate in [44100.0, 96000.0] {
            let mut c = core("Alto saxophone: as built", rate);
            let s = settings();
            c.midi(&s, 0x90, 65, 100);
            c.midi(&s, 0xB0, 2, 90);
            let (hz, _) = pitch(&play(&mut c, &s, 1.0), rate);
            assert!(cents(hz, 65.0).abs() < 40.0, "{rate}: {hz:.1} Hz");
        }
    }
}
