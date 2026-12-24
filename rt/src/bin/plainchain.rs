//! The effects a built-in instrument plays with when it has no preset ("Plain"), as JSON: what bank::plain_chain makes
//! of the app's starting effects. For the browser demo's instrument files (tools/web_instruments.py).
//! usage: plainchain ID        (the instrument's id in bank::HORNS, e.g. violin)
use openhorn_rt::bank;

fn main() {
    let id = std::env::args().nth(1).unwrap_or_else(|| { eprintln!("usage: plainchain ID"); std::process::exit(2) });
    let Some(h) = bank::HORNS.iter().find(|h| h.1 == id) else { eprintln!("no instrument {id}"); std::process::exit(1) };
    let model = openhorn_rt::engine::Model::parse(h.2, h.1).expect("a built-in instrument");
    let base: openhorn_rt::chain::ChainParams = serde_json::from_str(bank::CHAIN).expect("the app's starting effects");
    println!("{}", serde_json::to_string(&bank::plain_chain(&base, h.1, model.kind, None)).expect("json"));
}
