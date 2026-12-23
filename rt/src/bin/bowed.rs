//! Offline render of one bowed string, for checking the string model.
//! usage: bowed LENGTH TENSION MASS INHARM B1 B2 STOP_HZ BOW_FRACTION SPEED FORCE SECONDS OUT.f64
//!   STOP_HZ: the note sounded (0: the open string). BOW_FRACTION: the bow's distance from the bridge over the
//!   sounding length. Raw little-endian f64 pairs at 96 kHz: bridge force (N), string velocity under the bow (m/s).
use std::io::Write;
use openhorn_rt::string::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() == 8 && a[1] == "voice" {
        // bowed voice FILE.json KEY BREATH LIP SECONDS OUT.f64 : the instrument as played, 48 kHz, raw f64
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&a[2]).expect("file")).expect("json");
        let m: BowedModel = serde_json::from_value(v["bowed"].clone()).expect("bowed");
        assert!(m.valid(), "not a valid string file");
        let mut bv = BowedVoice::new(&m);
        let (key, breath, lip, secs): (u8, f64, f64, f64) = (a[3].parse().unwrap(), a[4].parse().unwrap(), a[5].parse().unwrap(), a[6].parse().unwrap());
        // SUL=n: on string n (0 the lowest), wherever the rule would play it
        match std::env::var("SUL").ok().and_then(|x| x.parse::<usize>().ok()) { Some(st) => bv.finger_on(st, key.saturating_sub(m.strings[st.min(m.strings.len() - 1)].open)), None => bv.finger(key) }
        let n = (secs * 48000.0) as usize;
        let mut out = Vec::with_capacity(n * 8);
        let (mut stick, t0) = (0usize, std::time::Instant::now());
        for k in 0..n {
            let b = if k < n - 9600 { breath } else { 0.0 };           // the last 0.2 s: the bow stopped on the string
            let x = bv.sample(b, lip, 1.0);
            if bv.sticking() { stick += 1 }
            out.extend_from_slice(&x.to_le_bytes());
        }
        std::fs::File::create(&a[7]).unwrap().write_all(&out).unwrap();
        eprintln!("{:.2} Hz, sticking {:.1} %, {:.1}x real time", bv.sounding_hz(), 100.0 * stick as f64 / n as f64, secs / t0.elapsed().as_secs_f64());
        return;
    }
    if a.len() == 5 && a[1] == "seq" {
        // bowed seq FILE.json OUT.f64 KEY:BREATH:LIP:SECONDS,... : notes one after another without a break, 48 kHz, raw f64
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&a[2]).expect("file")).expect("json");
        let m: BowedModel = serde_json::from_value(v["bowed"].clone()).expect("bowed");
        let mut bv = BowedVoice::new(&m);
        let mut out = Vec::new();
        for part in a[4].split(',') {
            let f: Vec<f64> = part.split(':').map(|x| x.parse().expect("number")).collect();
            bv.finger(f[0] as u8);
            for _ in 0..(f[3] * 48000.0) as usize { out.extend_from_slice(&bv.sample(f[1], f[2], 1.0).to_le_bytes()) }
        }
        std::fs::File::create(&a[3]).unwrap().write_all(&out).unwrap();
        return;
    }
    if a.len() < 13 { eprintln!("usage: bowed LENGTH TENSION MASS INHARM B1 B2 STOP_HZ BOW_FRACTION SPEED FORCE SECONDS OUT.f64"); std::process::exit(2) }
    let f = |i: usize| -> f64 { a[i].parse().unwrap_or_else(|_| { eprintln!("bad number {}", a[i]); std::process::exit(2) }) };
    let spec = StringSpec { length: f(1), tension: f(2), mass: f(3), inharm: f(4), b1: f(5), b2: f(6), twist_hz: std::env::var("TWIST_HZ").ok().and_then(|x| x.parse().ok()).unwrap_or(0.0), twist_z: std::env::var("TWIST_Z").ok().and_then(|x| x.parse().ok()).unwrap_or(0.0), twist_q: 34.0 };
    let fs = 96000.0;
    let mut s = BowedString::new(spec, 1.0 / fs, std::env::var("TOP_HZ").ok().and_then(|x| x.parse().ok()).unwrap_or(20000.0));
    let len = if f(7) > 0.0 { spec.length * spec.open_hz() / f(7) } else { spec.length };
    if std::env::var("STEADY").is_ok() { s.friction = Friction::Steady }
    s.set(len, f(8) * len);
    let n = (f(11) * fs) as usize;
    let mut out = Vec::with_capacity(n * 16);
    let mut stick = 0usize;
    let accel: Option<f64> = std::env::var("ACCEL").ok().and_then(|x| x.parse().ok());
    let fstart: Option<f64> = std::env::var("F_START").ok().and_then(|x| x.parse().ok());
    for k in 0..n {
        let env = (k as f64 / fs / 0.05).clamp(0.0, 1.0);
        // F_START: the force of the first half second, gliding to FORCE over the next 0.3 s (does a settled note hold?)
        let t = k as f64 / fs;
        let force = match fstart { Some(f0) => f0 + (f(10) - f0) * ((t - 0.5) / 0.3).clamp(0.0, 1.0), None => f(10) };
        // ACCEL (m/s^2): the bow speeds up at this rate to SPEED under the full force from the start (a stroke's beginning)
        let x = match accel { Some(ac) => s.step(Bow { speed: (ac * t).min(f(9)), force, from_bridge: 0.0 }), None => s.step(Bow { speed: env * f(9), force: env * force, from_bridge: 0.0 }) };
        if s.sticking { stick += 1 }
        out.extend_from_slice(&x.to_le_bytes());
        out.extend_from_slice(&s.v_bow_point.to_le_bytes());
    }
    std::fs::File::create(&a[12]).unwrap().write_all(&out).unwrap();
    eprintln!("open {:.2} Hz, sounding {:.2} Hz, {} modes, impedance {:.3} kg/s, response {:.3} m/s per N (1/2Z = {:.3}), sticking {:.1} % of the time",
              spec.open_hz(), s.sounding_hz(), s.modes(), spec.impedance(), s.response(), 0.5 / spec.impedance(), 100.0 * stick as f64 / n as f64);
}
