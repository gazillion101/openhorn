//! Live player: WX5 (MIDI) -> cone alto model -> post chain -> sound card.
//! usage: play [MODEL.json] [--chain chain.json] [--midi NAME] [--volume V] [--transpose SEMITONES] [--pad-ms MS]
//!             [--buffer FRAMES] [--bend SEMITONES] [--size SEMITONES]
//! Instruments, from a wind controller (which sends each fingering an octave below where a saxophone writes it):
//! alto = --transpose 3; tenor = --transpose -2 --size -5; soprano = --transpose 10 --size 7.
//! Breath (CC2) gates the sound; the lip sensor (pitch bend) bends pitch and moves the reed opening.
//! chain.json is re-read whenever it changes: edit it while playing.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use openhorn_rt::chain::{self, ChainParams};
use openhorn_rt::control::{decode, fingered, Event};
use openhorn_rt::engine::Model;
use openhorn_rt::voice::Voice;

struct Shared {
    breath: AtomicU32,
    bend: AtomicI32,
    note: AtomicU32, // fingered MIDI note after transpose, 255 = none yet
    peak: AtomicU64,
    xruns: AtomicU32,
    resets: AtomicU32,
    load: AtomicU32,
    new_chain: Mutex<Option<ChainParams>>,
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let model_path = args.iter().find(|a| a.ends_with(".json") && !a.contains("chain")).cloned().unwrap_or_else(|| "alto_v23.json".into());
    let chain_path = arg(&args, "--chain").unwrap_or_else(|| "chain.json".into());
    let volume: f64 = arg(&args, "--volume").map(|v| v.parse().unwrap()).unwrap_or(3.0);
    let transpose: i32 = arg(&args, "--transpose").map(|v| v.parse().unwrap()).unwrap_or(0);
    let pad_ms: f64 = arg(&args, "--pad-ms").map(|v| v.parse().unwrap()).unwrap_or(3.0);
    let bend_range: f64 = arg(&args, "--bend").map(|v| v.parse().unwrap()).unwrap_or(2.0);
    let buffer: u32 = arg(&args, "--buffer").map(|v| v.parse().unwrap()).unwrap_or(256);
    let want = arg(&args, "--midi").unwrap_or_else(|| "USB MIDI".into());
    // without a horn file beside it, the built-in horn
    let model = if std::path::Path::new(&model_path).exists() || args.iter().any(|a| a.ends_with(".json") && !a.contains("chain")) { Model::load(&model_path)? }
        else { Model::parse(include_str!("../../alto_v23.json"), "built-in horn")? };
    if !std::path::Path::new(&chain_path).exists() {
        std::fs::write(&chain_path, serde_json::to_string_pretty(&ChainParams::default())?)?;
        println!("wrote default {chain_path}");
    }
    let chain0 = if std::path::Path::new(&chain_path).exists() { chain::load(&chain_path)? } else { serde_json::from_str(include_str!("../../chain.json"))? };
    let sh = Arc::new(Shared { breath: AtomicU32::new(0), bend: AtomicI32::new(0), note: AtomicU32::new(255), peak: AtomicU64::new(0),
                               xruns: AtomicU32::new(0), resets: AtomicU32::new(0), load: AtomicU32::new(0), new_chain: Mutex::new(None) });

    let midi = midir::MidiInput::new("openhorn-play")?;
    let ports = midi.ports();
    let port = ports.iter().find(|p| midi.port_name(p).map(|n| n.contains(&want)).unwrap_or(false))
        .ok_or_else(|| format!("no MIDI input containing {want:?}; have: {:?}", ports.iter().filter_map(|p| midi.port_name(p).ok()).collect::<Vec<_>>()))?;
    println!("MIDI in: {}", midi.port_name(port)?);
    let s2 = sh.clone();
    let mut state: Option<u8> = None;
    let _conn = midi.connect(port, "openhorn-in", move |_, msg, _| {
        if msg.len() == 3 && msg[0] >= 0x80 && msg[0] < 0xF0 {
            let ev = decode(msg[0], msg[1], msg[2]);
            state = fingered(state, ev);
            match ev {
                Event::Breath(v) => s2.breath.store(v as u32, Ordering::Relaxed),
                Event::Bend(v) => s2.bend.store(v as i32, Ordering::Relaxed),
                Event::NoteOn { .. } => {
                    if let Some(k) = state { s2.note.store((k as i32 + transpose).clamp(0, 127) as u32, Ordering::Relaxed) }
                }
                Event::NoteOff { .. } | Event::Ignored => {}
            }
        }
    }, ())?;

    let host = cpal::default_host();
    let dev = host.default_output_device().ok_or("no output device")?;
    let cfg = cpal::StreamConfig { channels: 2, sample_rate: cpal::SampleRate(48000), buffer_size: cpal::BufferSize::Fixed(buffer) };
    println!("audio out: {} @ 48 kHz, buffer {buffer} ({:.1} ms); volume {volume}; pads {pad_ms} ms; transpose {transpose:+}; lip bend ±{bend_range} semitones; chain {chain_path} (edit while playing)",
             dev.name()?, buffer as f64 / 48.0);
    let mut voice = Voice::new(&model, pad_ms, bend_range, chain0);
    voice.size = arg(&args, "--size").map(|v| v.parse().unwrap()).unwrap_or(0);
    let s3 = sh.clone();
    let stream = dev.build_output_stream(&cfg, move |data: &mut [f32], _| {
        // flush denormals to zero: a decaying bore at rest would otherwise slow the CPU many-fold
        #[cfg(target_arch = "x86_64")]
        #[allow(deprecated)]
        unsafe { std::arch::x86_64::_mm_setcsr(std::arch::x86_64::_mm_getcsr() | 0x8040) }
        let t0 = std::time::Instant::now();
        if let Ok(mut g) = s3.new_chain.try_lock() {
            if let Some(p) = g.take() { voice.chain.set_params(p) }
        }
        let note = s3.note.load(Ordering::Relaxed);
        voice.set_note(if note == 255 { None } else { Some(note as u8) });
        let b = s3.breath.load(Ordering::Relaxed) as f64 / 127.0;
        let lip = s3.bend.load(Ordering::Relaxed) as f64 / 8192.0;
        let mut pk = 0.0f64;
        for fr in data.chunks_mut(2) {
            let (l, r) = voice.sample_stereo(b, lip);
            let (l, r) = ((l * volume).tanh(), (r * volume).tanh());
            pk = pk.max(l.abs()).max(r.abs());
            fr[0] = l as f32;
            fr[1] = r as f32;
        }
        let old = f64::from_bits(s3.peak.load(Ordering::Relaxed));
        if pk > old { s3.peak.store(pk.to_bits(), Ordering::Relaxed) }
        s3.resets.store(voice.resets(), Ordering::Relaxed);
        let pct = (t0.elapsed().as_secs_f64() / (data.len() as f64 / 2.0 / 48000.0) * 100.0) as u32;
        s3.load.fetch_max(pct, Ordering::Relaxed);
    }, { let s4 = sh.clone(); move |e| { s4.xruns.fetch_add(1, Ordering::Relaxed); eprintln!("audio: {e}") } }, None)?;
    stream.play()?;
    println!("{}", openhorn_rt::rtprio::promote("cpal_alsa_out", 20));
    println!("playing. Ctrl-C to stop.");
    let mut mtime = std::fs::metadata(&chain_path).and_then(|m| m.modified()).ok();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(400));
        let mt = std::fs::metadata(&chain_path).and_then(|m| m.modified()).ok();
        if mt != mtime {
            mtime = mt;
            match chain::load(&chain_path) {
                Ok(p) => { *sh.new_chain.lock().unwrap() = Some(p); println!("\nchain reloaded") }
                Err(e) => println!("\nchain not reloaded: {e}"),
            }
        }
        let pk = f64::from_bits(sh.peak.swap(0, Ordering::Relaxed));
        let n = sh.note.load(Ordering::Relaxed);
        print!("\rnote {:>3}  breath {:>3}  lip {:>+6}  peak {:>6.1} dBFS  load {:>3}%  xruns {}  resets {}   ",
               if n == 255 { "--".to_string() } else { n.to_string() }, sh.breath.load(Ordering::Relaxed), sh.bend.load(Ordering::Relaxed),
               20.0 * (pk + 1e-9).log10(), sh.load.swap(0, Ordering::Relaxed), sh.xruns.load(Ordering::Relaxed), sh.resets.load(Ordering::Relaxed));
        use std::io::Write;
        std::io::stdout().flush().ok();
    }
}
