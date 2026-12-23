//! The instrument as a player holds it, without a window, a sound card or a host: MIDI in, the voice, one frame of sound
//! out. Shared by the plug-in (plugin/) and the phone and tablet app (../ios/); the desktop app's audio and MIDI threads
//! do the same by themselves (src/bin/gui.rs `build_stream`, `midi_open`).
use crate::bank::{Bank, KeyPlayer, Setup};
use crate::chain::ChainParams;
use crate::control::{decode_from, fingered, BreathFrom, Event};
use crate::voice::Voice;

/// The app's volume at 0 dB: up to it the finished sound is only turned down; above, it is pushed into the limiter.
pub const VOLUME_0DB: f64 = 3.0;

/// A voice made ready away from the audio thread.
pub struct Loaded {
    pub which: usize,
    pub voice: Voice,
    pub setup: Setup,
}

pub fn make(bank: &Bank, which: usize, rate: f64) -> Loaded {
    let setup = bank.setup(which);
    let mut voice = Voice::new_at(&setup.model, 3.0, 2.0, ChainParams { match_bare: true, ..setup.chain.clone() }, setup.coarse);
    voice.set_params(&setup.params);
    voice.rate = 48000.0 / rate;
    Loaded { which, voice, setup }
}

/// The controls as the host holds them, read once a block.
#[derive(Clone, Copy, PartialEq)]
pub struct Settings {
    pub volume_db: f64,
    pub written: bool,
    pub transpose: i32,
    pub fine: bool,
    pub effects: bool,
    pub room: f64,
    pub breath_from: BreathFrom,
    pub breath_gain: f64,
    pub lip: bool,
    pub bend_range: f64,
    pub emb: [f64; 4],
    pub keys_breath: f64,
    pub keys_vibrato: f64,
    pub keys_lung: f64,
}

/// The instrument itself, without the host: MIDI in, the voice, one frame of sound out. What the app's audio and MIDI
/// threads do (rt/src/bin/gui.rs `build_stream`, `midi_open`), for a host's rate and its events.
pub struct Core {
    pub now: Option<Loaded>,
    pub rate: f64,
    // the controller
    state: Option<u8>,
    key: Option<u8>,
    breath: f64,
    bend: f64,
    /// A wind controller is playing (breath has arrived); until then keys are played with a breath of their own.
    pub wind: bool,
    down: Vec<u8>,
    pub keys: bool,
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
    pub fn new() -> Core {
        Core { now: None, rate: 48000.0, state: None, key: None, breath: 0.0, bend: 0.0, wind: false, down: Vec::with_capacity(32), keys: false, kp: KeyPlayer::default(), vb_fast: 0.0, vb_slow: 0.0, vb_on: 0.0, set: None, drive: VOLUME_0DB, level: 1.0 }
    }

    /// A voice takes the place of the one playing, which is given back.
    pub fn take(&mut self, l: Loaded) -> Option<Loaded> {
        self.set = None;
        self.now.replace(l)
    }

    /// The controller forgotten: no key, no breath, and it is not yet known whether a wind controller plays.
    pub fn reset(&mut self) {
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
    pub fn settings(&mut self, s: &Settings) {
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

    pub fn midi(&mut self, s: &Settings, status: u8, d1: u8, d2: u8) {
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
    pub fn frame(&mut self, s: &Settings) -> (f64, f64) {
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


impl Default for Settings {
    /// As the plug-in's controls start.
    fn default() -> Settings {
        Settings { volume_db: 0.0, written: false, transpose: 0, fine: false, effects: true, room: 1.0, breath_from: BreathFrom::Cc2, breath_gain: 1.0, lip: true, bend_range: 2.0, emb: [1.0; 4],
                   keys_breath: 90.0, keys_vibrato: 1.0, keys_lung: 7.0 }
    }
}

impl Core {
    /// The key sounding and the breath as last heard from the controller (0..1), the lip (-1..1): for a display.
    pub fn heard(&self) -> (Option<u8>, f64, f64) { (self.key, self.breath, self.bend) }
}
