//! Openhorn GUI: the live player (WX5 MIDI -> cone alto model -> post chain -> sound card) with meters, scope,
//! spectrum and sliders for the chain, the player (pp/mf/ff anchors) and the reed.
//! usage: gui [MODEL.json] [--chain chain.json] [--midi NAME] [--buffer FRAMES]
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use eframe::egui;
use egui_plot::{Line, Plot, PlotPoints};
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use openhorn_rt::chain::{self, ChainParams};
use openhorn_rt::control::{decode, fingered, place, Event};
use openhorn_rt::engine::{Model, Params};
use openhorn_rt::voice::Voice;

const SCOPE: usize = 4096;

struct Shared {
    breath: AtomicU32,
    bend: AtomicI32,
    note: AtomicU32,
    key: AtomicU32,
    transpose: AtomicI32,
    size: AtomicI32,
    volume: AtomicU64,
    bend_range: AtomicU64,
    peak: AtomicU64,
    xruns: AtomicU32,
    resets: AtomicU32,
    load: AtomicU32,
    new_chain: Mutex<Option<ChainParams>>,
    new_params: Mutex<Option<Params>>,
    scope: Mutex<(Vec<f32>, usize)>,
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

struct App {
    sh: Arc<Shared>,
    chain: ChainParams,
    chain_path: String,
    params: Params,
    params0: Params,
    volume: f64,
    bend_range: f64,
    transpose: i32,
    size: i32,
    status: String,
    peak_hold: f64,
    _stream: cpal::Stream,
    _midi: midir::MidiInputConnection<()>,
    fft: Arc<dyn rustfft::Fft<f32>>,
}

fn slider(ui: &mut egui::Ui, label: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, log: bool) -> bool {
    ui.add(egui::Slider::new(v, range).text(label).logarithmic(log)).changed()
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
        let sh = self.sh.clone();
        let note = sh.note.load(Ordering::Relaxed);
        let breath = sh.breath.load(Ordering::Relaxed) as f32 / 127.0;
        let lip = sh.bend.load(Ordering::Relaxed) as f32 / 8192.0;
        let pk = f64::from_bits(sh.peak.swap(0, Ordering::Relaxed));
        self.peak_hold = (self.peak_hold * 0.9).max(pk);
        let (mut chain_changed, mut params_changed) = (false, false);

        egui::TopBottomPanel::top("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let names = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];
                let txt = if note == 255 { "note --".to_string() } else {
                    let pl = place((note as i32 - self.size).clamp(0, 127) as u8);
                    format!("sounding {} ({}{})  fingered on horn as {}  octave shift {:+}", note, names[note as usize % 12], note as i32 / 12 - 1, pl.on_horn, pl.oct)
                };
                ui.monospace(txt);
                ui.separator();
                ui.label("breath");
                ui.add(egui::ProgressBar::new(breath).desired_width(120.0));
                ui.label("lip");
                ui.add(egui::ProgressBar::new((lip + 1.0) / 2.0).desired_width(80.0));
                ui.label("out");
                ui.add(egui::ProgressBar::new(self.peak_hold as f32).desired_width(120.0).text(format!("{:.0} dBFS", 20.0 * (self.peak_hold + 1e-9).log10())));
                ui.separator();
                ui.monospace(format!("load {:>3}%  xruns {}  resets {}", sh.load.swap(0, Ordering::Relaxed), sh.xruns.load(Ordering::Relaxed), sh.resets.load(Ordering::Relaxed)));
            });
        });

        egui::SidePanel::left("controls").min_width(380.0).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading("Output");
                if slider(ui, "volume", &mut self.volume, 0.1..=10.0, true) { sh.volume.store(self.volume.to_bits(), Ordering::Relaxed) }
                if slider(ui, "lip bend (semitones)", &mut self.bend_range, 0.0..=12.0, false) { sh.bend_range.store(self.bend_range.to_bits(), Ordering::Relaxed) }
                ui.horizontal(|ui| {
                    ui.label("Instrument:");
                    for (name, tr, sz) in [("Soprano", -2, 7), ("Alto", -9, 0), ("Tenor", -14, -5), ("Baritone", -21, -12), ("Concert", 0, 0)] {
                        if ui.selectable_label(self.transpose == tr && self.size == sz, name).clicked() { self.transpose = tr; self.size = sz }
                    }
                });
                ui.add(egui::Slider::new(&mut self.transpose, -36..=24).text("transpose (written to sounding)"));
                ui.add(egui::Slider::new(&mut self.size, -17..=12).text("horn size (semitones; 0 = alto)"));
                sh.transpose.store(self.transpose, Ordering::Relaxed);
                sh.size.store(self.size, Ordering::Relaxed);

                ui.separator();
                ui.heading("Tone chain (always playable)");
                let c = &mut self.chain;
                chain_changed |= ui.checkbox(&mut c.enabled, "enabled").changed();
                ui.label("Enhancer (adds overtones)");
                chain_changed |= slider(ui, "drive", &mut c.enh_drive, 0.0..=20.0, false);
                chain_changed |= slider(ui, "drive from breath", &mut c.enh_drive_breath, 0.0..=100.0, false);
                chain_changed |= slider(ui, "mix", &mut c.enh_wet, 0.0..=3.0, false);
                chain_changed |= slider(ui, "works above (Hz)", &mut c.enh_hpf_hz, 100.0..=4000.0, true);
                ui.label("Filter (opens with breath)");
                chain_changed |= slider(ui, "cutoff, no breath (Hz)", &mut c.filt_lo_hz, 100.0..=8000.0, true);
                chain_changed |= slider(ui, "cutoff, full breath (Hz)", &mut c.filt_hi_hz, 1000.0..=20000.0, true);
                chain_changed |= slider(ui, "breath curve", &mut c.filt_curve, 0.3..=4.0, false);
                chain_changed |= slider(ui, "resonance", &mut c.filt_q, 0.3..=5.0, false);
                chain_changed |= slider(ui, "breath noise", &mut c.noise, 0.0..=0.3, false);
                ui.label("EQ");
                ui.horizontal(|ui| {
                    for band in c.eq.iter_mut() {
                        ui.vertical(|ui| {
                            ui.spacing_mut().slider_width = 110.0;
                            chain_changed |= ui.add(egui::Slider::new(&mut band[1], -18.0..=18.0).vertical().suffix(" dB")).changed();
                            chain_changed |= ui.add(egui::DragValue::new(&mut band[0]).range(40.0..=16000.0).speed(10.0).suffix(" Hz")).changed();
                            chain_changed |= ui.add(egui::DragValue::new(&mut band[2]).range(0.2..=8.0).speed(0.02).prefix("Q ")).changed();
                        });
                    }
                });
                ui.label("Body resonator");
                chain_changed |= slider(ui, "mix ", &mut c.res_wet, 0.0..=1.5, false);
                chain_changed |= slider(ui, "ring", &mut c.res_fb, 0.0..=0.9, false);
                chain_changed |= slider(ui, "chain gain", &mut c.gain, 0.05..=4.0, true);
                chain_changed |= slider(ui, "dynamics dB", &mut c.dyn_db, 0.0..=30.0, false);
                ui.label("Echo");
                chain_changed |= slider(ui, "echo mix", &mut c.echo_mix, 0.0..=1.0, false);
                chain_changed |= slider(ui, "echo time (ms)", &mut c.echo_ms, 30.0..=1500.0, true);
                chain_changed |= slider(ui, "echo feedback", &mut c.echo_fb, 0.0..=0.9, false);
                ui.label("Reverb");
                chain_changed |= slider(ui, "reverb mix", &mut c.rev_mix, 0.0..=1.0, false);
                chain_changed |= slider(ui, "room size", &mut c.rev_size, 0.0..=1.0, false);
                chain_changed |= slider(ui, "damping", &mut c.rev_damp, 0.0..=1.0, false);
                ui.horizontal(|ui| {
                    if ui.button("Save chain").clicked() {
                        self.status = match serde_json::to_string_pretty(&*c).map_err(|e| e.to_string()).and_then(|s| std::fs::write(&self.chain_path, s).map_err(|e| e.to_string())) {
                            Ok(()) => format!("saved {}", self.chain_path),
                            Err(e) => format!("save failed: {e}"),
                        };
                    }
                    if ui.button("Reload").clicked() {
                        match chain::load(&self.chain_path) { Ok(p) => { *c = p; chain_changed = true; self.status = "reloaded".into() } Err(e) => self.status = e }
                    }
                    if ui.button("Defaults").clicked() { *c = ChainParams::default(); chain_changed = true }
                });

                ui.separator();
                ui.heading("Player (what breath does to the reed)");
                ui.label("Three anchors: soft (breath 20 %), medium (60 %), full (100 %).");
                let p = &mut self.params;
                egui::Grid::new("player").show(ui, |ui| {
                    ui.label(""); ui.label("soft"); ui.label("medium"); ui.label("full"); ui.end_row();
                    ui.label("blowing pressure");
                    for v in [&mut p.g_pp, &mut p.g_mf, &mut p.g_ff] { params_changed |= ui.add(egui::DragValue::new(v).range(0.1..=2.0).speed(0.005)).changed() }
                    ui.end_row();
                    ui.label("reed opening (mm)");
                    for v in [&mut p.H_pp, &mut p.H_mf, &mut p.H_ff] {
                        let mut mm = *v * 1000.0;
                        if ui.add(egui::DragValue::new(&mut mm).range(0.05..=2.0).speed(0.005)).changed() { *v = mm / 1000.0; params_changed = true }
                    }
                    ui.end_row();
                    ui.label("lip damping");
                    for v in [&mut p.qr_pp, &mut p.qr_mf, &mut p.qr_ff] { params_changed |= ui.add(egui::DragValue::new(v).range(0.02..=3.0).speed(0.005)).changed() }
                    ui.end_row();
                });
                ui.heading("Reed and bore (can stop the note!)");
                params_changed |= slider(ui, "reed resonance (Hz)", &mut p.fr, 400.0..=4000.0, true);
                params_changed |= slider(ui, "reed strength (closing pressure, Pa)", &mut p.pM, 800.0..=9000.0, true);
                let mut wid_mm = p.wid * 1000.0;
                if slider(ui, "reed slit width (mm)", &mut wid_mm, 4.0..=18.0, false) { p.wid = wid_mm / 1000.0; params_changed = true }
                params_changed |= slider(ui, "wall loss (physical = 1)", &mut p.a_phys, 0.2..=4.0, true);
                params_changed |= slider(ui, "extra flat loss", &mut p.a_lo, 0.005..=1.0, true);
                if ui.button("Reset player/reed to the fitted model").clicked() { *p = self.params0.clone(); params_changed = true }
                ui.separator();
                ui.label(&self.status);
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let (buf, pos) = { let g = sh.scope.lock().unwrap(); (g.0.clone(), g.1) };
            let ordered: Vec<f32> = (0..SCOPE).map(|i| buf[(pos + i) % SCOPE]).collect();
            let h = ui.available_height() / 2.0 - 10.0;
            ui.label("Waveform (last 20 ms)");
            let pts: PlotPoints = ordered[SCOPE - 960..].iter().enumerate().map(|(i, v)| [i as f64 / 48.0, *v as f64]).collect();
            Plot::new("scope").height(h).include_y(-1.0).include_y(1.0).allow_scroll(false).show(ui, |pu| pu.line(Line::new(pts)));
            ui.label("Spectrum (dB, 0–8 kHz)");
            let mut x: Vec<rustfft::num_complex::Complex<f32>> = ordered.iter().enumerate()
                .map(|(i, v)| rustfft::num_complex::Complex::new(*v * (0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / SCOPE as f32).cos()), 0.0)).collect();
            self.fft.process(&mut x);
            let pts: PlotPoints = (1..SCOPE * 8000 / 48000).map(|k| [k as f64 * 48000.0 / SCOPE as f64, (20.0 * (x[k].norm() / (SCOPE as f32 / 4.0) + 1e-6).log10()) as f64]).collect();
            Plot::new("spectrum").height(h).include_y(-90.0).include_y(0.0).allow_scroll(false).show(ui, |pu| pu.line(Line::new(pts)));
        });

        if chain_changed { *sh.new_chain.lock().unwrap() = Some(self.chain.clone()) }
        if params_changed { *sh.new_params.lock().unwrap() = Some(self.params.clone()) }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let model_path = args.iter().find(|a| a.ends_with(".json") && !a.contains("chain")).cloned().unwrap_or_else(|| "alto_v4.json".into());
    let chain_path = arg(&args, "--chain").unwrap_or_else(|| "chain.json".into());
    let buffer: u32 = arg(&args, "--buffer").map(|v| v.parse().unwrap()).unwrap_or(256);
    let want = arg(&args, "--midi").unwrap_or_else(|| "USB MIDI".into());
    let model = Model::load(&model_path)?;
    let chain0 = if std::path::Path::new(&chain_path).exists() { chain::load(&chain_path)? } else { ChainParams::default() };
    let (volume, bend_range) = (3.0f64, 2.0f64);
    let sh = Arc::new(Shared {
        breath: AtomicU32::new(0), bend: AtomicI32::new(0), note: AtomicU32::new(255), key: AtomicU32::new(255), transpose: AtomicI32::new(0), size: AtomicI32::new(0),
        volume: AtomicU64::new(volume.to_bits()), bend_range: AtomicU64::new(bend_range.to_bits()), peak: AtomicU64::new(0),
        xruns: AtomicU32::new(0), resets: AtomicU32::new(0), load: AtomicU32::new(0),
        new_chain: Mutex::new(None), new_params: Mutex::new(None), scope: Mutex::new((vec![0.0; SCOPE], 0)),
    });

    let midi = midir::MidiInput::new("openhorn-gui")?;
    let ports = midi.ports();
    let port = ports.iter().find(|p| midi.port_name(p).map(|n| n.contains(&want)).unwrap_or(false))
        .ok_or_else(|| format!("no MIDI input containing {want:?}; have: {:?}", ports.iter().filter_map(|p| midi.port_name(p).ok()).collect::<Vec<_>>()))?;
    let midi_name = midi.port_name(port)?;
    let s2 = sh.clone();
    let mut state: Option<u8> = None;
    let conn = midi.connect(port, "openhorn-in", move |_, msg, _| {
        if msg.len() == 3 && msg[0] >= 0x80 && msg[0] < 0xF0 {
            let ev = decode(msg[0], msg[1], msg[2]);
            state = fingered(state, ev);
            match ev {
                Event::Breath(v) => s2.breath.store(v as u32, Ordering::Relaxed),
                Event::Bend(v) => s2.bend.store(v as i32, Ordering::Relaxed),
                Event::NoteOn { .. } => {
                    if let Some(k) = state { s2.key.store(k as u32, Ordering::Relaxed) }
                }
                Event::NoteOff { .. } | Event::Ignored => {}
            }
        }
    }, ()).map_err(|e| e.to_string())?;

    let host = cpal::default_host();
    let dev = host.default_output_device().ok_or("no output device")?;
    let cfg = cpal::StreamConfig { channels: 2, sample_rate: cpal::SampleRate(48000), buffer_size: cpal::BufferSize::Fixed(buffer) };
    let mut voice = Voice::new(&model, 3.0, bend_range, chain0.clone());
    let s3 = sh.clone();
    let mut local = vec![0f32; 0];
    let stream = dev.build_output_stream(&cfg, move |data: &mut [f32], _| {
        #[cfg(target_arch = "x86_64")]
        #[allow(deprecated)]
        unsafe { std::arch::x86_64::_mm_setcsr(std::arch::x86_64::_mm_getcsr() | 0x8040) }
        let t0 = std::time::Instant::now();
        if let Ok(mut g) = s3.new_chain.try_lock() { if let Some(p) = g.take() { voice.chain.set_params(p) } }
        if let Ok(mut g) = s3.new_params.try_lock() { if let Some(p) = g.take() { voice.set_params(&p) } }
        voice.bend_range = f64::from_bits(s3.bend_range.load(Ordering::Relaxed));
        voice.size = s3.size.load(Ordering::Relaxed);
        let volume = f64::from_bits(s3.volume.load(Ordering::Relaxed));
        let key = s3.key.load(Ordering::Relaxed);
        let note = if key == 255 { 255 } else { (key as i32 + s3.transpose.load(Ordering::Relaxed)).clamp(0, 127) as u32 };
        s3.note.store(note, Ordering::Relaxed);
        voice.set_note(if note == 255 { None } else { Some(note as u8) });
        let b = s3.breath.load(Ordering::Relaxed) as f64 / 127.0;
        let lip = s3.bend.load(Ordering::Relaxed) as f64 / 8192.0;
        let mut pk = 0.0f64;
        local.clear();
        for fr in data.chunks_mut(2) {
            let (l, r) = voice.sample_stereo(b, lip);
            let (l, r) = ((l * volume).tanh(), (r * volume).tanh());
            pk = pk.max(l.abs()).max(r.abs());
            fr[0] = l as f32;
            fr[1] = r as f32;
            local.push((0.5 * (l + r)) as f32);
        }
        if let Ok(mut g) = s3.scope.try_lock() {
            let (buf, pos) = &mut *g;
            for v in &local { buf[*pos] = *v; *pos = (*pos + 1) % SCOPE }
        }
        let old = f64::from_bits(s3.peak.load(Ordering::Relaxed));
        if pk > old { s3.peak.store(pk.to_bits(), Ordering::Relaxed) }
        s3.resets.store(voice.resets(), Ordering::Relaxed);
        let pct = (t0.elapsed().as_secs_f64() / (data.len() as f64 / 2.0 / 48000.0) * 100.0) as u32;
        s3.load.fetch_max(pct, Ordering::Relaxed);
    }, { let s4 = sh.clone(); move |e| { s4.xruns.fetch_add(1, Ordering::Relaxed); eprintln!("audio: {e}") } }, None)?;
    stream.play()?;
    let rt_status = openhorn_rt::rtprio::promote("cpal_alsa_out", 20);

    let app = App {
        sh, chain: chain0, chain_path, params0: model.params.clone(), params: model.params.clone(), volume, bend_range, transpose: 0, size: 0,
        status: format!("MIDI in: {midi_name}; audio buffer {buffer} frames; {rt_status}"), peak_hold: 0.0, _stream: stream, _midi: conn,
        fft: rustfft::FftPlanner::new().plan_fft_forward(SCOPE),
    };
    let opts = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1150.0, 820.0]).with_title("Openhorn"), ..Default::default() };
    eframe::run_native("Openhorn", opts, Box::new(|_cc| Ok(Box::new(app)))).map_err(|e| e.to_string())?;
    Ok(())
}
