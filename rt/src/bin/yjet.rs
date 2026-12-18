//! What the jet of a flute or recorder sees: the flow through the window per pressure across it, measured on the
//! engine itself with no breath. A short pulse of pressure in the window's branch, the flow through the window recorded.
//! usage: yjet MODEL.json NOTE > y.csv      NOTE: the sounding note whose fingering is held; prints pe,u at 96 kHz
//! (2 s), for an FFT elsewhere: Y = U / Pe.
use openhorn_rt::engine::{Drive, Engine, Model, FS};
use openhorn_rt::control::{chart, place};
use std::io::Write;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 2 { eprintln!("usage: yjet MODEL.json NOTE"); std::process::exit(2) }
    let m = Model::load(&a[0])?;
    let pl = place(m.kind, (a[1].parse::<i32>()? - m.pitch).clamp(0, 127) as u8, m.top());
    let mut e = Engine::new(&m, 0.0);
    e.set_params(&m.params);
    match chart(m.kind, pl.on_horn) { Some((c, h)) => e.set_chart(c, h, true), None => e.finger(pl.on_horn, true) }      // a recorder: its chart
    let d = Drive { pm: 0.0, h: m.params.H_mf, qr: m.params.qr_mf, lip_pos: 1.0 };
    for _ in 0..(0.05 * FS) as usize { e.step(d); }
    let (n, w) = ((2.0 * FS) as usize, 8usize);
    let mut o = std::io::BufWriter::new(std::io::stdout().lock());
    writeln!(o, "pe,u")?;
    for k in 0..n {
        e.probe_pe = if k < w { 1e-3 * 0.5 * (1.0 - (2.0 * std::f64::consts::PI * k as f64 / w as f64).cos()) } else { 0.0 };
        e.step(d);
        writeln!(o, "{},{}", e.probe_pe, e.window_flow())?;
    }
    Ok(())
}
