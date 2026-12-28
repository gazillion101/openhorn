//! One playable voice at 48 kHz: controller values in, sound out. Used by `play` (live) and `replay` (offline).
use crate::chain::{Chain, ChainParams};
use crate::control::{chart, half, holes, lip_up, between, blown, overtone, place, scaled, slide, stopped, vent, Kind};
use crate::engine::{Engine, Model, Params, Player};

pub const OUT_SCALE: f64 = 1.0 / 60.0;       // model units -> roughly ±0.3 at full breath

pub struct Voice {
    eng: Engine,
    player: Player,
    pub chain: Chain,
    cur_note: Option<u8>,
    vented: bool,
    low: bool,
    oct: f64,
    phase: f64,
    prev: f64,
    cur: f64,
    /// The engine's last 16 samples (a ring; `xi` the newest), for the output's interpolation.
    xh: [f64; 16],
    xi: usize,
    lp: f64,
    pub bend_range: f64,
    /// Pitch offset in semitones added to the lip bend (breath vibrato turned into pitch).
    pub extra: f64,
    out_gain: f64,
    bal: f64,
    out_lp: f64,
    fundamental: Option<f64>,
    free_blow: Option<f64>,
    lp2: f64,
    /// The breath's air (Params::air): its band filter's two states.
    air_hp: f64,
    air_lp: f64,
    /// The player's unsteadiness (Params::unsteady): cents rms, its two slow noises (pitch, breath), a counter and the generator.
    unsteady: f64,
    /// Params::breath_gain
    breath_gain: f64,
    un: [f64; 2],
    un_k: u32,
    un_rs: u64,
    tune: Vec<f64>,
    tune_oct: f64,
    tune_s: f64,
    /// 2 to the power last asked for, with its exponent: not worked out again while the pitch stays where it is
    ratio_memo: (f64, f64),
    /// Fine tuning on (Model::fine_cents): off by default, the horn then plays as it is.
    pub fine: bool,
    fine_breaths: Vec<f64>,
    fine_cents: Vec<Vec<f64>>,
    fine_note: usize,
    /// The level table (Model::level_db) as factors, the factor of the note sounding and its smoothed value.
    level: Vec<f64>,
    emb: Vec<crate::engine::NoteEmb>,
    harm_lv: Vec<f64>,
    lvl: f64,
    lvl_s: f64,
    /// An overtone flute that overblows: the harmonic fingered (0: not such a flute), the one aimed at, and the breath
    /// (0 to 127) at which that was last settled.
    harm: u32,
    harm_now: u32,
    harm_breath: u32,
    /// Samples since the harmonic last changed; samples left of two sounding in passing; the breath rests on a boundary.
    since: u32,
    pair_left: u32,
    on_edge: bool,
    /// Horn size in semitones (0 = the alto-sized horn as designed; -5 = a tenor-sized one; +7 soprano; -12 baritone).
    /// The fingering is taken for `note - size`, and the whole horn is scaled to sound `size` semitones higher.
    pub size: i32,
    last_size: i32,
    /// 48000 / the sound card's rate, when the card cannot run at 48 kHz: the pitch stays right, the effects' tuning
    /// shifts by that ratio.
    pub rate: f64,
    /// The horn's own pitch against the alto, in semitones (Model::pitch): only the rest of `size` is made by scaling.
    pitch: i32,
    /// The horn's top note (Model::top).
    top: u8,
    /// Kind of instrument (Model::kind): its fingering rules.
    kind: Kind,
    /// A bowed string instrument (Model::bowed): it plays instead of the horn.
    bow: Option<Box<crate::string::BowedVoice>>,
}

impl Voice {
    pub fn new(model: &Model, pad_ms: f64, bend_range: f64, chain: ChainParams) -> Voice { Voice::new_at(model, pad_ms, bend_range, chain, 1.0) }

    /// With the engine `coarse` times as coarse (Engine::new_at): 2 runs it at 48 kHz.
    pub fn new_at(model: &Model, pad_ms: f64, bend_range: f64, chain: ChainParams, coarse: f64) -> Voice {
        let mut v = Voice::bare(model, pad_ms, bend_range, chain, coarse);
        // a reed or mouthpiece other than the horn's own (Params::reed_strength, cork_dv) is applied from the first sample
        if model.params.reed_strength != 0.0 || model.params.cork_dv != 0.0 { v.set_params(&model.params) }
        v
    }

    fn bare(model: &Model, pad_ms: f64, bend_range: f64, chain: ChainParams, coarse: f64) -> Voice {
        let eng = Engine::new_at(model, pad_ms / 1000.0, coarse);
        let player = Player::new_at(&model.params, eng.dt());
        Voice { eng, player, chain: Chain::new(chain),
                level: model.level_db.iter().map(|d| 10f64.powf(d / 20.0)).collect(), free_blow: model.free_blow, emb: model.note_voicing.clone(), harm_lv: model.harm_db.iter().map(|d| 10f64.powf(d / 20.0)).collect(), extra: 0.0, lvl: 1.0, lvl_s: 1.0, harm: 0, harm_now: 0, harm_breath: 64, since: 0, pair_left: 0, on_edge: false, cur_note: None, vented: false, low: false, oct: 0.0, phase: 0.0, prev: 0.0, xh: [0.0; 16], xi: 0, cur: 0.0, lp: 0.0, bend_range, out_gain: model.out_gain, fundamental: model.fundamental_hz, bal: 1.0, out_lp: if model.out_lp_hz > 0.0 { 1.0 - (-2.0 * std::f64::consts::PI * model.out_lp_hz / 48000.0).exp() } else { 1.0 }, lp2: 0.0, air_hp: 0.0, air_lp: 0.0, unsteady: model.params.unsteady, breath_gain: model.params.breath_gain, un: [0.0; 2], un_k: 0, un_rs: 24680, tune: model.tune.clone(), tune_oct: 0.0, tune_s: 0.0, ratio_memo: (f64::NAN, 1.0),  fine: false, fine_breaths: model.fine_breaths.clone(), fine_cents: model.fine_cents.clone(), fine_note: 0, size: model.pitch, last_size: model.pitch, rate: 1.0, pitch: model.pitch - model.oversize, top: model.top(), kind: model.kind, bow: model.bowed.as_ref().map(|b| Box::new(crate::string::BowedVoice::new(b))) }
    }

    pub fn resets(&self) -> u32 { self.eng.resets }
    pub fn lip_probe(&self) -> [f64; 5] { self.eng.lip_probe() }

    /// Change reed, loss and player settings while running.
    /// The reed chosen (Params::reed_strength) is applied here: the engine and player get the settings as played.
    pub fn set_params(&mut self, par: &Params) {
        let p = par.as_played();
        self.unsteady = p.unsteady;
        self.breath_gain = p.breath_gain;
        self.eng.set_params(&p);
        self.player.set_params(&p);
    }

    /// Listening direction in degrees from the bore's axis, 0 to 180 (spec/HornFile.agda).
    pub fn set_listen(&mut self, deg: f64) { self.eng.set_listen(deg.clamp(0.0, 180.0)) }

    /// How much of a buzzing membrane's motion is felt and heard, 0 to 1 (nothing on a horn without one).
    /// What the player moves while playing: factors on blowing pressure, reed opening and lip damping.
    pub fn set_auto(&mut self, g: f64, h: f64, qr: f64) { self.player.set_auto(g, h, qr) }
    pub fn set_auto_lip(&mut self, f: f64) { self.player.set_auto_lip(f) }
    /// The player's tongue on the reed (Engine::tongue_on), and whether this horn has a reed or lips for it.
    pub fn set_tongue(&mut self, on: bool) { self.eng.tongue_on = on }
    pub fn set_tongue_ms(&mut self, ms: f64) { self.eng.tongue_ms = ms }
    pub fn has_tongue(&self) -> bool { self.eng.has_tongue() }
    pub fn set_pad_pop(&mut self, amount: f64) { self.eng.pad_pop = amount.max(0.0) }
    pub fn set_buzz(&mut self, amount: f64) { if let Some(m) = &mut self.eng.mem { m.amount = amount.clamp(0.0, 1.0) } }

    /// `note`: the fingered MIDI note (after transpose), if any yet.
    pub fn set_note(&mut self, note: Option<u8>) {
        if let (Some(n), Some(b)) = (note, &mut self.bow) {
            if self.cur_note != Some(n) { b.finger(n); self.cur_note = Some(n) }
            return;
        }
        if let Some(n) = note {
            if self.cur_note != Some(n) || self.size != self.last_size {
                self.last_size = self.size;
                let k = self.kind;
                let pl = place(k, (n as i32 - self.size).clamp(0, 127) as u8, self.top);
                if let Some((c, h)) = chart(k, pl.on_horn) {
                    self.eng.set_chart(c, h, self.cur_note.is_none());       // a recorder: any pattern of holes
                } else {
                    self.eng.set_half(if half(k, pl.on_horn) { Some(holes(k, pl.on_horn)) } else { None });
                    self.eng.finger(pl.on_horn, self.cur_note.is_none());
                }
                self.oct = pl.oct as f64 + (pl.up as f64 - pl.down as f64) / 12.0;
                self.vented = vent(k, pl.on_horn);
                let ot = if self.free_blow.is_some() { 0 } else { overtone(k, pl.on_horn) };
                if let (Some(f), Some(h0)) = (self.fundamental, self.free_blow) {
                    // the breath chooses the harmonic through the jet itself: the key only sets the pipe's length
                    self.eng.set_stop(false, self.cur_note.is_none());
                    self.eng.set_jet_note(f * h0);
                    self.harm = 0;
                    self.eng.jet_pair = None;
                } else if let (Some(f), true) = (self.fundamental, ot > 0) {
                    self.eng.set_stop(stopped(k, pl.on_horn), self.cur_note.is_none());        // an overtone flute: the end, and the jet aimed at the overtone itself
                    self.eng.set_jet_note(f * ot as f64 / 2.0);
                    self.harm = if scaled(k) { (ot / 2) as u32 } else { 0 };
                    self.harm_now = self.harm;
                    if self.harm > 0 { self.lvl = self.hlv(self.harm) }
                    self.since = 0;
                    self.pair_left = 0;
                    self.on_edge = false;
                    self.eng.jet_pair = None;
                    self.harm_breath = 64;
                } else
                { self.eng.set_jet_note(440.0 * 2f64.powf((pl.on_horn as f64 + slide(k, pl.on_horn) as f64 - 69.0 + self.pitch as f64) / 12.0)) }    // a flute player aims the jet at the note
                self.player.set_palm(k.palm(pl.on_horn));
                self.player.set_note_emb(self.emb.iter().find(|e| e.note == pl.on_horn).copied());       // a saxophone above its second register: the palm keys
                self.player.retrigger();
                self.low = (pl.on_horn as f64) < self.player.low_below();
                self.tune_oct = -self.tune.get((pl.on_horn as usize).saturating_sub(k.low_note() as usize)).copied().unwrap_or(0.0) / 1200.0 + (lip_up(k, pl.on_horn) as f64 - slide(k, pl.on_horn) as f64) / 12.0;     // and the lip bending up (kaval, ney)
                if let (Some(f), true) = (self.fundamental, ot > 0 && scaled(k)) {
                    // a fujara as we play it: the pipe's length changed so that the overtone sounds the tempered note
                    self.tune_oct += (440.0 * 2f64.powf((pl.on_horn as f64 - 69.0) / 12.0) / (f * ot as f64 / 2.0)).log2();
                }
                if let (Some(f), Some(h0)) = (self.fundamental, self.free_blow) {
                    self.tune_oct = (440.0 * 2f64.powf((pl.on_horn as f64 - 69.0) / 12.0) / (f * h0)).log2();
                }
                self.fine_note = (pl.on_horn as usize).saturating_sub(k.low_note() as usize);
                self.lvl = self.level.get(self.fine_note).copied().unwrap_or(1.0);
                self.cur_note = Some(n);
            }
        }
    }

    /// The level factor of a harmonic of the pipe (Model::harm_db); 1 without a table.
    fn hlv(&self, h: u32) -> f64 { self.harm_lv.get((h as usize).saturating_sub(1)).copied().unwrap_or(1.0) }

    /// Cents the current note sounds off at this breath, from the horn's fine-tuning table (0 without one).
    fn fine_at(&self, breath: f64) -> f64 {
        let (b, c, n) = (&self.fine_breaths, &self.fine_cents, self.fine_note);
        let at = |i: usize| c.get(i).and_then(|r| r.get(n)).copied().unwrap_or(0.0);
        if b.is_empty() || c.len() != b.len() { return 0.0 }
        if breath <= b[0] { return at(0) }
        for i in 1..b.len() {
            if breath <= b[i] { return at(i - 1) + (at(i) - at(i - 1)) * (breath - b[i - 1]) / (b[i] - b[i - 1]).max(1e-9) }
        }
        at(b.len() - 1)
    }

    /// One 48 kHz sample. breath 0..1, lip -1..1.
    #[inline]
    pub fn sample(&mut self, breath: f64, lip: f64) -> f64 {
        let (l, r) = self.sample_stereo(breath, lip);
        0.5 * (l + r)
    }

    /// One 48 kHz stereo sample (echo and reverb are stereo).
    #[inline]
    pub fn sample_stereo(&mut self, breath: f64, lip: f64) -> (f64, f64) {
        if let Some(b) = &mut self.bow {
            // bowed: the breath is the bow's speed and force, the lip its place on the string (not the pitch)
            let x = b.sample(breath, lip, 2f64.powf(self.extra / 12.0) * self.rate);
            let (l, r) = self.chain.process_stereo(x * OUT_SCALE * self.out_gain, breath);
            if !(l.abs() < 1e3 && r.abs() < 1e3) {
                self.chain = self.chain.cleared();
                return (0.0, 0.0);
            }
            return (l, r);
        }
        if self.harm > 0 {
            // overblowing: the breath chooses among the pipe's harmonics (spec `blown`). Two sound together only in passing:
            // for a quarter of a second after a settled harmonic gives way to its neighbour, and while the breath rests
            // right on a boundary (spec `between`). A harmonic is settled after 150 ms, so an attack passes straight through.
            const SETTLED: u32 = 7200;
            const PASSING: u32 = 12000;
            self.since = self.since.saturating_add(1);
            let f = self.fundamental.unwrap_or(0.0);
            if self.pair_left > 0 {
                self.pair_left -= 1;
                if self.pair_left == 0 && !self.on_edge { self.eng.jet_pair = None }
            }
            let b = (breath * 127.0).round().clamp(0.0, 127.0) as u32;
            if b != self.harm_breath {
                self.harm_breath = b;
                let (lo, hi) = (blown(self.harm, b.saturating_sub(2)), blown(self.harm, b + 2));
                let edge = between(b) && lo != hi && (self.on_edge || self.since >= SETTLED);
                if edge {
                    if !self.on_edge {
                        self.on_edge = true;
                        self.eng.jet_pair = Some((f * lo as f64, f * hi as f64));
                        self.eng.set_jet_note(f * (lo + hi) as f64 / 2.0);
                        self.lvl = 0.5 * (self.hlv(lo) + self.hlv(hi));
                    }
                } else {
                    let h = blown(self.harm, b);
                    let was_edge = std::mem::replace(&mut self.on_edge, false);
                    if h != self.harm_now || was_edge {
                        if was_edge { self.pair_left = PASSING }                    // both fade into the one
                        else if self.since >= SETTLED {
                            self.eng.jet_pair = Some((f * self.harm_now.min(h) as f64, f * self.harm_now.max(h) as f64));
                            self.pair_left = PASSING;
                        } else if self.pair_left == 0 { self.eng.jet_pair = None }
                        if h != self.harm_now { self.since = 0 }
                        self.harm_now = h;
                        self.lvl = self.hlv(h);
                        self.eng.set_jet_note(f * h as f64);
                    }
                }
            }
        }
        let target = if self.fine { self.tune_oct - self.fine_at(breath) / 1200.0 } else { self.tune_oct };
        let breath = if self.breath_gain != 1.0 { (breath * self.breath_gain).min(1.0) } else { breath };
        self.tune_s += 0.01 * (target - self.tune_s);          // glide the correction over ~2 ms
        let mut wander = 0.0;
        let breath = if self.unsteady > 0.0 && breath > 0.0 {
            // two slow noises (white through one pole at 10 Hz, set anew 750 times a second; 4.9 brings them to 1 rms)
            self.un_k += 1;
            if self.un_k >= 64 {
                self.un_k = 0;
                for u in self.un.iter_mut() {
                    self.un_rs = (self.un_rs * 1103515245 + 12345) % 2147483648;
                    *u += 0.08 * ((self.un_rs as f64 / 1073741824.0 - 1.0) * 1.7320508075688772 - *u);
                }
            }
            wander = self.unsteady * 4.9 * self.un[0] / 1200.0;
            (breath * (1.0 + 0.005 * self.unsteady * 4.9 * self.un[1])).clamp(0.0, 1.0)
        } else { breath };
        let oct = self.oct + self.tune_s + wander + ((self.size - self.pitch) as f64 + lip * self.bend_range + self.extra) / 12.0;
        if self.ratio_memo.0 != oct { self.ratio_memo = (oct, 2f64.powf(oct)) }
        let ratio = self.ratio_memo.1;
        let steps = self.eng.fs() / 48000.0 * ratio * self.rate;  // engine steps per output sample (2 at 96 kHz and the horn's own size)
        self.phase += steps;
        let k = self.phase.floor() as usize;
        self.phase -= k as f64;
        for _ in 0..k {
            let d = self.player.next(breath, lip, self.vented, self.low);
            // full from breath 0.15 (19 of 127) up, falling with its square below (owner, 2026-12-07: noise stayed after stopping)
            let nb = (self.player.breath / 0.15).clamp(0.0, 1.0);
            self.eng.noise_gain = nb * nb;
            let x = self.eng.step(d);
            self.prev = self.cur;
            self.cur = x;
            self.xi = (self.xi + 1) & 15;
            self.xh[self.xi] = x;
        }
        // The engine's samples to output samples: always the same filter (a mean over `w` engine samples: two at the
        // horn's own size, more when it is scaled up) read at the output instant along a cubic through four points.
        // Before, a sample was the mean of the engine steps taken for it (two or three, as they fell) or, with one step,
        // a point on a line: at a size slightly off the horn's own (a tuning table's correction, a lip bend) the two
        // alternated in a regular pattern and put tones beside every harmonic (owner, 2026-12-16: "baroque recorder,
        // note 71, exhibits weird oscillations": 208 Hz either side of each harmonic, 44 dB down).
        let w = (steps.round() as usize).clamp(2, 8);
        let z = |back: usize| -> f64 { (0..w).map(|i| self.xh[(self.xi + 32 - back - i) & 15]).sum::<f64>() / w as f64 };
        let (z0, z1, z2, z3) = (z(3), z(2), z(1), z(0));         // oldest to newest; the output instant lies between z1 and z2
        let t = self.phase;
        let y = z1 + 0.5 * t * (z2 - z0 + t * (2.0 * z0 - 5.0 * z1 + 4.0 * z2 - z3 + t * (3.0 * (z1 - z2) + z3 - z0)));
        self.lp += 0.6 * (y - self.lp);
        self.lp2 += self.out_lp * (self.lp - self.lp2);
        // the breath's air, beside the tone: 1 to 7 kHz, in the units of the tone's own output (a flow's rate of change)
        let a = self.eng.air_out * 2.0 * std::f64::consts::PI * 3000.0;
        self.air_hp += 0.123 * (a - self.air_hp);                  // one pole at 1 kHz
        self.air_lp += 0.6 * ((a - self.air_hp) - self.air_lp);     // one pole at 7 kHz
        if !(self.air_lp.abs() < 1e6) { self.air_hp = 0.0; self.air_lp = 0.0 }
        // A horn that blows up numerically is reset by the engine, but its last huge samples must not stay in the
        // filters, echo and reverb: there they would silence the instrument for good.
        if !(self.lp2.abs() < 1e6) {
            self.lp = 0.0;
            self.lp2 = 0.0;
            self.prev = 0.0;
            self.xh = [0.0; 16];
            self.cur = 0.0;
        }
        self.bal += 0.002 * (self.eng.balance() - self.bal);       // about 10 ms: no step in level on a slur
        self.lvl_s += 0.002 * (self.lvl - self.lvl_s);
        let (l, r) = self.chain.process_stereo((self.lp2 + self.air_lp) * OUT_SCALE * self.out_gain * self.bal * self.lvl_s, breath);
        if !(l.abs() < 1e3 && r.abs() < 1e3) {
            self.chain = self.chain.cleared();
            return (0.0, 0.0);
        }
        (l, r)
    }
}
