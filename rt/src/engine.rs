//! Cone alto physical model: port of synth/cone/alto.py `run` (v4: one-mass reed on a hard lay, conical bore
//! as a staggered finite-difference Webster line, sqrt(f) wall loss as 5 relaxation sections, tone holes,
//! bell radiation). Runs at 96 kHz. Addition over the Python reference: pads move over `pad_time` seconds
//! instead of instantly (pad_time = 0 reproduces the reference sample for sample).
use serde::Deserialize;
use std::f64::consts::PI;

pub const RHO: f64 = 1.2;
pub const C: f64 = 343.0;
pub const FS: f64 = 96000.0;
pub const DT: f64 = 1.0 / FS;
pub const DX: f64 = C * DT / 0.9;
/// Brassiness: samples kept, and the delay (samples) around which the sound leaving the bell is moved.
const BZ_N: usize = 2048;
const BZ_T0: f64 = 48.0;
const BZ_STEEP: f64 = 2.5;

/// Number type of the air column's state (pressures, flows, loss sections): double precision by default, so that the
/// engine matches the Python reference to rounding; single precision with the `single` feature, which is twice as
/// wide in SIMD and what small processors want. Everything else (reed, holes, bell end) stays in double precision.
#[cfg(not(feature = "single"))]
pub type Fl = f64;
#[cfg(feature = "single")]
pub type Fl = f32;

/// Speed of sound (m/s) and air density (kg/m^3) at `air_c` degrees Celsius. `C` and `RHO` are the values at 20 degrees;
/// the cell length `DX` does not change with temperature (alto.py `air`).
pub fn air(air_c: f64) -> (f64, f64) {
    let k = (273.15 + air_c) / 293.15;
    (C * k.sqrt(), RHO * (1.0 / k))
}
pub const R0: f64 = 6.0e-3;
pub const TAN: f64 = 0.032;
pub const T_HOLE: f64 = 4.0e-3;
/// Damping (Q) of the cone-tip resonances in the mouthpiece model (alto.py APEX_Q).
pub const APEX_Q: f64 = 30.0;
const WK_HZ: [f64; 5] = [60.0, 250.0, 1000.0, 4000.0, 12000.0];
const CK: [f64; 5] = [0.2588, 0.0897, 0.5224, 0.5058, 1.8241];

#[derive(Deserialize, Clone)]
pub struct Hole {
    pub node: usize,
    pub radius: f64,
}

#[derive(Deserialize, serde::Serialize, Clone, PartialEq, Debug)]
#[allow(non_snake_case)]
pub struct Params {
    pub fr: f64,
    pub pM: f64,
    pub a_lo: f64,
    pub a_phys: f64,
    pub wid: f64,
    pub g_pp: f64,
    pub g_mf: f64,
    pub g_ff: f64,
    pub H_pp: f64,
    pub H_mf: f64,
    pub H_ff: f64,
    pub qr_pp: f64,
    pub qr_mf: f64,
    pub qr_ff: f64,
    /// Voicing of vented (second-register) notes: factors on reed opening, lip damping and blowing pressure.
    #[serde(default = "one")]
    pub vent_h: f64,
    #[serde(default = "one")]
    pub vent_qr: f64,
    #[serde(default = "one")]
    pub vent_g: f64,
    /// Blowing pressure (as a fraction of the closing pressure) at which notes begin to speak. When set (> 0), the
    /// softest fifth of the breath's travel is spent just above it, where a real reed instrument plays its soft, dark
    /// notes: breath 0-`b_thr` rises to `g_thr`, `b_thr`-`b_pp` from `g_thr` to `g_pp`. 0 = the older straight line from zero to `g_pp`.
    #[serde(default)]
    pub g_thr: f64,
    /// Where on the breath's travel (0-1) the soft, medium and speaking points sit; loud is at 1. The breath a player
    /// actually uses is not spread evenly over the sensor's range (on the WX5 takes: median 0.65-0.85, a tenth below 0.35).
    #[serde(default = "b_thr_default")]
    pub b_thr: f64,
    #[serde(default = "b_pp_default")]
    pub b_pp: f64,
    #[serde(default = "b_mf_default")]
    pub b_mf: f64,
    /// Voicing of the lowest notes (below `low_below` on the horn, first register): factor on blowing pressure.
    #[serde(default = "one")]
    pub low_g: f64,
    /// The same for reed opening and lip damping on the lowest notes.
    #[serde(default = "one")]
    pub low_h: f64,
    #[serde(default = "one")]
    pub low_qr: f64,
    /// Notes on the horn below this one get the low-note voicing (first register only).
    #[serde(default = "low_default")]
    pub low_below: f64,
    /// Smoothing time of breath and lip (ms): how fast the mouth pressure can rise.
    #[serde(default = "four")]
    pub breath_ms: f64,
    /// Upper register, after the note has locked: the reed opening relaxes to `vent_open` times its tight starting
    /// value over `vent_settle_ms`. A player starts an upper note tight and then opens up; a fixed tight embouchure
    /// leaves the lowest upper-register notes dull, a fixed open one lets them drop an octave. 1.0 = no relaxing.
    /// Reed stiffness in Pa per metre of opening. 0 = old behaviour (closing pressure fixed at pM whatever the
    /// opening). > 0 = a physical reed: closing pressure = k_reed * opening, so a looser lip (larger opening) needs
    /// and takes more blowing pressure; g_* are then fractions of that closing pressure (gamma in the literature).
    #[serde(default)]
    pub k_reed: f64,
    /// > 0: the reed rolls onto the curved facing once it is half closed, so it stiffens progressively and never
    /// slams shut: spring force K*y up to half the opening, then K*h^2/(4*gap). 0 = linear spring with a hard stop.
    #[serde(default)]
    pub lay: f64,
    /// Turbulence in the jet through the reed gap: the flow fluctuates by this fraction (rms). The source of breath noise.
    #[serde(default)]
    pub reed_noise: f64,
    /// The breath heard as air: the turbulence of the flow through the reed's slit as a sound of its own, beside
    /// `reed_noise` (which wobbles the flow into the tube, is filtered by the tube and the output's low-pass like the
    /// tone, and dies with the tone). Its strength follows the flow through the slit as it is at each instant, to the
    /// power `air_law`, so it pulses with the reed and stays when the note is soft; it is heard from 1 to 7 kHz
    /// without the output's low-pass. In three recordings of tenors the sound between the harmonics above 2 kHz is
    /// 26 to 31 dB under the whole sound in soft and in loud playing alike, while the high harmonics fall 13 dB from
    /// loud to soft; ours had it 45 dB under when soft (owner, 2026-12-27, of a fitted tenor: "the original is airy,
    /// open. The fit is playing from a barrel"). `air`: the level, as a part of the flow. Ours, to confirm: all of it.
    #[serde(default)]
    pub air: f64,
    /// A player is not a machine: the pitch wanders by this many cents (rms), slowly (under some 10 Hz), and the breath
    /// with it by a two-hundredth of itself for each cent. In three recordings of tenors the pitch moves 1.8 to 2.1 cents
    /// from one 21 ms frame to the next (median); ours, given the same notes and breath, 0.5 to 0.8 (2026-12-27).
    /// Ours, to confirm: the amounts and the spectrum of the wander. 0: none.
    #[serde(default)]
    pub unsteady: f64,
    /// The breath that arrives is multiplied by this before the horn is blown (and held at 1): a reed fitted to a
    /// recording has the recording's loud playing at the top of its range, which a player's breath seldom reaches
    /// (a preset's "breath_gain" does the same for a preset, and multiplies with this). The fine-tuning table is
    /// read at the breath as it arrives. 1: as it is.
    #[serde(default = "one")]
    pub breath_gain: f64,
    #[serde(default = "one")]
    pub air_law: f64,
    /// Where the lip presses on the reed: the free length from the tip to the lip, as a fraction of the reference
    /// (the facing, where every other reed value was fitted). A reed tapers to its tip, so its stiffness goes as
    /// 1 / length^2 and its resonance as 1 / length; the lip's damping acts on a shorter lever (1 / length); and the
    /// reed feels the pressure and lets its air in over that shorter (or longer) span. 1 = the reference.
    #[serde(default = "one")]
    pub lip_pos: f64,
    /// The lip's place on the palm-key notes, as a factor on `lip_pos`: a player moves in towards the tip for them.
    #[serde(default = "one")]
    pub lip_palm: f64,
    /// > 1 (with `lay` 0): a reed that stiffens past half closure and does shut, at `lay_c` times the linear closing
    /// pressure (contact force growing with the square of the travel past half closure).
    #[serde(default)]
    pub lay_c: f64,
    /// Tip opening of the mouthpiece with no lip on the reed, m (0: not modelled, the facing curve then scales with
    /// the embouchure as before). With it, the lip's force is what brings the reed from this opening down to the
    /// opening played (`H_*`), along the facing curve; the reed then swings on the part of the curve it was pressed
    /// to, so a tighter lip means a stiffer reed that lands on the lay more gently.
    #[serde(default)]
    pub tip_open: f64,
    /// > 0: the reed meets the facing as in Colinot et al. 2021 (Acta Acustica 5, 33, eq. 4): a linear spring up to
    /// closure, then a contact force of `contact_kc` times the reed's stiffness times (travel past closure)^2 / opening;
    /// the reed beds into the facing (their value: 100). Replaces `lay` and `lay_c` when set.
    #[serde(default)]
    pub contact_kc: f64,
    /// Reed strength as reeds are sold, 2 (soft) to 4 (hard); 0 = the horn's own reed, taken as a 3. Each half
    /// strength is 10 % stiffer (`reed_factor`). The mouthpiece and the player's lungs stay (owner, 2026-12-11): the tip
    /// opening (`H_*`, `tip_open`) is unchanged and a breath gives the same blowing pressure in pascals, so a harder reed
    /// shuts at a higher pressure, needs more breath to speak and holds more at the top; a softer one speaks sooner and
    /// shuts sooner. (Fitted the other way, the tip closing to keep the shutting pressure, the reeds sounded alike.) The
    /// reed's mass stays, so its resonance rises as the square root; its give, the air volume it stands for at the top
    /// of the bore (the bore's `vmp`), falls as 1 / the factor. Ours, to confirm (2026-12-11): 10 % per half strength,
    /// the horn's own reed a 3, the mass unchanged.
    #[serde(default)]
    pub reed_strength: f64,
    /// The mouthpiece moved on the cork from where the horn was built: the air volume it adds at the top of the bore
    /// (m^3; negative = pushed in). Set by retuning after a change of reed (owner, 2026-12-11: retune as a player does).
    #[serde(default)]
    pub cork_dv: f64,
    /// The player's airway (throat and mouth) as one resonance between the lungs and the reed, which the reed's flow
    /// sets ringing: peak impedance (Pa s/m^3; 0 = none, the mouth a steady pressure as in every horn so far), its Q,
    /// and its frequency as a multiple of the note played (players tune it to the note for the top register; Chen,
    /// Smith & Wolfe 2008). Ours, to confirm (2026-12-11): an experiment, one mode, tuned on every note alike.
    #[serde(default)]
    pub tract_z: f64,
    #[serde(default)]
    pub tract_q: f64,
    #[serde(default)]
    pub tract_ratio: f64,
    /// Where the player starts tuning the airway (sounding Hz; 0 = on every note). Below it the airway is the
    /// untuned one of ordinary playing: `tract_z_low`, at the note + `tract_hz_low` (Chen, Smith & Wolfe: moderate
    /// peaks, some 150 Hz above the note; experts tune a strong one, 10-40 MPa s/m^3, just above the note only for the
    /// top register).
    #[serde(default)]
    pub tract_from_hz: f64,
    #[serde(default)]
    pub tract_z_low: f64,
    #[serde(default)]
    pub tract_hz_low: f64,
    #[serde(default = "one")]
    pub vent_open: f64,
    #[serde(default = "hundred")]
    pub vent_settle_ms: f64,
    /// A flute player's jet (used when the horn has an embouchure hole).
    #[serde(default)]
    pub jet: Jet,
    /// A brass player's lips (used when the horn is of a brass kind).
    #[serde(default)]
    pub lips: Lips,
}

/// A brass player's lips: one mass on a spring that the mouth pressure pushes open into the mouthpiece (an
/// outward-striking valve, as in Adachi and Sato 1996 and Velut and others 2017):
///   y'' + (w / q) y' + w^2 (y - h0) = (p_mouth - p_mouthpiece) / mu,   flow = width * max(y, 0) * sqrt(2 |dp| / rho).
/// The player tunes the lips to the note: w = 2 pi * ratio * the note's frequency.
#[derive(Deserialize, serde::Serialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Lips {
    /// Lip resonance as a part of the note's frequency. Lips that open outward sound a little above their own
    /// resonance, so this is under 1.
    pub ratio: f64,
    /// Quality factor of the lips' resonance.
    pub q: f64,
    /// Mass of the lips per area the pressure acts on, kg/m^2.
    pub mu: f64,
    /// Width of the opening between the lips, m.
    pub width: f64,
    /// Opening at rest, m.
    pub h0: f64,
    /// How the lips' mass grows for low notes: mu times (reference note / note's frequency) to this power, the
    /// reference being `mu_at` Hz. 0: one mass for all notes.
    pub mass_low: f64,
    pub mu_at: f64,
    /// How the blowing pressure rises with the note: the player's pressure times (note's frequency / `mu_at`) to this
    /// power. Brass players blow much harder for high notes.
    pub rise: f64,
    /// How the rest opening narrows for high notes: h0 times (`mu_at` / note's frequency) to this power.
    pub narrow: f64,
    /// Level balance, not physics: the output is scaled by (`mu_at` / note's frequency) to this power, to even out
    /// the range. The model's low notes are much weaker against its high ones than a played instrument's. 0: off.
    pub balance: f64,
    /// The tongue: below this mouth pressure (Pa) it holds the lips shut, and lets go when the pressure passes it, so
    /// a note starts with a kick instead of growing from nothing. It closes again below half of it. 0: no tongue.
    #[serde(default)]
    pub tongue: f64,
    /// The part of `tongue` below which it closes again (0: half). Near 1 the lips are let go and stopped at about the
    /// same pressure: a falling breath then does not pass, sounding, through the pressures where another resonance speaks.
    #[serde(default)]
    pub tongue_off: f64,
    /// A slur: at a change of note the blowing pressure at the lips falls by this part and comes back over `slur_ms`
    /// (time constant, ms). Players' mouthpiece pressure drops markedly in a lip slur (Logie 2013); without it a slur
    /// down across a resonance at a strong breath can stay on the upper one. 0: none. Ours.
    #[serde(default)]
    pub slur_dip: f64,
    #[serde(default)]
    pub slur_ms: f64,
    /// The start of a tongued note: the lips' resonance begins at this part of its value and reaches it over
    /// `attack_periods` periods of the note. Lips let go at their full tension buzz at their own pitch, well above the
    /// note, until the wave coming back from the horn pulls them down (measured: 1 to 3 semitones sharp for 40 to
    /// 150 ms); a player starts slacker. 0 or 1: off.
    #[serde(default)]
    pub attack: f64,
    #[serde(default = "twelve")]
    pub attack_periods: f64,
    /// The burst of a tongued note: when the tongue lets go, the lips are thrown open at the speed of an oscillation
    /// of this many rest openings, so the note starts at its size instead of growing into it. While it grows the
    /// model sounds a semitone above the note and snaps down when it is full (130 to 200 ms on a horn's low notes).
    /// Scaled by the square root of `mu_at` over the note's frequency: the low notes grow slowest. 0: off.
    #[serde(default)]
    pub kick: f64,
    /// The burst is for notes below this frequency (Hz), fading in over the octave under it. 0: all notes.
    #[serde(default)]
    pub kick_below: f64,
    /// A stretch of the horn's notes where the player sets the lips otherwise: [from Hz, to Hz, ratio]. Between the two
    /// frequencies `ratio` is this value. A horn in F slurred into its notes from C sharp 4 to A 4 with the ratio of the
    /// rest (0.9) sounds two pitches at once, some 22 Hz apart, and stays so until it leaves them; at 0.94 to 0.95 it
    /// does not (synth/tone_match/slur.py). None: one ratio for every note.
    #[serde(default)]
    pub band: Option<[f64; 3]>,
    /// Brassiness: a loud wave steepens on its way down the tube, because its crests travel faster than its troughs
    /// (the speed of a point of the wave is c + (gamma + 1) / 2 times the air's own speed there), and the tone gains
    /// high harmonics with level: the "brassy" sound of a loud trumpet or trombone (Hirschberg and others 1996).
    /// Here the sound leaving the bell is moved in time by what the forward wave at the start of the bell has gained
    /// over the tube before it: a crest of p Pa arrives L (gamma + 1) p / (2 gamma P0 c) early. What steepening sends
    /// back into the tube is left out. 1: as the physics gives; 0: off (a linear tube). Ours, to confirm (2026-12-07).
    #[serde(default)]
    pub brassy: f64,
    /// The lips meeting: when they are shut (opening below 0) they press on each other, a spring this many times the
    /// lips' own on top of it (Adachi and Sato 1996: 3), and their flesh damps the motion: quality factor `q_shut`
    /// while shut (Adachi and Sato: 0.5 shut against 3 open). 0: lips that pass through each other freely, as before.
    #[serde(default)]
    pub k_shut: f64,
    #[serde(default)]
    pub q_shut: f64,
    /// The depth (m) over which shut lips come to their full contact spring and damping; 0: at once, as Adachi and
    /// Sato have it. Ours.
    #[serde(default)]
    pub soft: f64,
    /// Lips open from the middle towards the corners: the opening's width is `width` times tanh(opening / `corner`),
    /// so a small opening is also a short one (area as the opening squared) and a large one has the full width (area
    /// as the opening). Measured on players: area as the opening to the power 1 (loud, low) to 2 (soft, high)
    /// (Bromage and others 2010); the width "grows quickly and then plateaus" (Copley and Strong 1996). After Vergez
    /// and Rodet 2001, who found it takes a false brightness out of the tone (no kink in the flow where the lips
    /// shut). m; 0: the full width at every opening.
    #[serde(default)]
    pub corner: f64,
    /// The air the lips themselves push: moving out into the mouthpiece they displace this area times their speed
    /// (m^2), a flow on top of the one between them. Measured on a trombone's B flat 2 at about 45% of the whole flow,
    /// leading it (Boutin and others 2015). 0: none.
    #[serde(default)]
    pub sweep: f64,
    /// The lips of Adachi and Sato 1996 ("Trumpet sound simulation using a two-dimensional lip vibration model"), used
    /// when `swing` is above 0: the lip is a flap of this length (m) hinged at the rim, that both swings out into the
    /// mouthpiece (x) and stretches across the opening (y), one mass on equal springs both ways. Its tip is at
    /// (x, y), the hinge at (0, swing), the two lips meet at y = 0, and the opening's area is 2 `width` y.
    ///   x'' = -(w/Q) x' - w^2 (x - fwd) + (2/m) width (swing - y) dp
    ///   y'' = -(w/Q) y' - w^2 (y - h0)  + (2/m) width (x dp + thick p_lip)      dp = mouth - mouthpiece
    /// p_lip is the pressure between the lips (Bernoulli: the mouth's less the air's 1/2 rho v^2), acting on the lips'
    /// faces, `thick` deep. Shut (y below 0): a spring `k_shut` times the lips' own more (theirs: 3) and quality factor
    /// `q_shut` (0.5; open: `q`, 3). The mass is `m_hz` / the lips' frequency (theirs: 1.5 / (2 pi)^2 = 0.038 kg Hz, a
    /// trumpet; after Elliott and Bowsher 1982, lips' mass falls as the note rises), w = 2 pi `ratio` times the note.
    /// The flow is the air between the lips (Bernoulli, with the jet's loss into the cup) and the air the lips sweep,
    /// width (x y' + (swing - y) x'). Unlike lips that only swing out, these sound on either side of the tube's
    /// resonance, as players do. `mu`, `mass_low` and `sweep` are not used; `h0` and `narrow` are y's rest place.
    #[serde(default)]
    pub swing: f64,
    #[serde(default)]
    pub thick: f64,
    #[serde(default)]
    pub fwd: f64,
    #[serde(default)]
    pub m_hz: f64,
    /// The player eases the lips as the breath rises: at the softest breath that sounds the lips' frequency is
    /// `ratio` times (1 + `ease`), at full breath `ratio`, in between as the mouth pressure stands between `ease_at`
    /// [0] and [1] (Pa, before `rise`). With one tension for all breaths these lips play some 40 cents flatter soft than
    /// loud; players hold the pitch through a crescendo, and the lips' frequency found from a played crescendo falls
    /// through it (Freour and others 2023). 0: one tension. Ours, to confirm (2026-12-18).
    #[serde(default)]
    pub ease: f64,
    #[serde(default)]
    pub ease_at: [f64; 2],
}

fn twelve() -> f64 {
    12.0
}

impl Default for Lips {
    fn default() -> Self {
        Lips { ratio: 0.9, q: 7.0, mu: 9.0, width: 12.0e-3, h0: 0.5e-3, mass_low: 1.0, mu_at: 233.0, rise: 1.0, narrow: 0.0, balance: 0.0, soft: 0.0, tongue: 0.0, tongue_off: 0.0, slur_dip: 0.0, slur_ms: 0.0, attack: 0.0, attack_periods: 12.0, kick: 0.0, kick_below: 0.0, brassy: 0.0, k_shut: 0.0, q_shut: 0.0, corner: 0.0, sweep: 0.0, swing: 0.0, thick: 0.0, fwd: 0.0, m_hz: 0.0, ease: 0.0, ease_at: [0.0, 0.0], band: None }
    }
}

fn half() -> f64 { 0.5 }
fn hundred() -> f64 {
    100.0
}

fn b_thr_default() -> f64 {
    0.05
}
fn b_pp_default() -> f64 {
    0.2
}
fn b_mf_default() -> f64 {
    0.6
}
fn low_default() -> f64 {
    56.0
}

fn four() -> f64 {
    4.0
}

fn one() -> f64 {
    1.0
}

#[derive(Deserialize, Clone)]
pub struct Vent {
    pub note: u8,
    pub node: usize,
    pub radius: f64,
    /// The vent's own acoustic length (its pip and both end corrections), m. Absent: a tone hole's (`t_hole` + 1.4 radius).
    #[serde(default)]
    pub len: Option<f64>,
    /// Friction of the air in the vent's narrow pip: the rate at which its flow dies, 1/s. For a pip of radius r at
    /// the frequency f it works against (the low register it spoils), sqrt(4 pi f nu) / r with nu the air's kinematic
    /// viscosity: some 130 /s for r = 1.25 mm at 150 Hz. Absent: a tone hole's (`a_lo` / radius, a few per second).
    #[serde(default)]
    pub loss: Option<f64>,
}

/// A buzzing membrane over a side hole (a dizi's dimo, a kazoo's skin; here the gnus fistula's): a thin skin that the
/// bore's pressure moves. It is a mass on a spring that stiffens as it stretches, which is where the buzz comes from.
#[derive(Deserialize, Clone, Copy)]
pub struct Membrane {
    /// Node of the bore the hole stands on.
    pub node: usize,
    /// Radius of the hole, m.
    pub radius: f64,
    /// The skin's own resonance when it moves little, Hz.
    pub hz: f64,
    /// Quality factor of that resonance.
    pub q: f64,
    /// Mass of the skin per area, kg/m^2 (a 10 micrometre skin: about 0.01).
    pub mass: f64,
    /// How slack the skin is: the displacement, m, at which stretching has doubled its stiffness. Smaller: more buzz.
    pub slack: f64,
    /// How much of the skin's motion the tube feels and the listener hears, 0 to 1 (0: no membrane).
    #[serde(default = "one")]
    pub amount: f64,
}

/// A flute's embouchure hole: a side hole near the stopped end that is always open, with the player's air jet across it.
/// The horn then has no reed: the tip of the bore (the cork) is closed.
#[derive(Deserialize, Clone)]
pub struct Embouchure {
    /// Node of the bore the hole stands on.
    pub node: usize,
    /// Radius of a round hole of the same area, m.
    pub radius: f64,
    /// Acoustic length of the hole: its chimney and the end corrections, with the lip covering part of it, m.
    pub length: f64,
    /// The part of the hole's acoustic length that the player's face adds outside it, m, at a factor of 1. Measured on a
    /// flautist it grows with the note played (P. Dickens, thesis, UNSW 2007: the radiation load of the hole, times
    /// 2.937 ln(MIDI note) - 11.628, from 0.4 at C4 to 1.8 at C sharp 7), as the lip covers more of the hole going up.
    /// The hole's whole length is `length` plus this times that factor for the note aimed at.
    #[serde(default)]
    pub lip_length: f64,
}

/// The air jet of a flute player, after the jet-drive models of Verge, Fabre and others: the jet leaves the lips,
/// is carried sideways by the air moving in the hole, grows as it travels, and feeds the hole alternately inside and
/// outside as it crosses the edge. The player holds the lip-to-edge distance so that the jet takes the same part of a
/// period to cross for every note.
#[derive(Deserialize, serde::Serialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Jet {
    /// Height and width of the lip opening, m.
    pub h: f64,
    pub b: f64,
    /// How the lip opening widens for low notes: its width is `b` from A4 up, and below A4 `b` times (440 / note's
    /// frequency) to this power, up to 2.2 times.
    /// Flute players open the lips wide for low notes and narrow them going up (Fletcher 1975: about 12 mm for loud
    /// low notes, 5 mm for soft high ones); without it the low register, blown gently, is much the quieter. 0: one width.
    pub widen: f64,
    /// How the blowing pressure rises with the note: as its frequency to this power (1: in proportion, Fletcher's
    /// 0.8 Pa per Hz; measured players are between 0.6 and 0.9). Below 1 the low notes are blown harder than in
    /// proportion and are louder.
    pub rise: f64,
    /// Lip-to-edge distance the player may use, m, and the part of the note's period the jet takes to cross it.
    /// The player's settings scale that part: the "reed opening" of a breath or register (Params::H_*, vent_h), read
    /// as 1 at 1 mm, and the lip (a flute player rolls and reaches to bend a note and to change register).
    /// Level balance, not physics: the output is scaled by (440 / note's frequency) to this power, to even out the
    /// registers. The model's low register is weaker against the top than a played flute's. 0: off.
    pub balance: f64,
    pub w_min: f64,
    /// How the lips draw back for low notes: below A4 the nearest distance is `w_min` times (440 / note's frequency)
    /// to this power (never beyond `w_max`). A longer jet drives the tube harder: a fuller low register. 0: one distance.
    pub reach: f64,
    pub w_max: f64,
    pub phase: f64,
    /// Speed at which a disturbance travels along the jet, as a fraction of the jet's speed.
    pub conv: f64,
    /// Growth of the jet's displacement per metre travelled, times the jet height (dimensionless, about 0.4).
    pub growth: f64,
    /// A jet only amplifies slow disturbances: those faster than `cut` x (jet speed / jet height) / 2 pi die out along
    /// it (two first-order sections). This is what keeps a flute on its low resonances. 0: every frequency grows alike.
    pub cut: f64,
    /// Where the player aims the jet: degrees from the line through the lips and the edge, positive into the hole
    /// (0: straight at the edge). At the edge the jet's centre is off by the lip-to-edge distance times the tangent of
    /// this. Aimed off the edge, the two half-cycles differ: the even harmonics of a flute's tone. Too far off, the
    /// jet misses the edge and the note stops.
    pub angle: f64,
    /// How the aim moves with the note: the angle is `angle` at A4, times (note's frequency / 440) to this power
    /// elsewhere, between a third and three times `angle`. A player does not hold one aim over the whole range: on a
    /// Persian ney recorded for us (2026-12-26) the low register has almost no even harmonics and the upper register
    /// clear ones, which one angle cannot give (straight at the edge the half-cycles are alike; off it they differ).
    /// Ours, to confirm: the form. 0: one aim for every note.
    #[serde(default)]
    pub turn: f64,
    /// The mouth around the blown end: a Persian ney is held between the upper front teeth, half inside the mouth,
    /// with the upper lip over its end, so the jet and the edge are in the front of the mouth and not in the open
    /// air. That space is in the model as a volume of air (`mouth_v`, m^3) between the embouchure hole and an opening
    /// under the lip (`mouth_a`, m^2, of acoustic length `mouth_l`, m) through which the sound leaves: the hole's
    /// flow, and the jet's own, go into the volume, the opening's flow comes out of it and is what is heard from
    /// that end. Its pressure stands against the blowing pressure, so the jet's speed follows it (the player's
    /// mouth coupled to the jet as a pressure on its speed, not as a resonator in series: Auvray, Ernoult, Terrien,
    /// Lagree, Fabre and Vergez, Acta Acustica 101, 2015). The volume and the opening are a resonator of their own
    /// (c / 2 pi x sqrt(mouth_a / (mouth_v x mouth_l))) and, below it, more length on the hole: a ney blown with the
    /// lips sounds a semitone higher than between the teeth (K. van den Doel, persianney.com).
    /// Ours, to confirm (2026-12-26): the mouth as one volume and one opening; nobody has published this embouchure
    /// as a model or measured it. `mouth_v` 0: the open air, as a flute.
    #[serde(default)]
    pub mouth_v: f64,
    #[serde(default)]
    pub mouth_a: f64,
    #[serde(default)]
    pub mouth_l: f64,
    /// How far the jet's thickness follows its speed: when the speed changes by a part x of itself, the jet leaves
    /// the lips thicker by `swell` x of its height, and that swelling travels to the edge at twice the speed of the
    /// sideways wave, growing two thirds as fast (Auvray and others 2015, eq. 12-17: 4/5, at 0.8 and 0.4 of the
    /// jet's speed, growing 0.2 and 0.3 per height). A jet that is thicker on one half-cycle than on the other
    /// feeds the two sides unequally: even harmonics, up to 20 dB more or less by the phase between the mouth's
    /// pressure and the tube's in their measurements. 0: a jet of one thickness.
    #[serde(default)]
    pub swell: f64,
    /// How the jet's turbulence grows with its speed: `noise` is the turbulence at a Reynolds number of 1000 (jet
    /// speed x `h` / 1.5e-5 m^2/s), times (Reynolds number / 1000)^`gust` elsewhere (held within 1/10 to 10 times). A
    /// faster jet is more turbulent, so the upper registers, blown harder, carry more air than the low one: a soft
    /// Persian ney's low register is nearly free of it (tone 24 dB over the air between the harmonics, the octave
    /// above 16 dB, owner's recording, 2026-12-26). Ours, to confirm: the power law. 0: the same part at every speed.
    #[serde(default)]
    pub gust: f64,
    /// The air is not a steady hiss: its level drifts. In a soft Persian ney held in the teeth the sound above 2.5 kHz
    /// (air, hardly any harmonics) strays from what the tone's level would give by 4.6 dB (rms) when smoothed over a
    /// quarter of a second, and by no more than a steady noise does from one 21 ms frame to the next (owner, of a fit
    /// with a steady noise: "in the original the noise is NOT steady. In our model it is constant"; of a first
    /// form of this that moved within 4 and 40 ms: "the noise is very harsh"; 2026-12-27). Here the turbulence's
    /// strength is a slow random walk held around 1: two parts, one keeping its value some 0.25 s and one some
    /// 1.2 s, as the exponent of this many nepers (rms), the mean left where it was. Ours, to confirm: the form and
    /// the two times; what moves it in a player (the lips, the aim) is not modelled. 0: a steady noise.
    #[serde(default)]
    pub burst: f64,
    /// Effective distance between the two sources at the edge, as a factor on (4 / pi) sqrt(2 h W).
    pub delta: f64,
    /// Vena contracta of the flow separating at the edge (vortex shedding loss).
    pub vena: f64,
    /// Turbulence of the jet: its flow fluctuates by this fraction (rms).
    pub noise: f64,
    /// A fixed delay, s, in the loop besides the jet's crossing (found by playing: about 0.14 ms on the chindinkalu's
    /// window). The player's crossing time is `phase` of the period less this. 0: none (the flutes).
    #[serde(default)]
    pub lag: f64,
    /// How the jet's gain falls for slow waves: two high-pass poles at this times (jet speed / `h`), rad/s. 0: off.
    #[serde(default)]
    pub hp: f64,
    /// Not physics: how firmly the player holds the overtone aimed at, as the quality factor of a resonance at the
    /// note on the jet's wave. Without it an overtone flute's note depends on the details of the attack. 0: off.
    #[serde(default)]
    pub focus: f64,
    /// Effective length of the windway, m: the air in it has inertia, so the jet's speed follows the blowing pressure
    /// by the unsteady Bernoulli equation, rho l dU/dt + rho U^2 / 2 = p (Verge 1995; Ernoult 2016, who finds the
    /// jet's rise limited to 3-11 ms by it). 0: the jet follows the pressure at once (a flute player's lips).
    /// The wave on the jet as an average over its transit: a raised cosine this part of the delay to each side of it
    /// (1: from no delay to twice the delay). Takes out waves shorter than the lip-to-edge distance without putting
    /// the longer ones out of step, as `cut` does. 0: off.
    /// Ours, to confirm (2026-12-17): the published models have no such limit; they keep only a pipe's first few resonances.
    #[serde(default)]
    pub smooth: f64,
    /// How much more the jet amplifies a faster wave (with `smooth`): the gain is times 1 + steep (2 f tau)^2, f the
    /// wave's frequency and tau the delay. A jet's growth rate rises with the frequency up to a wavelength of a few
    /// jet thicknesses (de la Cuadra 2005); this is what lets the upper register win over the lower on pinched notes.
    /// Ours, to confirm (2026-12-17): the form and the number. 0: the same gain for all waves.
    #[serde(default)]
    pub steep: f64,
    #[serde(default)]
    pub channel: f64,
    /// The jet as a source of flow into the window: this part of (jet speed x `h` x `b`) is fed in between the
    /// window and the tube (2/3: a Poiseuille profile leaving a long windway). When the breath comes on, the rising
    /// flow raises the pressure under the window and sets the tube ringing before the jet's wave has grown: the start
    /// of a recorder's note (Verge 1995, ch. 3; Ernoult 2016, eq. 4.4-4.9). 0: off.
    /// Below 0: a jet blown from the lips across an open hole (a flute, a ney) has no windway to say what part of it
    /// goes in. There the part is the one the edge sends inside with the jet at rest, which the model has already:
    /// the edge splits the jet by where its centre stands against it (the tanh of the drive below), and at rest the
    /// centre is off the edge by the lip-to-edge distance times the tangent of the aim; so half of (1 + tanh(that
    /// offset / the jet's half-width)) of the jet's flow enters, about 0.8 to 1 for an aim of 3 degrees into the
    /// hole. The alternating part of that split is the drive itself (two sources `delta` apart); this is the
    /// part that does not alternate, and it only acts while the jet's speed changes: when the breath comes on.
    /// Without it a flute's note had to grow from the turbulence alone and began 35 to 45 dB under itself, 20 to
    /// 45 ms before it was heard (owner, 2026-12-27, of every instrument: the starts are late; "What's the physics
    /// here?!"). Ours, to confirm (2026-12-27): that the share at rest is the right one for the pulse, and the
    /// mouth (`mouth_v`), which still takes the whole jet: the share entering the pipe is not taken off it there,
    /// so this must stay 0 with a mouth.
    #[serde(default)]
    pub flow: f64,
}

impl Default for Jet {
    fn default() -> Jet {
        Jet { h: 1.0e-3, b: 10.0e-3, widen: 0.0, rise: 1.0, balance: 0.0, w_min: 3.0e-3, reach: 0.0, w_max: 12.0e-3, phase: 0.2, conv: 0.4, growth: 0.4, cut: 0.3, angle: 2.0, delta: 1.0, vena: 0.6, noise: 0.02, lag: 0.0, hp: 0.0, focus: 0.0, channel: 0.0, flow: 0.0, smooth: 0.0, steep: 0.0, turn: 0.0, mouth_v: 0.0, mouth_a: 0.0, mouth_l: 0.0, swell: 0.0, gust: 0.0, burst: 0.0 }
    }
}

#[derive(Deserialize, Clone)]
pub struct Model {
    pub n_cells: usize,
    pub holes: Vec<Hole>,
    #[serde(default)]
    pub vents: Vec<Vent>,
    /// Named setups of this horn: another mouthpiece, reed and player on the same tube. Each is {"params": the reed and
    /// player values that differ (in this horn's own units, not the alto's), "model": the values a preset's "model" may
    /// set}. A preset takes one by name ("setup"); with none the horn is as the file has it (bank::with_setup).
    #[serde(default)]
    pub setups: std::collections::BTreeMap<String, serde_json::Value>,
    /// Tuning table: cents each note on the horn (49, 50, …) sounds off; the voice corrects it by resizing the horn.
    #[serde(default)]
    pub tune: Vec<f64>,
    /// Optional fine tuning, for keyboards and controllers that cannot bend the pitch: the cents each note on the horn
    /// (49, 50, …) sounds off at each of `fine_breaths` (0..1, rising), as measured on this horn. Used only when the
    /// player switches fine tuning on; the horn itself is not changed.
    #[serde(default)]
    pub fine_breaths: Vec<f64>,
    #[serde(default)]
    pub fine_cents: Vec<Vec<f64>>,
    /// "real": a saxophone fingered by its keywork (spec/WxControl.agda `keyed`): some holes stand closed and some
    /// notes are forks. Absent: one more hole opens for each semitone (the horns up to 2026-12-14).
    #[serde(default)]
    pub keys: Option<String>,
    /// Mouthpiece model: 0 = a plain volume equal to the missing cone tip; n = the tip as its first n resonances
    /// plus the remaining volume (alto.py y_mouthpiece), which keeps octaves and twelfths aligned for every fingering.
    #[serde(default)]
    pub apex: usize,
    /// Jet loss at the holes: pressure drop = hole_nl * rho * v|v| (alto.py hole_nl). Negligible in wide tone holes,
    /// large in a narrow register vent. 0 = off (models up to v4).
    #[serde(default)]
    pub hole_nl: f64,
    /// An open tone hole radiates: its outer end is the end inertance (0.6 radius) in parallel with rho c / its area,
    /// as the bell's (alto.py's end). false = a plain inertance, no radiation loss (models up to tenor v6).
    /// Fitted to UNSW's measured tenor impedance (synth/cone/measured/unsw_tenor.py), 2026-12-11.
    #[serde(default)]
    pub hole_rad: bool,
    /// A closed tone hole's air is reached through a lossy throat (the pad's seat, felt, leather): a resistance in
    /// series with the closed chimney, given as the loss tangent it makes at 300 Hz (resistance x 2 pi 300 Hz x the
    /// chimney's compliance). 0 = a lossless volume added to the bore (models up to tenor v6). Fitted to UNSW's
    /// measured tenor impedance: about 0.4. Ours, to confirm (2026-12-11).
    #[serde(default)]
    pub closed_loss: f64,
    /// Output level of this model relative to the v4 alto (1.0), so that models are equally loud at full breath.
    #[serde(default = "one")]
    pub out_gain: f64,
    /// Milliseconds a flute player takes to move the jet (lips, pressure, aim) to a new note. 0: at once.
    #[serde(default)]
    pub jet_ms: f64,
    /// Milliseconds a hole takes to open or close, when the horn sets it: a bare finger on a hole is slower and
    /// softer than a sprung pad. None: the caller's (3 ms).
    #[serde(default)]
    pub finger_ms: Option<f64>,
    /// The sound of the pads (owner, 2026-12-16): a pad moving over its tone hole sweeps air, and this part of it goes
    /// into the bore at the hole (the rest escapes sideways). The bore answers with a soft pitched pop, also when
    /// nobody blows. The pad is taken as wide as the hole and lifting 0.6 of its radius. 0: silent pads.
    /// Ours, to confirm (2026-12-16): the lift and the default part are estimates, not measurements.
    #[serde(default)]
    pub pad_pop: f64,
    /// How far open a half-open hole is (kaval, ney): the part of its area left by the finger.
    #[serde(default = "half")]
    pub half_open: f64,
    /// How far open a recorder's pinched thumb hole is (the chart's half-closed thumb, hole 7 from the foot): a narrow
    /// crack, where a half-holed finger hole (`half_open`) is about half open. None: as `half_open`.
    #[serde(default)]
    pub thumb_open: Option<f64>,
    /// A hole held part open loses as a hole of that area does: its air moves faster (the loss of its jet and its
    /// friction go up). Off: as a full hole pushed on by part of the pressure (the first recorders).
    #[serde(default)]
    pub part_loss: bool,
    /// Fixed output low-pass (Hz), from the fit: the bell beams its highs and the listener is off its axis. 0 = off.
    #[serde(default)]
    pub out_lp_hz: f64,
    /// Temperature of the air in the bore, degrees Celsius (spec/HornFile.agda: 0 to 45; none given = 20).
    #[serde(default = "air0")]
    pub air_c: f64,
    /// Bell end correction as a fraction of the end radius (spec/HornFile.agda: 0.05 to 1; none given = 0.61).
    #[serde(default = "end0")]
    pub end_corr: f64,
    /// Direction of the listener, degrees from the bore's axis (spec/HornFile.agda: 0 to 180; none given = 90, where
    /// every hole and the bell are heard at once). 0 looks back along the tube from beyond the bell.
    #[serde(default = "listen0")]
    pub listen_deg: f64,
    /// Cells from the tip over which the reed feels the pressure and lets its flow in (spec/HornFile.agda; none given
    /// = 1, a point reed at the tip).
    #[serde(default = "span1")]
    pub reed_span: usize,
    /// Semitones this horn sounds above the alto with the same fingering (spec/HornFile.agda: a soprano 7, a tenor -5;
    /// none given = 0). The fingerings and note numbers on the horn are the alto's.
    #[serde(default)]
    pub pitch: i32,
    /// Kind of instrument (spec/WxControl.agda `Kind`; none given = a saxophone). It decides the fingerings: which
    /// notes the horn has, how many tone holes, and the interval between its registers. On a clarinet the notes on
    /// the horn are those of the clarinet in B flat, and `pitch` is counted against that instrument.
    #[serde(default)]
    pub kind: crate::control::Kind,
    /// A flute's embouchure hole and jet (none: a reed instrument).
    #[serde(default)]
    pub embouchure: Option<Embouchure>,
    /// A buzzing membrane over a side hole (none: no membrane).
    #[serde(default)]
    pub membrane: Option<Membrane>,
    /// Semitones the file's tube is larger than the horn it describes (0: its true size). The engine plays it that
    /// much faster, which is the same horn with every dimension smaller: a way to a small horn that the grid would
    /// draw too coarsely (the gnus fistula is the alto recorder's tube with 7 here).
    #[serde(default)]
    pub oversize: i32,
    /// An overtone flute (kind chindinkalu): the open pipe's fundamental, Hz, as the tube sounds it. The player
    /// aims the jet at multiples of half of it (spec/WxControl.agda `overtone`). None: not such a horn.
    #[serde(default)]
    pub fundamental_hz: Option<f64>,
    /// An overtone flute whose breath chooses the harmonic through the jet itself (spec/WxControl.agda, "the breath
    /// chooses by the physics"), not through the bands of `blown`: the key sets the pipe's length so that this harmonic
    /// of it is the key's note. A fujara: the harmonic that speaks at a medium breath; a kalyuka: 1, the pipe's own
    /// note, which speaks at a quiet one. None: the banded rule. Needs `fundamental_hz`.
    #[serde(default)]
    pub free_blow: Option<f64>,
    /// Voicing: decibels added to each note's level, from the lowest note up (measured by playing). Empty: none.
    #[serde(default)]
    pub level_db: Vec<f64>,
    /// The player's embouchure for single notes on the horn, where the shared one fails (the changeover between two
    /// register vents): factors on blowing pressure, reed opening and lip damping. Notes not named get 1.
    #[serde(default)]
    pub note_voicing: Vec<NoteEmb>,
    /// The same for an overtone flute, by the harmonic of the pipe that sounds (the 1st first): its harmonics differ in
    /// strength, and the breath moves among them.
    #[serde(default)]
    pub harm_db: Vec<f64>,
    /// Bore. Default: the v1-v10 cone (alto.py BORE).
    #[serde(default = "bore0")]
    pub bore: Bore,
    pub params: Params,
    /// A bowed string instrument (rt/src/string.rs, spec/Strings.agda). Its file gives only this part (and `note`,
    /// `out_gain`): there is no air column, and the fields above are then those of a placeholder horn that is never
    /// blown (`Model::parse`).
    #[serde(default)]
    pub bowed: Option<crate::string::BowedModel>,
}

/// Shape of the air column (alto.py `bore_arrays`, `mouthpiece`).
#[derive(Deserialize, Clone)]
#[serde(untagged)]
pub enum Bore {
    /// A straight cone: radius at the mouthpiece end (m), tangent, tone-hole chimney height incl. the pad's end correction (m).
    Cone([f64; 3]),
    /// Any tube: radius at the n_cells + 1 nodes and at the n_cells cell centres (m); the mouthpiece as the length (m)
    /// and volume (m^3) of the cone tip it stands for; chimney height (m).
    /// `t_hole` is the acoustic length of an open hole (chimney plus the pad's end correction); `t_closed` the height
    /// of air a closed hole adds (the chimney alone; default `t_hole`).
    Profile { rp: Vec<f64>, rh: Vec<f64>, x0: f64, vmp: f64, t_hole: f64, #[serde(default)] t_closed: Option<f64> },
}

fn span1() -> usize {
    crate::control::DEFAULT_REED_SPAN
}

fn end0() -> f64 {
    crate::control::DEFAULT_END as f64 / 1000.0
}

fn listen0() -> f64 {
    crate::control::DEFAULT_LISTEN as f64
}

fn air0() -> f64 {
    crate::control::DEFAULT_AIR as f64 / 10.0
}

fn bore0() -> Bore {
    Bore::Cone([R0, TAN, T_HOLE])
}

impl Params {
    /// Stiffness of the reed chosen against the horn's own (`reed_strength`): 1.1 per half strength from a 3.
    pub fn reed_factor(&self) -> f64 {
        if self.reed_strength <= 0.0 { 1.0 } else { 1.1f64.powf((self.reed_strength - 3.0) / 0.5) }
    }

    /// The settings as played with the reed chosen (`reed_strength`): stiffness and resonance up; the player's
    /// pressures, given as fractions of the closing pressure (`g_*`, `g_thr`), scaled down to stay the same in pascals.
    /// The same settings when the horn's own reed is chosen.
    pub fn as_played(&self) -> Params {
        let f = self.reed_factor();
        let mut p = self.clone();
        if f != 1.0 {
            p.k_reed *= f;
            p.pM *= f;
            p.fr *= f.sqrt();
            p.g_pp /= f;
            p.g_mf /= f;
            p.g_ff /= f;
            p.g_thr /= f;
        }
        p
    }
}

impl Model {
    /// The same horn on a grid `coarse` times as coarse (as near as a whole number of cells allows), for an engine
    /// that takes that many fewer steps (Engine::new_at) -> the horn and its cell length. The tube's radius is read
    /// off the fine one; holes, vents and openings move to the nearest coarse node (up to half a coarse cell from
    /// where they were, which a tuning table made on the fine grid does not know).
    /// Can an engine `coarse` times as coarse carry this horn? Not when its reed's resonance is too high for the longer
    /// time step (the soprano's reed, at 7.5 kHz, is at 48 kHz: every note came out wrong).
    pub fn coarse_ok(&self, coarse: f64) -> bool {
        coarse == 1.0 || self.params.lips.swing > 0.0 || self.embouchure.is_some() || 2.0 * PI * self.params.fr * DT * coarse < 0.8
    }

    pub fn regrid(&self, coarse: f64) -> (Model, f64) {
        if coarse == 1.0 { return (self.clone(), DX) }
        let n = self.n_cells;
        let n2 = ((n as f64 / coarse).round() as usize).max(8);
        let k = n as f64 / n2 as f64;                               // fine cells in a coarse one
        let at = |i: usize| ((i as f64 / k).round() as usize).min(n2);
        let mut m = self.clone();
        m.n_cells = n2;
        if let Bore::Profile { rp, rh, .. } = &mut m.bore {
            // nodes and cell centres together: the radius every half cell
            let fine: Vec<f64> = (0..=2 * n).map(|i| if i % 2 == 0 { rp[i / 2] } else { rh[i / 2] }).collect();
            let r = |x: f64| { let x = (2.0 * x).clamp(0.0, (2 * n) as f64); let i = (x.floor() as usize).min(2 * n - 1); fine[i] + (fine[i + 1] - fine[i]) * (x - i as f64) };
            let (rp2, rh2): (Vec<f64>, Vec<f64>) = ((0..=n2).map(|i| r(i as f64 * k)).collect(), (0..n2).map(|i| r((i as f64 + 0.5) * k)).collect());
            *rp = rp2;
            *rh = rh2;
        }
        for h in m.holes.iter_mut() { h.node = at(h.node) }
        for v in m.vents.iter_mut() { v.node = at(v.node) }
        if let Some(e) = m.embouchure.as_mut() { e.node = at(e.node) }
        if let Some(b) = m.membrane.as_mut() { b.node = at(b.node) }
        m.reed_span = ((self.reed_span as f64 / k).round() as usize).max(1);
        (m, DX * k)
    }

    /// The horn's top note. Saxophone: 76 with the 15 tone holes of the first register, one more for each palm-key
    /// hole. Clarinet: 82.
    pub fn top(&self) -> u8 {
        crate::control::top_note(self.kind, self.holes.len())
    }

    pub fn load(path: &str) -> Result<Model, String> {
        let s = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        Model::parse(&s, path)
    }

    /// A horn from the text of a horn file; `path` only names it in error messages.
    pub fn parse(s: &str, path: &str) -> Result<Model, String> {
        let mut val: serde_json::Value = serde_json::from_str(s).map_err(|e| format!("{path}: {e}"))?;
        if val.get("bowed").is_some() && val.get("n_cells").is_none() {
            // a string file: the rest of a Model is a placeholder horn, never blown
            let mut stub: serde_json::Value = serde_json::from_str(include_str!("../alto_v9.json")).expect("placeholder horn");
            if let (Some(o), Some(st)) = (val.as_object(), stub.as_object_mut()) { for (k, v) in o { st.insert(k.clone(), v.clone()); } }
            val = stub;
        }
        let m: Model = serde_json::from_value(val).map_err(|e| format!("{path}: {e}"))?;
        if let Some(b) = &m.bowed {
            if !b.valid() { return Err(format!("{path}: not a valid string instrument (spec/Strings.agda: the instrument's four strings, lowest first, each naming its open note; lengths, masses and bowing within reason)")) }
        }
        if !m.valid() {
            return Err(format!("{path}: not a valid horn (spec/HornFile.agda: a saxophone's 15 to 20 or a clarinet's 18 tone holes from the bell upward, holes and vents inside the bore, radius tables of n_cells + 1 and n_cells entries, air between 0 and 45 degrees, bell end correction between 0.05 and 1)"));
        }
        // not yet a rule of the spec (HornFile.agda, "to confirm"): a membrane stands inside the bore and can move
        if let Some(mb) = &m.membrane {
            if mb.node > m.n_cells || !(mb.radius > 0.0 && mb.hz > 0.0 && mb.q > 0.0 && mb.mass > 0.0 && mb.slack > 0.0) || !(0.0..=1.0).contains(&mb.amount) || !(0..=24).contains(&m.oversize) {
                return Err(format!("{path}: a membrane must stand inside the bore, with positive radius, resonance, quality factor, mass and slack and an amount from 0 to 1"));
            }
        }
        if m.note_voicing.len() > 128 || m.note_voicing.iter().any(|e| !e.valid()) { return Err(format!("{path}: a note's embouchure factors lie between 0.3 and 3")) }
        if m.level_db.len() > 64 || m.harm_db.len() > 64 || m.level_db.iter().chain(m.harm_db.iter()).any(|d| !(d.abs() <= 30.0)) { return Err(format!("{path}: the level table has at most 64 entries of at most 30 dB")) }
        if m.fundamental_hz.map_or(false, |f| !(f > 10.0 && f < 2000.0)) { return Err(format!("{path}: the fundamental must be between 10 and 2000 Hz")) }
        if m.free_blow.map_or(false, |h| !(1.0..=16.0).contains(&h) || m.fundamental_hz.is_none()) { return Err(format!("{path}: free_blow is a harmonic from 1 to 16 and needs fundamental_hz")) }
        if !(0..=24).contains(&m.oversize) { return Err(format!("{path}: oversize must be 0 to 24 semitones")) }
        Ok(m)
    }

    /// The horn-file rule of spec/HornFile.agda.
    pub fn valid(&self) -> bool {
        // the lips' band (spec/HornFile.agda, the brass): from < to, both positive, ratio 0.5 to 1.5
        if let Some([lo, hi, r]) = self.params.lips.band { if !(lo > 0.0 && lo < hi && (0.5..=1.5).contains(&r)) { return false } }
        let (rp, rh) = match &self.bore {
            Bore::Cone(_) => (0, 0),
            Bore::Profile { rp, rh, .. } => (rp.len(), rh.len()),
        };
        let holes: Vec<usize> = self.holes.iter().map(|h| h.node).collect();
        let vents: Vec<usize> = self.vents.iter().map(|v| v.node).collect();
        ({
            // the embouchure hole is judged as a vent is: inside the bore (spec/HornFile.agda)
            let mut vents = vents;
            if let Some(e) = &self.embouchure { vents.push(e.node) }
            crate::control::horn_valid(self.kind, self.n_cells, rp, rh, &holes, &vents)
        }) && crate::control::air_valid((self.air_c * 10.0).round() as i64)
            && crate::control::end_valid((self.end_corr * 1000.0).round() as i64)
            && crate::control::listen_valid(self.listen_deg.round() as i64)
            && crate::control::pitch_valid(self.pitch as i64)
            && crate::control::reed_span_valid(self.n_cells, self.reed_span)
    }
}

/// What the player does at one instant: mouth pressure (Pa), reed rest opening (m), reed/lip damping.
#[derive(Clone, Copy, Debug)]
pub struct Drive {
    pub pm: f64,
    pub h: f64,
    pub qr: f64,
    /// Free length of the reed against its reference (Params::lip_pos).
    pub lip_pos: f64,
}

pub struct Engine {
    /// Speed of sound and air density at the horn's air temperature.
    c: f64,
    rho: f64,
    n: usize,
    sh: Vec<f64>,
    rh: Vec<f64>,
    cap_base: Vec<f64>,
    cap: Vec<f64>,
    /// The first cell's volume as built, and the reed's give in it (the bore's vmp): Params::reed_strength, cork_dv.
    cap0: f64,
    vmp: f64,
    sig: Vec<f64>,
    hnode: Vec<usize>,
    /// Listening direction other than square-on: travel-time delay (whole samples, fraction) of each hole and, last,
    /// of the bell; `ring` holds what has left the horn and not yet reached the listener.
    ldel: Vec<(usize, f64)>,
    ring: Vec<f64>,
    rpos: usize,
    n_tone: usize,
    kind: crate::control::Kind,
    vent_notes: Vec<u8>,
    reed_span: usize,
    hb: Vec<f64>,
    lh: Vec<f64>,
    hvol: Vec<f64>,
    /// Open-hole radiation (Model::hole_rad): end inertance and radiation resistance per hole, the flow through the end
    /// inertance, and the decay per step of that flow toward the hole's (exp(-DT R/L)).
    h_le: Vec<f64>,
    h_ul: Vec<f64>,
    h_dec: Vec<f64>,
    /// Closed-hole loss (Model::closed_loss): the throat's resistance per hole and the chimney's pressure.
    c_r: Vec<f64>,
    c_p: Vec<f64>,
    target: Vec<bool>,
    /// A tone hole held half open (a kaval's or a ney's note between two holes), and how far open that is.
    half: Option<usize>,
    /// Every pad is where its fingering wants it and none is moving air: the pads need no look this step. Any change
    /// of fingering clears it; a step that finds no pad to move sets it.
    pads_rest: bool,
    goals: Option<(u8, u8)>,
    real_keys: bool,
    half_open: f64,
    thumb_open: f64,
    part_loss: bool,
    open: Vec<f64>,
    uh: Vec<f64>,
    /// Air a pad sweeps into the bore over its whole travel (m^3), per hole (Model::pad_pop); and that flow now.
    pad_vol: Vec<f64>,
    /// The part of that air that goes into the bore (Model::pad_pop; the app's slider changes it while playing).
    pub pad_pop: f64,
    pad_u: Vec<f64>,
    p: Vec<Fl>,
    u: Vec<Fl>,
    z: [Vec<Fl>; 5],
    acc: Vec<Fl>,
    /// The time step (s), its inverse, the cell length (m), and the brass's wave delay in steps: 1 / 96000, 96000,
    /// DX and BZ_T0 unless the engine was made coarser (new_at).
    dt: f64,
    fs: f64,
    dx: f64,
    bz_t0: f64,
    /// Values that change only with the note aimed at or a setting, kept instead of worked out at every step (a power,
    /// an exponential or a tangent each): the key each was worked out for, then the value. NaN: not yet.
    memo_f: f64,
    jm: [f64; 4],
    bm: [f64; 3],
    tongue_memo: (f64, f64),
    c_open: Vec<f64>,
    c_e: Vec<f64>,
    c_cc: Vec<f64>,
    c_ccdt: Vec<f64>,
    /// Per tone hole, worked out once (and again when a setting changes): its friction, 1 / its inertance, and
    /// 1 / the inertance without the end's. A division for each, at every step and for every open hole, before.
    hole_memo: bool,
    h_fric: Vec<f64>,
    h_ilh: Vec<f64>,
    h_ili: Vec<f64>,
    /// The processor has AVX2 (found once, when the engine is made).
    #[cfg(target_arch = "x86_64")]
    avx2: bool,
    inv_rh: Vec<Fl>,
    s1: Vec<Fl>,
    s2: Vec<Fl>,
    kcap: Vec<Fl>,
    nl: Vec<f64>,
    a_kp: Vec<f64>,
    a_dtl: Vec<f64>,
    a_r: Vec<f64>,
    aq: Vec<f64>,
    ap: Vec<f64>,
    wk: [f64; 5],
    y: f64,
    v: f64,
    ul: f64,
    last: f64,
    rr: f64,
    lr: f64,
    wr: f64,
    pm_close: f64,
    k_reed: f64,
    lay: f64,
    reed_noise: f64,
    air: f64,
    air_law: f64,
    /// The breath's air as sound this step (Params::air), before the voice's band filter.
    pub air_out: f64,
    rs_air: u64,
    /// How much of the reed noise sounds now (1: all). The voice lowers it at the bottom of the breath: the hiss of air
    /// grows much faster than the flow, and a controller at rest (breath not quite 0) would hiss on between notes.
    pub noise_gain: f64,
    rs: i64,
    lay_c: f64,
    tip_open: f64,
    contact_kc: f64,
    a_lo: f64,
    /// Each hole's own friction rate where its file gives one (Vent::loss).
    vloss: Vec<Option<f64>>,
    a_phys: f64,
    wid: f64,
    pad_step: f64,
    pub resets: u32,
    /// Flute: the embouchure hole (node, area, inertance, loss) and the jet's state.
    emb: Option<Embouchure>,
    lips: Lips,
    brass: bool,
    /// Brassiness (Lips::brassy): node where the bell begins, seconds a Pa of forward wave gains over the tube before
    /// it, samples from there to the end; what left the bell and the forward wave there, kept to be read moved in time.
    bz_j: usize,
    bz_k: f64,
    bz_tf: f64,
    bz_rad: Vec<f64>,
    bz_p: Vec<f64>,
    bz_t: i64,
    bz_s: f64,
    ly: f64,
    lv: f64,
    /// The lips' swing (Lips::swing): place and speed along the tube.
    lx: f64,
    lvx: f64,
    /// The flow between the lips at the last step.
    lu: f64,
    /// How far open the far end is, 1 open to 0 stopped by a finger, and where it is going.
    end_open: f64,
    end_goal: f64,
    /// The membrane, its displacement and velocity (m, m/s) and the flow it takes from the bore.
    pub mem: Option<Membrane>,
    mx: f64,
    mv: f64,
    mu_flow: f64,
    /// The tongue is holding the lips shut.
    held: bool,
    /// Seconds since the tongue let go (Lips::attack).
    since_tongue: f64,
    /// The part of the blowing pressure a slur is taking away just now (Lips::slur_dip).
    dip: f64,
    /// The player's tongue is on the reed (or the lips) now, whatever the pressure: no air passes, a sounding note stops,
    /// and pressure builds in the mouth; let go, the reed springs open against it and the note speaks at once, as a
    /// tongued note does, instead of growing from nothing out of a rising breath. Set by a player of keys (Voice::set_tongue).
    pub tongue_on: bool,
    /// A volume flow (m^3/s) added to the reed's at the top of the bore: for measuring the horn's input impedance
    /// with the reed held shut (`zin_engine`). 0 in playing.
    lip_probe: [f64; 5],
    pub probe_u: f64,
    /// A pressure (Pa) added in the window's branch of a jet-blown horn, where the jet's own push acts: for measuring
    /// what the jet sees, the flow through the window per pressure across it (`yjet`). 0 in playing.
    pub probe_pe: f64,
    /// The player's airway (Params::tract_z): peak impedance, Q, frequency / note; its state (x' = p_tract).
    tract: (f64, f64, f64),
    tract_low: (f64, f64, f64),
    tr_x: f64,
    tr_p: f64,
    /// How far the tongue still holds the reed shut (1 held, 0 free), and how fast it comes away once let go (ms):
    /// a tongue peels off the reed over a few milliseconds; snapped off at once, the burst throws a low note into a higher register.
    tongue_hold: f64,
    pub tongue_ms: f64,
    jet_goal: f64,
    jet_glide: f64,
    jet_first: bool,
    jet: Jet,
    e_area: f64,
    e_l: f64,
    e_u: f64,
    e_q: f64,
    /// The jet's speed (m/s) when the windway has inertia (Jet::channel), and the jet's flow one step ago.
    e_uj: f64,
    e_qj: f64,
    /// The mouth around the blown end (Jet::mouth_v): its pressure, Pa, and the flow out under the lip, m^3/s.
    m_p: f64,
    m_q: f64,
    /// The part of that flow carried by the opening's own air (the rest passes as the sound it radiates).
    m_qm: f64,
    /// The jet's speed averaged over some 20 ms, and the swelling it left the lips with, sample by sample (Jet::swell).
    e_ubar: f64,
    /// The air's drift (Jet::burst): its own random numbers, and the two parts of the walk.
    b_rs: i64,
    b_fast: f64,
    b_slow: f64,
    e_hist_b: Vec<f64>,
    /// The jet's speed as it left the lips, sample by sample: with a mouth around the edge it reaches the edge later.
    e_hist_uj: Vec<f64>,
    e_lp: [f64; 2],
    e_hp: [f64; 2],
    e_bp: [f64; 2],
    e_bp2: [f64; 2],
    /// Two overtones held at once (Hz), instead of the one at the jet's note: a fujara between two harmonics.
    pub jet_pair: Option<(f64, f64)>,
    e_hist: Vec<f64>,
    e_pos: usize,
    /// Frequency of the note the player aims the jet at, Hz (on this horn at its own size).
    pub jet_f: f64,
}

/// The air column's two loops over its cells, each a function of its own: as parameters the slices are known to the
/// compiler not to overlap, and it turns the loops into SIMD without checks (inside `step` it did not). Each cell's
/// arithmetic and its order are as they were, so the numbers are the same; `_avx2` is the same code compiled for
/// vectors twice as wide (no fused multiply-add). In single precision on ARM the products are fused (see below).
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn flow_cells(u: &mut [Fl], acc: &mut [Fl], z: [&mut [Fl]; 5], s1: &[Fl], s2: &[Fl], ir: &[Fl], pl: &[Fl], pr: &[Fl], ck: [Fl; 5], wkdt: [Fl; 5], ka: Fl) {
    let n = u.len();
    let [z0, z1, z2, z3, z4] = z;
    let (acc, z0, z1, z2, z3, z4, s1, s2, ir, pl, pr) = (&mut acc[..n], &mut z0[..n], &mut z1[..n], &mut z2[..n], &mut z3[..n], &mut z4[..n], &s1[..n], &s2[..n], &ir[..n], &pl[..n], &pr[..n]);
    for i in 0..n {
        // the five loss sections on the old flow, then the flow (u_new = s1 u - s2 (p[i+1] - p[i]) - DT a_phys acc / r)
        let ui = u[i];
        let mut a: Fl = 0.0;
        #[cfg(not(all(feature = "single", target_arch = "aarch64")))]
        {
            let dq = ui - z0[i]; a += ck[0] * dq; z0[i] += wkdt[0] * dq;
            let dq = ui - z1[i]; a += ck[1] * dq; z1[i] += wkdt[1] * dq;
            let dq = ui - z2[i]; a += ck[2] * dq; z2[i] += wkdt[2] * dq;
            let dq = ui - z3[i]; a += ck[3] * dq; z3[i] += wkdt[3] * dq;
            let dq = ui - z4[i]; a += ck[4] * dq; z4[i] += wkdt[4] * dq;
            acc[i] = a;
            u[i] = ui * s1[i] - s2[i] * (pr[i] - pl[i]) - ka * a * ir[i];
        }
        // Single precision on ARM: each product and its sum in one fused step (one rounding, not two). A tenth to a
        // fifth less time in this loop's horn, and a difference inside what single precision itself makes (held alto
        // notes: pitch within 0.001 cents, each harmonic within 0.02 dB). Not in double precision, which is the
        // reference build and must match synth/cone/alto.py to rounding; not on x86 until it is tied to the
        // processor's own instruction (without it a fused multiply-add is a slow library call).
        #[cfg(all(feature = "single", target_arch = "aarch64"))]
        {
            let dq = ui - z0[i]; a = ck[0].mul_add(dq, a); z0[i] = wkdt[0].mul_add(dq, z0[i]);
            let dq = ui - z1[i]; a = ck[1].mul_add(dq, a); z1[i] = wkdt[1].mul_add(dq, z1[i]);
            let dq = ui - z2[i]; a = ck[2].mul_add(dq, a); z2[i] = wkdt[2].mul_add(dq, z2[i]);
            let dq = ui - z3[i]; a = ck[3].mul_add(dq, a); z3[i] = wkdt[3].mul_add(dq, z3[i]);
            let dq = ui - z4[i]; a = ck[4].mul_add(dq, a); z4[i] = wkdt[4].mul_add(dq, z4[i]);
            acc[i] = a;
            u[i] = (-(ka * a)).mul_add(ir[i], (-s2[i]).mul_add(pr[i] - pl[i], ui * s1[i]));
        }
    }
}
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn flow_cells_base(u: &mut [Fl], acc: &mut [Fl], z: [&mut [Fl]; 5], s1: &[Fl], s2: &[Fl], ir: &[Fl], pl: &[Fl], pr: &[Fl], ck: [Fl; 5], wkdt: [Fl; 5], ka: Fl) {
    flow_cells(u, acc, z, s1, s2, ir, pl, pr, ck, wkdt, ka)
}
#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[target_feature(enable = "avx2")]
#[allow(clippy::too_many_arguments)]
unsafe fn flow_cells_avx2(u: &mut [Fl], acc: &mut [Fl], z: [&mut [Fl]; 5], s1: &[Fl], s2: &[Fl], ir: &[Fl], pl: &[Fl], pr: &[Fl], ck: [Fl; 5], wkdt: [Fl; 5], ka: Fl) {
    flow_cells(u, acc, z, s1, s2, ir, pl, pr, ck, wkdt, ka)
}
#[inline(always)]
fn pressure_cells(p: &mut [Fl], k: &[Fl], ua: &[Fl], ub: &[Fl]) {
    let n = p.len();
    let (k, ua, ub) = (&k[..n], &ua[..n], &ub[..n]);
    #[cfg(not(all(feature = "single", target_arch = "aarch64")))]
    for i in 0..n { p[i] -= k[i] * (ub[i] - ua[i]) }
    #[cfg(all(feature = "single", target_arch = "aarch64"))]
    for i in 0..n { p[i] = (-k[i]).mul_add(ub[i] - ua[i], p[i]) }
}
#[inline(never)]
fn pressure_cells_base(p: &mut [Fl], k: &[Fl], ua: &[Fl], ub: &[Fl]) { pressure_cells(p, k, ua, ub) }
#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[target_feature(enable = "avx2")]
unsafe fn pressure_cells_avx2(p: &mut [Fl], k: &[Fl], ua: &[Fl], ub: &[Fl]) { pressure_cells(p, k, ua, ub) }

impl Engine {
    /// The pressure in the top cell of the bore (Pa), where the reed is.
    pub fn p0(&self) -> f64 { self.p[0] as f64 }
    /// Time steps per second (96000 unless made coarser) and the time step.
    pub fn fs(&self) -> f64 { self.fs }
    pub fn dt(&self) -> f64 { self.dt }
    /// For measuring (bin/lipprobe): mouth pressure, pressure in the mouthpiece, the lips' opening, the flow between them,
    /// and the forward wave where the bell begins (Pa, Pa, m, m^3/s, Pa), as of the last step.
    pub fn lip_probe(&self) -> [f64; 5] { self.lip_probe }
    /// The flow through the window or embouchure hole, m^3/s, outward.
    pub fn window_flow(&self) -> f64 { self.e_u }

    pub fn new(m: &Model, pad_time: f64) -> Engine { Engine::new_at(m, pad_time, 1.0) }

    /// The engine on a grid `coarse` times as coarse in space and in time (1: the horn's file as it is, at 96 kHz; 2:
    /// at 48 kHz with cells twice as long, some four times less work, and less exact: Model::regrid).
    pub fn new_at(m: &Model, pad_time: f64, coarse: f64) -> Engine {
        let (regridded, dx) = m.regrid(coarse);
        let m = &regridded;
        // the same share of the stability limit as at 96 kHz; at `coarse` 1 the very same numbers
        let (dt, fs) = if coarse == 1.0 { (DT, FS) } else { (dx * 0.9 / C, C / (dx * 0.9)) };
        let bz_t0 = BZ_T0 * fs / FS;
        let n = m.n_cells;
        let (c, rho) = air(m.air_c);
        let (rp, rh, x0, vmp, t_hole, t_closed): (Vec<f64>, Vec<f64>, f64, f64, f64, f64) = match &m.bore {
            Bore::Cone([r0, tan, th]) => (
                (0..=n).map(|i| r0 + tan * i as f64 * dx).collect(),
                (0..n).map(|i| r0 + tan * (i as f64 + 0.5) * dx).collect(),
                r0 / tan,
                PI * r0 * r0 * (r0 / tan) / 3.0,
                *th,
                *th,
            ),
            Bore::Profile { rp, rh, x0, vmp, t_hole, t_closed } => {
                assert!(rp.len() == n + 1 && rh.len() == n, "bore profile: need n_cells + 1 node radii and n_cells cell radii (Model::valid)");
                (rp.clone(), rh.clone(), *x0, *vmp, *t_hole, t_closed.unwrap_or(*t_hole))
            }
        };
        let sp: Vec<f64> = rp.iter().map(|r| PI * r * r).collect();
        let sh: Vec<f64> = rh.iter().map(|r| PI * r * r).collect();
        let mut cap_base: Vec<f64> = sp.iter().map(|s| s * dx).collect();
        cap_base[0] = vmp + sp[0] * dx / 2.0;
        let (mut a_kp, mut a_dtl, mut a_r) = (Vec::new(), Vec::new(), Vec::new());
        for k in 1..=m.apex {
            let av = vmp * 6.0 / (PI * PI * (k * k) as f64);
            let wn = k as f64 * PI * c / x0;
            let al = rho * c * c / (wn * wn * av);
            a_kp.push(av);
            a_dtl.push(al);
            a_r.push(wn * al / APEX_Q);
            cap_base[0] -= av;
        }
        cap_base[n] = sp[n] * dx / 2.0;
        let nh = m.holes.len() + m.vents.len();
        let hb: Vec<f64> = m.holes.iter().map(|h| h.radius).chain(m.vents.iter().map(|v| v.radius)).collect();
        let sho: Vec<f64> = hb.iter().map(|b| PI * b * b).collect();
        let vlen: Vec<Option<f64>> = m.holes.iter().map(|_| None).chain(m.vents.iter().map(|v| v.len)).collect();
        let vloss: Vec<Option<f64>> = m.holes.iter().map(|_| None).chain(m.vents.iter().map(|v| v.loss)).collect();
        let lh: Vec<f64> = (0..nh).map(|j| rho * vlen[j].unwrap_or(t_hole + 1.4 * hb[j]) / sho[j]).collect();
        let pad_vol: Vec<f64> = (0..nh).map(|j| if j < m.holes.len() { std::f64::consts::PI * hb[j] * hb[j] * 0.6 * hb[j] } else { 0.0 }).collect();
        // closed tone holes add their chimney volume; closed vents are taken as sealed flush (no volume)
        let hvol: Vec<f64> = (0..nh).map(|j| if j < m.holes.len() { sho[j] * t_closed } else { 0.0 }).collect();
        let nl: Vec<f64> = (0..nh).map(|j| m.hole_nl * rho / (sho[j] * sho[j] * lh[j])).collect();
        let h_le: Vec<f64> = (0..nh).map(|j| if m.hole_rad { rho * 0.6 * hb[j] / sho[j] } else { 0.0 }).collect();
        let h_dec: Vec<f64> = (0..nh).map(|j| if m.hole_rad { (-dt * (rho * c / sho[j]) / h_le[j]).exp() } else { 1.0 }).collect();
        let c_r: Vec<f64> = (0..nh).map(|j| if m.closed_loss > 0.0 && hvol[j] > 0.0 {
            m.closed_loss / (2.0 * PI * 300.0 * hvol[j] / (rho * c * c)) } else { 0.0 }).collect();
        let a = rp[n];
        let se = PI * a * a;
        let mut e = Engine {
            n,
            dt, fs, dx, bz_t0,
            sig: rh.iter().map(|r| m.params.a_lo / r).collect(),
            sh,
            rh,
            cap: cap_base.clone(),
            cap0: cap_base[0],
            vmp,
            cap_base,
            hnode: m.holes.iter().map(|h| h.node).chain(m.vents.iter().map(|v| v.node)).collect(),
            ring: Vec::new(),
            ldel: Vec::new(),
            rpos: 0,
            n_tone: m.holes.len(),
            kind: m.kind,
            vent_notes: m.vents.iter().map(|v| v.note).collect(),
            reed_span: m.reed_span.clamp(1, n.max(2) - 1),
            hb,
            lh,
            hvol,
            h_ul: vec![0.0; nh],
            h_le,
            h_dec,
            c_p: vec![0.0; nh],
            c_r,
            target: vec![false; nh],
            half: None,
            pads_rest: false,
            goals: None,
            real_keys: m.keys.as_deref() == Some("real") && m.kind == crate::control::Kind::Saxophone,
            half_open: m.half_open,
            thumb_open: m.thumb_open.unwrap_or(m.half_open),
            part_loss: m.part_loss,
            open: vec![0.0; nh],
            uh: vec![0.0; nh],
            pad_vol,
            pad_pop: m.pad_pop.max(0.0),
            pad_u: vec![0.0; nh],
            p: vec![0.0; n + 1],
            u: vec![0.0; n],
            z: std::array::from_fn(|_| vec![0.0; n]),
            acc: vec![0.0; n],
            memo_f: f64::NAN, jm: [0.0; 4], bm: [0.0; 3], tongue_memo: (f64::NAN, 0.0), c_open: vec![f64::NAN; nh], c_e: vec![0.0; nh], c_cc: vec![0.0; nh], c_ccdt: vec![0.0; nh], hole_memo: false, h_fric: Vec::new(), h_ilh: Vec::new(), h_ili: Vec::new(),
            #[cfg(target_arch = "x86_64")]
            avx2: std::env::var_os("OPENHORN_NO_AVX2").is_none() && is_x86_feature_detected!("avx2"),
            inv_rh: Vec::new(),
            s1: Vec::new(),
            s2: Vec::new(),
            kcap: Vec::new(),
            nl,
            aq: vec![0.0; a_kp.len()],
            ap: vec![0.0; a_kp.len()],
            a_kp,
            a_dtl,
            a_r,
            wk: WK_HZ.map(|f| 2.0 * PI * f),
            y: 0.0,
            v: 0.0,
            ul: 0.0,
            last: 0.0,
            rr: rho * c / se,
            lr: rho * m.end_corr * a / se,
            c,
            rho,
            wr: 2.0 * PI * m.params.fr,
            pm_close: m.params.pM,
            k_reed: m.params.k_reed,
            lay: m.params.lay,
            reed_noise: m.params.reed_noise,
            air: m.params.air,
            air_law: m.params.air_law,
            air_out: 0.0,
            rs_air: 987654321,
            noise_gain: 1.0,
            rs: 12345,
            lay_c: m.params.lay_c,
            tip_open: m.params.tip_open,
            contact_kc: m.params.contact_kc,
            a_lo: m.params.a_lo,
            vloss,
            a_phys: m.params.a_phys,
            wid: m.params.wid,
            pad_step: { let t = m.finger_ms.map_or(pad_time, |ms| ms / 1000.0); if t > 0.0 { dt / t } else { 2.0 } },
            resets: 0,
            emb: m.embouchure.clone(),
            lips: m.params.lips.clone(),
            brass: m.kind.brass(),
            bz_j: 0, bz_k: 0.0, bz_tf: 0.0, bz_rad: vec![0.0; BZ_N], bz_p: vec![0.0; BZ_N], bz_t: 0, bz_s: -bz_t0,
            ly: m.params.lips.h0,
            lv: 0.0,
            lx: m.params.lips.fwd,
            lvx: 0.0,
            lu: 0.0,
            end_open: 1.0,
            end_goal: 1.0,
            mem: m.membrane.clone(),
            mx: 0.0,
            mv: 0.0,
            mu_flow: 0.0,
            held: false,
            since_tongue: 1.0,
            dip: 0.0,
            lip_probe: [0.0; 5],
            tongue_on: false,
            probe_u: 0.0,
            probe_pe: 0.0,
            tract: (m.params.tract_z, m.params.tract_q, m.params.tract_ratio),
            tract_low: (m.params.tract_from_hz, m.params.tract_z_low, m.params.tract_hz_low),
            tr_x: 0.0,
            tr_p: 0.0,
            tongue_hold: 0.0,
            tongue_ms: 4.0,
            jet_goal: 440.0,
            jet_glide: if m.jet_ms > 0.0 { dt / (m.jet_ms / 1000.0) } else { 0.0 },
            jet_first: true,
            jet: m.params.jet.clone(),
            e_area: m.embouchure.as_ref().map_or(0.0, |x| PI * x.radius * x.radius),
            e_l: m.embouchure.as_ref().map_or(1.0, |x| rho * x.length / (PI * x.radius * x.radius)),
            e_u: 0.0,
            e_q: 0.0,
            e_uj: 0.0,
            e_qj: 0.0,
            m_p: 0.0,
            m_q: 0.0,
            m_qm: 0.0,
            e_ubar: 0.0,
            b_rs: 987654321,
            b_fast: 0.0,
            b_slow: 0.0,
            e_hist_b: vec![0.0; if m.embouchure.is_some() { 4096 } else { 0 }],
            e_hist_uj: vec![0.0; if m.embouchure.is_some() { 4096 } else { 0 }],
            e_lp: [0.0; 2],
            e_hp: [0.0; 2],
            e_bp: [0.0; 2],
            e_bp2: [0.0; 2],
            jet_pair: None,
            e_hist: vec![0.0; if m.embouchure.is_some() { 4096 } else { 0 }],
            e_pos: 0,
            jet_f: 440.0,
        };
        e.inv_rh = e.rh.iter().map(|r| (1.0 / r) as Fl).collect();
        e.s1 = e.sig.iter().map(|s| ((1.0 - 0.5 * dt * s) / (1.0 + 0.5 * dt * s)) as Fl).collect();
        e.s2 = (0..n).map(|i| (dt / (rho * dx) * e.sh[i] / (1.0 + 0.5 * dt * e.sig[i])) as Fl).collect();
        e.kcap = vec![0.0; n + 1];
        e.refresh_caps();
        for i in 0..=n {
            e.kcap[i] = (dt * rho * c * c / e.cap[i]) as Fl;
        }
        e.set_listen(m.listen_deg);
        if e.brass {
            // the bell begins where the tube, going towards the end, is last no wider than 1.5 times its usual width
            let mut r: Vec<f64> = e.rh.clone();
            r.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let med = r[r.len() / 2];
            e.bz_j = (0..n).rev().find(|&i| e.rh[i] <= 1.5 * med).unwrap_or(0).min(n - 1);
            e.bz_k = e.bz_j as f64 * dx * 2.4 / (2.0 * 1.4 * 101325.0 * c);
            e.bz_tf = (n - e.bz_j) as f64 * dx / c / dt;
        }
        e
    }

    fn refresh_caps(&mut self) {
        for j in 0..self.hnode.len() {
            self.cap[self.hnode[j]] = self.cap_base[self.hnode[j]];
        }
        for j in 0..self.hnode.len() {
            if self.c_r[j] == 0.0 { self.cap[self.hnode[j]] += (1.0 - self.open[j]) * self.hvol[j] }      // holes may share a node
        }
        if !self.kcap.is_empty() {
            for j in 0..self.hnode.len() {
                self.kcap[self.hnode[j]] = (self.dt * self.rho * self.c * self.c / self.cap[self.hnode[j]]) as Fl;
            }
        }
    }

    /// Fingering: the `n_open` tone holes nearest the bell are open; `vent_for` is the note on the horn, which opens
    /// the register vent that serves it (spec/WxControl.agda `ventOf`).
    /// `instant` skips the pad travel (start-up).
    /// A recorder's fingering: bit j of `closed` closes tone hole j (counted from the bell), bit j of `half` leaves it
    /// half open; the others are open. Holes need not open in order (fork fingerings).
    pub fn set_chart(&mut self, closed: u8, half: u8, instant: bool) {
        self.goals = Some((closed, half));
        self.pads_rest = false;
        for j in 0..self.target.len() {
            self.target[j] = j < self.n_tone && j < 8 && closed >> j & 1 == 0;
            if instant {
                self.open[j] = self.goal(j);
                if self.open[j] == 0.0 { self.uh[j] = 0.0 }
            }
        }
        self.refresh_caps();
    }

    /// Stop the far end with a finger, or open it (an overtone flute).
    pub fn set_stop(&mut self, stopped: bool, instant: bool) {
        self.end_goal = if stopped { 0.0 } else { 1.0 };
        if instant { self.end_open = self.end_goal }
    }

    /// Hold this tone hole (counted from the bell) half open from the next `set_fingering` on; None: no half hole.
    pub fn set_half(&mut self, hole: Option<usize>) {
        self.half = hole.filter(|&j| j < self.n_tone);
        self.pads_rest = false;
    }

    #[inline]
    fn goal(&self, j: usize) -> f64 {
        if let Some((_, h)) = self.goals { if j < 8 && h >> j & 1 == 1 { return if j == 7 { self.thumb_open } else { self.half_open } } }
        if self.half == Some(j) { self.half_open } else if self.target[j] { 1.0 } else { 0.0 }
    }

    pub fn set_fingering(&mut self, n_open: usize, vent_for: Option<u8>, instant: bool) {
        let open_vent = vent_for.and_then(|n| crate::control::vent_of(self.kind, &self.vent_notes, n));
        self.pads_rest = false;
        for j in 0..self.target.len() {
            self.target[j] = if j < self.n_tone { j < n_open } else { open_vent == Some(j - self.n_tone) };
            if instant {
                self.open[j] = self.goal(j);
                if self.open[j] == 0.0 {
                    self.uh[j] = 0.0;
                }
            }
        }
        self.refresh_caps();
    }

    /// A saxophone with real keywork: bit j of `closed` closes tone hole j (counted from the bell), the others are open;
    /// the register vent as in `set_fingering`.
    pub fn set_keys(&mut self, closed: u32, vent_for: Option<u8>, instant: bool) {
        let open_vent = vent_for.and_then(|n| crate::control::vent_of(self.kind, &self.vent_notes, n));
        self.pads_rest = false;
        for j in 0..self.target.len() {
            self.target[j] = if j < self.n_tone { j < 32 && closed >> j & 1 == 0 } else { open_vent == Some(j - self.n_tone) };
            if instant {
                self.open[j] = self.goal(j);
                if self.open[j] == 0.0 {
                    self.uh[j] = 0.0;
                }
            }
        }
        self.refresh_caps();
    }

    /// Whether this horn is fingered by its keywork (`Model::keys`).
    pub fn real_keys(&self) -> bool { self.real_keys }

    /// Finger a note on the horn, with its register vent: by the keywork (`set_keys`) or with the holes opened in
    /// order (`set_fingering`), as the horn file says.
    pub fn finger(&mut self, on_horn: u8, instant: bool) {
        use crate::control::{holes, keyed, vent};
        let v = if vent(self.kind, on_horn) { Some(on_horn) } else { None };
        if self.real_keys { self.set_keys(keyed(self.kind, on_horn), v, instant) } else { self.set_fingering(holes(self.kind, on_horn), v, instant) }
    }

    pub fn set_open_holes(&mut self, n_open: usize, instant: bool) {
        self.set_fingering(n_open, None, instant)
    }

    /// Flute: the note the player aims the jet at, Hz (on this horn at its own size). The lip over the embouchure hole
    /// follows the note (Embouchure::lip_length).
    pub fn set_jet_note(&mut self, f: f64) {
        if self.brass && !self.jet_first && f != self.jet_goal { self.dip = self.lips.slur_dip }
        self.jet_goal = f;
        if self.jet_glide <= 0.0 || self.jet_first { self.jet_first = false; self.aim(f) }
    }

    /// The jet is aimed at `f` now. The player moves there over `Model::jet_ms` (step): lips, pressure and aim do not
    /// jump from one note to the next, which was heard as a knock on every change of fingering.
    fn aim(&mut self, f: f64) {
        self.jet_f = f;
        if let Some(e) = &self.emb {
            let corr = (2.9370 * (69.0 + 12.0 * (f / 440.0).log2()).max(1.0).ln() - 11.6284).clamp(0.3, 1.8);
            self.e_l = self.rho * (e.length + e.lip_length * corr) / self.e_area;
        }
    }

    /// One 96 kHz sample. Returns the radiated sound (d/dt of all flows leaving the bell and open holes).
    #[inline]
    /// One time step. On a processor with AVX2 the same code runs compiled for it (vectors twice as wide; no fused
    /// multiply-add, so the numbers are the same).
    pub fn step(&mut self, d: Drive) -> f64 {
        #[cfg(target_arch = "x86_64")]
        {
            if self.avx2 { return unsafe { self.step_avx2(d) } }
        }
        self.step_impl(d)
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    unsafe fn step_avx2(&mut self, d: Drive) -> f64 { self.step_impl(d) }

    #[inline(always)]
    fn step_impl(&mut self, d: Drive) -> f64 {
        let n = self.n;
        if !self.hole_memo {
            self.hole_memo = true;
            self.h_fric = (0..self.hnode.len()).map(|j| self.vloss[j].unwrap_or(self.a_lo / self.hb[j])).collect();
            self.h_ilh = self.lh.iter().map(|l| 1.0 / l).collect();
            self.h_ili = self.lh.iter().zip(&self.h_le).map(|(l, e)| 1.0 / (l - e)).collect();
        }
        if self.memo_f != self.jet_f {
            self.memo_f = self.jet_f;
            let j = &self.jet;
            self.jm = [(self.jet_f / 440.0).powf(j.rise), (j.w_min * (440.0 / self.jet_f).powf(j.reach).max(1.0)).min(j.w_max),
                       if j.widen == 0.0 { j.b } else { j.b * (440.0 / self.jet_f).powf(j.widen).clamp(1.0, 2.2) }, (j.angle * if j.turn == 0.0 { 1.0 } else { (self.jet_f / 440.0).powf(j.turn).clamp(1.0 / 3.0, 3.0) }).to_radians().tan()];
            let l = &self.lips;
            let rel = self.jet_f / l.mu_at;
            self.bm = [rel.powf(l.rise), if l.mass_low == 0.0 { l.mu } else { l.mu * (l.mu_at / self.jet_f).powf(l.mass_low) }, if l.narrow == 0.0 { l.h0 } else { l.h0 / rel.powf(l.narrow) }];
        }
        let nh = self.hnode.len();
        // pads
        let mut moved = false;
        if !self.pads_rest {
            for j in 0..nh {
                let t = self.goal(j);
                if self.open[j] != t {
                    let o = self.open[j] + (t - self.open[j]).clamp(-self.pad_step, self.pad_step);
                    self.pad_u[j] = (self.open[j] - o) * self.pad_pop * self.pad_vol[j] / self.dt;      // a closing pad pushes air in, an opening one draws it out
                    self.open[j] = o;
                    if o == 0.0 {
                        self.uh[j] = 0.0;
                    }
                    moved = true;
                } else {
                    self.pad_u[j] = 0.0;
                }
            }
            self.pads_rest = !moved;
        }
        if moved {
            self.refresh_caps();
        }
        // reed (y > 0 closes); hard lay at y = h
        // where the lip presses sets the reed's free length (Params::lip_pos): resonance 1/L, stiffness 1/L^2, lip damping 1/L
        let lp = d.lip_pos.clamp(0.4, 1.6);
        let wr = if lp == 1.0 { self.wr } else { self.wr / lp };
        let mu = if self.k_reed > 0.0 { (if lp == 1.0 { self.k_reed } else { self.k_reed / (lp * lp) }) / (wr * wr) } else { self.pm_close / d.h / (wr * wr) };
        let d = if lp == 1.0 { d } else { Drive { qr: d.qr / lp, ..d } };
        // the pressure the reed feels: at the tip, or the mean over the cells it spans (the span follows the free length:
        // `span` whole cells and `sfrac` of the next one)
        let (span, sfrac) = if self.reed_span == 1 || lp == 1.0 { (self.reed_span, 0.0) } else {
            let s = (self.reed_span as f64 * lp).clamp(1.0, (self.n - 2) as f64);
            (s.floor() as usize, s - s.floor())
        };
        let sw = span as f64 + sfrac;
        let p_reed = if span == 1 && sfrac == 0.0 { self.p[0] as f64 } else if sfrac == 0.0 { self.p[..span].iter().map(|v| *v as f64).sum::<f64>() / span as f64 }
            else { (self.p[..span].iter().map(|v| *v as f64).sum::<f64>() + sfrac * self.p[span] as f64) / sw };
        let dp = d.pm - self.tr_p - p_reed;
        // end stop stiffness in units of the reed's own; the newer reed laws keep it inside what the time step can carry
        let kstop = if self.lay > 0.0 || self.lay_c > 1.0 { (1.4 / (wr * self.dt)).powi(2).min(100.0) } else { 100.0 };
        let mut ys = self.y;
        if self.contact_kc > 0.0 {
        } else if self.lay > 0.0 && self.y > 0.5 * d.h {
            let (gap, gm) = (d.h - self.y, 0.5 * d.h / kstop.sqrt());
            ys = if gap > gm { d.h * d.h / (4.0 * gap) } else { d.h * d.h / (4.0 * gm) + kstop * (gm - gap) };
        }
        if self.contact_kc > 0.0 {
        } else if self.lay == 0.0 && self.lay_c > 1.0 && self.tip_open > 0.0 {
            // the lip has pressed the reed from the open tip (h0) to the opening played (d.h); the spring force is the
            // facing curve taken at the reed's whole displacement, less what the lip's force holds
            let h0 = self.tip_open.max(d.h);
            let fs = |yy: f64| { let q = ((yy.min(h0) - 0.5 * h0) / (0.5 * h0)).max(0.0); yy + (self.lay_c - 1.0) * h0 * q * q };
            let yl = h0 - d.h;
            ys = fs(yl + self.y) - fs(yl);
        } else if self.lay == 0.0 && self.lay_c > 1.0 && self.y > 0.5 * d.h {
            let q = (self.y.min(d.h) - 0.5 * d.h) / (0.5 * d.h);
            ys = self.y + (self.lay_c - 1.0) * d.h * q * q;
        }
        // the damping one time step can carry takes the reed's whole speed and no more: beyond it this step sent the
        // reed's speed back and forth, growing (a soprano's top notes at full breath with a note's own damping of 3
        // and the lip far in: the model blew up and was reset some 300 times a second)
        let damp = (d.qr * wr).min(1.0 / self.dt);
        let mut f = dp / mu - damp * self.v - wr * wr * ys;
        if self.contact_kc > 0.0 {
            if self.y > d.h { f -= self.contact_kc * wr * wr * (self.y - d.h) * (self.y - d.h) / d.h; }
        } else if self.lay == 0.0 && self.y > d.h {
            f -= kstop * wr * wr * (self.y - d.h);
        }
        self.v += self.dt * f;
        self.y += self.dt * self.v;
        if self.tongue_memo.0 != self.tongue_ms { self.tongue_memo = (self.tongue_ms, (-self.dt / (self.tongue_ms.max(0.01) / 1000.0)).exp()) }
        self.tongue_hold = if self.tongue_on { 1.0 } else { self.tongue_hold * self.tongue_memo.1 };
        if self.tongue_hold > 1e-3 && self.y < d.h * self.tongue_hold { self.y = d.h * self.tongue_hold; self.v = self.v.max(0.0) }
        let h = d.h - self.y;
        let mut ur = if self.emb.is_some() { 0.0 } else if h > 0.0 { self.wid * h * (2.0 * dp.abs() / self.rho).sqrt() * dp.signum() } else { 0.0 };
        if self.brass {
            // lips instead of a reed: pushed open by the mouth pressure, tuned by the player to the note
            let l = &self.lips;
            let slack = if l.attack > 0.0 && l.attack < 1.0 { 1.0 - (1.0 - l.attack) * (-self.since_tongue * self.jet_f / l.attack_periods.max(0.5)).exp() } else { 1.0 };
            let ratio = match l.band { Some([lo, hi, r]) if self.jet_f >= lo && self.jet_f < hi => r, _ => l.ratio };
            let ratio = if l.ease != 0.0 && l.ease_at[1] > l.ease_at[0] { ratio * (1.0 + l.ease * (1.0 - ((d.pm - l.ease_at[0]) / (l.ease_at[1] - l.ease_at[0])).clamp(0.0, 1.0))) } else { ratio };
            let wl = 2.0 * PI * ratio * slack * self.jet_f / lp;
            let mu = self.bm[1];
            let rel = self.jet_f / l.mu_at;
            if self.dip > 0.0 { self.dip *= 1.0 - (self.dt / (l.slur_ms.max(0.1) / 1000.0)).min(1.0); if self.dip < 1e-4 { self.dip = 0.0 } }
            let pm_now = d.pm * (1.0 - self.dip);
            let rel_rise = self.bm[0];
            let dpl = pm_now * rel_rise - p_reed;
            let h0 = self.bm[2];
            let was_held = self.held;
            self.held = self.tongue_on || (l.tongue > 0.0 && d.pm < if self.held { l.tongue } else { (if l.tongue_off > 0.0 { l.tongue_off } else { 0.5 }) * l.tongue });
            if was_held && !self.held && l.kick > 0.0 {
                // low notes grow slowest and get the most; where the horn's resonances lie close together a burst sets off the wrong one
                let below = if l.kick_below > 0.0 { (l.kick_below / self.jet_f).log2().clamp(0.0, 1.0) } else { 1.0 };
                self.lv = l.kick * below * (1.0 / rel).sqrt().min(1.5) * h0 * wl;
            }
            if self.held {
                self.since_tongue = 0.0;
                self.ly = 0.0;
                self.lv = 0.0;
                self.lx = l.fwd;
                self.lvx = 0.0;
            } else if l.swing > 0.0 {
                self.since_tongue += self.dt;
                let shut = self.ly < 0.0;
                // `soft` > 0: the lips meet gradually over that depth (the damping and the spring grow in), not at once
                let meet = if !shut { 0.0 } else if l.soft > 0.0 { (-self.ly / l.soft).min(1.0) } else { 1.0 };
                let damp = if l.q_shut > 0.0 { wl / l.q + meet * (wl / l.q_shut - wl / l.q) } else { wl / l.q }.min(1.0 / self.dt);
                let m2 = 2.0 * wl / (2.0 * PI) / l.m_hz.max(1e-6) * l.width;          // 2 width / mass
                // the pressure between the lips, from the flow of the step before
                let s_lip = 2.0 * l.width * self.ly.max(0.0) * if l.corner > 0.0 { (self.ly.max(0.0) / l.corner).tanh() } else { 1.0 };
                let p_lip = if s_lip > 1e-9 { pm_now * rel_rise - 0.5 * self.rho * (self.lu / s_lip).powi(2) } else { p_reed };
                let press = meet * 2.0 * l.k_shut * wl * wl * self.ly;
                let ax = -damp * self.lvx - wl * wl * (self.lx - l.fwd) + m2 * (l.swing - self.ly) * dpl;
                let ay = -damp * self.lv - wl * wl * (self.ly - h0) + m2 * (self.lx * dpl + l.thick * p_lip) - press;
                self.lvx += self.dt * ax;
                self.lv += self.dt * ay;
                self.lx += self.dt * self.lvx;
                self.ly += self.dt * self.lv;
            } else {
                self.since_tongue += self.dt;
                let shut = self.ly < 0.0;
                let q = if shut && l.q_shut > 0.0 { l.q_shut } else { l.q };
                let press = if shut { l.k_shut * wl * wl * self.ly } else { 0.0 };
                self.lv += self.dt * (dpl / mu - (wl / q).min(1.0 / self.dt) * self.lv - wl * wl * (self.ly - h0) - press);
                self.ly += self.dt * self.lv;
            }
            let wide = if l.corner > 0.0 { l.width * (self.ly / l.corner).tanh() } else { l.width };
            ur = if self.ly > 0.0 { wide * self.ly * (2.0 * dpl.abs() / self.rho).sqrt() * dpl.signum() } else { 0.0 };
            if !self.held { ur += l.sweep * self.lv }
            if l.swing > 0.0 {
                // the air between the lips: Bernoulli up to the opening, the jet's loss of momentum into the cup after it
                // (their equations 7 and 8, without the inertia of the air in the opening, which is small: Boutin and others 2015)
                let s_lip = 2.0 * wide * self.ly.max(0.0);
                let sc = self.sh[0];
                // R u |u| = pm - p, with p the cup's pressure as this step's flow will leave it (p + k (u - the flow before)):
                // solved for u. With p taken as it stood, the flow changed sign at every step whenever the cup's pressure
                // came up to the mouth's with the lips open (its slope against the pressure has no bound there): heard as
                // a crackle at slurs (owner, 2026-12-18: "unpleasant noise at transition")
                self.lu = if s_lip > 1e-9 {
                    let r = self.rho * (0.5 / (s_lip * s_lip) - 1.0 / (s_lip * sc) + 1.0 / (sc * sc));
                    let k = self.kcap[0] as f64;
                    let dd = dpl + k * self.lu;
                    dd.signum() * (-k + (k * k + 4.0 * r * dd.abs()).sqrt()) / (2.0 * r)
                } else { 0.0 };
                ur = self.lu;
                if !self.held { ur += l.width * (self.lx * self.lv + (l.swing - self.ly) * self.lvx) }
            }
        }
        if self.air > 0.0 {
            // 1e-4 m^3/s is a flow a tenor's reed passes at a middle dynamic: `air_law` turns about it
            self.rs_air = (self.rs_air * 1103515245 + 12345) % 2147483648;
            let u = ur.abs();
            self.air_out = if u < 2.0e-6 { 0.0 } else { self.air * self.noise_gain * 1.0e-4 * (u / 1.0e-4).powf(self.air_law).min(10.0) } * (self.rs_air as f64 / 1073741824.0 - 1.0) * 1.7320508075688772;
        } else { self.air_out = 0.0 }
        if self.reed_noise > 0.0 {
            self.rs = (self.rs * 1103515245 + 12345) % 2147483648;
            ur *= 1.0 + self.reed_noise * self.noise_gain * (self.rs as f64 / 1073741824.0 - 1.0) * 1.7320508075688772;
        }
        if self.tract.0 > 0.0 || self.tract_low.1 > 0.0 {
            // x'' + (w/Q) x' + w^2 x = Z (w/Q) u, p = x': at w the airway's pressure is Z u, against the flow
            let (zt, q, r) = self.tract;
            let q = if q > 0.0 { q } else { 10.0 };
            let (from, zl, hl) = self.tract_low;
            let (z, f) = if self.jet_f >= from { (zt, r * self.jet_f) } else { (zl, self.jet_f + hl) };
            let w = 2.0 * PI * f;
            let a = z * w / q * ur - w / q * self.tr_p - w * w * self.tr_x;
            self.tr_p += self.dt * a;
            self.tr_x += self.dt * self.tr_p;
        }
        if self.brass { let j = self.bz_j; self.lip_probe = [d.pm, p_reed, if self.lips.swing > 0.0 { 2.0 * self.ly } else { self.ly }, ur, 0.5 * (self.p[j] as f64 + self.rho * self.c / self.sh[j] * self.u[j] as f64)] }
        ur += self.probe_u;
        // flows (u_new = s1*u - s2*(p[i+1]-p[i]) - self.dt*a_phys*acc/r, acc from the 5 loss sections on the old u)
        // The five loss sections and the flow update in one pass over the cells (they were six passes over the same
        // arrays): each cell's arithmetic and its order are unchanged, so the result is the same to the last bit.
        // Written over slices of equal length, so that the compiler can drop the bounds checks and use SIMD.
        let ka = (self.dt * self.a_phys) as Fl;
        {
            let (pl, pr) = (&self.p[..n], &self.p[1..n + 1]);
            let (u, acc, s1, s2, ir) = (&mut self.u[..n], &mut self.acc[..n], &self.s1[..n], &self.s2[..n], &self.inv_rh[..n]);
            if self.a_phys > 0.0 {
                let ck: [Fl; 5] = std::array::from_fn(|q| CK[q] as Fl);
                let wkdt: [Fl; 5] = std::array::from_fn(|q| (self.dt * self.wk[q]) as Fl);
                let [z0, z1, z2, z3, z4] = &mut self.z;
                let z = [&mut z0[..n], &mut z1[..n], &mut z2[..n], &mut z3[..n], &mut z4[..n]];
                #[cfg(target_arch = "x86_64")]
                { if self.avx2 { unsafe { flow_cells_avx2(u, acc, z, s1, s2, ir, pl, pr, ck, wkdt, ka) } } else { flow_cells_base(u, acc, z, s1, s2, ir, pl, pr, ck, wkdt, ka) } }
                #[cfg(not(target_arch = "x86_64"))]
                flow_cells_base(u, acc, z, s1, s2, ir, pl, pr, ck, wkdt, ka);
            } else {
                for i in 0..n {
                    u[i] = u[i] * s1[i] - s2[i] * (pr[i] - pl[i]) - ka * acc[i] * ir[i];
                }
            }
        }
        // tone holes
        let mut rad = 0.0;
        {
            // the fields as slices of the holes' number: no bounds checks in the loop (each hole's arithmetic and its order
            // are as they were, so the numbers are the same)
            let (half, part_loss, jet_f, dt, fs) = (self.half, self.part_loss, self.jet_f, self.dt, self.fs);
            let gh = self.goals.map(|(_, h)| h);
            let rpos = self.rpos;
            let Engine { open, hb, h_fric, h_le, uh, h_ul, h_dec, h_ili, h_ilh, p, hnode, nl, lh, ring, ldel, .. } = self;
            let (open, hb, h_fric, h_le, uh, h_ul, h_dec, h_ili, h_ilh, hnode, nl, lh) = (&open[..nh], &hb[..nh], &h_fric[..nh], &h_le[..nh], &mut uh[..nh], &mut h_ul[..nh], &h_dec[..nh], &h_ili[..nh], &h_ilh[..nh], &hnode[..nh], &nl[..nh], &lh[..nh]);
            let heard = !ring.is_empty();
            let rl = ring.len();
            for j in 0..nh {
                let o = open[j];
                if o > 0.0 {
                    let closing = if half == Some(j) || gh.map_or(false, |h| j < 8 && h >> j & 1 == 1) { 0.0 } else { (1.0 - o) * 3000.0 };      // a pad on its way; a finger half over a hole stays
                    // a hole held part open by a finger (a recorder's pinched thumb hole): the same flow goes through `o` of
                    // the area, so it is faster there. The loss of its jet (in v^2) is 1 / o^2 as large across the hole,
                    // which is 1 / o in this equation. The gap is a narrow crescent, as long as the hole is wide: its
                    // friction is that of a slit of its half-width a, rate sqrt(2 nu omega) / a at the note played.
                    let (nlo, gap) = if closing == 0.0 && o < 1.0 && part_loss {
                        (1.0 / o, Some((2.0 * 1.5e-5 * 2.0 * PI * jet_f).sqrt() / (o * PI * hb[j] / 4.0)))
                    } else { (1.0, None) };
                    let fric = gap.unwrap_or(h_fric[j]);
                    let pn = p[hnode[j]] as f64;
                    if h_le[j] > 0.0 {
                        // the end: its inertance carries h_ul, the rest of the hole's flow goes out as radiation; the end's
                        // pressure is what moves h_ul this step (exact for a held hole flow, so stable at any hole size)
                        let ul = uh[j] + (h_ul[j] - uh[j]) * h_dec[j];
                        let pe = h_le[j] * (ul - h_ul[j]) * fs;
                        h_ul[j] = ul;
                        let ili = h_ili[j];
                        uh[j] += dt * ((o * pn - pe) * ili - (fric + closing) * uh[j] - nlo * nl[j] * uh[j] * uh[j].abs() * lh[j] * ili);
                    } else {
                        uh[j] += dt * (o * pn * h_ilh[j] - (fric + closing) * uh[j] - nlo * nl[j] * uh[j] * uh[j].abs());
                    }
                    if !heard {
                        rad += uh[j];
                    } else {
                        // `send`, written out here (the fields are borrowed apart)
                        let (d, f) = ldel[j];
                        let q = uh[j];
                        let mut a = rpos + d;
                        if a >= rl { a -= rl; if a >= rl { a %= rl } }
                        let b = if a + 1 == rl { 0 } else { a + 1 };
                        ring[a] += (1.0 - f) * q;
                        ring[b] += f * q;
                    }
                }
            }
        }
        // flute: the embouchure hole with the jet across it
        if (self.brass || self.emb.is_some()) && self.jet_f != self.jet_goal {
            let f = self.jet_f + self.jet_glide * (self.jet_goal - self.jet_f);
            self.aim(if (f - self.jet_goal).abs() < 0.01 { self.jet_goal } else { f });
        }
        if let Some(e) = &self.emb {
            let j = &self.jet;
            let v_ac = self.e_u / self.e_area;                         // air moving out of the hole
            let len = self.e_hist.len();
            self.e_hist[self.e_pos] = v_ac;
            // a flute player blows harder the higher the note, about in proportion to its frequency (Fletcher); the
            // pressure asked for (Params::pM times the breath's g) is that of A4
            let mouth = j.mouth_v > 0.0 && j.mouth_a > 0.0 && j.mouth_l > 0.0;
            // in the mouth the jet is blown against the pressure standing around the edge
            // (no more than twice the blowing pressure: the mouth's own pressure can help the jet along or hold it back, but
            // without breath there is no jet. Without this bound a pressure swinging below zero in the mouth drew a jet
            // by itself and the low notes went on sounding after the breath had stopped; owner, 2026-12-27: "I am not
            // blowing, but it generates noise")
            let pj = if mouth { let pb = (d.pm * self.jm[0]).max(0.0); (pb - self.m_p).clamp(0.0, 2.0 * pb) } else { (d.pm * self.jm[0]).max(0.0) };
            let uj = if j.channel > 0.0 {
                self.e_uj = (self.e_uj + self.dt * (pj - 0.5 * self.rho * self.e_uj * self.e_uj) / (self.rho * j.channel)).max(0.0);
                self.e_uj
            } else { (2.0 * pj / self.rho).sqrt() };
            if j.swell > 0.0 {
                // the swelling the jet leaves the lips with now: its speed against its own average
                self.e_ubar += (uj - self.e_ubar) * (self.dt / 0.02).min(1.0);
                self.e_hist_b[self.e_pos] = if self.e_ubar > 1.0 { j.swell * j.h * ((uj - self.e_ubar) / self.e_ubar).clamp(-0.5, 0.5) } else { 0.0 };
            }
            if mouth { self.e_hist_uj[self.e_pos] = uj }
            let mut drive = 0.0;
            let mut kick = 0.0;
            if j.flow != 0.0 {
                // the jet's own flow, fed in under the window: as a pressure in the window's branch it is the
                // window's inertance times the flow's rate of change. Below 0: the part of the jet that the edge
                // sends inside as it stands at rest (see Jet::flow)
                let share = if j.flow > 0.0 { j.flow } else if uj > 1.0 {
                    let w0 = ((j.phase * (d.h / 1.0e-3) * d.lip_pos / self.jet_f - j.lag).max(0.0) * j.conv * uj).clamp(self.jm[1], j.w_max);
                    0.5 * (1.0 + (w0 * self.jm[3] / (0.4 * j.h)).tanh())
                } else { 0.0 };
                let qj = share * uj * j.h * j.b;
                kick = -self.e_l * (qj - self.e_qj) / self.dt;
                self.e_qj = qj;
            }
            if uj > 1.0 {
                // the player's lip-to-edge distance: the jet crosses in `phase` of the note's period (the lip moves it a little)
                // with a lag given, the delay of the jet's own filters at the note aimed at is taken off as well
                let own = if j.lag > 0.0 {
                    let x = 2.0 * PI * self.jet_f * j.h / uj;       // the note's angular frequency over uj / h
                    (if j.cut > 0.0 { 2.0 * (x / j.cut).atan() } else { 0.0 } - if j.hp > 0.0 { 2.0 * (j.hp / x).atan() } else { 0.0 }) / (2.0 * PI * self.jet_f)
                } else { 0.0 };
                let w = ((j.phase * (d.h / 1.0e-3) * d.lip_pos / self.jet_f - j.lag - own).max(0.0) * j.conv * uj).clamp(self.jm[1], j.w_max);
                let delay = (w / (j.conv * uj) / self.dt).min((len - 2) as f64);
                let (di, df) = (delay.floor() as usize, delay - delay.floor());
                // `back` samples ago (back <= len): no division for the wrap
                let at = |back: usize| { let i = self.e_pos + len - back; if i >= len { i - len } else { i } };
                let a = self.e_hist[at(di)];
                let b = self.e_hist[at(di + 1)];
                let mut vd = a + (b - a) * df;
                if j.smooth > 0.0 {
                    // the wave carried is an average over the jet's own transit, centred on the delay (a raised
                    // cosine `smooth` x the delay to each side): waves shorter than the way to the edge are not
                    // carried, and, the weights being even about the delay, no wave is put out of step
                    let k = (j.smooth * delay).min(delay).min((len - 2) as f64 - delay);
                    if k >= 1.0 {
                        let (n0, n1) = ((delay - k).ceil() as usize, (delay + k).floor() as usize);
                        // `steep`: minus the second time derivative, by the cosine part of the same weights
                        let (mut sum, mut wsum, mut csum, mut cw) = (0.0, 0.0, 0.0, 0.0);
                        // the cosine of each tap from the one before (a turn by pi / k), not a call for each
                        let (st, ct) = (PI * (n0 as f64 - delay) / k).sin_cos();
                        let (sd, cd) = (PI / k).sin_cos();
                        let (mut cs, mut sn) = (ct, st);
                        let mut idx = at(n0);
                        for _ in n0..=n1 {
                            let c = 0.5 * cs;
                            let v = self.e_hist[idx];
                            sum += (0.5 + c) * v;
                            wsum += 0.5 + c;
                            csum += c * v;
                            cw += c;
                            (cs, sn) = (cs * cd - sn * sd, sn * cd + cs * sd);
                            idx = if idx == 0 { len - 1 } else { idx - 1 };
                        }
                        if wsum > 0.0 { vd = (sum + j.steep * (csum - cw / wsum * sum)) / wsum }
                    }
                }
                if j.cut > 0.0 {
                    let k = 1.0 - (-self.dt * j.cut * uj / j.h).exp();
                    self.e_lp[0] += k * (vd - self.e_lp[0]);
                    self.e_lp[1] += k * (self.e_lp[0] - self.e_lp[1]);
                    vd = self.e_lp[1];
                }
                let mut pair_b: Option<f64> = None;
                if j.focus > 0.0 {
                    // the player holds the overtone aimed at: a resonance at the note on the jet's wave, gain 1 and no
                    // delay at the note itself, less and out of step for the overtones beside it
                    let (fa, fb) = self.jet_pair.unwrap_or((self.jet_f, 0.0));
                    // two held at once: each resonance narrow enough to keep the other's harmonic out (as for the 2nd and 3rd)
                    let qf = if fb > 0.0 { j.focus * ((fa + fb) / (5.0 * (fb - fa).abs().max(1.0))).max(1.0) } else { j.focus };
                    let f1 = 2.0 * (PI * fa * self.dt).sin();
                    self.e_bp[0] += f1 * self.e_bp[1];
                    let high = vd - self.e_bp[0] - self.e_bp[1] / qf;
                    self.e_bp[1] += f1 * high;
                    let held = self.e_bp[1] / qf;
                    pair_b = None;
                    if fb > 0.0 {
                        // between two harmonics the player holds both
                        let f2 = 2.0 * (PI * fb * self.dt).sin();
                        self.e_bp2[0] += f2 * self.e_bp2[1];
                        let high = vd - self.e_bp2[0] - self.e_bp2[1] / qf;
                        self.e_bp2[1] += f2 * high;
                        pair_b = Some(self.e_bp2[1] / qf);
                    }
                    vd = held;
                }
                if j.hp > 0.0 {
                    // a jet amplifies slow waves less (its growth falls with the Strouhal number): two high-pass poles
                    let k = 1.0 - (-self.dt * j.hp * uj / j.h).exp();
                    self.e_hp[0] += k * (vd - self.e_hp[0]);
                    let v1 = vd - self.e_hp[0];
                    self.e_hp[1] += k * (v1 - self.e_hp[1]);
                    vd = v1 - self.e_hp[1];
                }
                let eta = (j.growth * w / j.h).exp() * (j.h / uj) * vd;                       // the jet's displacement at the edge
                // flow fed inside less outside: a jet with a Bickley velocity profile of half-width 2 h / 5 (as in the
                // jet-drive papers). The offset from the edge makes the two half-cycles unequal: the even harmonics.
                let mut bj = 0.4 * j.h;
                if j.swell > 0.0 {
                    // the swelling arriving at the edge: it left the lips half the sideways wave's time ago
                    let ds = (0.5 * delay).min((len - 2) as f64);
                    let (si, sf) = (ds.floor() as usize, ds - ds.floor());
                    let (a, b) = (self.e_hist_b[at(si)], self.e_hist_b[at(si + 1)]);
                    bj = (bj + (j.growth * (2.0 / 3.0) * w / j.h).exp() * (a + (b - a) * sf)).clamp(0.25 * bj, 3.0 * bj);
                }
                let bw = self.jm[2];     // up to 2.2 times the width; never narrower than `b`
                // The air that meets the edge now left the lips the jet's own travel time ago (the lip-to-edge distance
                // over its speed). In the open air the speed only follows the breath and that fraction of a
                // millisecond does not matter. With a mouth around the edge the speed follows the mouth's pressure,
                // and taken at once it closed a loop with no delay in it: the mouth's own resonance (some 5 kHz) rang
                // 40 to 50 dB over the note, a whistle (owner, 2026-12-27: "75 goes into autooscillations").
                let uq = if mouth {
                    let du = (w / uj / self.dt).min((len - 2) as f64);
                    let (ui, uf) = (du.floor() as usize, du - du.floor());
                    let (a, b) = (self.e_hist_uj[at(ui)], self.e_hist_uj[at(ui + 1)]);
                    a + (b - a) * uf
                } else { uj };
                let mut q = bw * bj * uq * ((eta - w * self.jm[3]) / bj).tanh();
                if let Some(vb) = pair_b {
                    // not physics: between two harmonics each drives half of the jet on its own, so that neither puts the other out
                    let eta_b = (j.growth * w / j.h).exp() * (j.h / uj) * vb;
                    q = 0.6 * q + 0.6 * bw * bj * uq * ((eta_b - w * self.jm[3]) / bj).tanh();
                }
                if j.noise > 0.0 {
                    self.rs = (self.rs * 1103515245 + 12345) % 2147483648;
                    let burst = if j.burst > 0.0 {
                        let mut step = |z: &mut f64, tau: f64| {
                            self.b_rs = (self.b_rs * 1103515245 + 12345) % 2147483648;
                            let k = (self.dt / tau).min(1.0);
                            *z += -*z * k + (2.0 * k).sqrt() * (self.b_rs as f64 / 1073741824.0 - 1.0) * 1.7320508075688772;
                        };
                        let (mut zf, mut zs) = (self.b_fast, self.b_slow);
                        step(&mut zf, 0.25);
                        step(&mut zs, 1.2);
                        (self.b_fast, self.b_slow) = (zf, zs);
                        (j.burst * (zf + zs) * std::f64::consts::FRAC_1_SQRT_2 - 0.5 * j.burst * j.burst).exp().min(8.0)
                    } else { 1.0 };
                    q += burst * bw * bj * uq * j.noise * if j.gust == 0.0 { 1.0 } else { (uj * j.h / 1.5e-2).powf(j.gust).clamp(0.1, 10.0) } * (self.rs as f64 / 1073741824.0 - 1.0) * 1.7320508075688772;
                }
                let dd = j.delta * (4.0 / PI) * (2.0 * j.h * w).sqrt();
                drive = self.rho * dd / self.e_area * (q - self.e_q) / self.dt;
                self.e_q = q;
            } else {
                self.e_q = 0.0;
            }
            let loss = 0.5 * self.rho * (v_ac / j.vena) * (v_ac / j.vena).abs();
            let pn = self.p[e.node] as f64;
            let heard = if mouth {
                // the hole opens into the mouth: its flow and the jet's fill the volume, the opening under the lip lets
                // it out (its air's inertia, the loss of the flow separating at it, and the radiation loss a hole has)
                self.e_u += self.dt * (pn - self.m_p + drive + kick + self.probe_pe - loss) / self.e_l;
                let vl = self.m_q / j.mouth_a;
                // The opening radiates: the sound it sends out is energy the mouth loses, the more the higher the
                // frequency (a resistance rho w^2 / (4 pi c) for an opening in the open, in series with its air's
                // inertia). Here as a resistance across that inertia, R = 4 pi c rho (l / S)^2, which is the same
                // loss as long as the inertia's own reactance is under R. Without it the mouth and its opening
                // were a resonator with next to no loss (only the flat loss below) and the jet made it whistle at
                // its own resonance, some 5 kHz, over the note (owner, 2026-12-27: "75 goes into autooscillations");
                // with it the resonance has a quality factor of 2 or 3, as an opening that size must.
                let pd = self.m_p - 0.5 * self.rho * vl * vl.abs();
                let lm = j.mouth_l / j.mouth_a;
                self.m_qm += self.dt * (pd / (self.rho * lm) - self.a_lo / (j.mouth_a / PI).sqrt() * self.m_qm);
                self.m_q = self.m_qm + pd / (4.0 * PI * self.c * self.rho * lm * lm);
                self.m_p += self.dt * self.rho * self.c * self.c / j.mouth_v * (self.e_u + uj * j.h * self.jm[2] - self.m_q);
                self.m_q
            } else {
                self.e_u += self.dt * ((pn + drive + kick + self.probe_pe - loss) / self.e_l - self.a_lo / e.radius * self.e_u);
                self.e_u
            };
            self.e_pos = if self.e_pos + 1 == len { 0 } else { self.e_pos + 1 };
            if self.ring.is_empty() {
                rad += heard;
            } else {
                // heard after its own travel time, like every opening. Square to the tube (no delays) the embouchure
                // hole and the first open hole are equally far and a flute's even harmonics, which leave them in
                // opposite phase, cancel: that is a clarinet's spectrum, heard only from that one direction.
                let k = self.hnode.len() + 1;
                self.send(k, heard);
            }
        }
        // a buzzing membrane
        if let Some(mb) = self.mem {
            if mb.amount > 0.0 {
                let w = 2.0 * PI * mb.hz;
                let k = 1.0 + (self.mx / mb.slack) * (self.mx / mb.slack);
                self.mv += self.dt * (self.p[mb.node] as f64 / mb.mass - w / mb.q * self.mv - w * w * k * self.mx);
                self.mx = (self.mx + self.dt * self.mv).clamp(-20.0 * mb.slack, 20.0 * mb.slack);
                self.mu_flow = mb.amount * PI * mb.radius * mb.radius * self.mv;
                if self.ring.is_empty() {
                    rad += self.mu_flow;
                } else {
                    let (q, k) = (self.mu_flow, self.hnode.len() + 1 + self.emb.is_some() as usize);
                    self.send(k, q);
                }
            } else {
                self.mu_flow = 0.0;
            }
        }
        // pressures
        let mut qa = 0.0;
        for k in 0..self.aq.len() {
            // same operation order as alto.py, so the two engines agree to rounding (a_dtl = L, a_kp = V)
            self.aq[k] += self.dt * (self.p[0] as f64 - self.ap[k] - self.a_r[k] * self.aq[k]) / self.a_dtl[k];
            self.ap[k] += self.dt * self.rho * self.c * self.c / self.a_kp[k] * self.aq[k];
            qa += self.aq[k];
        }
        // the reed's flow comes in at the tip, or evenly over the cells it spans
        let ur0 = if span == 1 && sfrac == 0.0 { ur } else if sfrac == 0.0 { ur / span as f64 } else { ur / sw };
        self.p[0] += self.kcap[0] * ((ur0 - self.u[0] as f64 - qa) as Fl);
        {
            let (ua, ub) = (&self.u[..n - 1], &self.u[1..n]);
            let (p, k) = (&mut self.p[1..n], &self.kcap[1..n]);
            #[cfg(target_arch = "x86_64")]
            { if self.avx2 { unsafe { pressure_cells_avx2(p, k, ua, ub) } } else { pressure_cells_base(p, k, ua, ub) } }
            #[cfg(not(target_arch = "x86_64"))]
            pressure_cells_base(p, k, ua, ub);
        }
        for i in 1..span {
            self.p[i] += self.kcap[i] * (ur0 as Fl);
        }
        if sfrac > 0.0 {
            self.p[span] += self.kcap[span] * ((sfrac * ur0) as Fl);
        }
        {
            // as for the holes' flows: slices of the holes' number, the arithmetic and its order unchanged
            let (dt, fs, rcc) = (self.dt, self.fs, self.rho * self.c * self.c);
            let moving = !self.pads_rest;          // at rest no pad moves air (every pad_u is 0)
            let Engine { open, hnode, uh, pad_u, c_r, c_open, c_cc, c_ccdt, c_e, c_p, hvol, p, kcap, .. } = self;
            let (open, hnode, uh, pad_u, c_r, c_open, c_cc, c_ccdt, c_e, c_p, hvol) = (&open[..nh], &hnode[..nh], &uh[..nh], &pad_u[..nh], &c_r[..nh], &mut c_open[..nh], &mut c_cc[..nh], &mut c_ccdt[..nh], &mut c_e[..nh], &mut c_p[..nh], &hvol[..nh]);
            for j in 0..nh {
                let nd = hnode[j];
                if open[j] > 0.0 {
                    p[nd] -= kcap[nd] * uh[j] as Fl;
                }
                if moving && pad_u[j] != 0.0 {
                    p[nd] += kcap[nd] * pad_u[j] as Fl;
                }
                if c_r[j] > 0.0 {
                    // the closed part of the chimney, reached through its throat's resistance: its pressure relaxes toward
                    // the bore's (exactly, for the bore's pressure held over the step), and the air that moved is the flow
                    if c_open[j] != open[j] {
                        c_open[j] = open[j];
                        let cc = (1.0 - open[j]) * hvol[j] / rcc;
                        c_cc[j] = cc;
                        c_ccdt[j] = cc * fs;
                        c_e[j] = if cc > 0.0 { (-dt / (c_r[j] * cc)).exp() } else { 0.0 };
                    }
                    if c_cc[j] > 0.0 {
                        let pc = p[nd] as f64 + (c_p[j] - p[nd] as f64) * c_e[j];
                        let q = c_ccdt[j] * (pc - c_p[j]);
                        c_p[j] = pc;
                        p[nd] -= kcap[nd] * q as Fl;
                    } else {
                        c_p[j] = p[nd] as f64;
                    }
                }
            }
        }
        if let Some(e) = &self.emb {
            self.p[e.node] -= self.kcap[e.node] * self.e_u as Fl;
        }
        if let Some(mb) = self.mem {
            self.p[mb.node] -= self.kcap[mb.node] * self.mu_flow as Fl;
        }
        let kk = self.kcap[n] as f64;
        // the far end: open, or stopped by a finger (an overtone flute), which takes the radiation away
        if self.end_open != self.end_goal {
            self.end_open += (self.end_goal - self.end_open).clamp(-self.pad_step, self.pad_step);
        }
        let eo = self.end_open;
        self.p[n] = ((self.p[n] as f64 + kk * (self.u[n - 1] as f64 - eo * self.ul)) / (1.0 + eo * kk / self.rr)) as Fl;
        self.ul += self.dt * self.p[n] as f64 / self.lr;
        if eo < 1.0 { self.ul *= 1.0 - (1.0 - eo) * 0.002 }       // no air stands moving behind a stopped end
        if self.ring.is_empty() {
            rad += eo * (self.ul + self.p[n] as f64 / self.rr);
        } else {
            self.send(nh, eo * (self.ul + self.p[n] as f64 / self.rr));
            rad = self.ring[self.rpos];
            self.ring[self.rpos] = 0.0;
            self.rpos = if self.rpos + 1 == self.ring.len() { 0 } else { self.rpos + 1 };
        }
        if self.brass && self.lips.brassy > 0.0 { rad = self.steepen(rad) }
        let out = (rad - self.last) / self.dt;
        self.last = rad;
        if !out.is_finite() {
            self.reset();
            return 0.0;
        }
        out
    }

    /// Brassiness (Lips::brassy): `rad`, what leaves the bell now, goes in; out comes what left it a little earlier or
    /// later, by the pressure of the forward wave that carried it (crests early, troughs late), self.bz_t0 samples behind.
    fn steepen(&mut self, rad: f64) -> f64 {
        let j = self.bz_j;
        let pf = 0.5 * (self.p[j] as f64 + self.rho * self.c / self.sh[j] * self.u[j] as f64);
        let m = BZ_N as i64;
        self.bz_rad[(self.bz_t % m) as usize] = rad;
        self.bz_p[(self.bz_t % m) as usize] = pf;
        // read between samples through four of them (a straight line between two folds the steep fronts' highs back down)
        let at = |b: &[f64], x: f64| {
            let i = x.floor(); let f = x - i; let i = i as i64; let g = |k: i64| b[(i + k).rem_euclid(m) as usize];
            let (y0, y1, y2, y3) = (g(-1), g(0), g(1), g(2));
            y1 + 0.5 * f * (y2 - y0 + f * (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3 + f * (3.0 * (y1 - y2) + y3 - y0)))
        };
        let k = self.lips.brassy * self.bz_k / self.dt;                       // samples a Pa gains
        let t = self.bz_t as f64;
        let tf = self.bz_tf + if self.ring.is_empty() { 0.0 } else { self.ldel.last().map_or(0.0, |d| d.0 as f64 + d.1) };
        // the sound that left at s arrives at s + T0 - k p(s): find the s that arrives now
        let mut s = self.bz_s + 1.0;
        for _ in 0..3 { s = t - self.bz_t0 + (k * at(&self.bz_p, s - tf)).clamp(-0.8 * self.bz_t0, 0.8 * self.bz_t0) }
        // a crest that has caught up with the trough before it is a shock: time does not run backwards through it
        // and a front may only steepen so far (BZ_STEEP times), or its harmonics pass half the sampling rate and fold
        // back as tones that belong to no harmonic (heard on the trumpet's C6 at once)
        s = s.clamp(self.bz_s + 1.0 / BZ_STEEP, self.bz_s + BZ_STEEP).min(t - 2.0);
        self.bz_s = s;
        self.bz_t += 1;
        at(&self.bz_rad, s)
    }

    /// Change reed and loss settings while running (GUI).
    pub fn set_params(&mut self, par: &Params) {
        self.memo_f = f64::NAN;
        self.hole_memo = false;
        self.c_open.iter_mut().for_each(|o| *o = f64::NAN);
        self.wr = 2.0 * PI * par.fr;
        self.jet = par.jet.clone();
        self.lips = par.lips.clone();
        self.pm_close = par.pM;
        self.k_reed = par.k_reed;
        self.lay = par.lay;
        self.reed_noise = par.reed_noise;
        self.air = par.air;
        self.air_law = par.air_law;
        self.lay_c = par.lay_c;
        self.tip_open = par.tip_open;
        self.contact_kc = par.contact_kc;
        self.wid = par.wid;
        self.tract = (par.tract_z, par.tract_q, par.tract_ratio);
        self.tract_low = (par.tract_from_hz, par.tract_z_low, par.tract_hz_low);
        // the reed's give follows its stiffness; the mouthpiece moved on the cork adds or takes air at the top
        let c0 = (self.cap0 + self.vmp * (1.0 / par.reed_factor() - 1.0) + par.cork_dv).max(0.2 * self.cap0);
        if c0 != self.cap_base[0] {
            self.cap_base[0] = c0;
            self.cap[0] = c0;
            self.refresh_caps();
            if !self.kcap.is_empty() { self.kcap[0] = (self.dt * self.rho * self.c * self.c / self.cap[0]) as Fl }
        }
        if par.a_lo != self.a_lo || par.a_phys != self.a_phys {
            self.a_lo = par.a_lo;
            self.a_phys = par.a_phys;
            for i in 0..self.n {
                self.sig[i] = par.a_lo / self.rh[i];
                self.s1[i] = ((1.0 - 0.5 * self.dt * self.sig[i]) / (1.0 + 0.5 * self.dt * self.sig[i])) as Fl;
                self.s2[i] = (self.dt / (self.rho * self.dx) * self.sh[i] / (1.0 + 0.5 * self.dt * self.sig[i])) as Fl;
            }
        }
    }

    /// Listening direction, degrees from the bore's axis (spec/HornFile.agda; the caller keeps it within 0 to 180).
    /// Same arithmetic as alto.py listen_delays. Not for the audio thread's inner loop: it allocates.
    /// Output scale for the level balance of a flute (1 for other horns).
    pub fn balance(&self) -> f64 {
        if self.emb.is_some() && self.jet.balance != 0.0 { (440.0 / self.jet_f).powf(self.jet.balance).clamp(0.25, 4.0) }
        else if self.brass && self.lips.balance != 0.0 { (self.lips.mu_at / self.jet_f).powf(self.lips.balance).clamp(0.05, 4.0) }
        else { 1.0 }
    }

    pub fn set_listen(&mut self, deg: f64) {
        self.rpos = 0;
        if deg == 90.0 {
            self.ldel = Vec::new();
            self.ring = Vec::new();
            return;
        }
        let cs = (deg * PI / 180.0).cos();
        let far = (self.n as f64 * self.dx * cs).max(0.0);      // the end of the bore nearest the listener arrives first
        // holes, the bell, a flute's embouchure hole, and last a membrane
        self.ldel = self.hnode.iter().copied().chain(std::iter::once(self.n)).chain(self.emb.iter().map(|e| e.node)).chain(self.mem.iter().map(|m| m.node)).map(|k| { let d = (far - k as f64 * self.dx * cs) / self.c / self.dt; (d.floor() as usize, d - d.floor()) }).collect();
        self.ring = vec![0.0; self.ldel.iter().map(|d| d.0).max().map_or(0, |d| d + 3)];
    }

    /// Flow `q` leaving source `j` (a hole, or the bell as the last one) now, heard after its travel time.
    #[inline]
    fn send(&mut self, j: usize, q: f64) {
        let (d, f) = self.ldel[j];
        let l = self.ring.len();
        // the wrap without a division (the delay is shorter than the ring, but a longer one is still taken right)
        let mut a = self.rpos + d;
        if a >= l { a -= l; if a >= l { a %= l } }
        let b = if a + 1 == l { 0 } else { a + 1 };
        self.ring[a] += (1.0 - f) * q;
        self.ring[b] += f * q;
    }

    /// Clear the acoustic state (after a numerical blow-up); fingering and parameters stay.
    /// Whether a tongue on the reed or the lips stops this horn (a jet has none: a flute is tongued by its air).
    pub fn has_tongue(&self) -> bool { self.emb.is_none() }

    pub fn reset(&mut self) {
        self.ring.iter_mut().for_each(|x| *x = 0.0);
        self.p.iter_mut().for_each(|x| *x = 0.0);
        self.u.iter_mut().for_each(|x| *x = 0.0);
        self.uh.iter_mut().for_each(|x| *x = 0.0);
        self.h_ul.iter_mut().for_each(|x| *x = 0.0);
        self.c_p.iter_mut().for_each(|x| *x = 0.0);
        self.tr_x = 0.0;
        self.tr_p = 0.0;
        self.aq.iter_mut().for_each(|x| *x = 0.0);
        self.ap.iter_mut().for_each(|x| *x = 0.0);
        for z in self.z.iter_mut() {
            z.iter_mut().for_each(|x| *x = 0.0);
        }
        self.y = 0.0;
        self.ly = self.lips.h0;
        self.lv = 0.0;
        self.lx = self.lips.fwd;
        self.lvx = 0.0;
        self.bz_rad.iter_mut().for_each(|x| *x = 0.0);
        self.bz_p.iter_mut().for_each(|x| *x = 0.0);
        self.bz_s = self.bz_t as f64 - self.bz_t0;
        self.mx = 0.0;
        self.mv = 0.0;
        self.mu_flow = 0.0;
        self.v = 0.0;
        self.ul = 0.0;
        self.e_u = 0.0;
        self.e_q = 0.0;
        self.e_uj = 0.0;
        self.e_qj = 0.0;
        self.m_p = 0.0;
        self.m_q = 0.0;
        self.m_qm = 0.0;
        self.e_ubar = 0.0;
        self.b_fast = 0.0;
        self.b_slow = 0.0;
        self.e_hist_b.iter_mut().for_each(|x| *x = 0.0);
        self.e_hist_uj.iter_mut().for_each(|x| *x = 0.0);
        self.e_lp = [0.0; 2];
        self.e_hp = [0.0; 2];
        self.e_bp = [0.0; 2];
        self.e_bp2 = [0.0; 2];
        self.e_hist.iter_mut().for_each(|x| *x = 0.0);
        self.last = 0.0;
        self.resets += 1;
    }
}

/// Turns controller values (breath 0..1, lip -1..1) into the reed drive, using the three fitted player
/// settings (pp, mf, ff) as anchors, and smooths them (the WX5 sends 7-bit steps).
/// One note's embouchure (Model::note_voicing).
#[derive(Debug, Clone, Copy, serde::Serialize, Deserialize, PartialEq)]
pub struct NoteEmb {
    pub note: u8,
    #[serde(default = "one")]
    pub g: f64,
    #[serde(default = "one")]
    pub h: f64,
    #[serde(default = "one")]
    pub qr: f64,
    /// The lip moved along the reed for this note: a factor on the lip position.
    #[serde(default = "one")]
    pub lip: f64,
    /// Other factors (pressure, opening, damping, lip) for soft and for loud breath; the entry's own are for the middle.
    #[serde(default)]
    pub soft: Option<[f64; 4]>,
    #[serde(default)]
    pub loud: Option<[f64; 4]>,
}

impl NoteEmb {
    /// The factors at breath b (0..1): soft up to 0.47, middle 0.59 to 0.71, loud from 0.83, straight lines between.
    pub fn at(&self, b: f64) -> [f64; 4] {
        let mid = [self.g, self.h, self.qr, self.lip];
        let (other, w) = if b < 0.59 { (self.soft, ((0.59 - b) / 0.12).clamp(0.0, 1.0)) } else { (self.loud, ((b - 0.71) / 0.12).clamp(0.0, 1.0)) };
        match other { Some(o) if w > 0.0 => [0, 1, 2, 3].map(|i| mid[i] + (o[i] - mid[i]) * w), _ => mid }
    }
    pub fn valid(&self) -> bool {
        let ok = |f: &[f64; 4]| f[..3].iter().all(|v| (0.3..=3.0).contains(v)) && (0.5..=1.6).contains(&f[3]);
        ok(&[self.g, self.h, self.qr, self.lip]) && self.soft.map_or(true, |f| ok(&f)) && self.loud.map_or(true, |f| ok(&f))
    }
}

pub struct Player {
    par: Params,
    /// The note's own embouchure (Model::note_voicing): factors on pressure, opening, damping; and their smoothed values.
    emb: [f64; 3],
    embv: [f64; 3],
    note_emb: Option<NoteEmb>,
    emb_lipv: f64,
    auto: [f64; 3],
    auto_lip: f64,
    auto_lipv: f64,
    pub breath: f64,
    lip: f64,
    smooth: f64,
    voicing: f64,
    lowv: f64,
    settle: f64,
    /// The engine's time step.
    dt: f64,
    /// The settle rate for one step (an exponential), kept for the setting it was worked out for.
    settle_memo: (f64, f64),
    /// On a palm-key note (set by the voice), and its smoothed value.
    palm: bool,
    palmv: f64,
}

impl Player {
    pub fn new(par: &Params) -> Player { Player::new_at(par, DT) }

    /// For an engine with time step `dt` (Engine::dt).
    pub fn new_at(par: &Params, dt: f64) -> Player {
        Player { dt, par: par.clone(), breath: 0.0, lip: 0.0, smooth: 1.0 - (-dt / (par.breath_ms.max(0.1) / 1000.0)).exp(), voicing: 0.0, lowv: 0.0, settle: 0.0, settle_memo: (f64::NAN, 0.0), palm: false, palmv: 0.0, emb: [1.0; 3], embv: [1.0; 3], note_emb: None, emb_lipv: 1.0, auto: [1.0; 3], auto_lip: 1.0, auto_lipv: 1.0 }
    }

    /// Breath b in 0..1: below 0.2 the pressure rises to the pp setting; 0.2 → pp, 0.6 → mf, 1.0 → ff.
    pub fn drive_for(par: &Params, b: f64, lip: f64, vented: bool) -> Drive {
        let lerp = |a: f64, c: f64, t: f64| a + (c - a) * t;
        let (bp, bm) = (par.b_pp, par.b_mf.max(par.b_pp + 1e-6));
        let bt = par.b_thr.clamp(1e-6, bp - 1e-6);
        let (g, h, qr) = if b < bp {
            let g = if par.g_thr <= 0.0 {
                par.g_pp * b / bp
            } else if b < bt {
                par.g_thr * b / bt
            } else {
                lerp(par.g_thr, par.g_pp, (b - bt) / (bp - bt))
            };
            (g, par.H_pp, par.qr_pp)
        } else if b < bm {
            let t = (b - bp) / (bm - bp);
            (lerp(par.g_pp, par.g_mf, t), lerp(par.H_pp, par.H_mf, t), lerp(par.qr_pp, par.qr_mf, t))
        } else {
            let t = ((b - bm) / (1.0 - bm).max(1e-6)).min(1.0);
            (lerp(par.g_mf, par.g_ff, t), lerp(par.H_mf, par.H_ff, t), lerp(par.qr_mf, par.qr_ff, t))
        };
        // lip (pitch-bend sensor): biting closes the reed opening, relaxing opens it (±30 %)
        let (vg, vh, vq) = if vented { (par.vent_g, par.vent_h, par.vent_qr) } else { (1.0, 1.0, 1.0) };
        // blowing pressure is a fraction of the closing pressure of the embouchure chosen for this breath and register;
        // the lip sensor then bends the opening without changing the breath
        let lp = par.lip_pos.clamp(0.4, 1.6);
        let close = if par.k_reed > 0.0 { (if lp == 1.0 { par.k_reed } else { par.k_reed / (lp * lp) }) * h * vh } else { par.pM };
        Drive { pm: g * vg * close, h: h * vh * (1.0 - 0.3 * lip.clamp(-1.0, 1.0)), qr: qr * vq, lip_pos: lp }
    }

    /// A new note starts: the upper-register embouchure goes back to its tight starting position.
    pub fn retrigger(&mut self) {
        self.settle = 0.0;
    }

    pub fn low_below(&self) -> f64 {
        self.par.low_below
    }

    pub fn set_params(&mut self, par: &Params) {
        self.par = par.clone();
        self.smooth = 1.0 - (-self.dt / (par.breath_ms.max(0.1) / 1000.0)).exp();
    }

    #[inline]
    /// Whether the note fingered is a palm-key note (above the second register).
    pub fn set_palm(&mut self, palm: bool) {
        self.palm = palm;
    }

    /// The embouchure of the note fingered: factors on blowing pressure, reed opening and lip damping.
    /// What the player moves while playing, on top of the note's embouchure: factors on blowing pressure, reed opening and lip damping.
    pub fn set_auto(&mut self, g: f64, h: f64, qr: f64) {
        self.auto = [g, h, qr];
    }

    /// The lip moved along the reed while playing: a factor on the lip position.
    pub fn set_auto_lip(&mut self, f: f64) {
        self.auto_lip = f.clamp(0.5, 1.6);
    }

    pub fn set_emb(&mut self, g: f64, h: f64, qr: f64) {
        self.emb = [g, h, qr];
        self.note_emb = None;
    }

    /// The embouchure of the note fingered, as the horn's table has it (it may differ for soft and loud breath, and move the lip).
    pub fn set_note_emb(&mut self, e: Option<NoteEmb>) {
        self.note_emb = e;
        if e.is_none() { self.emb = [1.0; 3] }
    }

    pub fn next(&mut self, breath_target: f64, lip_target: f64, vented: bool, low: bool) -> Drive {
        self.breath += self.smooth * (breath_target - self.breath);
        self.lip += self.smooth * (lip_target - self.lip);
        self.voicing += self.smooth * ((if vented { 1.0 } else { 0.0 }) - self.voicing);
        let a = Self::drive_for(&self.par, self.breath, self.lip, false);
        let mut b = Self::drive_for(&self.par, self.breath, self.lip, true);
        if vented && self.breath > 0.05 {
            if self.settle_memo.0 != self.par.vent_settle_ms { self.settle_memo = (self.par.vent_settle_ms, 1.0 - (-self.dt / (self.par.vent_settle_ms.max(1.0) / 1000.0)).exp()) }
            self.settle += self.settle_memo.1 * (1.0 - self.settle);
        } else {
            self.settle = 0.0;
        }
        b.h *= 1.0 + (self.par.vent_open - 1.0) * self.settle;
        let v = self.voicing;
        self.lowv += self.smooth * ((if low { 1.0 } else { 0.0 }) - self.lowv);
        // with a threshold set, the low-note embouchure comes in with the breath (it is there to hold loud low notes
        // down; at soft breath it would push them under the threshold)
        let lw = if self.par.g_thr > 0.0 { self.lowv * ((self.breath - self.par.b_pp) / (self.par.b_mf - self.par.b_pp).max(1e-6)).clamp(0.0, 1.0) } else { self.lowv };
        let lg = 1.0 + (self.par.low_g - 1.0) * lw;
        let lh = 1.0 + (self.par.low_h - 1.0) * lw;
        let lq = 1.0 + (self.par.low_qr - 1.0) * lw;
        // on the palm keys the lip moves along the reed: the free length changes, and the closing pressure with the stiffness (1 / length^2)
        self.palmv += self.smooth * ((if self.palm { 1.0 } else { 0.0 }) - self.palmv);
        let ne = self.note_emb.map(|e| e.at(self.breath));
        if let Some(f) = ne { self.emb = [f[0], f[1], f[2]] }
        self.emb_lipv += self.smooth * (ne.map_or(1.0, |f| f[3]) - self.emb_lipv);
        self.auto_lipv += self.smooth * (self.auto_lip - self.auto_lipv);
        let lf = (1.0 + (self.par.lip_palm - 1.0) * self.palmv) * self.auto_lipv * self.emb_lipv;
        let (lpos, lpm) = if lf == 1.0 { (a.lip_pos, 1.0) } else { ((a.lip_pos * lf).clamp(0.4, 1.6), 1.0 / (lf * lf)) };
        for i in 0..3 { self.embv[i] += self.smooth * (self.emb[i] * self.auto[i] - self.embv[i]) }
        let e = self.embv;
        Drive { pm: (a.pm + (b.pm - a.pm) * v) * lg * lpm * e[0], h: (a.h + (b.h - a.h) * v) * lh * e[1], qr: (a.qr + (b.qr - a.qr) * v) * lq * e[2], lip_pos: lpos }
    }
}
