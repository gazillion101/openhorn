//! The start check (openhorn_rt::check) from the command line: every note of a horn started five ways at three breaths.
//! usage: speaks MODEL.json [--threads N]       prints a row per note (. = clean, otherwise the wrong starts), then totals
use openhorn_rt::check::{self, Horn};
use openhorn_rt::engine::Model;
use std::sync::atomic::{AtomicBool, AtomicUsize};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.is_empty() { eprintln!("usage: speaks MODEL.json [--threads N]"); std::process::exit(2) }
    let model = Model::load(&a[0])?;
    let threads = a.iter().position(|x| x == "--threads").and_then(|i| a.get(i + 1)).map(|v| v.parse().unwrap())
        .unwrap_or_else(|| std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4));
    let h = Horn { model: &model, params: &model.params, size: model.pitch };
    let t0 = std::time::Instant::now();
    let rows = check::run(&h, threads, &AtomicUsize::new(0), &AtomicBool::new(false));
    for n in check::notes(&model, model.pitch) {
        let tag: Vec<String> = rows.iter().filter(|r| r.note == n && r.wrong()).map(|r| format!("{}{}:{}", r.start.name(), r.breath, r.verdict.short())).collect();
        println!("{n:3}  {}", if tag.is_empty() { ".".into() } else { tag.join(" ") });
    }
    println!("wrong starts: {} of {} weighted: {} in ordinary playing: {} ({:.0} s)", rows.iter().filter(|r| r.wrong()).count(), rows.len(),
             check::weighted(&rows), rows.iter().filter(|r| r.fault()).count(), t0.elapsed().as_secs_f64());
    Ok(())
}
