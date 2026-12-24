//! A bowed string: a stiff, damped string as its modes of vibration, driven at one point by a rosined bow.
//! Measurements and their sources: the README's "Published work the model relies on" (our own notes of them, research/strings/measurements.md, are not in the repository).
//!
//! The string. Mode n of a string of length L, tension T and mass per length rho moves as sin(n pi x / L), at
//! f_n = n f0 sqrt(1 + B n^2) (B: the measured inharmonicity) and dies away at the measured rate of a mode of that
//! frequency. Each mode is stepped exactly for a force held over the step, so nothing here depends on the step being
//! short against a mode's period.
//!
//! The bow. The string's velocity under the bow one step on is v_h + Y F: what it would be with no force, plus the
//! force times the string's response within one step. The friction force is F_N mu(v_string - v_bow) while slipping
//! (the measured steady-sliding curve of rosin, Smith and Woodhouse 2000) and whatever holds the string to the hair
//! while sticking, up to mu_s F_N. Where both are possible the string stays as it was (sticking or slipping), which is
//! the hysteresis of the bowed string (Friedlander 1953; McIntyre and Woodhouse 1979).
//!
//! The string also twists: the bow pulls at its surface, not its centre, so part of what the hair sees is the string
//! rolling under it. The twist travels as waves several times faster than the sideways motion and dies quickly; it
//! does not move the bridge. It is what lets a bowed string settle (McIntyre, Schumacher and Woodhouse 1983, in
//! research/papers: "it is vital to take torsional as well as transverse motion into account"): without it the bow
//! holds a clean note only in a narrow band of force. Here the twist is a second set of modes driven by the same
//! force, whose surface velocity adds to the string's under the bow.
//!
//! Left out, for want of measurements: the width of the hair and the bow's own give. The bridge is taken as fixed:
//! what the bridge takes out of the string is in the measured decays.

use crate::control::{string_place, strings_valid, Bowed};

/// The friction of rosin at sliding speed `u` (m/s, positive).
///
/// `Steady`: the curve measured in steady sliding (Smith and Woodhouse 2000; J. Woodhouse, Euphonics section 9.2.1,
/// eq. 5): 1.2 at rest falling to 0.35. It is not what a bowed string follows: rosin softens with the heat of sliding,
/// and within one cycle of the string the contact's temperature cannot keep up. A model on this curve waits too
/// long for the first slip and takes tens of periods to settle (Euphonics 9.6: "decidedly disappointing" against
/// measurements; found the same here, synth/strings/starts.py).
///
/// `Cycle`: the friction at the contact's working temperature, as the string meets it within a cycle: the "jump"
/// curve measured with a cello bow (Euphonics 9.6.2, eq. 12), 0.5 (u + 0.27)^-0.4: 0.84 at rest, 0.45 at 1 m/s.
/// Ours, to confirm (2026-12-22): the contact is taken to stay at that temperature. The thermal model lets it warm
/// and cool; its heat conduction term is not given in what we could read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Friction {
    Steady,
    #[default]
    Cycle,
}

impl Friction {
    #[inline]
    pub fn mu(self, u: f64) -> f64 {
        match self {
            Friction::Steady => 0.40 * (-u / 0.01).exp() + 0.45 * (-u / 0.10).exp() + 0.35,
            Friction::Cycle => 0.5 * (u + 0.27).powf(-0.4),
        }
    }
    #[inline]
    fn dmu(self, u: f64) -> f64 {
        match self {
            Friction::Steady => -40.0 * (-u / 0.01).exp() - 4.5 * (-u / 0.10).exp(),
            Friction::Cycle => -0.2 * (u + 0.27).powf(-1.4),
        }
    }
    /// The limit of sticking, mu(0).
    #[inline]
    pub fn mu_s(self) -> f64 { self.mu(0.0) }
    /// The least the curve falls to (where Newton's search for the slipping speed may start above the root).
    #[inline]
    fn floor(self) -> f64 { match self { Friction::Steady => 0.35, Friction::Cycle => 0.0 } }
    /// How far friction falls from sticking to slipping at `slip` m/s: what Schelleng's greatest bow force divides by.
    #[inline]
    pub fn drop(self, slip: f64) -> f64 { (self.mu_s() - self.mu(slip.abs())).max(0.02) }
}

/// One string as built: open length (m), tension (N), mass per length (kg/m), inharmonicity B of the open string,
/// and the decay rate of a mode (1/s) as b1 + b2 (f / f_open - 1)^2.
#[derive(Debug, Clone, Copy, serde::Deserialize, serde::Serialize)]
pub struct StringSpec {
    pub length: f64,
    pub tension: f64,
    pub mass: f64,
    pub inharm: f64,
    pub b1: f64,
    pub b2: f64,
    /// Twisting: the open string's first torsional resonance (Hz; 0: the string does not twist), the torsional wave
    /// impedance as the bow feels it at the string's surface (kg/s), and the quality factor of the torsional modes.
    pub twist_hz: f64,
    pub twist_z: f64,
    pub twist_q: f64,
}

impl StringSpec {
    pub fn open_hz(&self) -> f64 { (self.tension / self.mass).sqrt() / (2.0 * self.length) }
    /// Wave impedance sqrt(T rho), kg/s.
    pub fn impedance(&self) -> f64 { (self.tension * self.mass).sqrt() }
}

/// What the bow does: its speed along itself (m/s, signed), the force pressing it on the string (N), and its distance
/// from the bridge (m).
#[derive(Debug, Clone, Copy, Default)]
pub struct Bow {
    pub speed: f64,
    pub force: f64,
    pub from_bridge: f64,
}

struct Mode {
    // state
    a: f64,
    v: f64,
    // homogeneous step
    m11: f64,
    m12: f64,
    m21: f64,
    m22: f64,
    // response to a unit force held over the step, per unit of the mode's shape at the bow
    xa: f64,
    xv: f64,
    // shape at the bow, and slope at the bridge (n pi / L)
    g: f64,
    slope: f64,
}

pub struct BowedString {
    spec: StringSpec,
    dt: f64,
    modes: Vec<Mode>,
    /// How many of the modes are the string's sideways ones (first); the rest are its twisting.
    n_side: usize,
    /// Sounding length now (m): the open length, or from the bridge to the finger.
    len: f64,
    from_bridge: f64,
    /// Width of the hair on the string (m): the hair holds the string over this length, so a mode is felt as its mean
    /// over it. Waves shorter than the hair is wide pass under it unfelt.
    pub width: f64,
    pub friction: Friction,
    /// The string's response under the bow within one step (m/s per N).
    y: f64,
    pub sticking: bool,
    /// The friction force of the last step (N) and the string's velocity under the bow (m/s).
    pub force: f64,
    pub v_bow_point: f64,
}

impl BowedString {
    /// Modes up to `top_hz` (and below 0.45 of the stepping rate).
    pub fn new(spec: StringSpec, dt: f64, top_hz: f64) -> BowedString {
        let mut s = BowedString { spec, dt, modes: Vec::new(), n_side: 0, len: spec.length, from_bridge: 0.1 * spec.length, width: 0.0, friction: Friction::default(), y: 0.0, sticking: true, force: 0.0, v_bow_point: 0.0 };
        let top = top_hz.min(0.45 / dt);
        // the count for the open string; a stopped string keeps as many (its top modes then lie higher)
        let f0 = spec.open_hz();
        let mut n = 0usize;
        while n < 4000 && (n + 1) as f64 * f0 * (1.0 + spec.inharm * ((n + 1) * (n + 1)) as f64).sqrt() < top { n += 1 }
        s.n_side = n.max(1);
        // and the twisting modes, to the same top
        let nt = if spec.twist_hz > 0.0 && spec.twist_z > 0.0 { ((top / spec.twist_hz) as usize).min(400) } else { 0 };
        s.modes = (0..s.n_side + nt).map(|_| Mode { a: 0.0, v: 0.0, m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, xa: 0.0, xv: 0.0, g: 0.0, slope: 0.0 }).collect();
        s.set(spec.length, s.from_bridge);
        s
    }

    pub fn spec(&self) -> &StringSpec { &self.spec }
    pub fn sounding_hz(&self) -> f64 { self.spec.open_hz() * self.spec.length / self.len }

    /// Stop the string at `len` metres from the bridge (the open length: not stopped) and put the bow `from_bridge`
    /// metres from the bridge. The modes keep their motion: mode n of the old length goes on as mode n of the new.
    pub fn set(&mut self, len: f64, from_bridge: f64) {
        let sp = self.spec;
        let len = len.clamp(0.05 * sp.length, sp.length);
        let xb = from_bridge.clamp(0.002 * sp.length, 0.5 * len);
        self.len = len;
        self.from_bridge = xb;
        let (dt, f0, f_open) = (self.dt, sp.open_hz() * sp.length / len, sp.open_hz());
        let b = sp.inharm * (sp.length / len) * (sp.length / len);        // the same wire, shorter: B goes as 1 / L^2
        let mass = 0.5 * sp.mass * len;                                    // a mode's mass
        let nyq = 0.49 / dt;
        let mut y = 0.0;
        let n_side = self.n_side;
        // twisting, in the coordinate of the string's surface: a string of mass per length Z / c with no stiffness
        let ft = sp.twist_hz * sp.length / len;
        let mass_t = if sp.twist_hz > 0.0 { 0.5 * sp.twist_z / (2.0 * sp.length * sp.twist_hz) * len } else { 1.0 };
        for (i, m) in self.modes.iter_mut().enumerate() {
            let twist = i >= n_side;
            let n = (if twist { i - n_side } else { i } + 1) as f64;
            let f = if twist { n * ft } else { n * f0 * (1.0 + b * n * n).sqrt() };
            let k = n * std::f64::consts::PI / len;
            let mass = if twist { mass_t } else { mass };
            m.slope = if twist { 0.0 } else { k };
            if f >= nyq {
                // above what the step can carry (a short stopped length): the mode is left out
                *m = Mode { a: 0.0, v: 0.0, m11: 0.0, m12: 0.0, m21: 0.0, m22: 0.0, xa: 0.0, xv: 0.0, g: 0.0, slope: 0.0 };
                continue;
            }
            let w0 = 2.0 * std::f64::consts::PI * f;
            let q = f / f_open - 1.0;
            let r = if twist { 0.5 * w0 / sp.twist_q.max(0.6) } else { (sp.b1 + sp.b2 * q * q).min(0.9 * w0) };
            let wd = (w0 * w0 - r * r).sqrt();
            let (e, c, s) = ((-r * dt).exp(), (wd * dt).cos(), (wd * dt).sin());
            m.m11 = e * (c + r / wd * s);
            m.m12 = e * s / wd;
            m.m21 = -e * w0 * w0 / wd * s;
            m.m22 = e * (c - r / wd * s);
            let hw = 0.5 * k * self.width;
            m.g = (k * xb).sin() * if hw > 1e-6 { hw.sin() / hw } else { 1.0 };
            m.xa = m.g / mass * (1.0 - m.m11) / (w0 * w0);
            m.xv = m.g / mass * m.m12;
            y += m.g * m.xv;
        }
        self.y = y;
    }

    /// One step. Returns the force of the string on the bridge across the string (N): T times its slope there.
    #[inline]
    pub fn step(&mut self, bow: Bow) -> f64 {
        // the string one step on with no force
        let mut vh = 0.0;
        for m in self.modes.iter_mut() {
            let (a, v) = (m.m11 * m.a + m.m12 * m.v, m.m21 * m.a + m.m22 * m.v);
            m.a = a;
            m.v = v;
            vh += m.g * v;
        }
        let f = if bow.force > 0.0 { self.friction(vh, bow) } else { self.sticking = false; 0.0 };
        let mut slope = 0.0;
        for m in self.modes.iter_mut() {
            m.a += m.xa * f;
            m.v += m.xv * f;
            slope += m.slope * m.a;
        }
        self.force = f;
        self.v_bow_point = vh + self.y * f;
        self.spec.tension * slope
    }

    /// The friction force for this step, given the bow-point velocity `vh` the string would have with none.
    #[inline]
    fn friction(&mut self, vh: f64, bow: Bow) -> f64 {
        let (y, fnorm) = (self.y, bow.force);
        let s = bow.speed - vh;                 // how far the string lags the bow with no force; sticking needs F = s / Y
        let a = y * fnorm;
        let fr = self.friction;
        let can_stick = s.abs() <= a * fr.mu_s();
        if can_stick && self.sticking { return s / y }
        // slipping at speed u > 0 against the bow: u + A mu(u) = |s|. The far root, by Newton from above it
        // (the left side is convex, so the steps come down onto the largest root, or run out when there is none).
        let t = s.abs();
        let mut u = t - a * fr.floor();
        let mut found = u > 0.0;
        if found {
            for _ in 0..40 {
                let d = 1.0 + a * fr.dmu(u);
                if d <= 1e-9 { found = false; break }
                let du = (u + a * fr.mu(u) - t) / d;
                u -= du;
                if u <= 0.0 { found = false; break }
                if du.abs() < 1e-12 { break }
            }
        }
        if found {
            self.sticking = false;
            s.signum() * fnorm * fr.mu(u)
        } else if can_stick {
            self.sticking = true;
            s / y
        } else {
            // cannot happen with a continuous curve (a root exists whenever sticking fails); hold the limit
            self.sticking = false;
            s.signum() * fnorm * fr.mu_s()
        }
    }

    /// Take the same part off every mode's motion (a finger leaving the string, a hand laid on it).
    #[inline]
    pub fn damp(&mut self, keep: f64) {
        for m in self.modes.iter_mut() { m.a *= keep; m.v *= keep }
    }

    /// The string at rest.
    pub fn reset(&mut self) {
        for m in self.modes.iter_mut() { m.a = 0.0; m.v = 0.0 }
        self.sticking = true;
        self.force = 0.0;
    }

    pub fn modes(&self) -> usize { self.modes.len() }
    pub fn response(&self) -> f64 { self.y }
}

// ---------------------------------------------------------------------------------------------------------------
// The instrument: its strings, the player's bow, the body.


/// One string in a string file. The tension is not given: it is what tunes this string to its open note
/// (A = 440 Hz, equal temperament).
#[derive(Debug, Clone, Copy, serde::Deserialize, serde::Serialize)]
pub struct StringFile {
    /// The open string's sounding MIDI note.
    pub open: u8,
    /// Sounding length, nut to bridge (m).
    pub length: f64,
    /// Mass per length (kg/m).
    pub mass: f64,
    /// Inharmonicity B of the open string: f_n = n f0 sqrt(1 + B n^2).
    pub inharm: f64,
    /// Decay rate of a mode (1/s): b1 + b2 (f / f_open - 1)^2.
    pub b1: f64,
    pub b2: f64,
    /// Twisting (StringSpec): the open string's first torsional resonance (Hz), the torsional impedance at the
    /// string's surface (kg/s) and the torsional modes' quality factor. Left out: the string does not twist.
    #[serde(default)]
    pub twist_hz: f64,
    #[serde(default)]
    pub twist_z: f64,
    #[serde(default)]
    pub twist_q: f64,
}

impl StringFile {
    pub fn spec(&self) -> StringSpec {
        let f = 440.0 * 2f64.powf((self.open as f64 - 69.0) / 12.0);
        let c = 2.0 * self.length * f;
        StringSpec { length: self.length, tension: self.mass * c * c, mass: self.mass, inharm: self.inharm, b1: self.b1, b2: self.b2, twist_hz: self.twist_hz, twist_z: self.twist_z, twist_q: self.twist_q }
    }
}

/// One resonance of the body between the force on the bridge and the sound: its frequency, quality factor and
/// its gain at resonance (signed).
#[derive(Debug, Clone, Copy, serde::Deserialize, serde::Serialize)]
pub struct BodyMode {
    pub hz: f64,
    pub q: f64,
    pub gain: f64,
}

fn tenth() -> f64 { 0.1 }
fn third() -> f64 { 0.2 }
fn one() -> f64 { 1.0 }
fn accel0() -> f64 { 6.0 }
fn finger_ms0() -> f64 { 40.0 }
fn bow_ms0() -> f64 { 30.0 }
fn follow0() -> f64 { 0.7 }
fn force_max0() -> f64 { 3.0 }

/// A bowed string instrument as a file gives it (the `bowed` part of a model file).
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct BowedModel {
    pub instrument: Bowed,
    /// The strings, lowest first (spec/Strings.agda `stringsOk`).
    pub strings: Vec<StringFile>,
    /// Where the bow rests: metres from the bridge with the lip sensor at rest.
    pub bow_from_bridge: f64,
    /// How far the lip moves the bow: at full lip the bow is this many times nearer to (lip up) or farther from
    /// (lip down) the bridge.
    #[serde(default = "bow_reach0")]
    pub bow_reach: f64,
    /// How far the bow follows the left hand toward the bridge as the string is stopped shorter: its distance from
    /// the bridge goes as (sounding length / open length) to this power (0: it stays; 1: always the same part of
    /// the sounding length).
    #[serde(default = "follow0")]
    pub bow_follow: f64,
    /// Which friction curve the rosin follows (`Friction`).
    #[serde(default)]
    pub friction: Friction,
    /// Width of the bow hair on the string (m).
    #[serde(default)]
    pub bow_width: f64,
    /// Bow speed at full breath (m/s), where the arm's force allows it (`force_max`).
    pub bow_speed: f64,
    /// The greatest force the arm puts on the bow (N). A heavy string, or a bow near the bridge, needs more force
    /// for the same speed; where the start of a stroke at full breath would need more than this, the bow moves
    /// slower instead, as a player's does on the low strings.
    #[serde(default = "force_max0")]
    pub force_max: f64,
    /// Bow force as a part of the greatest force that still lets the string go once a period (Schelleng's limit,
    /// 2 Z v / (beta (mu_s - mu_d))): the player keeps the force in step with speed and place.
    #[serde(default = "third")]
    pub force_part: f64,
    /// The bow's greatest acceleration (m/s^2): the start of a stroke. A bowed note starts cleanly when a light,
    /// steady force meets a bow that gathers speed at a few m/s^2 (Guettler 2002; the same is found on this model,
    /// synth/strings/starts.py): the string is periodic within some tens of milliseconds. A bow at full force before
    /// it moves creaks instead.
    #[serde(default = "accel0")]
    pub bow_accel: f64,
    /// A new note under a moving bow: the bow's speed drops to this part of what it was and gathers again
    /// (`bow_accel`), on the same string and on a change of string. 1: the bow sails on.
    #[serde(default = "one")]
    pub note_dip: f64,
    #[serde(default = "one")]
    pub cross_dip: f64,
    /// A string the bow has left: an open string rings on; a stopped one dies in about this long (ms) as the finger
    /// leaves it.
    #[serde(default = "finger_ms0")]
    pub finger_ms: f64,
    /// An open string the bow has left: how quickly it is quieted (ms; 0: it rings on by itself, as a string nobody
    /// touches does).
    #[serde(default)]
    pub open_ms: f64,
    /// How quickly the bow slows when the breath falls (ms).
    #[serde(default = "bow_ms0")]
    pub bow_ms: f64,
    /// The least force of the bow on the lowest string (N): what a stroke starts with, and what rests on the string and
    /// holds it still when the breath stops. A lighter string gets less, in proportion to its wave impedance (a force
    /// that suits a heavy string crushes a light one into noise). Above it the force follows the bow's speed (`force_part`).
    #[serde(default = "tenth")]
    pub rest_force: f64,
    /// The body: its resonances, and how much of the bridge force is heard past them.
    #[serde(default)]
    pub body: Vec<BodyMode>,
    #[serde(default)]
    pub direct: f64,
    /// Newtons of bridge force to model output units (the voice's own gain follows).
    #[serde(default = "one")]
    pub gain: f64,
}
fn bow_reach0() -> f64 { 1.5 }

impl BowedModel {
    pub fn valid(&self) -> bool {
        let opens: Vec<u8> = self.strings.iter().map(|s| s.open).collect();
        strings_valid(self.instrument, &opens)
            && self.strings.iter().all(|s| s.length > 0.05 && s.length < 2.0 && s.mass > 1e-5 && s.mass < 0.5 && (0.0..0.01).contains(&s.inharm) && s.b1 >= 0.0 && s.b2 >= 0.0)
            && self.bow_from_bridge > 0.0 && self.bow_speed > 0.0 && self.force_max > 0.0 && self.bow_reach >= 1.0 && (0.0..=1.0).contains(&self.bow_follow) && self.bow_ms > 0.0 && self.force_part > 0.0 && self.bow_accel > 0.0 && self.rest_force >= 0.0
            && self.body.len() <= 256 && self.body.iter().all(|m| m.hz > 10.0 && m.hz < 20000.0 && m.q > 0.3 && m.gain.is_finite())
    }
}

/// The body at the output rate: resonators side by side, each with the gain given at its resonance.
pub struct Body {
    // per mode: b (the gain on x[n] - x[n-2]), a1, a2, and the state
    modes: Vec<[f64; 5]>,
    direct: f64,
    x1: f64,
    x2: f64,
}

impl Body {
    pub fn new(modes: &[BodyMode], direct: f64, fs: f64) -> Body {
        let m = modes.iter().filter(|m| m.hz < 0.45 * fs).map(|m| {
            let th = 2.0 * std::f64::consts::PI * m.hz / fs;
            let r = (-th / (2.0 * m.q)).exp();
            [m.gain * 0.5 * (1.0 - r * r), 2.0 * r * th.cos(), -r * r, 0.0, 0.0]
        }).collect();
        Body { modes: m, direct, x1: 0.0, x2: 0.0 }
    }
    #[inline]
    pub fn step(&mut self, x: f64) -> f64 {
        let d = x - self.x2;
        let mut y = self.direct * x;
        for m in self.modes.iter_mut() {
            let o = m[0] * d + m[1] * m[3] + m[2] * m[4];
            m[4] = m[3];
            m[3] = o;
            y += o;
        }
        self.x2 = self.x1;
        self.x1 = x;
        y
    }
    pub fn clear(&mut self) {
        for m in self.modes.iter_mut() { m[3] = 0.0; m[4] = 0.0 }
        self.x1 = 0.0;
        self.x2 = 0.0;
    }
}

/// The body's gain at a frequency (the size of its response to a steady tone on the bridge), as `Body` at rate `fs`
/// computes it: for the app's picture of the body.
pub fn body_gain(modes: &[BodyMode], direct: f64, fs: f64, hz: f64) -> f64 {
    let w = 2.0 * std::f64::consts::PI * hz / fs;
    let (c1, s1, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
    let (mut re, mut im) = (direct, 0.0);
    for m in modes.iter().filter(|m| m.hz < 0.45 * fs) {
        let th = 2.0 * std::f64::consts::PI * m.hz / fs;
        let r = (-th / (2.0 * m.q)).exp();
        let (b, a1, a2) = (m.gain * 0.5 * (1.0 - r * r), 2.0 * r * th.cos(), -r * r);
        let (nr, ni) = (b * (1.0 - c2), b * s2);                       // b (1 - z^-2)
        let (dr, di) = (1.0 - a1 * c1 - a2 * c2, a1 * s1 + a2 * s2);   // 1 - a1 z^-1 - a2 z^-2
        let d = dr * dr + di * di;
        re += (nr * dr + ni * di) / d;
        im += (ni * dr - nr * di) / d;
    }
    re.hypot(im)
}

/// The string model's own rate.
pub const STRING_FS: f64 = 96000.0;

/// The instrument played: breath and lip in, sound (before the effects) out at 48 kHz.
pub struct BowedVoice {
    model: BowedModel,
    strings: Vec<BowedString>,
    /// Steps a string still rings for after the bow has left it (0: at rest, not stepped).
    ring: Vec<u32>,
    /// Whether each string was stopped by a finger when the bow left it.
    fingered: Vec<bool>,
    cur: usize,
    stop: u8,
    /// The string's speed for a key outside the range (1: in range; below 1: a longer string, lower).
    scale: f64,
    body: Body,
    /// The bow: smoothed breath, direction (+1 or -1), place.
    breath: f64,
    /// The breath as it arrives, freed of steps (about 2 ms): what the force follows.
    asked: f64,
    dir: f64,
    down: bool,
    /// Steps since the stroke began (or the bow came to another string).
    since: f64,
    place: f64,
    placed: f64,
    phase: f64,
    xh: [f64; 16],
    xi: usize,
}

impl BowedVoice {
    pub fn new(model: &BowedModel) -> BowedVoice {
        let strings: Vec<BowedString> = model.strings.iter().map(|s| { let mut b = BowedString::new(s.spec(), 1.0 / STRING_FS, 20000.0); b.width = model.bow_width.clamp(0.0, 0.03); b.friction = model.friction; b }).collect();
        let mut v = BowedVoice { model: model.clone(), ring: vec![0; strings.len()], fingered: vec![false; strings.len()], strings, cur: 0, stop: 0, scale: 1.0, body: Body::new(&model.body, model.direct, 48000.0),
                                 breath: 0.0, asked: 0.0, dir: 1.0, down: false, since: 0.0, place: model.bow_from_bridge, placed: 0.0, phase: 0.0, xh: [0.0; 16], xi: 0 };
        v.finger(model.instrument.tuning()[model.strings.len() - 1]);
        v
    }

    /// The key fingered (spec/Strings.agda: which string, and the stop on it).
    pub fn finger(&mut self, key: u8) {
        let p = string_place(self.model.instrument, key);
        if p.string != self.cur {
            self.ring[self.cur] = (6.0 * STRING_FS) as u32;        // the string left rings on, if it was open
            self.fingered[self.cur] = self.stop > 0;
            self.cur = p.string;
            self.since = 0.0;
            self.breath *= self.model.cross_dip.clamp(0.0, 1.0);
        } else if p.stop != self.stop || p.scale != self.scaled() {
            self.since = 0.0;
            self.breath *= self.model.note_dip.clamp(0.0, 1.0);
        }
        self.stop = p.stop;
        self.scale = 2f64.powf(p.scale as f64 / 12.0);
        self.placed = 0.0;                                         // set the length (and the bow's place) on the next step
    }

    /// A note on a string of the player's choosing (the fit to recordings made "sul" one string): `stop` semitones
    /// above the open string.
    pub fn finger_on(&mut self, string: usize, stop: u8) {
        let string = string.min(self.strings.len() - 1);
        if string != self.cur {
            self.ring[self.cur] = (6.0 * STRING_FS) as u32;
            self.fingered[self.cur] = self.stop > 0;
            self.cur = string;
            self.since = 0.0;
        }
        self.stop = stop.min(36);
        self.scale = 1.0;
        self.placed = 0.0;
    }

    /// One 48 kHz sample. `breath` 0..1, `lip` -1..1, `ratio`: the pitch factor asked on top of the note (1: none).
    #[inline]
    pub fn sample(&mut self, breath: f64, lip: f64, ratio: f64) -> f64 {
        let steps = STRING_FS / 48000.0 * ratio * self.scale;
        self.phase += steps;
        let k = self.phase.floor() as usize;
        self.phase -= k as f64;
        let m = &self.model;
        let target = m.bow_from_bridge * m.bow_reach.powf(-lip.clamp(-1.0, 1.0)) * 2f64.powf(-(self.stop as f64) / 12.0 * m.bow_follow);
        let rest = m.rest_force * self.strings[self.cur].spec().impedance() / self.strings[0].spec().impedance();
        for _ in 0..k {
            // the bow arm: about 4 ms to follow the breath, 20 ms to move along the string
            self.asked += 0.005 * (breath - self.asked);
            let d = self.asked - self.breath;
            if d < 0.0 { self.breath += d / (m.bow_ms.max(0.1) * 1e-3 * STRING_FS) }
            self.place += 0.0005 * (target - self.place);
            if self.asked < 0.004 && self.breath < 0.02 { self.down = false } else if !self.down { self.down = true; self.dir = -self.dir; self.since = 0.0 }       // a new stroke goes the other way
            let s = &mut self.strings[self.cur];
            let len = s.spec().length * 2f64.powf(-(self.stop as f64) / 12.0);
            if (self.place - self.placed).abs() > 0.002 * self.place {
                self.placed = self.place;
                s.set(len, self.place);
            }
            let beta = self.placed.min(0.5 * len) / len;
            // Schelleng's limit of force per m/s of bow speed; the string slips back at about speed / beta
            let per_speed = 2.0 * s.spec().impedance() / (beta * m.friction.drop(m.bow_speed * self.breath.max(0.05) / beta));
            let full = m.bow_speed.min(m.force_max / (m.force_part * per_speed));
            if d > 0.0 { self.breath = (self.breath + m.bow_accel / (full * STRING_FS)).min(self.asked) }
            let speed = full * self.breath;
            let force = (m.force_part * per_speed * speed).max(rest);
            self.since += 1.0;
            let keep = 1.0 - 1.0 / (m.finger_ms.max(1.0) * 1e-3 * STRING_FS);
            let mut x = s.step(Bow { speed: self.dir * speed, force, from_bridge: self.placed });
            for (i, o) in self.strings.iter_mut().enumerate() {
                if i != self.cur && self.ring[i] > 0 {
                    self.ring[i] -= 1;
                    if self.ring[i] == 0 { o.reset() } else {
                        x += o.step(Bow::default());
                        if self.fingered[i] { o.damp(keep) } else if m.open_ms > 0.0 { o.damp(1.0 - 1.0 / (m.open_ms * 1e-3 * STRING_FS)) }
                    }
                }
            }
            self.xi = (self.xi + 1) & 15;
            self.xh[self.xi] = x;
        }
        // to the output rate as the horns go (voice.rs): a mean over the steps of one sample, read along a cubic
        let w = (steps.round() as usize).clamp(2, 8);
        let z = |back: usize| -> f64 { (0..w).map(|i| self.xh[(self.xi + 32 - back - i) & 15]).sum::<f64>() / w as f64 };
        let (z0, z1, z2, z3) = (z(3), z(2), z(1), z(0));
        let t = self.phase;
        let y = z1 + 0.5 * t * (z2 - z0 + t * (2.0 * z0 - 5.0 * z1 + 4.0 * z2 - z3 + t * (3.0 * (z1 - z2) + z3 - z0)));
        if !(y.abs() < 1e6) {
            for s in self.strings.iter_mut() { s.reset() }
            self.xh = [0.0; 16];
            self.body.clear();
            return 0.0;
        }
        self.body.step(y) * self.model.gain
    }

    /// Semitones the string is scaled by now (spec `above` less `below`).
    fn scaled(&self) -> i32 { (12.0 * self.scale.log2()).round() as i32 }
    pub fn sounding_hz(&self) -> f64 { self.strings[self.cur].sounding_hz() * self.scale }
    pub fn sticking(&self) -> bool { self.strings[self.cur].sticking }
}
