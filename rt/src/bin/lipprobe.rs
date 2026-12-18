//! What a brass player's lips and the tube do on one note at one breath, for comparing with published measurements.
//! usage: lipprobe MODEL.json NOTE BREATH(0..127) [OUT.csv]
//! Prints: the mouth pressure, the swing of the pressure in the mouthpiece, the lips' largest opening and the part of a
//! period they are shut, the largest flow, the forward wave at the start of the bell and its steepest rise, and the
//! distance at which that wave would become a shock in a plain tube. OUT.csv: the last 40 ms, sample by sample (96 kHz).
use openhorn_rt::chain::ChainParams;
use openhorn_rt::engine::{Model, FS};
use openhorn_rt::voice::Voice;
use std::io::Write;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 3 { eprintln!("usage: lipprobe MODEL.json NOTE BREATH [OUT.csv]"); std::process::exit(2) }
    let m = Model::load(&a[0])?;
    let (note, breath): (u8, f64) = (a[1].parse()?, a[2].parse::<f64>()? / 127.0);
    let mut v = Voice::new(&m, 3.0, 2.0, ChainParams { enabled: false, ..ChainParams::default() });
    v.set_note(Some(note));
    // the voice runs at 48 kHz and steps the engine twice a sample: the probe is read once a sample
    let n = (1.5 * 48000.0) as usize;
    let mut rows: Vec<[f64; 5]> = Vec::with_capacity(n);
    // LP_TO=NOTE LP_CSV=FILE: a slur to that note after 1 s; the samples from 5 ms before to 40 ms after it (with the output) go to FILE
    let to: Option<u8> = std::env::var("LP_TO").ok().and_then(|v| v.parse().ok());
    let mut slur: Vec<String> = Vec::new();
    for i in 0..n {
        if i == 48000 { if let Some(t) = to { v.set_note(Some(t)) } }
        let y = v.sample(breath, 0.0); rows.push(v.lip_probe());
        if to.is_some() && i >= 48000 - 240 && i < 48000 + 1920 { let r = v.lip_probe(); slur.push(format!("{},{},{},{},{},{}", r[0], r[1], r[2], r[3], r[4], y)) }
    }
    if let (Some(_), Ok(f)) = (to, std::env::var("LP_CSV")) { std::fs::write(f, slur.join("\n"))? }
    let tail = &rows[n - 9600..];
    let mx = |k: usize| tail.iter().map(|r| r[k]).fold(f64::MIN, f64::max);
    let mn = |k: usize| tail.iter().map(|r| r[k]).fold(f64::MAX, f64::min);
    let shut = tail.iter().filter(|r| r[2] <= 0.0).count() as f64 / tail.len() as f64;
    let dpdt = tail.windows(2).map(|w| (w[1][4] - w[0][4]) * 48000.0).fold(0.0, f64::max);
    let xs = 1.2 * 343.0f64.powi(3) / (1.2 * dpdt.max(1e-9));
    // the note's frequency from the forward wave's upward zero crossings
    let mean = tail.iter().map(|r| r[4]).sum::<f64>() / tail.len() as f64;
    let zc: Vec<f64> = tail.windows(2).enumerate().filter(|(_, w)| w[0][4] < mean && w[1][4] >= mean).map(|(i, w)| i as f64 + (mean - w[0][4]) / (w[1][4] - w[0][4])).collect();
    let f = if zc.len() > 2 { 48000.0 * (zc.len() - 1) as f64 / (zc[zc.len() - 1] - zc[0]) } else { 0.0 };
    let fn_ = 440.0 * 2f64.powf((note as f64 - 69.0) / 12.0);
    print!("{:6.1} Hz ({:+5.0} c) ", f, 1200.0 * (f / fn_).log2());
    println!("pm {:6.0} Pa | mouthpiece {:7.0} .. {:6.0} Pa | opening max {:5.2} mm, shut {:4.1}% | flow max {:6.1} cm3/s | bell-ward wave {:6.0} .. {:6.0} Pa, rise {:6.1} MPa/s, shock at {:6.2} m",
        tail[0][0], mn(1), mx(1), mx(2) * 1e3, shut * 100.0, mx(3) * 1e6, mn(4), mx(4), dpdt / 1e6, xs);
    if let Some(p) = a.get(3) {
        let mut o = std::io::BufWriter::new(std::fs::File::create(p)?);
        writeln!(o, "pm,p,h,u,pf")?;
        for r in &tail[tail.len() - 1920..] { writeln!(o, "{},{},{},{},{}", r[0], r[1], r[2], r[3], r[4])? }
    }
    let _ = FS;
    Ok(())
}
