//! How fast is the engine? Holds notes across an instrument's range and reports the share of real time each took and
//! the slowest block of 256 samples (what a sound card's buffer of that size must wait for).
//! usage: bench MODEL.json [seconds per note] [--bare] [--coarse F]      (--bare: the engine without effects, EQ and room; --coarse 2: the engine at 48 kHz)
use openhorn_rt::chain::ChainParams;
use openhorn_rt::engine::Model;
use openhorn_rt::voice::Voice;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let model = Model::load(args.first().map(|s| s.as_str()).unwrap_or("alto_v29.json"))?;
    let secs: f64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(3.0);
    let mut chain = ChainParams::default();
    chain.enabled = !args.iter().any(|a| a == "--bare");
    // --coarse F: the engine F times as coarse (2: at 48 kHz)
    let coarse: f64 = args.iter().position(|a| a == "--coarse").and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(1.0);
    // sounding notes: the lowest, the middle, the top, and an octave above the top (the horn scaled smaller: the dearest)
    let (low, top) = (model.kind.low_note() as i32 + model.pitch, model.top() as i32 + model.pitch);
    let notes = [("lowest", low), ("middle", (low + top) / 2), ("top", top), ("top + 7", top + 7), ("top + 12", top + 12)];
    let mut line = format!("{:14} {:4} cells", args.first().map(|s| s.trim_end_matches(".json")).unwrap_or("alto_v29"), model.n_cells);
    let (mut worst_load, mut worst_blk) = (0.0f64, 0.0f64);
    for (label, note) in notes {
        let mut v = Voice::new_at(&model, 3.0, 2.0, chain.clone(), coarse);
        v.size = model.pitch;
        v.set_note(Some(note.clamp(0, 127) as u8));
        let n = (secs * 48000.0) as usize;
        let t0 = std::time::Instant::now();
        let (mut blk, mut slow, mut acc) = (t0, 0.0f64, 0.0f64);
        for i in 0..n {
            if i % 256 == 0 && i > 0 { slow = slow.max(blk.elapsed().as_secs_f64()); blk = std::time::Instant::now() }
            let (l, r) = v.sample_stereo(0.7, 0.0);
            acc += l * l + r * r;
        }
        let load = 100.0 * t0.elapsed().as_secs_f64() / secs;
        std::hint::black_box(acc);
        worst_load = worst_load.max(load); worst_blk = worst_blk.max(slow);
        line += &format!("  {label} {load:4.1}%");
    }
    println!("{line}   | worst {worst_load:4.1}% of real time, slowest 256 samples {:.2} ms of 5.33 ({})", worst_blk * 1e3, if cfg!(feature = "single") { "single precision" } else { "double precision" });
    Ok(())
}
