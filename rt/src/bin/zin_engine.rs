//! The engine's own input impedance, measured as UNSW measure a real horn: the reed held shut, a short pulse of flow
//! at the top of the bore, the pressure there recorded; Z = P / U. The reed's give is taken out (the measurement is
//! of the bore alone).
//! usage: zin_engine MODEL.json N_OPEN [VENT_NOTE] [--raw] > z.csv      prints f (Hz), Re Z, Im Z (Pa s / m^3) up to
//! 4 kHz; N_OPEN may be note=SOUNDING (the fingering the app plays for that note, vent included); --raw prints the flow, the pressure and the radiated sound at 96 kHz instead (u,p,out), for an FFT elsewhere
use openhorn_rt::engine::{Bore, Drive, Engine, Model, DT, FS};
use openhorn_rt::control::{holes, place, vent as vented};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 2 { eprintln!("usage: zin_engine MODEL.json N_OPEN [VENT_NOTE]"); std::process::exit(2) }
    let mut m = Model::load(&a[0])?;
    let mut on_horn: Option<u8> = None;
    let (n_open, vent): (usize, Option<u8>) = if let Some(n) = a[1].strip_prefix("note=") {
        let pl = place(m.kind, (n.parse::<i32>()? - m.pitch).clamp(0, 127) as u8, m.top());
        on_horn = Some(pl.on_horn);
        (holes(m.kind, pl.on_horn), if vented(m.kind, pl.on_horn) { Some(pl.on_horn) } else { None })
    } else { (a[1].parse()?, a.get(2).filter(|v| !v.starts_with("--")).map(|v| v.parse()).transpose()?) };
    let raw = a.iter().any(|x| x == "--raw");
    eprintln!("open holes {n_open}, vent {vent:?}");
    // no reed give: the bore alone; --with-vmp keeps the bore's vmp (the volume standing for the mouthpiece's chamber,
    // which a measurement through the mouthpiece includes)
    if !a.iter().any(|x| x == "--with-vmp") { if let Bore::Profile { vmp, .. } = &m.bore { m.params.cork_dv = -*vmp } }
    let mut e = Engine::new(&m, 0.0);
    e.set_params(&m.params);
    match on_horn { Some(n) => e.finger(n, true), None => e.set_fingering(n_open, vent, true) }        // note=: the horn's own fingering (its keywork, if it has one)
    e.tongue_on = true;
    let d = Drive { pm: 0.0, h: m.params.H_mf, qr: m.params.qr_mf, lip_pos: 1.0 };
    for _ in 0..(0.05 * FS) as usize { e.step(d); }
    // a raised-cosine pulse of flow, short against 4 kHz, small enough to stay linear
    let (n, w) = ((2.0 * FS) as usize, 8usize);
    let u0 = 1e-6;
    let mut u = vec![0.0f64; n];
    let mut p = vec![0.0f64; n];
    let mut out = vec![0.0f64; n];
    for k in 0..n {
        u[k] = if k < w { u0 * 0.5 * (1.0 - (2.0 * std::f64::consts::PI * k as f64 / w as f64).cos()) } else { 0.0 };
        e.probe_u = u[k];
        out[k] = e.step(d);
        p[k] = e.p0();
    }
    if raw {
        use std::io::Write;
        let mut o = std::io::BufWriter::new(std::io::stdout().lock());
        writeln!(o, "u,p,out")?;
        for k in 0..n { writeln!(o, "{},{},{}", u[k], p[k], out[k])?; }
        return Ok(());
    }
    // a plain DFT at the frequencies wanted (0.5 Hz steps); the response has died away well within 2 s
    println!("f,re,im");
    let mut f = 50.0;
    while f <= 4000.0 {
        let (mut pr, mut pi, mut ur, mut ui) = (0.0, 0.0, 0.0, 0.0);
        let wdt = 2.0 * std::f64::consts::PI * f * DT;
        let (c, s) = (wdt.cos(), wdt.sin());
        let (mut cr, mut ci) = (1.0f64, 0.0f64);
        for k in 0..n {
            pr += p[k] * cr; pi -= p[k] * ci;
            if k < w { ur += u[k] * cr; ui -= u[k] * ci; }
            let t = cr * c - ci * s; ci = cr * s + ci * c; cr = t;
        }
        let den = ur * ur + ui * ui;
        println!("{f},{},{}", (pr * ur + pi * ui) / den, (pi * ur - pr * ui) / den);
        f += 0.5;
    }
    Ok(())
}
