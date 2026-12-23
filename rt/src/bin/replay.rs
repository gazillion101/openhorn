//! Offline replay of a recorded take's MIDI through the voice (model + chain) -> 16-bit mono WAV at 48 kHz.
//! usage: replay MODEL.json TAKE_midi.json OUT.wav [--chain chain.json | --plain ID] [--volume V] [--bend SEMITONES] [--transpose N]
//! The take's MIDI file is a JSON list of [seconds, status, data1, data2] (see synth/takes/).
use std::io::Write;
use openhorn_rt::chain::{self, ChainParams};
use openhorn_rt::control::{decode, fingered, Event};
use openhorn_rt::engine::Model;
use openhorn_rt::voice::Voice;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 3 { eprintln!("usage: replay MODEL.json TAKE_midi.json OUT.wav [--chain F] [--volume V] [--bend S] [--transpose N]"); std::process::exit(2) }
    let model = Model::load(&a[0])?;
    let ev: Vec<Vec<f64>> = serde_json::from_str(&std::fs::read_to_string(&a[1])?)?;
    // --plain ID: the effects of the app's "Plain" preset for the instrument with that id (bank.rs), as the app plays it
    let chain = match (arg(&a, "--chain"), arg(&a, "--plain")) {
        (Some(p), _) => chain::load(&p)?,
        (None, Some(id)) => openhorn_rt::bank::plain_chain(&serde_json::from_str(openhorn_rt::bank::CHAIN)?, &id, model.kind, None),
        (None, None) => ChainParams::default(),
    };
    // --dry: no room (reverb, echo), to judge the instrument's own sound
    let chain = if a.iter().any(|x| x == "--dry") { ChainParams { rev_mix: 0.0, echo_mix: 0.0, ..chain } } else { chain };
    let volume: f64 = arg(&a, "--volume").map(|v| v.parse().unwrap()).unwrap_or(3.0);
    let bend: f64 = arg(&a, "--bend").map(|v| v.parse().unwrap()).unwrap_or(2.0);
    let transpose: i32 = arg(&a, "--transpose").map(|v| v.parse().unwrap()).unwrap_or(0);
    // --coarse F: the engine F times as coarse (2: at 48 kHz)
    let coarse: f64 = arg(&a, "--coarse").map(|v| v.parse().unwrap()).unwrap_or(1.0);
    let mut voice = Voice::new_at(&model, 3.0, bend, chain, coarse);
    if let Some(v) = arg(&a, "--tongue-ms") { voice.set_tongue_ms(v.parse().unwrap()) }
    voice.fine = a.iter().any(|x| x == "--fine");
    voice.size = arg(&a, "--size").map(|v| v.parse().unwrap()).unwrap_or(model.pitch);
    let dur = ev.last().map(|e| e[0]).unwrap_or(0.0) + 1.0;
    let n = (dur * 48000.0) as usize;
    let (mut breath, mut lip, mut state, mut i) = (0.0f64, 0.0f64, None, 0usize);
    let mut pcm: Vec<u8> = Vec::with_capacity(n * 2);
    let t0 = std::time::Instant::now();
    // the slowest block of 256 samples (5.3 ms of sound): what a sound card's buffer of that size must wait for
    let (mut blk, mut worst, mut worst_at) = (t0, 0.0f64, 0.0f64);
    for k in 0..n {
        if k % 256 == 0 && k > 0 { let e = blk.elapsed().as_secs_f64(); if e > worst { worst = e; worst_at = k as f64 / 48000.0 } blk = std::time::Instant::now() }
        let t = k as f64 / 48000.0;
        while i < ev.len() && ev[i][0] <= t {
            if ev[i].len() == 4 {
                let e = decode(ev[i][1] as u8, ev[i][2] as u8, ev[i][3] as u8);
                state = fingered(state, e);
                match e {
                    Event::Breath(v) => breath = v as f64 / 127.0,
                    Event::Bend(v) => lip = v as f64 / 8192.0,
                    Event::NoteOn { .. } => voice.set_note(state.map(|k| (k as i32 + transpose).clamp(0, 127) as u8)),
                    Event::NoteOff { .. } | Event::Ignored => {}
                }
            }
            // [seconds, 255, on]: the tongue on the reed (1) or off (0)
            if ev[i].len() == 3 && ev[i][1] == 255.0 { voice.set_tongue(ev[i][2] > 0.0) }
            // [seconds, g, h, qr, lip]: what the player moves (factors on blowing pressure, reed opening, lip damping, lip position; lip 0 = leave)
            if ev[i].len() == 5 { voice.set_auto(ev[i][1], ev[i][2], ev[i][3]); if ev[i][4] > 0.0 { voice.set_auto_lip(ev[i][4]) } }
            i += 1;
        }
        let o = (voice.sample(breath, lip) * volume).tanh();
        pcm.extend_from_slice(&((o * 32767.0) as i16).to_le_bytes());
    }
    let mut f = std::fs::File::create(&a[2])?;
    let len = pcm.len() as u32;
    f.write_all(b"RIFF")?; f.write_all(&(36 + len).to_le_bytes())?; f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?; f.write_all(&1u16.to_le_bytes())?; f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&48000u32.to_le_bytes())?; f.write_all(&96000u32.to_le_bytes())?; f.write_all(&2u16.to_le_bytes())?; f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?; f.write_all(&len.to_le_bytes())?; f.write_all(&pcm)?;
    eprintln!("{dur:.1} s replayed in {:.1} s; slowest 256 samples {:.2} ms at {worst_at:.2} s; model resets {}", t0.elapsed().as_secs_f64(), worst * 1e3, voice.resets());
    Ok(())
}
