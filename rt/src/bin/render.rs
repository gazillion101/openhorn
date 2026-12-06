//! Offline render for checking the Rust engine against the Python reference.
//! usage: render MODEL.json NOTE DYN SECONDS OUT.f64   (DYN = pp|mf|ff; raw little-endian f64 at 96 kHz)
use std::io::Write;
use openhorn_rt::control::{holes, vent};
use openhorn_rt::engine::*;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 6 {
        eprintln!("usage: render MODEL.json NOTE DYN SECONDS OUT.f64");
        std::process::exit(2);
    }
    let m = Model::load(&a[1]).unwrap_or_else(|e| { eprintln!("{e}"); std::process::exit(1) });
    let note: u8 = a[2].parse().expect("NOTE");
    let secs: f64 = a[4].parse().expect("SECONDS");
    let p = &m.params;
    let (g, h, qr) = match a[3].as_str() {
        "pp" => (p.g_pp, p.H_pp, p.qr_pp),
        "mf" => (p.g_mf, p.H_mf, p.qr_mf),
        "ff" => (p.g_ff, p.H_ff, p.qr_ff),
        d => { eprintln!("unknown dynamic {d}"); std::process::exit(2) }
    };
    let mut e = Engine::new(&m, 0.0);
    e.set_fingering(holes(m.kind, note), if vent(m.kind, note) { Some(note) } else { None }, true);
    let n = (secs * FS) as usize;
    let mut out = Vec::with_capacity(n * 8);
    let t0 = std::time::Instant::now();
    for k in 0..n {
        let env = (k as f64 / FS / 0.02).clamp(0.0, 1.0);          // same 20 ms ramp as synth/cone/fit.py simulate()
        let lp = p.lip_pos.clamp(0.4, 1.6);                         // the closing pressure follows the reed's stiffness, 1 / free length^2
        let s = e.step(Drive { pm: env * g * p.pM / (lp * lp), h, qr, lip_pos: lp });
        out.extend_from_slice(&s.to_le_bytes());
    }
    let el = t0.elapsed().as_secs_f64();
    std::fs::File::create(&a[5]).unwrap().write_all(&out).unwrap();
    eprintln!("{secs} s rendered in {el:.3} s ({:.1}x real time)", secs / el);
}
