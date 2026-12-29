//! What the app and the plug-in share beyond the engine: the built-in horns and presets, how a preset is laid over
//! its horn, and the player for keys that send no breath.
use crate::chain::ChainParams;
use crate::control::Kind;
use crate::engine::{Model, NoteEmb, Params};

/// The built-in horns: name in the menu, the word a preset uses for it ("instrument"), the horn file, and the
/// semitones from the key a controller sends to the note that sounds.
pub const HORNS: [(&str, &str, &str, i32); 23] = [
    ("Alto saxophone", "alto", include_str!("../alto_v29.json"), 3),
    ("Soprano saxophone", "soprano", include_str!("../soprano_v7.json"), 10),
    ("Tenor saxophone", "tenor", include_str!("../tenor_v14.json"), -2),
    ("Baritone saxophone", "baritone", include_str!("../baritone_v3.json"), -9),
    ("Clarinet in B flat", "clarinet", include_str!("../clarinet_v2.json"), 10),
    ("Oboe", "oboe", include_str!("../oboe_v1.json"), 12),
    ("Duduk in A", "duduk", include_str!("../duduk_v1.json"), 9),
    ("Flute", "flute", include_str!("../flute_v3.json"), 12),
    ("Kaval", "kaval", include_str!("../kaval_v2.json"), 12),
    ("Persian ney", "ney", include_str!("../ney_v3.json"), 12),
    ("Quena", "quena", include_str!("../quena_v1.json"), 12),
    ("Pan flute", "siku", include_str!("../siku_v1.json"), 12),
    ("Baroque recorder", "recorder", include_str!("../recorder_v2.json"), 12),
    ("Renaissance recorder", "ganassi", include_str!("../ganassi_v2.json"), 12),
    ("Fujara", "fujara", include_str!("../fujara_v3.json"), 12),
    ("Trumpet", "trumpet", include_str!("../trumpet_v3.json"), 12),
    ("Trombone", "trombone", include_str!("../trombone_v3.json"), 0),
    ("French horn", "horn", include_str!("../horn_v3.json"), 0),
    ("Tuba", "tuba", include_str!("../tuba_v3.json"), -12),
    ("Violin", "violin", include_str!("../violin_v1.json"), -12),
    ("Viola", "viola", include_str!("../viola_v1.json"), -12),
    ("Cello", "cello", include_str!("../cello_v1.json"), -12),
    ("Double bass", "bass", include_str!("../bass_v1.json"), -24),
];
/// The horn the app starts on (the alto).
/// The instrument menu: families in the order of an orchestral score, each family's members from high to low.
pub const FAMILIES: [(&str, &[&str]); 7] = [
    ("Saxophones", &["soprano", "alto", "tenor", "baritone"]),
    ("Other reeds", &["clarinet", "oboe", "duduk"]),
    ("Flutes", &["flute", "fujara", "fistula", "chindinkalu"]),
    ("End-blown flutes", &["kaval", "ney", "quena", "siku", "kalyuka"]),
    ("Recorders", &["recorder", "ganassi"]),
    ("Brass", &["trumpet", "horn", "trombone", "tuba"]),
    ("Strings", &["violin", "viola", "cello", "bass"]),
];

pub const START: usize = 0;
/// Horns offered through their presets only, without "Plain": the soprano (owner, 2026-12-07: "As built does not make
/// sense anymore").
pub const NO_PLAIN: [&str; 1] = ["soprano"];
/// The effects the app starts with, and how many dB each horn as built is turned to be as loud as the other voices.
pub const CHAIN: &str = include_str!("../chain.json");
pub const PLAIN_LEVELS: &str = include_str!("../plain_levels.json");
/// The built-in presets (rt/presets/), in the order they are offered.
pub const PRESETS: [&str; 106] = [
    include_str!("../presets/01_alto_1.json"),
    include_str!("../presets/02_alto_2.json"),
    include_str!("../presets/03_alto_3.json"),
    include_str!("../presets/04_alto_4.json"),
    include_str!("../presets/05_alto_5.json"),
    include_str!("../presets/51_alto_7.json"),
    include_str!("../presets/53_alto_8.json"),
    include_str!("../presets/54_alto_9.json"),
    include_str!("../presets/55_alto_10.json"),
    include_str!("../presets/56_alto_11.json"),
    include_str!("../presets/57_alto_12.json"),
    include_str!("../presets/34_tenor_8.json"),
    include_str!("../presets/59_tenor_11.json"),
    include_str!("../presets/52_tenor_9.json"),
    include_str!("../presets/98_tenor_14.json"),
    include_str!("../presets/96_tenor_12.json"),
    include_str!("../presets/35_soprano_3.json"),
    include_str!("../presets/36_soprano_4.json"),
    include_str!("../presets/37_soprano_5.json"),
    include_str!("../presets/49_soprano_6.json"),
    include_str!("../presets/50_soprano_7.json"),
    include_str!("../presets/59_soprano_8.json"),
    include_str!("../presets/87_fujara2_1.json"),
    include_str!("../presets/88_fujara2_2.json"),
    include_str!("../presets/38_baritone_1.json"),
    include_str!("../presets/39_baritone_2.json"),
    include_str!("../presets/40_clarinet_3.json"),
    include_str!("../presets/41_oboe_1.json"),
    include_str!("../presets/06_tenor_1.json"),
    include_str!("../presets/07_tenor_2.json"),
    include_str!("../presets/08_tenor_3.json"),
    include_str!("../presets/09_tenor_4.json"),
    include_str!("../presets/10_tenor_5.json"),
    include_str!("../presets/31_tenor_6.json"),
    include_str!("../presets/97_tenor_13.json"),
    include_str!("../presets/32_tenor_7.json"),
    include_str!("../presets/58_tenor_10.json"),
    include_str!("../presets/13_clarinet_1.json"),
    include_str!("../presets/14_clarinet_2.json"),
    include_str!("../presets/15_duduk_1.json"),
    include_str!("../presets/16_duduk_2.json"),
    include_str!("../presets/72_duduk_3.json"),
    include_str!("../presets/73_duduk_4.json"),
    include_str!("../presets/74_duduk_5.json"),
    include_str!("../presets/121_flute_room.json"),
    include_str!("../presets/122_flute_hall.json"),
    include_str!("../presets/131_kaval_room.json"),
    include_str!("../presets/132_kaval_hall.json"),
    include_str!("../presets/133_kaval_d.json"),
    include_str!("../presets/134_kaval_a.json"),
    include_str!("../presets/141_ney_room.json"),
    include_str!("../presets/142_ney_hall.json"),
    include_str!("../presets/143_ney_teeth_bright.json"),
    include_str!("../presets/144_ney_teeth_soft.json"),
    include_str!("../presets/145_ney_teeth_low.json"),
    include_str!("../presets/23_trumpet_1.json"),
    include_str!("../presets/24_trumpet_2.json"),
    include_str!("../presets/25_trombone_1.json"),
    include_str!("../presets/26_trombone_2.json"),
    include_str!("../presets/27_horn_1.json"),
    include_str!("../presets/28_horn_2.json"),
    include_str!("../presets/29_tuba_1.json"),
    include_str!("../presets/30_tuba_2.json"),
    include_str!("../presets/101_recorder_room.json"),
    include_str!("../presets/102_recorder_hall.json"),
    include_str!("../presets/103_recorder_alto.json"),
    include_str!("../presets/104_recorder_soprano.json"),
    include_str!("../presets/105_recorder_tenor.json"),
    include_str!("../presets/111_ganassi_room.json"),
    include_str!("../presets/112_ganassi_hall.json"),
    include_str!("../presets/113_ganassi_alto.json"),
    include_str!("../presets/114_ganassi_soprano.json"),
    include_str!("../presets/115_ganassi_tenor.json"),
    include_str!("../presets/91_quena_1.json"),
    include_str!("../presets/92_quena_2.json"),
    include_str!("../presets/97_quena_3.json"),
    include_str!("../presets/98_quena_4.json"),
    include_str!("../presets/93_siku_1.json"),
    include_str!("../presets/94_siku_2.json"),
    include_str!("../presets/99_siku_3.json"),
    include_str!("../presets/42_recorder_3.json"),
    include_str!("../presets/43_recorder_4.json"),
    include_str!("../presets/44_recorder_5.json"),
    include_str!("../presets/45_recorder_6.json"),
    include_str!("../presets/83_recorder_9.json"),
    include_str!("../presets/84_recorder_10.json"),
    include_str!("../presets/75_ganassi_3.json"),
    include_str!("../presets/76_ganassi_4.json"),
    include_str!("../presets/77_ganassi_5.json"),
    include_str!("../presets/82_ganassi_8.json"),
    include_str!("../presets/85_flute_3.json"),
    include_str!("../presets/86_flute_4.json"),
    include_str!("../presets/65_kaval_3.json"),
    include_str!("../presets/66_kaval_4.json"),
    include_str!("../presets/67_kaval_5.json"),
    include_str!("../presets/68_kaval_6.json"),
    include_str!("../presets/69_ney_3.json"),
    include_str!("../presets/70_ney_4.json"),
    include_str!("../presets/46_trumpet_3.json"),
    include_str!("../presets/60_trumpet_4.json"),
    include_str!("../presets/61_trumpet_5.json"),
    include_str!("../presets/62_trumpet_6.json"),
    include_str!("../presets/63_trumpet_7.json"),
    include_str!("../presets/64_trumpet_8.json"),
    include_str!("../presets/48_trombone_3.json"),
    include_str!("../presets/47_horn_3.json"),
];

/// A horn with a preset's own values laid over it ("model" in the preset): "out_lp_hz" (how dark it is heard),
/// "hole_nl" (loss at the holes), "note_voicing" (single notes' own embouchure), "tune" and the fine-tuning table.
pub fn preset_model(base: &Model, pm: &serde_json::Value) -> Model {
    let mut model = base.clone();
    if let Some(v) = pm["out_lp_hz"].as_f64() { model.out_lp_hz = v.clamp(200.0, 20000.0) }
    if let Some(v) = pm["hole_nl"].as_f64() { model.hole_nl = v.clamp(0.0, 5.0) }
    // the blown hole's acoustic length as this player closes it: a ney held in the teeth has the mouth around its end
    // (Jet::mouth_v), which takes over part of that length; a factor on the horn's own
    if let (Some(v), Some(e)) = (pm["embouchure_length"].as_f64(), model.embouchure.as_mut()) { e.length *= v.clamp(0.5, 1.5) }
    // single notes' own embouchure, fitted for this preset's reed and player (factors kept inside what the loader takes)
    if let Ok(t) = serde_json::from_value::<Vec<NoteEmb>>(pm["note_voicing"].clone()) {
        if t.iter().all(|e| e.valid()) { model.note_voicing = t }
    }
    // the tuning table of the horn as this preset's reed and player sound it (cents off per note; the voice corrects it by resizing)
    if let Ok(t) = serde_json::from_value::<Vec<f64>>(pm["tune"].clone()) {
        if t.len() <= 128 && t.iter().all(|c| c.is_finite() && c.abs() <= 200.0) { model.tune = t }
    }
    // and its fine-tuning table (cents off per breath and note), which a preset with its own reed needs for itself: the instrument's was measured with another reed
    if let (Ok(b), Ok(c)) = (serde_json::from_value::<Vec<f64>>(pm["fine_breaths"].clone()), serde_json::from_value::<Vec<Vec<f64>>>(pm["fine_cents"].clone())) {
        if !b.is_empty() && b.len() <= 16 && c.len() == b.len() && b.iter().all(|x| x.is_finite() && (0.0..=1.0).contains(x)) && c.iter().all(|r| r.len() <= 128 && r.iter().all(|x| x.is_finite() && x.abs() <= 300.0)) { model.fine_breaths = b; model.fine_cents = c }
    }
    model
}

/// A horn in one of its named setups (Model::setups; a preset's "setup"): the setup's own values over the horn's, both
/// the reed and player and what a preset's "model" may set. No name, or one the horn does not have: the horn as it is.
pub fn with_setup(base: &Model, name: &str) -> Model {
    let Some(s) = base.setups.get(name) else { return base.clone() };
    let mut model = preset_model(base, &s["model"]);
    // written in the horn's own units: nothing is scaled
    if let Some(p) = preset_params(&model.params, 0, &s["params"]) { model.params = p }
    model
}

/// The player and reed of a horn (`p0`, pitched `pitch` semitones from the alto) with a preset's own values on top
/// ("params"). A preset writes lengths (reed opening, slit width) and the reed's stiffness and resonance for the
/// alto; they are scaled to this horn. None: the result is not a valid set (the horn's own stay).
pub fn preset_params(p0: &Params, pitch: i32, pp: &serde_json::Value) -> Option<Params> {
    let r = 2f64.powf(pitch as f64 / 12.0);
    let mut v = serde_json::to_value(p0).unwrap_or_default();
    if let (Some(o), Some(m)) = (pp.as_object(), v.as_object_mut()) {
        for (k, x) in o {
            let x = match x.as_f64() {
                Some(f) if k.starts_with("H_") || k == "wid" => serde_json::json!(f / r),
                Some(f) if k == "fr" || k == "k_reed" => serde_json::json!(f * r),
                _ => x.clone(),
            };
            // a group (the jet, the lips): the preset's values over the horn's own, the rest stay
            match (m.get_mut(k).and_then(|h| h.as_object_mut()), x.as_object()) {
                (Some(h), Some(o)) => { for (kk, xx) in o { h.insert(kk.clone(), xx.clone()); } }
                _ => { m.insert(k.clone(), x); }
            }
        }
    }
    serde_json::from_value::<Params>(v).ok()
}

/// The effects of a horn as built ("Plain"), from the effects the app starts with (`base`): `room` is the chain of the
/// horn's "Room" preset, if it has one; `id`, `kind` say which horn.
pub fn plain_chain(base: &ChainParams, id: &str, kind: Kind, room: Option<&ChainParams>) -> ChainParams {
    let mut c = base.clone();
    // a fujara's loudness hardly follows the breath (owner, 2026-12-06): as built, 2 dB instead of the effects' 10
    // (and the effects the app starts with are a saxophone's: an exciter driven by the breath, a filter the breath opens
    // and a treble lift, which made the overblown fujara loud and harsh; a fujara as built gets none of them, and a large room)
    if matches!(kind, Kind::Fujara | Kind::Chindinkalu) {
        c.dyn_db = 2.0;
        (c.enh_drive, c.enh_drive_breath, c.enh_wet, c.noise) = (0.0, 0.0, 0.0, 0.0);
        (c.filt_lo_hz, c.filt_hi_hz) = (5000.0, 6500.0);
        for band in c.eq.iter_mut() { band[1] = 0.0 }
        (c.echo_mix, c.echo_ms, c.echo_fb) = (0.15, 420.0, 0.35);
        (c.rev_mix, c.rev_size, c.rev_damp) = (0.4, 0.9, 0.3);
    }
    // a bowed string instrument: its loudness is the bow's speed, its tone the bow and the body; none of the saxophone's
    // effects, and a small room (the body was fitted to recordings made in a dead room)
    if matches!(id, "violin" | "viola" | "cello" | "bass") {
        c.dyn_db = 0.0;
        (c.enh_drive, c.enh_drive_breath, c.enh_wet, c.noise) = (0.0, 0.0, 0.0, 0.0);
        (c.filt_lo_hz, c.filt_hi_hz) = (16000.0, 18000.0);
        for band in c.eq.iter_mut() { band[1] = 0.0 }
        c.echo_mix = 0.0;
        (c.rev_mix, c.rev_size, c.rev_damp) = (0.15, 0.6, 0.4);
        return c;
    }
    // the other instruments that have a Room preset: Plain is that preset's clean chain without the room, not the saxophone's
    // effects the app starts with (their exciter made loud brass harsh: owner, 2026-12-09, "loud breath causes noise, possible overflow")
    if let Some(room) = room {
        c = ChainParams { rev_mix: 0.0, echo_mix: 0.0, ..room.clone() };
    } else if let Some(db) = serde_json::from_str::<serde_json::Value>(PLAIN_LEVELS).ok().and_then(|v| v[id].as_f64()) {
        // as loud as the other voices (owner, 2026-12-19; synth/tone_match/even.py measures the dB)
        c.gain *= 10f64.powf(db / 20.0);
    }
    c
}

/// A player for keys that send no breath (ours, to confirm, 2026-12-10; owner: "fade with vibrato into nothing. Humans
/// don't have enough breath to blow forever", and "I press another key and it does legato").
/// Keys as keyboard wind instruments play them: a key pressed while another is still held is a slur (the fingers move, the
/// air goes on); a key pressed after all keys were up is tongued: the tongue stops the reed for a moment and the note
/// starts again, harder and quicker the harder it is struck. A held note blooms, takes a vibrato after a moment that widens
/// as the air runs out, and dies away to nothing when one breath is spent. A key let go tapers off. Keys up for half a
/// second: the player breathes in and the next note has a full breath.
#[derive(Default)]
pub struct KeyPlayer { held: bool, key: u32, air: f64, note_t: f64, off_t: f64, env: f64, peak: f64, hard: f64, tongue: f64, last: f64, gain: f64, phase: f64, rate: f64, seed: u32 }

impl KeyPlayer {
    /// One sample: the breath asked for (0..1, 0 = keys up), the key, the time step, vibrato (1 = as fitted) and one breath's length (s).
    /// Gives the breath to blow, the pitch vibrato in cents, and the gain the sound is heard at.
    /// `reed`: the horn has a reed or lips the tongue can stop (Voice::has_tongue); a flute is tongued by stopping its air.
    /// The last value given back says whether the tongue is on the reed now.
    pub fn step(&mut self, want: f64, key: u32, dt: f64, vib: f64, lung: f64, reed: bool) -> (f64, f64, f64, bool) {
        if want > 0.0 {
            if !self.held {
                // tongued: all keys were up. Struck harder: a firmer tongue, a quicker attack and an accent.
                if self.off_t > 0.5 { self.air = 0.0 }
                self.hard = ((want - 0.25) / 0.75).clamp(0.0, 1.0);
                // the tongue on the reed: it stops a note still sounding, and the breath builds behind it; let go, the note speaks at once
                self.tongue = if self.last > 0.004 { 0.04 - 0.015 * self.hard } else { 0.022 - 0.01 * self.hard };
                self.env = if reed { 0.75 + 0.25 * self.hard } else { 0.0 };
                self.peak = 0.08 + 0.22 * self.hard;
                self.note_t = 0.0;
            } else if key != self.key {
                self.note_t = self.note_t.min(0.2);                                          // a slur: the vibrato settles again on the new note
                self.peak = 0.04;                                                            // and a little push of air carries it over
            }
            if !self.held || key != self.key {
                self.held = true; self.key = key;
                self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223 ^ key);
                self.rate = 4.9 + 0.8 * (self.seed >> 8) as f64 / (1u32 << 24) as f64;     // each note its own vibrato speed, 4.9 to 5.7 Hz
            }
            self.off_t = 0.0;
            // louder uses the air faster: at full breath a breath lasts 0.7 of the set time, at soft 1.3
            self.air += dt / (lung * (1.3 - 0.6 * want));
            let x = self.air.min(1.0);
            let sink = 1.0 - 0.5 * smooth((x - 0.1) / 0.9);                                    // pressure sinks as the lungs empty
            let fade = 1.0 - smooth((x - 0.55) / 0.45);                                        // and the sound dies to nothing
            if self.tongue > 0.0 {
                // the tongue holds the reed: no air passes, the note stops; the mouth pressure stands behind it
                self.tongue -= dt;
                self.gain = fade;
                if reed { self.last = want * self.env * (1.0 + self.peak); return (self.last, 0.0, self.gain, true) }
                self.last = 0.0;
                return (0.0, 0.0, self.gain, false);
            }
            self.note_t += dt;
            let a = 0.012 + 0.05 * (1.0 - self.hard);                                          // attack: 12 ms struck hard, 60 ms soft
            self.env += (1.0 - self.env) * (dt / a).min(1.0);
            self.peak *= (-dt / 0.09).exp();                                                   // the accent falls back in a tenth of a second
            let swell = 1.0 + 0.05 * (self.note_t / 0.4).min(1.0) * (-self.note_t / 1.5).exp();      // the note blooms a little after the attack
            self.gain = fade;
            let vd = ((self.note_t - 0.35) / 0.7).clamp(0.0, 1.0) * vib * (1.0 + 0.8 * x);      // vibrato comes in late and widens
            self.phase += std::f64::consts::TAU * self.rate * dt;
            let s = self.phase.sin();
            let breath = want * self.env * (1.0 + self.peak) * swell * sink * (1.0 + 0.05 * vd * s);
            self.last = breath;
            (breath, 10.0 * vd * s, self.gain, false)
        } else {
            if self.held { self.held = false; self.off_t = 0.0 }
            self.off_t += dt;
            let k = (-dt / 0.07).exp();                                                       // a released note tapers in under a tenth of a second
            self.last *= k; self.gain *= k;
            if self.last < 0.004 { self.last = 0.0 }
            (self.last, 0.0, self.gain, false)
        }
    }
}

fn smooth(x: f64) -> f64 { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) }

/// A preset as the plug-in keeps it (the app has its own, which it can also edit and save).
pub struct BankPreset {
    pub name: String,
    pub chain: ChainParams,
    pub transpose: Option<i32>,
    pub resize: i32,
    pub vib: i32,
    pub breath_pct: i32,
    pub params: serde_json::Value,
    pub model: serde_json::Value,
    /// The horn's setup this preset is played on ("setup"; empty: the horn as its file has it).
    pub setup: String,
    pub inst: usize,
}

/// One built-in horn.
pub struct Horn {
    pub name: &'static str,
    pub id: &'static str,
    pub model: Model,
    pub transpose: i32,
}

/// Everything a voice is started from: the horn with the preset laid over it, and the settings that go with it.
pub struct Setup {
    pub model: Model,
    pub params: Params,
    pub chain: ChainParams,
    /// Semitones from the key a wind controller sends to the note that sounds.
    pub transpose: i32,
    /// The voice's `size`: the horn's pitch and the preset's resizing.
    pub size: i32,
    pub breath_pct: i32,
    pub vib: i32,
    /// The lip (pitch bend) bends the pitch: off for the flutes of all kinds, on for the rest.
    pub lip_on: bool,
    /// How coarse the engine runs (2: 48 kHz, the brass), as the app's automatic engine rate chooses.
    pub coarse: f64,
}

/// The built-in horns and presets, and the voices they make: each horn as built, then its presets.
pub struct Bank {
    pub horns: Vec<Horn>,
    pub presets: Vec<BankPreset>,
    /// (horn, preset or none for the horn as built: "Plain", which the horns of NO_PLAIN do not have)
    pub voices: Vec<(usize, Option<usize>)>,
    chain0: ChainParams,
}

/// Whether the lip (pitch bend) bends the pitch when nothing was chosen: off for the flutes, whose players do not
/// hold the instrument with a lip that tightens, on for the rest; and on for the ney and the kaval, whose notes are
/// placed and bent with the lips and the angle all the time.
pub fn lip_bends(kind: Kind) -> bool { !kind.jet() || matches!(kind, Kind::Ney | Kind::Kaval) }

impl Bank {
    pub fn load() -> Result<Bank, String> {
        let mut horns = Vec::new();
        for (name, id, text, transpose) in HORNS { horns.push(Horn { name, id, model: Model::parse(text, "built-in horn")?, transpose }) }
        let chain0: ChainParams = serde_json::from_str(CHAIN).map_err(|e| e.to_string())?;
        let mut presets: Vec<BankPreset> = Vec::new();
        for t in PRESETS {
            let (c, v): (ChainParams, serde_json::Value) = (serde_json::from_str(t).map_err(|e| e.to_string())?, serde_json::from_str(t).map_err(|e| e.to_string())?);
            let inst = match v["instrument"].as_str() {
                Some(id) => horns.iter().position(|i| i.id == id),
                None => { let size = v["size"].as_i64().unwrap_or(0) as i32; horns.iter().position(|i| i.model.kind == Kind::Saxophone && i.model.pitch == size) }
            };
            let Some(inst) = inst else { continue };
            let p = BankPreset { name: v["name"].as_str().unwrap_or("preset").to_string(), chain: c, transpose: v["transpose"].as_i64().map(|t| t as i32), resize: v["resize"].as_i64().unwrap_or(0).clamp(-12, 12) as i32, vib: v["vib"].as_i64().unwrap_or(0).clamp(-15, 15) as i32, breath_pct: (v["breath_gain"].as_f64().unwrap_or(1.0) * 100.0).round().clamp(50.0, 250.0) as i32, params: v["params"].clone(), model: v["model"].clone(), setup: v["setup"].as_str().unwrap_or("").to_string(), inst };
            // a later preset with the name of an earlier one of the same horn takes its place
            match presets.iter().position(|q| q.name == p.name && q.inst == p.inst) { Some(j) => presets[j] = p, None => presets.push(p) }
        }
        let mut voices = Vec::new();
        for i in 0..horns.len() {
            if !NO_PLAIN.contains(&horns[i].id) { voices.push((i, None)) }
            for (j, p) in presets.iter().enumerate() { if p.inst == i { voices.push((i, Some(j))) } }
        }
        Ok(Bank { horns, presets, voices, chain0 })
    }

    /// A voice's name: the horn, and the preset or "Plain" (the horn without a preset, as the app calls it).
    pub fn name(&self, v: usize) -> String {
        let (i, j) = self.voices[v.min(self.voices.len() - 1)];
        format!("{}: {}", self.horns[i].name, j.map_or("Plain", |j| self.presets[j].name.as_str()))
    }

    pub fn find(&self, name: &str) -> Option<usize> { (0..self.voices.len()).find(|&v| self.name(v) == name) }

    /// The voice the app starts on: the alto, plain.
    pub fn start(&self) -> usize { self.voices.iter().position(|v| *v == (START, None)).unwrap_or(0) }

    pub fn setup(&self, v: usize) -> Setup {
        let (i, j) = self.voices[v.min(self.voices.len() - 1)];
        let h = &self.horns[i];
        let none = serde_json::Value::Null;
        let (chain, pm, pp, setup, transpose, resize, breath_pct, vib) = match j {
            Some(j) => { let p = &self.presets[j]; (p.chain.clone(), &p.model, &p.params, p.setup.as_str(), p.transpose.unwrap_or(h.transpose), p.resize, p.breath_pct, p.vib) }
            None => {
                let room = self.presets.iter().find(|p| p.inst == i && p.name == "Room").map(|p| &p.chain);
                (plain_chain(&self.chain0, h.id, h.model.kind, room), &none, &none, "", h.transpose, 0, 100, 0)
            }
        };
        let model = preset_model(&with_setup(&h.model, setup), pm);
        let params = preset_params(&model.params, model.pitch, pp).unwrap_or_else(|| model.params.clone());
        let brass = matches!(model.kind, Kind::Trumpet | Kind::Trombone | Kind::Horn | Kind::Tuba);
        let coarse = if brass && model.coarse_ok(2.0) { 2.0 } else { 1.0 };
        Setup { size: model.pitch + resize, lip_on: lip_bends(model.kind), params, chain, transpose, breath_pct, vib, coarse, model }
    }
}
