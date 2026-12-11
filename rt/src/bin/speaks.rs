//! The start check (openhorn_rt::check) from the command line: every note of a horn started five ways at three breaths.
//! usage: speaks MODEL.json [--threads N] [--reed S] [--notes A-B]       prints a row per note (. = clean, otherwise the wrong starts), then totals
use openhorn_rt::check::{self, Horn};
use openhorn_rt::engine::{Model, Params};
use std::sync::atomic::{AtomicBool, AtomicUsize};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.is_empty() { eprintln!("usage: speaks MODEL.json [--threads N]"); std::process::exit(2) }
    let mut model = Model::load(&a[0])?;
    // --reed S: the reed strength S (2 to 4), the mouthpiece fitted and retuned (Params::reed_strength, check::retune)
    if let Some(st) = a.iter().position(|x| x == "--reed").and_then(|i| a.get(i + 1)).map(|v| v.parse::<f64>().unwrap()) {
        model.params.reed_strength = st;
        let own = Params { reed_strength: 0.0, ..model.params.clone() };
        let before = check::mean_cents(&Horn { model: &model, params: &own, size: model.pitch });
        let raw = check::mean_cents(&Horn { model: &model, params: &model.params, size: model.pitch });
        model.params = check::retune(&model, &model.params, model.pitch);
        let after = check::mean_cents(&Horn { model: &model, params: &model.params, size: model.pitch });
        println!("reed {st}: stiffness x{:.2}; pitch {before:+.1} c with the horn's own reed, {raw:+.1} c with this one, {after:+.1} c retuned (mouthpiece {:+.2} cm3 on the cork)", model.params.reed_factor(), model.params.cork_dv * 1e6);
    }
    let threads = a.iter().position(|x| x == "--threads").and_then(|i| a.get(i + 1)).map(|v| v.parse().unwrap())
        .unwrap_or_else(|| std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4));
    let h = Horn { model: &model, params: &model.params, size: model.pitch };
    let t0 = std::time::Instant::now();
    // --notes A-B: only these sounding notes
    let range = match a.iter().position(|x| x == "--notes").and_then(|i| a.get(i + 1)) {
        Some(v) => { let (lo, hi) = v.split_once('-').unwrap_or((v, v)); lo.parse::<u8>()?..=hi.parse::<u8>()? }
        None => check::notes(&model, model.pitch),
    };
    let rows = check::run_notes(&h, range.clone(), threads, &AtomicUsize::new(0), &AtomicBool::new(false));
    for n in range {
        let tag: Vec<String> = rows.iter().filter(|r| r.note == n && r.wrong()).map(|r| format!("{}{}:{}", r.start.name(), r.breath, r.verdict.short())).collect();
        println!("{n:3}  {}", if tag.is_empty() { ".".into() } else { tag.join(" ") });
    }
    println!("wrong starts: {} of {} weighted: {} in ordinary playing: {} ({:.0} s)", rows.iter().filter(|r| r.wrong()).count(), rows.len(),
             check::weighted(&rows), rows.iter().filter(|r| r.fault()).count(), t0.elapsed().as_secs_f64());
    Ok(())
}
