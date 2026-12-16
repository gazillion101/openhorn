//! A horn's tuning as it plays: every note started with a quick swell at several breaths, the settled pitch in cents
//! from the tempered note (check::render, check::pitch).
//! usage: tuning MODEL.json...        a row per sounding note; -- where no steady pitch
//! environment: NOTE=n one note only; B=0.6 one breath only; DB=1 prints the level in dB instead of the pitch
use openhorn_rt::check::{self, Horn, Start};
use openhorn_rt::engine::{Model, FS};
fn main() {
    let one: Option<f64> = std::env::var("B").ok().and_then(|v| v.parse().ok());
    let bs: Vec<f64> = match one { Some(b) => vec![b], None => vec![0.3, 0.45, 0.6, 0.75, 0.9, 1.0] };
    let only: Option<u8> = std::env::var("NOTE").ok().and_then(|v| v.parse().ok());
    for path in std::env::args().skip(1) {
        let model = Model::load(&path).unwrap();
        let h = Horn { model: &model, params: &model.params, size: model.pitch };
        println!("{path}  (sounding note; cents at breath {:?}; -- no steady pitch)", bs);
        let notes: Vec<u8> = check::notes(&model, model.pitch).filter(|n| only.map_or(true, |o| o == *n)).collect();
        let rows: Vec<Vec<Option<f64>>> = std::thread::scope(|sc| {
            let hs: Vec<_> = notes.iter().map(|&n| { let h = &h; let bs = &bs; sc.spawn(move || bs.iter().map(|&b| {
                let x = check::render(h, n, Start::Swell, b); let x = &x[x.len() - (0.18 * FS) as usize..];
                { let db = 10.0 * (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64 + 1e-12).log10(); if std::env::var("DB").is_ok() { Some(db) } else { check::pitch(x, check::hz(n as f64)).map(|f| 1200.0 * (f / check::hz(n as f64)).log2()) } }
            }).collect()) }).collect();
            hs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        for (n, r) in notes.iter().zip(rows) {
            println!("{n:4}  {}", r.iter().map(|c| c.map(|c| format!("{c:+5.0}")).unwrap_or("   --".into())).collect::<Vec<_>>().join(" "));
        }
    }
}
