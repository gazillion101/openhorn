//! How fast is the engine? Plays one note for some seconds and reports the share of real time it took.
//! usage: bench MODEL.json [seconds]
use openhorn_rt::chain::ChainParams;
use openhorn_rt::engine::Model;
use openhorn_rt::voice::Voice;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let model = Model::load(args.first().map(|s| s.as_str()).unwrap_or("alto_v17.json"))?;
    let secs: f64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(10.0);
    let mut chain = ChainParams::default();
    for (label, enabled) in [("engine alone", false), ("engine + effects, EQ, room", true)] {
        chain.enabled = enabled;
        let mut v = Voice::new(&model, 3.0, 2.0, chain.clone());
        v.set_note(Some(57));
        let n = (secs * 48000.0) as usize;
        let t0 = std::time::Instant::now();
        let mut acc = 0.0f64;
        for i in 0..n {
            if i % 48000 == 24000 { v.set_note(Some(57 + ((i / 48000) % 12) as u8)) }      // a new note every second
            let (l, r) = v.sample_stereo(0.7, 0.0);
            acc += l * l + r * r;
        }
        let dt = t0.elapsed().as_secs_f64();
        println!("{label:28}: {:5.1} % of real time ({:.1}x), rms {:.4}, {} cells, {}", 100.0 * dt / secs, secs / dt, (acc / (2 * n) as f64).sqrt(), model.n_cells, if cfg!(feature = "single") { "single precision" } else { "double precision" });
    }
    Ok(())
}
