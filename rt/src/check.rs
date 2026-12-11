//! Does every note speak cleanly? The start check of `synth/takes/speaks.py`, here so the app can run it on the horn
//! and player being played (the Horn tab's "Check how every note starts"), and `speaks` from the command line.
//!
//! Each note is started five ways at three breaths: the breath stepped on (a keyboard), tongued (the reed held shut
//! while the breath builds, then let go after 20 ms), a quick swell over 20 ms (a wind controller), and the breath
//! rising as tanh over one period of the note or over 30 ms (Colinot et al. 2021, eq. 17). Every 20 ms of the first
//! 400 ms is judged by its periodicity (`judge`); a start is wrong when three windows in a row (some 80 ms) sound
//! another register, or when the note settles in one.
//! Ours, to confirm (2026-12-11): the starts, the breaths, the windows, the thresholds in `judge`, and the weights in
//! `Start::weight` that say which wrong starts are faults and which are the horn's expression.
use crate::chain::ChainParams;
use crate::engine::{Model, Params};
use crate::voice::Voice;

pub const FS: f64 = 48000.0;
pub const BREATHS: [f64; 3] = [0.45, 0.7, 1.0];
pub const STARTS: [Start; 5] = [Start::Step, Start::Tongue, Start::Swell, Start::RiseT, Start::Rise30];
/// Windows in a row (20 ms apart) in the wrong register that make a start wrong.
pub const RUN: u32 = 3;
/// Weight of a wrong start on the lowest seven notes: they are multistable on a real saxophone too (Colinot et al.
/// 2021: 20-60 % first register over the player's controls).
pub const LOW_W: f64 = 0.25;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Start { Step, Tongue, Swell, RiseT, Rise30 }

impl Start {
    pub fn name(self) -> &'static str {
        match self { Start::Step => "step", Start::Tongue => "tongue", Start::Swell => "swell", Start::RiseT => "riseT", Start::Rise30 => "rise30" }
    }
    pub fn words(self) -> &'static str {
        match self {
            Start::Step => "breath stepped on",
            Start::Tongue => "tongued",
            Start::Swell => "swelled over 20 ms",
            Start::RiseT => "smooth rise, one period",
            Start::Rise30 => "smooth rise, 30 ms",
        }
    }
    /// How much a wrong start counts. Ordinary playing (tongued or swelled, soft or medium breath) must be clean: 1.
    /// Pushing the horn (full breath, an abrupt step, the published smooth rises) may make it slip now and then: the
    /// instability a player uses for expression (owner, 2026-12-11).
    pub fn weight(self, breath: f64) -> f64 {
        match self {
            Start::Tongue | Start::Swell => if breath < 0.9 { 1.0 } else { 0.5 },
            Start::Step => 0.25,
            Start::RiseT | Start::Rise30 => 0.5,
        }
    }
}

/// One 40 ms window against the note.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Window { Ok, Up, Low }

/// What a start came to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Ok,
    /// No sound once settled.
    Silent,
    /// Settled in another register.
    Register,
    /// Started in the register below (or none) for this many 20 ms windows in a row, then came right.
    StartLow(u32),
    /// Started in a register above for this many windows.
    StartUp(u32),
}

impl Verdict {
    pub fn words(self) -> String {
        match self {
            Verdict::Ok => "clean".into(),
            Verdict::Silent => "silent".into(),
            Verdict::Register => "settles in another register".into(),
            Verdict::StartLow(n) => format!("starts below for {} ms", 20 * n + 20),
            Verdict::StartUp(n) => format!("starts above for {} ms", 20 * n + 20),
        }
    }
    pub fn short(self) -> String {
        match self {
            Verdict::Ok => "ok".into(),
            Verdict::Silent => "silent".into(),
            Verdict::Register => "register".into(),
            Verdict::StartLow(n) => format!("start-low{n}"),
            Verdict::StartUp(n) => format!("start-up{n}"),
        }
    }
}

pub fn hz(note: f64) -> f64 { 440.0 * 2f64.powf((note - 69.0) / 12.0) }

/// Normalised autocorrelation at lags within 3 % of `l0`, the best of them.
fn corr(x: &[f64], l0: f64) -> f64 {
    let mut best = -1.0f64;
    let lo = ((l0 * 0.97) as usize).max(1);
    let hi = (l0 * 1.03).ceil() as usize;
    for l in lo..=hi {
        if l + 64 >= x.len() { break }
        let (a, b) = (&x[..x.len() - l], &x[l..]);
        let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
        for (u, v) in a.iter().zip(b) { ab += u * v; aa += u * u; bb += v * v }
        best = best.max(ab / (aa * bb + 1e-30).sqrt());
    }
    best
}

/// One window against the note's frequency `f0`, from its periodicity, which does not depend on how strong the
/// radiated fundamental is (a low tenor note radiates little of it): Ok (it repeats every period of the note), Up (every
/// half or third period as well: a higher register), Low (only every two periods, or not at all), None when too quiet.
/// Ours, to confirm (2026-12-11): 0.6 periodic; 0.9 of the note's own for a higher register.
pub fn judge(seg: &[f64], f0: f64) -> Option<Window> {
    let m = seg.iter().sum::<f64>() / seg.len() as f64;
    let x: Vec<f64> = seg.iter().map(|v| v - m).collect();
    if (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt() < 1e-3 { return None }
    let t = FS / f0;
    let rt = corr(&x, t);
    if corr(&x, t / 2.0).max(corr(&x, t / 3.0)) > 0.9 * rt && rt > 0.6 { return Some(Window::Up) }
    if rt > 0.6 { Some(Window::Ok) } else { Some(Window::Low) }
}

/// What the player does: the note pressed, the breath (0..127), the tongue on the reed or off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev { Note(u8), Breath(u8), Tongue(bool) }

fn byte(x: f64) -> u8 { (x * 127.0).round().clamp(1.0, 127.0) as u8 }

/// The start's events, in time order, and when the start is judged from (s).
pub fn events(note: u8, start: Start, b: f64) -> (Vec<(f64, Ev)>, f64) {
    let mut ev = vec![(0.0, Ev::Note(note))];
    let mut t = 0.1;
    match start {
        Start::Step => ev.push((t, Ev::Breath(byte(b)))),
        Start::Tongue => { ev.extend([(t - 0.0005, Ev::Tongue(true)), (t, Ev::Breath(byte(b))), (t + 0.02, Ev::Tongue(false))]); t += 0.02 }
        Start::Swell => ev.extend((1..6).map(|k| (t + 0.004 * k as f64, Ev::Breath(byte(b * k as f64 / 5.0))))),
        Start::RiseT | Start::Rise30 => {
            let tau = if start == Start::RiseT { 1.0 / hz(note as f64) } else { 0.03 };
            let n = (10.0 * tau / 0.001) as usize + 1;
            ev.extend((0..n).map(|k| (t + 0.001 * k as f64, Ev::Breath(byte(b / 2.0 * (1.0 + ((0.001 * k as f64 - 5.0 * tau) / tau).tanh()))))));
            t += 5.0 * tau;
        }
    }
    ev.push((t + 0.7, Ev::Breath(0)));
    ev.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    (ev, t)
}

/// The horn: a model, the player's settings and its size (semitones, Voice::size).
pub struct Horn<'a> { pub model: &'a Model, pub params: &'a Params, pub size: i32 }

/// The sounding notes the check plays: the horn's lowest to its top, at its size.
pub fn notes(model: &Model, size: i32) -> std::ops::RangeInclusive<u8> {
    let lo = (model.kind.low_note() as i32 + size).clamp(0, 127) as u8;
    let hi = (model.top() as i32 + size).clamp(0, 127) as u8;
    lo..=hi
}

/// Play one start as `replay` would (no effects, volume 0.5 through tanh) and keep the sound from the judging point on.
pub fn render(h: &Horn, note: u8, start: Start, b: f64) -> Vec<f64> {
    let (ev, t0) = events(note, start, b);
    let mut voice = Voice::new(h.model, 3.0, 2.0, ChainParams::default());
    voice.set_params(h.params);
    voice.size = h.size;
    let n = ((t0 + 0.43) * FS) as usize;
    let k0 = (t0 * FS) as usize;
    let (mut breath, mut i) = (0.0f64, 0usize);
    let mut out = Vec::with_capacity(n - k0);
    for k in 0..n {
        let t = k as f64 / FS;
        while i < ev.len() && ev[i].0 <= t {
            match ev[i].1 {
                Ev::Note(m) => voice.set_note(Some(m)),
                Ev::Breath(v) => breath = v as f64 / 127.0,
                Ev::Tongue(on) => voice.set_tongue(on),
            }
            i += 1;
        }
        let o = (voice.sample(breath, 0.0) * 0.5).tanh();
        if k >= k0 { out.push(o) }
    }
    out
}

/// Judge a start's sound (from the judging point on, as `render` gives it).
pub fn verdict(x: &[f64], note: u8) -> Verdict {
    let f0 = hz(note as f64);
    let j: Vec<Option<Window>> = (0..20).map(|k| {
        let (a, b) = (k * 960, (k * 960 + 1920).min(x.len()));
        if b <= a + 128 { None } else { judge(&x[a..b], f0) }
    }).collect();
    let settled: Vec<Window> = j[12..].iter().flatten().copied().collect();
    if settled.is_empty() { return Verdict::Silent }
    if (settled.iter().filter(|w| **w == Window::Ok).count() as f64) < settled.len() as f64 / 2.0 { return Verdict::Register }
    // the longest stretch in the wrong register; a window or two is the blip a real reed makes too
    let (mut run, mut best, mut kind) = (0u32, 0u32, Window::Ok);
    for w in &j[1..12] {
        run = match w { Some(w) if *w != Window::Ok => run + 1, _ => 0 };
        if run > best { best = run; kind = w.unwrap() }
    }
    if best < RUN { Verdict::Ok } else if kind == Window::Up { Verdict::StartUp(best) } else { Verdict::StartLow(best) }
}

/// One start of one note.
#[derive(Clone, Copy, Debug)]
pub struct Row { pub note: u8, pub start: Start, pub breath: f64, pub verdict: Verdict }

impl Row {
    pub fn wrong(&self) -> bool { self.verdict != Verdict::Ok }
    /// A fault in ordinary playing (weight 1), not a slip at the extremes.
    pub fn fault(&self) -> bool { self.wrong() && self.start.weight(self.breath) >= 1.0 }
}

/// Every start of every note of the horn, on `threads` threads. `done` counts the starts judged so far (for a progress
/// bar), `stop` ends it early (the rows judged by then are returned).
pub fn run(h: &Horn, threads: usize, done: &std::sync::atomic::AtomicUsize, stop: &std::sync::atomic::AtomicBool) -> Vec<Row> {
    run_notes(h, notes(h.model, h.size), threads, done, stop)
}

/// As `run`, on the given notes only.
pub fn run_notes(h: &Horn, notes: impl Iterator<Item = u8>, threads: usize, done: &std::sync::atomic::AtomicUsize, stop: &std::sync::atomic::AtomicBool) -> Vec<Row> {
    use std::sync::atomic::Ordering;
    let jobs: Vec<(u8, Start, f64)> = notes.flat_map(|n| STARTS.iter().flat_map(move |&s| BREATHS.iter().map(move |&b| (n, s, b)))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = std::sync::Mutex::new(Vec::with_capacity(jobs.len()));
    std::thread::scope(|sc| {
        for _ in 0..threads.max(1) {
            sc.spawn(|| loop {
                if stop.load(Ordering::Relaxed) { break }
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(&(note, start, breath)) = jobs.get(i) else { break };
                let verdict = verdict(&render(h, note, start, breath), note);
                out.lock().unwrap().push(Row { note, start, breath, verdict });
                done.fetch_add(1, Ordering::Relaxed);
            });
        }
    });
    let mut rows = out.into_inner().unwrap();
    let key = |r: &Row| (r.note, STARTS.iter().position(|s| *s == r.start).unwrap(), (r.breath * 100.0) as u32);
    rows.sort_by_key(key);
    rows
}

/// How many starts the check plays on this horn.
pub fn count(model: &Model, size: i32) -> usize { notes(model, size).count() * STARTS.len() * BREATHS.len() }

/// Wrong starts weighted by `Start::weight`, those on the lowest seven notes `LOW_W` times that.
pub fn weighted(rows: &[Row]) -> f64 {
    let lo = rows.iter().map(|r| r.note).min().unwrap_or(0);
    rows.iter().filter(|r| r.wrong()).map(|r| if r.note < lo.saturating_add(7) { LOW_W } else { 1.0 } * r.start.weight(r.breath)).sum()
}

/// The pitch of a steady stretch, Hz: the autocorrelation's peak within a fifth of `f0`, refined by a parabola.
pub fn pitch(x: &[f64], f0: f64) -> Option<f64> {
    let m = x.iter().sum::<f64>() / x.len() as f64;
    let x: Vec<f64> = x.iter().map(|v| v - m).collect();
    let t = FS / f0;
    let (lo, hi) = ((t / 1.25) as usize, (t * 1.25) as usize + 1);
    if hi + 2 >= x.len() { return None }
    let r = |l: usize| { let (a, b) = (&x[..x.len() - l], &x[l..]); let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0); for (u, v) in a.iter().zip(b) { ab += u * v; aa += u * u; bb += v * v } ab / (aa * bb + 1e-30).sqrt() };
    let rs: Vec<f64> = (lo - 1..=hi + 1).map(r).collect();
    let i = (1..rs.len() - 1).max_by(|&a, &b| rs[a].partial_cmp(&rs[b]).unwrap())?;
    if rs[i] < 0.6 { return None }
    let (a, b, c) = (rs[i - 1], rs[i], rs[i + 1]);
    let d = if (a - 2.0 * b + c).abs() > 1e-12 { 0.5 * (a - c) / (a - 2.0 * b + c) } else { 0.0 };
    Some(FS / ((lo - 1 + i) as f64 + d))
}

/// Mean pitch, in cents from the tempered notes, of eight notes across both registers, tongued at medium breath.
pub fn mean_cents(h: &Horn) -> f64 {
    let ns: Vec<u8> = notes(h.model, h.size).collect();
    // evenly from the third note to the third from the top: the lowest and the palm notes are the least steady
    let (a, b) = (2.min(ns.len() - 1), ns.len().saturating_sub(3).max(2.min(ns.len() - 1)));
    let pick: Vec<u8> = (0..8).map(|k| ns[a + k * (b - a) / 7]).collect();
    let c: Vec<f64> = std::thread::scope(|sc| {
        let hs: Vec<_> = pick.iter().map(|&n| sc.spawn(move || {
            let x = render(h, n, Start::Tongue, 0.6);
            pitch(&x[(0.25 * FS) as usize..], hz(n as f64)).map(|f| 1200.0 * (f / hz(n as f64)).log2())
        })).collect();
        hs.into_iter().filter_map(|j| j.join().ok().flatten()).collect()
    });
    if c.is_empty() { 0.0 } else { c.iter().sum::<f64>() / c.len() as f64 }
}

/// Retune after a change of reed, as a player does: the mouthpiece moved on the cork (Params::cork_dv, m^3) until the
/// horn plays, on average, where it plays with its own reed. Returns the settings with `cork_dv` set.
pub fn retune(model: &Model, params: &Params, size: i32) -> Params {
    let mut p = params.clone();
    p.cork_dv = 0.0;
    if params.reed_strength <= 0.0 { return p }
    let own = Params { reed_strength: 0.0, cork_dv: 0.0, ..params.clone() };
    let target = mean_cents(&Horn { model, params: &own, size });
    let at = |dv: f64| { let q = Params { cork_dv: dv, ..p.clone() }; mean_cents(&Horn { model, params: &q, size }) - target };
    // the volume at the top of the bore lowers the pitch: secant steps from no move and a move of a fifth of a cm^3
    let mut x0 = 0.0;
    let mut e0 = at(x0);
    if e0.abs() < 1.0 { return p }
    let mut x1 = 0.2e-6 * e0.signum();          // sharp: more volume
    let mut e1 = at(x1);
    for _ in 0..5 {
        if e1.abs() < 1.0 || (e1 - e0).abs() < 1e-6 { break }
        let x2 = (x1 - e1 * (x1 - x0) / (e1 - e0)).clamp(-3e-6, 3e-6);
        x0 = x1; e0 = e1; x1 = x2; e1 = at(x1);
    }
    p.cork_dv = if e1.abs() <= e0.abs() { x1 } else { x0 };
    p
}
