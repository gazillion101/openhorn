//! Post chain after the physical model, at 48 kHz: what the VL calls Harmonic Enhancer, Dynamic Filter, EQ and
//! Resonator (see design_notes.md "How the VL makes blow harder → brighter"). Our own generic stages and settings.
//! Nothing here can stop the note sounding: these are the safe knobs.
//!   in → enhancer (waveshaper on the highs, driven by breath) → dynamic low-pass (opened by breath)
//!      → breath noise → high-pass + 5 peaking EQ bands → body resonator (3 short combs) → out
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

const SR: f64 = 48000.0;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct ChainParams {
    /// 0 bypasses the whole chain.
    pub enabled: bool,
    /// With the chain off, play the bare instrument as loud as the chain would be (the chain still runs, unheard, to
    /// be measured). For comparing by ear; off in files and offline renders, where the bare output is exact.
    #[serde(skip)]
    pub match_bare: bool,
    /// Enhancer: drive at no breath, extra drive at full breath, mix, and the high-pass before the shaper (Hz).
    pub enh_drive: f64,
    pub enh_drive_breath: f64,
    pub enh_wet: f64,
    pub enh_hpf_hz: f64,
    /// Dynamic low-pass: cutoff at no breath and at full breath (Hz), breath curve exponent, resonance Q.
    pub filt_lo_hz: f64,
    pub filt_hi_hz: f64,
    pub filt_curve: f64,
    pub filt_q: f64,
    /// Breath noise amount (0 = none).
    pub noise: f64,
    /// Air around the tone: noise that follows the tone's own level only, whatever the breath (a fujara's soft notes are
    /// as airy as its loud ones). 0 = none.
    #[serde(default)]
    pub air: f64,
    /// Rumble high-pass (Hz) and five EQ bands: [frequency Hz, gain dB, Q].
    pub hpf_hz: f64,
    pub eq: [[f64; 3]; 5],
    /// Body resonator: mix and feedback.
    pub res_wet: f64,
    pub res_fb: f64,
    /// Output gain after the chain.
    pub gain: f64,
    /// Dynamics: extra level range driven by breath, in dB. The output is turned down by this much at no breath and
    /// not at all at full breath, on top of what the model itself does (its own range is only about 8-10 dB).
    pub dyn_db: f64,
    /// Brighter as the breath swells: dB of tilt about swell_hz (above it up by half, below it down by half) for the breath standing twice as high as its own
    /// average over the last 3 s of playing (in proportion below that); darker by the same as it falls. A breath held at its average leaves the tone as it is.
    pub swell_db: f64,
    pub swell_hz: f64,
    /// Loudness against breath, set right: dB added at breath 0, 0.1, ... 1.0 (straight lines between). A preset fitted
    /// to a recording carries the correction that makes its loudness follow the breath by one rule (loudness.py).
    pub lvl_db: [f64; 11],
    /// Echo: mix, delay time (ms), feedback.
    pub echo_mix: f64,
    pub echo_ms: f64,
    pub echo_fb: f64,
    /// Reverb (stereo): mix, room size 0..1, damping 0..1.
    pub rev_mix: f64,
    pub rev_size: f64,
    pub rev_damp: f64,
}

impl Default for ChainParams {
    fn default() -> Self {
        ChainParams {
            enabled: true,
            match_bare: false,
            enh_drive: 0.2,
            enh_drive_breath: 40.0,
            enh_wet: 1.2,
            enh_hpf_hz: 400.0,
            filt_lo_hz: 350.0,
            filt_hi_hz: 18000.0,
            filt_curve: 2.0,
            filt_q: 0.9,
            noise: 0.02,
            air: 0.0,
            hpf_hz: 60.0,
            // low band lifts the fundamental of the low notes; a mid boost here made written C, E, F on alto sound a twelfth up
            eq: [[200.0, 5.0, 0.7], [600.0, -1.5, 1.2], [1800.0, 3.0, 1.2], [3200.0, 6.0, 1.2], [6500.0, 7.0, 0.9]],
            res_wet: 0.2,
            res_fb: 0.35,
            gain: 0.55,
            dyn_db: 10.0,
            swell_db: 0.0,
            swell_hz: 1500.0,
            lvl_db: [0.0; 11],
            echo_mix: 0.12,
            echo_ms: 330.0,
            echo_fb: 0.3,
            rev_mix: 0.22,
            rev_size: 0.72,
            rev_damp: 0.35,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn peaking(f: f64, gain_db: f64, q: f64) -> Biquad {
        let a = 10f64.powf(gain_db / 40.0);
        let w = 2.0 * PI * f.clamp(20.0, 20000.0) / SR;
        let al = w.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + al / a;
        Biquad { b0: (1.0 + al * a) / a0, b1: -2.0 * w.cos() / a0, b2: (1.0 - al * a) / a0, a1: -2.0 * w.cos() / a0, a2: (1.0 - al / a) / a0, z1: 0.0, z2: 0.0 }
    }
    fn highpass(f: f64) -> Biquad {
        let w = 2.0 * PI * f.clamp(10.0, 20000.0) / SR;
        let al = w.sin() / (2.0 * 0.707);
        let a0 = 1.0 + al;
        let c = w.cos();
        Biquad { b0: (1.0 + c) / 2.0 / a0, b1: -(1.0 + c) / a0, b2: (1.0 + c) / 2.0 / a0, a1: -2.0 * c / a0, a2: (1.0 - al) / a0, z1: 0.0, z2: 0.0 }
    }
    fn keep_state(mut self, old: &Biquad) -> Biquad {
        self.z1 = old.z1;
        self.z2 = old.z2;
        self
    }
    #[inline]
    fn run(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

const COMB_MS: [f64; 3] = [1.13, 1.71, 2.93];

// Freeverb-style reverb (Schroeder/Moorer: 8 damped combs + 4 allpasses per side), lengths for 48 kHz.
const RV_COMB: [usize; 8] = [1215, 1293, 1390, 1476, 1548, 1623, 1695, 1760];
const RV_AP: [usize; 4] = [605, 480, 371, 245];
const RV_SPREAD: usize = 25;

struct Reverb {
    comb: [[Vec<f64>; 8]; 2],
    ci: [[usize; 8]; 2],
    clp: [[f64; 8]; 2],
    ap: [[Vec<f64>; 4]; 2],
    ai: [[usize; 4]; 2],
}

impl Reverb {
    fn new() -> Reverb {
        Reverb {
            comb: [0, 1].map(|ch| RV_COMB.map(|n| vec![0.0; n + ch * RV_SPREAD])),
            ci: [[0; 8]; 2],
            clp: [[0.0; 8]; 2],
            ap: [0, 1].map(|ch| RV_AP.map(|n| vec![0.0; n + ch * RV_SPREAD])),
            ai: [[0; 4]; 2],
        }
    }
    #[inline]
    fn run(&mut self, x: f64, size: f64, damp: f64) -> (f64, f64) {
        let fb = 0.7 + 0.28 * size.clamp(0.0, 1.0);
        let d = 0.4 * damp.clamp(0.0, 1.0);
        let inp = x * 0.015;
        let mut out = [0.0f64; 2];
        for ch in 0..2 {
            let mut acc = 0.0;
            for k in 0..8 {
                let buf = &mut self.comb[ch][k];
                let i = self.ci[ch][k];
                let o = buf[i];
                self.clp[ch][k] = o * (1.0 - d) + self.clp[ch][k] * d;
                buf[i] = inp + self.clp[ch][k] * fb;
                self.ci[ch][k] = if i + 1 == buf.len() { 0 } else { i + 1 };
                acc += o;
            }
            for k in 0..4 {
                let buf = &mut self.ap[ch][k];
                let i = self.ai[ch][k];
                let b = buf[i];
                buf[i] = acc + b * 0.5;
                acc = b - acc;
                self.ai[ch][k] = if i + 1 == buf.len() { 0 } else { i + 1 };
            }
            out[ch] = acc;
        }
        (out[0], out[1])
    }
}

pub struct Chain {
    p: ChainParams,
    hp1: f64,
    enh_a: f64,
    svf: (f64, f64),
    hpf: Biquad,
    eq: [Biquad; 5],
    combs: [Vec<f64>; 3],
    comb_i: [usize; 3],
    comb_lp: [f64; 3],
    breath: f64,
    breath_slow: f64,
    swell_on: f64,
    swell_lp: f64,
    /// Values that cost a call to the maths library, kept with what they were worked out from: while the breath
    /// and the settings stay the same they are not worked out again (the same numbers, so the same sound).
    memo_g: ([f64; 4], f64),
    memo_lvl: (f64, f64),
    memo_swell: (f64, f64),
    memo_tilt: (f64, f64),
    env: f64,
    rng: u32,
    noise_bp: Biquad,
    /// The air noise's own low-pass (two poles at 1.8 kHz): the air around a flute's tone is a low rush, not a hiss.
    air_lp: (f64, f64),
    echo: Vec<f64>,
    echo_i: usize,
    echo_lp: f64,
    reverb: Reverb,
    /// Loudness match of the bare sound: weighting filter states, gated energies (bare, chain), gain in use.
    mw: [f64; 2],
    me: [f64; 2],
    mg: f64,
}

impl Chain {
    /// A fresh chain with the same settings: every filter, echo and reverb state cleared.
    pub fn cleared(&self) -> Chain {
        Chain::new(self.p.clone())
    }

    pub fn new(p: ChainParams) -> Chain {
        let mut c = Chain {
            p: ChainParams::default(),
            hp1: 0.0,
            enh_a: 0.0,
            svf: (0.0, 0.0),
            hpf: Biquad::default(),
            eq: [Biquad::default(); 5],
            combs: COMB_MS.map(|ms| vec![0.0; (ms * SR / 1000.0) as usize]),
            comb_i: [0; 3],
            comb_lp: [0.0; 3],
            breath: 0.0,
            breath_slow: 0.0,
            swell_on: 0.0,
            swell_lp: 0.0,
            memo_g: ([f64::NAN; 4], 0.0),
            memo_lvl: (f64::NAN, 0.0),
            memo_swell: (f64::NAN, 0.0),
            memo_tilt: (f64::NAN, 0.0),
            env: 0.0,
            rng: 0x1234_5678,
            noise_bp: Biquad::peaking(3000.0, 12.0, 0.7),
            air_lp: (0.0, 0.0),
            echo: vec![0.0; 2 * SR as usize],
            echo_i: 0,
            echo_lp: 0.0,
            reverb: Reverb::new(),
            mw: [0.0; 2],
            me: [0.0; 2],
            mg: 1.0,
        };
        c.set_params(p);
        c
    }

    pub fn set_params(&mut self, p: ChainParams) {
        self.enh_a = (-2.0 * PI * p.enh_hpf_hz.clamp(20.0, 20000.0) / SR).exp();
        self.hpf = Biquad::highpass(p.hpf_hz).keep_state(&self.hpf);
        for i in 0..5 {
            self.eq[i] = Biquad::peaking(p.eq[i][0], p.eq[i][1], p.eq[i][2]).keep_state(&self.eq[i]);
        }
        self.p = p;
    }

    /// One 48 kHz sample; `x` is the model output scaled to roughly ±0.3; `breath` is 0..1.
    #[inline]
    pub fn process(&mut self, x: f64, breath: f64) -> f64 {
        if !self.p.enabled {
            return x * self.p.gain;
        }
        self.effects(x, breath)
    }

    #[inline]
    fn effects(&mut self, x: f64, breath: f64) -> f64 {
        let p = &self.p;
        self.breath += 0.002 * (breath - self.breath);                      // ~10 ms
        let b = self.breath.clamp(0.0, 1.0);
        // enhancer: asymmetric soft clip of the high-passed signal, more drive with breath
        let lp = self.hp1 + (1.0 - self.enh_a) * (x - self.hp1);
        self.hp1 = lp;
        let hi = x - lp;
        let drive = p.enh_drive + p.enh_drive_breath * b;
        let shaped = ((drive * hi + 0.3).tanh() - 0.3f64.tanh()) / (1.0 + 0.15 * drive);
        let mut y = x + p.enh_wet * shaped;
        // dynamic low-pass (state-variable, trapezoidal), cutoff opened by breath
        let key = [b, p.filt_lo_hz, p.filt_hi_hz, p.filt_curve];
        if self.memo_g.0 != key {
            let fc = (p.filt_lo_hz * (p.filt_hi_hz / p.filt_lo_hz).powf(b.powf(p.filt_curve))).clamp(100.0, 20000.0);
            self.memo_g = (key, (PI * fc / SR).tan());
        }
        let g = self.memo_g.1;
        let k = 1.0 / p.filt_q.max(0.3);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let v1 = a1 * (self.svf.0 + g * (y - self.svf.1));
        let v2 = self.svf.1 + g * v1;
        self.svf = (2.0 * v1 - self.svf.0, 2.0 * v2 - self.svf.1);
        y = v2;
        // breath noise, following the breath and the signal's level
        self.env += 0.01 * (x.abs() - self.env);
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        let white = (self.rng >> 8) as f64 / 8388608.0 - 1.0;
        y += self.noise_bp.run(white) * p.noise * b * b * (0.1 + 2.0 * self.env);
        if p.air > 0.0 {
            let a = 1.0 - (-2.0 * PI * 1800.0 / SR).exp();
            self.air_lp.0 += a * (white - self.air_lp.0);
            self.air_lp.1 += a * (self.air_lp.0 - self.air_lp.1);
            y += self.air_lp.1 * p.air * self.env;
        }
        // EQ
        y = self.hpf.run(y);
        for q in self.eq.iter_mut() {
            y = q.run(y);
        }
        // brighter as the breath swells: a high shelf moved by the breath against its own slow average
        // (the average is taken over about 3 s of playing; rests do not count; the first 150 ms of playing set it)
        if b >= 0.02 {
            self.swell_on += 1.0 / SR;
            self.breath_slow += (b - self.breath_slow) / ((if self.swell_on < 0.15 { 0.03 } else { 3.0 }) * SR);
        }
        if p.swell_db != 0.0 {
            if self.memo_swell.0 != p.swell_hz { self.memo_swell = (p.swell_hz, 1.0 - (-2.0 * PI * p.swell_hz.clamp(100.0, 10000.0) / SR).exp()) }
            self.swell_lp += self.memo_swell.1 * (y - self.swell_lp);
            let db = (p.swell_db * (b - self.breath_slow) / self.breath_slow.max(0.1)).clamp(-12.0, 12.0);
            // a tilt: what is above the corner up by half, what is below down by half, so the level stays about where it was
            if self.memo_tilt.0 != db { self.memo_tilt = (db, 10f64.powf(db / 40.0)) }
            let g = self.memo_tilt.1;
            y = self.swell_lp / g + (y - self.swell_lp) * g;
        }
        // body resonator: three short damped combs
        let mut wet = 0.0;
        for i in 0..3 {
            let buf = &mut self.combs[i];
            let o = buf[self.comb_i[i]];
            self.comb_lp[i] += 0.4 * (o - self.comb_lp[i]);
            buf[self.comb_i[i]] = y + p.res_fb.clamp(0.0, 0.9) * self.comb_lp[i];
            self.comb_i[i] = (self.comb_i[i] + 1) % buf.len();
            wet += o;
        }
        let (i, f) = ((b * 10.0).floor().min(9.0) as usize, b * 10.0 - (b * 10.0).floor().min(9.0));
        let lvl = p.lvl_db[i] + (p.lvl_db[i + 1] - p.lvl_db[i]) * f;
        let e = (lvl - p.dyn_db * (1.0 - b)) / 20.0;
        if self.memo_lvl.0 != e { self.memo_lvl = (e, 10f64.powf(e)) }
        (y + p.res_wet * wet / 3.0) * p.gain * self.memo_lvl.1
    }
}

impl Chain {
    /// One 48 kHz sample, stereo: the mono chain, then echo, then reverb.
    #[inline]
    pub fn process_stereo(&mut self, x: f64, breath: f64) -> (f64, f64) {
        if !self.p.enabled && !self.p.match_bare {
            let dry = self.process(x, breath);
            return (dry, dry);
        }
        let dry = self.effects(x, breath);
        // echo: one tap with a darkened feedback
        let n = self.echo.len();
        let d = ((self.p.echo_ms.clamp(10.0, 1900.0) / 1000.0) * SR) as usize;
        let tap = self.echo[(self.echo_i + n - d) % n];
        self.echo_lp += 0.35 * (tap - self.echo_lp);
        self.echo[self.echo_i] = dry + self.p.echo_fb.clamp(0.0, 0.95) * self.echo_lp;
        self.echo_i = (self.echo_i + 1) % n;
        let y = dry + self.p.echo_mix * tap;
        let (l, r) = self.reverb.run(y, self.p.rev_size, self.p.rev_damp);
        let (l, r) = (y + self.p.rev_mix * l, y + self.p.rev_mix * r);
        if !self.p.match_bare {
            return (l, r);
        }
        // Loudness of the bare sound and of the chain's, both with the highs weighted up by 4 dB (as the ear does),
        // averaged over about 2 s of playing; silence is left out so that echo and reverb tails do not count.
        let bare = x * self.p.gain;
        let w = [bare, 0.5 * (l + r)];
        for i in 0..2 {
            self.mw[i] += 0.18 * (w[i] - self.mw[i]);                      // one pole at about 1.5 kHz
        }
        if self.env > 1e-4 {
            for i in 0..2 {
                let v = w[i] + 0.58 * (w[i] - self.mw[i]);
                self.me[i] += 1e-5 * (v * v - self.me[i]);
            }
        }
        if self.me[0] > 1e-12 {
            self.mg += 0.001 * ((self.me[1] / self.me[0]).sqrt().clamp(0.1, 10.0) - self.mg);
        }
        if self.p.enabled { (l, r) } else { (bare * self.mg, bare * self.mg) }
    }
}

/// Read chain settings from a JSON file; missing fields take their defaults.
pub fn load(path: &str) -> Result<ChainParams, String> {
    let s = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    serde_json::from_str(&s).map_err(|e| format!("{path}: {e}"))
}
