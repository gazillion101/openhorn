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
    pub played_by: PlayedBy,
    pub breath_from: BreathFrom,
    pub breath_gain: f64,
    pub lip: bool,
    pub bend_range: f64,
    pub emb: [f64; 4],
    pub keys_breath: f64,
    pub keys_vibrato: f64,
    pub keys_lung: f64,
}

/// Who plays: told, or found out from what the controller sends (`Controller`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PlayedBy {
    /// Found out from the messages.
    #[default]
    Auto,
    /// A keyboard: every note is a key struck, played with a breath of its own; breath that arrives only swells it.
    Keys,
    /// A wind controller, or a breath controller beside a keyboard: the keys only finger, and nothing sounds unblown.
    Wind,
}
impl PlayedBy {
    pub const ALL: [PlayedBy; 3] = [PlayedBy::Auto, PlayedBy::Keys, PlayedBy::Wind];
}

/// A wind controller's first breath may come this long after its note and still be a wind controller's (s): the two
/// leave it together, in either order. Breath that comes later while a key sounds is a keyboard's own (its pressure,
/// a pedal) and swells the note.
pub const WIND_WITHIN: f64 = 0.03;

/// What plays the instrument, as heard over MIDI: a wind controller, whose breath blows, or keys without breath
/// (a keyboard), which are played with a breath of their own (bank.rs `KeyPlayer`). Decoding is control.rs
/// (spec/WxControl.agda); what a keyboard's messages mean is decided here and is not in the spec. Which of the two
/// plays can be told (`PlayedBy`): then every note is a key struck, or none is. Left to be found out (`Auto`):
///  * a note that comes with no breath is a key struck. The last key held sounds; a key let go under another is a slur
///    back to it. How hard it is struck blows softer or harder around the keys' breath;
///  * breath on controller 2, which a keyboard does not send by itself, is a wind controller's (or a breath controller's
///    beside a keyboard) from its first message on: the keys only finger from then, blown or not, as before 2026-12-26;
///  * the other sources (expression, volume, channel pressure) a keyboard sends too. There a wind controller is known by
///    sending its notes only while it is blown: breath together with the note (`WIND_WITHIN`), or with no key sounding,
///    takes over from the keys, and a note with the breath at nothing is a key struck again;
///  * pressing into the keys (channel pressure), or the breath's own source moved while a key sounds, swells the note
///    from where it was struck towards a full breath;
///  * the sustain pedal (controller 64) holds the breath: keys let go keep sounding until it is lifted, and the next
///    key is slurred;
///  * the modulation wheel (controller 1) sets the keys' vibrato (`wheel`), as on the web page;
///  * all notes off and all sound off (controllers 123 and 120) let every key go.
/// Nothing here waits or allocates after `new`.
pub struct Controller {
    state: Option<u8>,
    /// The key sounding or last sounded.
    pub key: Option<u8>,
    /// The breath, 0..1: a wind controller's own, or what the keys ask of their player (0: all keys up).
    pub breath: f64,
    /// The lip, -1..1 (pitch bend).
    pub bend: f64,
    /// A wind controller's breath is playing.
    pub wind: bool,
    /// Keys are playing with a breath of their own.
    pub keys: bool,
    /// The modulation wheel's place, 0..1, once it has moved on a keyboard.
    pub wheel: Option<f64>,
    /// The keys sounding, the last one last; false: let go and held by the pedal.
    down: Vec<(u8, bool)>,
    pedal: bool,
    /// The breath of the last key struck, 0..1, and when the first key of the held ones was struck (s).
    struck: f64,
    struck_at: f64,
    /// Who was said to play at the last message.
    by: PlayedBy,
    /// Swell, 0..1: channel pressure, and the breath's own source moved late.
    press: f64,
    late: f64,
}

impl Default for Controller {
    fn default() -> Controller { Controller::new() }
}

impl Controller {
    pub fn new() -> Controller {
        Controller { state: None, key: None, breath: 0.0, bend: 0.0, wind: false, keys: false, wheel: None, down: Vec::with_capacity(32), pedal: false, struck: 0.0, struck_at: 0.0, by: PlayedBy::Auto, press: 0.0, late: 0.0 }
    }

    /// The controller forgotten: no key, no breath, and it is not yet known whether a wind controller plays.
    pub fn reset(&mut self) {
        self.down.clear();
        (self.state, self.key, self.wheel) = (None, None, None);
        (self.breath, self.bend, self.struck, self.struck_at, self.press, self.late) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        (self.wind, self.keys, self.pedal) = (false, false, false);
        self.by = PlayedBy::Auto;
    }

    /// The keys' breath: the last key held sounds, swelled from where it was struck; none held, none.
    fn blow(&mut self) {
        if self.wind || !self.keys { return }
        match self.down.last() {
            Some(k) => {
                self.key = Some(k.0);
                self.breath = self.struck + (1.0 - self.struck) * self.press.max(self.late);
            }
            None => self.breath = 0.0,
        }
    }

    /// One MIDI message at time `t` (s, on any clock that runs with the sound). `by`: who plays; `from`: where a wind
    /// controller's breath is read; `keys_breath`: the breath of a key struck at a medium velocity, 10..127. A channel-pressure message has one
    /// data byte: give it as d1.
    pub fn midi(&mut self, t: f64, by: PlayedBy, from: BreathFrom, keys_breath: f64, status: u8, d1: u8, d2: u8) {
        // the choice changed: what was found out or held before is forgotten (the lip stays where it is)
        if by != self.by {
            let bend = self.bend;
            self.reset();
            (self.bend, self.by) = (bend, by);
        }
        if by == PlayedBy::Wind { self.wind = true }
        let ev = decode_from(from, status, d1, d2);
        self.state = fingered(self.state, ev);
        match ev {
            Event::Bend(v) => self.bend = v as f64 / 8192.0,
            Event::Breath(v) => {
                let sounding = self.keys && !self.down.is_empty();
                // controller 2 is breath and nothing else: whatever sends it is blown, as it always was here
                if by != PlayedBy::Keys && (self.wind || from == BreathFrom::Cc2 || (v > 0 && (!sounding || t - self.struck_at < WIND_WITHIN))) {
                    if !self.wind {
                        self.wind = true;
                        self.keys = false;
                        self.down.clear();
                        (self.press, self.late) = (0.0, 0.0);
                    }
                    self.breath = v as f64 / 127.0;
                } else if sounding {
                    self.late = v as f64 / 127.0;
                    self.blow();
                }
            }
            Event::NoteOn { key, vel } => {
                if self.wind && (by == PlayedBy::Wind || from == BreathFrom::Cc2 || self.breath > 0.0) {
                    self.key = Some(key);
                    return;
                }
                // no breath with it: a key struck
                if self.wind || !self.keys {
                    self.wind = false;
                    self.keys = true;
                    self.down.clear();
                    (self.press, self.late) = (0.0, 0.0);
                }
                if self.down.is_empty() { self.struck_at = t }
                self.down.retain(|k| k.0 != key);
                if self.down.len() == self.down.capacity() { self.down.remove(0); }
                self.down.push((key, true));
                self.struck = (keys_breath * (0.45 + 0.75 * vel as f64 / 127.0)).clamp(10.0, 127.0).floor() / 127.0;
                self.blow();
            }
            Event::NoteOff { key } => {
                if self.pedal { for k in self.down.iter_mut().filter(|k| k.0 == key) { k.1 = false } } else { self.down.retain(|k| k.0 != key) }
                self.blow();
            }
            Event::Ignored => match (status >> 4, d1) {
                (11, 64) => {
                    self.pedal = d2 >= 64;
                    if !self.pedal { self.down.retain(|k| k.1) }
                    self.blow();
                }
                (11, 120) | (11, 123) => { self.down.clear(); self.blow() }
                (11, 1) if !self.wind => self.wheel = Some(d2 as f64 / 127.0),
                (13, _) if !self.wind => { self.press = d1 as f64 / 127.0; self.blow() }
                _ => {}
            },
        }
    }
}

/// The instrument itself, without the host: MIDI in, the voice, one frame of sound out. What the app's audio and MIDI
/// threads do (rt/src/bin/gui.rs `build_stream`, `midi_open`), for a host's rate and its events.
pub struct Core {
    pub now: Option<Loaded>,
    pub rate: f64,
    /// The controller: what its MIDI has asked for.
    pub ctl: Controller,
    /// Seconds of sound made: the controller's clock.
    clock: f64,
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
        Core { now: None, rate: 48000.0, ctl: Controller::new(), clock: 0.0, kp: KeyPlayer::default(), vb_fast: 0.0, vb_slow: 0.0, vb_on: 0.0, set: None, drive: VOLUME_0DB, level: 1.0 }
    }

    /// A voice takes the place of the one playing, which is given back.
    pub fn take(&mut self, l: Loaded) -> Option<Loaded> {
        self.set = None;
        self.now.replace(l)
    }

    /// The controller forgotten: no key, no breath, and it is not yet known whether a wind controller plays.
    pub fn reset(&mut self) {
        self.ctl.reset();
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
        self.ctl.midi(self.clock, s.played_by, s.breath_from, s.keys_breath, status, d1, d2);
    }

    /// One frame of sound at the host's rate.
    pub fn frame(&mut self, s: &Settings) -> (f64, f64) {
        let dt = 1.0 / self.rate;
        self.clock += dt;
        let Some(l) = self.now.as_mut() else { return (0.0, 0.0) };
        let shift = if s.written { l.setup.transpose } else { 0 } + s.transpose;
        l.voice.set_note(self.ctl.key.map(|k| (k as i32 + shift).clamp(0, 127) as u8));
        let pct = l.setup.breath_pct as f64 / 100.0 * s.breath_gain;
        let raw = self.ctl.breath;
        let b = (raw * pct).min(1.0);
        let lip0 = if s.lip && l.setup.lip_on { self.ctl.bend } else { 0.0 };
        // breath vibrato to pitch: the quick part of the breath (about 3 to 8 Hz) bends the pitch, as a jaw does; held off while a note starts
        self.vb_fast += (b - self.vb_fast) * (dt / 0.015).min(1.0);
        self.vb_slow += (self.vb_fast - self.vb_slow) * (dt / 0.16).min(1.0);
        self.vb_on = if b < 0.02 { 0.0 } else { self.vb_on + dt };
        let gate = ((self.vb_on - 0.15) / 0.15).clamp(0.0, 1.0);
        let vib = l.setup.vib as f64;
        l.voice.extra = if vib == 0.0 { 0.0 } else { (gate * vib / 100.0 * (self.vb_fast - self.vb_slow) / self.vb_slow.max(0.1) / 0.1).clamp(-1.0, 1.0) };
        let (b, lip, g) = if self.ctl.keys {
            let reed = l.voice.has_tongue();
            // the modulation wheel, once moved, sets the vibrato in place of the control: its travel is the control's
            let vib = self.ctl.wheel.map_or(s.keys_vibrato, |w| 2.0 * w);
            let (kb, cents, g, t) = self.kp.step(raw, self.ctl.key.unwrap_or(60) as u32, dt, vib, s.keys_lung, reed);
            l.voice.set_tongue(t);
            ((kb * pct).min(1.0), lip0 + cents / 200.0, g)
        } else {
            // a wind controller: its own tongue and breath; the keys' player starts afresh when keys come back
            l.voice.set_tongue(false);
            self.kp = KeyPlayer::default();
            (b, lip0, 1.0)
        };
        let (x, y) = l.voice.sample_stereo(b, lip);
        ((x * self.drive * g).tanh() * self.level, (y * self.drive * g).tanh() * self.level)
    }
}


impl Default for Settings {
    /// As the plug-in's controls start.
    fn default() -> Settings {
        Settings { volume_db: 0.0, written: false, transpose: 0, fine: false, effects: true, room: 1.0, played_by: PlayedBy::Auto, breath_from: BreathFrom::Cc2, breath_gain: 1.0, lip: true, bend_range: 2.0, emb: [1.0; 4],
                   keys_breath: 90.0, keys_vibrato: 1.0, keys_lung: 7.0 }
    }
}

impl Core {
    /// The key sounding and the breath as last heard from the controller (0..1), the lip (-1..1): for a display.
    pub fn heard(&self) -> (Option<u8>, f64, f64) { (self.ctl.key, self.ctl.breath, self.ctl.bend) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(c: &mut Controller, t: f64, from: BreathFrom, m: [u8; 3]) { c.midi(t, PlayedBy::Auto, from, 90.0, m[0], m[1], m[2]) }

    /// A keyboard: the last key held sounds, a key let go under another slurs back, all keys up is no breath.
    #[test]
    fn the_last_key_held_sounds() {
        let mut c = Controller::new();
        at(&mut c, 0.0, BreathFrom::Cc2, [0x90, 60, 64]);
        assert!(c.keys && !c.wind && c.key == Some(60) && c.breath > 0.0);
        let soft = c.breath;
        at(&mut c, 0.5, BreathFrom::Cc2, [0x90, 64, 127]);
        assert!(c.key == Some(64) && c.breath > soft);
        let hard = c.breath;
        at(&mut c, 1.0, BreathFrom::Cc2, [0x80, 64, 0]);
        assert!(c.key == Some(60) && c.breath == hard, "a slur back keeps the breath");
        at(&mut c, 1.5, BreathFrom::Cc2, [0x90, 60, 0]);
        assert!(c.breath == 0.0 && c.keys);
    }

    /// A wind controller on controller 2: from its first breath the keys only finger, in whatever order the two come and
    /// however late the breath; a note with no breath is silent, not a key struck.
    #[test]
    fn controller_2_is_always_blown() {
        for gap in [-0.001, 0.002, 0.5] {
            let mut c = Controller::new();
            let (note, breath) = ([0x90, 65, 100], [0xB0, 2, 80]);
            if gap < 0.0 { at(&mut c, 1.0, BreathFrom::Cc2, breath); at(&mut c, 1.0 - gap, BreathFrom::Cc2, note) }
            else { at(&mut c, 1.0, BreathFrom::Cc2, note); at(&mut c, 1.0 + gap, BreathFrom::Cc2, breath) }
            assert!(c.wind && !c.keys && c.key == Some(65) && (c.breath - 80.0 / 127.0).abs() < 1e-9, "gap {gap}");
            at(&mut c, 3.0, BreathFrom::Cc2, [0xB0, 2, 0]);
            at(&mut c, 4.0, BreathFrom::Cc2, [0x90, 60, 100]);
            assert!(c.wind && !c.keys && c.key == Some(60) && c.breath == 0.0, "gap {gap}");
            // pressure, the pedal and the wheel mean nothing to it
            at(&mut c, 4.1, BreathFrom::Cc2, [0xD0, 100, 0]);
            at(&mut c, 4.2, BreathFrom::Cc2, [0xB0, 64, 127]);
            at(&mut c, 4.3, BreathFrom::Cc2, [0xB0, 1, 127]);
            assert!(c.wind && c.breath == 0.0 && c.wheel.is_none());
        }
    }

    /// A wind controller on another source: breath with the note, in either order, is its own; a key that follows with
    /// no breath is a key again.
    #[test]
    fn breath_with_the_note_is_a_wind_controllers() {
        for breath_first in [true, false] {
            let mut c = Controller::new();
            let (note, breath) = ([0x90, 65, 100], [0xB0, 11, 80]);
            if breath_first { at(&mut c, 1.0, BreathFrom::Cc11, breath); at(&mut c, 1.001, BreathFrom::Cc11, note) }
            else { at(&mut c, 1.0, BreathFrom::Cc11, note); at(&mut c, 1.002, BreathFrom::Cc11, breath) }
            assert!(c.wind && !c.keys && c.key == Some(65) && (c.breath - 80.0 / 127.0).abs() < 1e-9, "breath first: {breath_first}");
            at(&mut c, 2.0, BreathFrom::Cc11, [0x90, 67, 100]);
            assert!(c.wind && c.key == Some(67) && (c.breath - 80.0 / 127.0).abs() < 1e-9);
            at(&mut c, 3.0, BreathFrom::Cc11, [0xB0, 11, 0]);
            assert!(c.wind && c.breath == 0.0);
            at(&mut c, 4.0, BreathFrom::Cc11, [0x90, 60, 100]);
            assert!(c.keys && !c.wind && c.breath > 0.0);
        }
    }

    /// The breath read from channel pressure, a keyboard played: pressing into a held key swells it and does not take
    /// the keys away; the next key sounds as struck.
    #[test]
    fn a_keyboards_pressure_swells_and_does_not_silence_the_keys() {
        let mut c = Controller::new();
        at(&mut c, 0.0, BreathFrom::Pressure, [0x90, 60, 64]);
        let struck = c.breath;
        at(&mut c, 0.4, BreathFrom::Pressure, [0xD0, 5, 0]);
        assert!(c.keys && !c.wind && c.breath >= struck, "a light press must not drop the note: {} from {struck}", c.breath);
        at(&mut c, 0.5, BreathFrom::Pressure, [0xD0, 127, 0]);
        assert!((c.breath - 1.0).abs() < 1e-9);
        at(&mut c, 0.6, BreathFrom::Pressure, [0xD0, 0, 0]);
        assert!(c.breath == struck);
        at(&mut c, 0.7, BreathFrom::Pressure, [0x80, 60, 0]);
        at(&mut c, 0.9, BreathFrom::Pressure, [0x90, 62, 64]);
        assert!(c.keys && c.key == Some(62) && c.breath == struck);
        // with the breath on controller 2, pressure swells as well
        let mut c = Controller::new();
        at(&mut c, 0.0, BreathFrom::Cc2, [0x90, 60, 64]);
        at(&mut c, 0.4, BreathFrom::Cc2, [0xD0, 64, 0]);
        assert!(c.keys && c.breath > struck && c.breath < 1.0);
    }

    /// The sustain pedal holds the breath: a key let go sounds on, the next is slurred, and lifting the pedal lets go.
    #[test]
    fn the_pedal_holds_the_breath() {
        let mut c = Controller::new();
        at(&mut c, 0.0, BreathFrom::Cc2, [0xB0, 64, 127]);
        at(&mut c, 0.1, BreathFrom::Cc2, [0x90, 60, 64]);
        at(&mut c, 0.5, BreathFrom::Cc2, [0x80, 60, 0]);
        assert!(c.key == Some(60) && c.breath > 0.0);
        at(&mut c, 0.6, BreathFrom::Cc2, [0x90, 64, 64]);
        at(&mut c, 0.9, BreathFrom::Cc2, [0x80, 64, 0]);
        assert!(c.key == Some(64) && c.breath > 0.0);
        at(&mut c, 1.0, BreathFrom::Cc2, [0xB0, 64, 0]);
        assert!(c.breath == 0.0);
        // a key still held when the pedal is lifted sounds on
        at(&mut c, 2.0, BreathFrom::Cc2, [0x90, 60, 64]);
        at(&mut c, 2.1, BreathFrom::Cc2, [0xB0, 64, 127]);
        at(&mut c, 2.2, BreathFrom::Cc2, [0x90, 67, 64]);
        at(&mut c, 2.3, BreathFrom::Cc2, [0x80, 67, 0]);
        at(&mut c, 2.4, BreathFrom::Cc2, [0xB0, 64, 0]);
        assert!(c.key == Some(60) && c.breath > 0.0);
        // all notes off
        at(&mut c, 2.5, BreathFrom::Cc2, [0xB0, 123, 0]);
        assert!(c.breath == 0.0);
    }

    /// The modulation wheel is the keys' vibrato; more keys than there is room for do not grow the list.
    #[test]
    fn the_wheel_and_a_full_hand() {
        let mut c = Controller::new();
        assert!(c.wheel.is_none());
        at(&mut c, 0.0, BreathFrom::Cc2, [0xB0, 1, 127]);
        assert_eq!(c.wheel, Some(1.0));
        let room = c.down.capacity();
        for k in 0..100u8 { at(&mut c, 0.0, BreathFrom::Cc2, [0x90, k, 64]) }
        assert!(c.down.capacity() == room && c.key == Some(99));
        c.reset();
        assert!(c.down.capacity() == room && c.key.is_none() && !c.keys && c.wheel.is_none());
    }

    /// Told who plays: as a keyboard, controller 2 does not take the keys away and only swells; as a wind controller,
    /// on any source, a note with no breath is silent and late breath blows it. Changing the choice starts afresh.
    #[test]
    fn told_who_plays() {
        let mut c = Controller::new();
        c.midi(0.0, PlayedBy::Keys, BreathFrom::Cc2, 90.0, 0xB0, 2, 80);
        assert!(!c.wind && c.breath == 0.0);
        c.midi(0.1, PlayedBy::Keys, BreathFrom::Cc2, 90.0, 0x90, 60, 64);
        let struck = c.breath;
        assert!(c.keys && !c.wind && struck > 0.0);
        c.midi(0.101, PlayedBy::Keys, BreathFrom::Cc2, 90.0, 0xB0, 2, 127);
        assert!(c.keys && !c.wind && (c.breath - 1.0).abs() < 1e-9);
        for from in BreathFrom::ALL {
            let b = |v: u8| if from == BreathFrom::Pressure { [0xD0, v, 0] } else { [0xB0, [2, 11, 7][BreathFrom::ALL.iter().position(|f| *f == from).unwrap()], v] };
            let mut c = Controller::new();
            c.midi(0.0, PlayedBy::Wind, from, 90.0, 0x90, 60, 100);
            assert!(c.wind && !c.keys && c.key == Some(60) && c.breath == 0.0, "{from:?}");
            let m = b(80);
            c.midi(2.0, PlayedBy::Wind, from, 90.0, m[0], m[1], m[2]);
            assert!(c.wind && !c.keys && (c.breath - 80.0 / 127.0).abs() < 1e-9, "{from:?}");
            let m = b(0);
            c.midi(3.0, PlayedBy::Wind, from, 90.0, m[0], m[1], m[2]);
            c.midi(4.0, PlayedBy::Wind, from, 90.0, 0x90, 62, 100);
            assert!(c.wind && !c.keys && c.key == Some(62) && c.breath == 0.0, "{from:?}");
            // the choice changed to a keyboard: the next note is a key
            c.midi(5.0, PlayedBy::Keys, from, 90.0, 0x90, 64, 100);
            assert!(c.keys && !c.wind && c.breath > 0.0, "{from:?}");
        }
    }
}
