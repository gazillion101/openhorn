#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! OpenHorn GUI: the live player (wind controller MIDI -> physical model -> post chain -> sound card) with meters,
//! scope, spectrum and sliders for the chain, the player (pp/mf/ff anchors) and the reed. The instrument and its preset
//! are chosen from one menu; each instrument brings its own panels (`Panel::of`), followed by the common ones.
//! usage: gui [MODEL.json] [--chain chain.json] [--midi NAME] [--buffer FRAMES] [--presets DIR]
//! --hold-key N holds MIDI key N with no breath (silent): for looking at the fingering picture.
//! Started without files beside it (a downloaded copy), it plays the built-in horn and effects.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use eframe::egui;
use egui_plot::{Line, Plot, PlotPoints};
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use openhorn_rt::bank::{self, KeyPlayer};
use openhorn_rt::chain::{self, ChainParams};
use openhorn_rt::check;
use openhorn_rt::control::{holes, place, vent, BreathFrom, Kind};
use openhorn_rt::player::{Controller, PlayedBy};
use openhorn_rt::engine::{air, Bore, Model, Params, Player, DX};
use openhorn_rt::voice::Voice;

const SCOPE: usize = 4096;

struct Shared {
    breath: AtomicU32,
    bend: AtomicI32,
    note: AtomicU32,
    key: AtomicU32,
    transpose: AtomicI32,
    /// Breath sensitivity, percent (the preset's "breath_gain"): the breath that arrives is multiplied by this.
    breath_pct: AtomicI32,
    vib: AtomicI32,                // breath vibrato to pitch: cents per 10% swing of the breath
    size: AtomicI32,
    listen: AtomicI32,
    /// A buzzing membrane's amount, in thousandths.
    buzz: AtomicI32,
    /// Pad sounds: how far below a medium-loud note, dB (PAD_OFF: silent pads).
    pad_db: AtomicI32,
    fine: std::sync::atomic::AtomicBool,
    /// The lip (pitch bend) bends the pitch. Off: the pitch bend that arrives is left out (a recorder has no lip on it).
    lip_on: std::sync::atomic::AtomicBool,
    /// Keys without breath (the on-screen keyboard, a MIDI keyboard): the app plays the breath as a player would.
    /// Cleared when a wind controller sends breath. kb_vib: vibrato for the keys, 0..100 (50 as fitted); kb_lung: how long one breath lasts, tenths of a second.
    kb_play: std::sync::atomic::AtomicBool,
    kb_vib: AtomicI32,
    /// Where a keyboard's modulation wheel has put the vibrato, 0..100, until the window takes it (-1: nothing new).
    kb_wheel: AtomicI32,
    kb_lung: AtomicU32,
    kb_base: AtomicU32,
    volume: AtomicU64,
    bend_range: AtomicU64,
    peak: AtomicU64,
    xruns: AtomicU32,
    resets: AtomicU32,
    load: AtomicU32,
    gaps: AtomicU32,
    new_chain: Mutex<Option<ChainParams>>,
    new_params: Mutex<Option<Params>>,
    scope: Mutex<(Vec<f32>, usize)>,
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

/// One instrument the app offers: its horn, and what is particular to it on screen. The instrument's own panels
/// (`Panel::of`) are chosen by its kind; the panels after them (effects, EQ, room, audio, about) are the same for all.
/// Whether the lip (pitch bend) bends the pitch on this instrument: as it was left, else as the bank has it (off for the flutes but the ney and the kaval, on for the rest).
fn lip_of(lip: &std::collections::BTreeMap<String, bool>, id: &str, kind: Kind) -> bool { lip.get(id).copied().unwrap_or(bank::lip_bends(kind)) }

struct Instrument {
    /// Name in the menu, and the word a preset file uses to say it belongs to this instrument ("instrument").
    name: &'static str,
    id: &'static str,
    model: Model,
    /// Semitones from the key a controller sends to the note that sounds, when no preset says otherwise.
    transpose: i32,
    /// Where the horn's file came from (shown on the About page).
    path: String,
}

/// A starting position for the knobs: effects, EQ, room, transposition, and player settings that differ from the
/// horn's own ("params"). `inst`: the instrument it was made for (none: it is offered with every instrument).
#[derive(Clone)]
struct Preset {
    name: String,
    chain: ChainParams,
    transpose: Option<i32>,
    /// Semitones the horn is scaled for this preset ("resize"; none: as built). A tenor recorder is the alto at -5.
    /// Ours, to confirm (2026-12-07).
    resize: i32,
    /// Breath sensitivity for this preset ("breath_gain"; none: 1). A preset fitted to a recording has the recording's
    /// soft-to-loud on breath 60 to 124; played breath is mostly 30 to 70. Ours, to confirm (2026-12-07).
    /// Breath vibrato to pitch for this voice ("vib": cents per 10 % swing of the breath; none: 0). It belongs to the
    /// voice, not to the app (owner, 2026-12-19: "makes no sense global").
    vib: i32,
    breath_pct: i32,
    params: serde_json::Value,
    /// The horn's own values a preset may set: "out_lp_hz" (how dark it is heard), "hole_nl" (loss at the holes) and
    /// "note_voicing" (single notes' own embouchure).
    model: serde_json::Value,
    /// The horn's setup this preset is played on ("setup": another mouthpiece, reed and player on the same tube; empty: the horn as its file has it).
    setup: String,
    inst: Option<usize>,
}

/// A page of controls. The first group belongs to the instrument and is drawn for its kind; the rest are common.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Player,
    Horn,
    Tuning,
    Effects,
    Eq,
    Room,
    Audio,
}

impl Panel {
    /// The panels an instrument of this kind brings, with the names it gives them.
    fn of(kind: Kind) -> &'static [(Panel, &'static str)] {
        match kind {
            Kind::Saxophone => &[(Panel::Player, "Player"), (Panel::Horn, "Horn"), (Panel::Tuning, "Tuning")],
            Kind::Clarinet => &[(Panel::Player, "Player"), (Panel::Horn, "Clarinet"), (Panel::Tuning, "Tuning")],
            Kind::Oboe => &[(Panel::Player, "Player"), (Panel::Horn, "Oboe"), (Panel::Tuning, "Tuning")],
            Kind::Duduk => &[(Panel::Player, "Player"), (Panel::Horn, "Duduk"), (Panel::Tuning, "Tuning")],
            Kind::Flute => &[(Panel::Player, "Player"), (Panel::Horn, "Flute"), (Panel::Tuning, "Tuning")],
            Kind::Kaval => &[(Panel::Player, "Player"), (Panel::Horn, "Kaval"), (Panel::Tuning, "Tuning")],
            Kind::Ney => &[(Panel::Player, "Player"), (Panel::Horn, "Ney"), (Panel::Tuning, "Tuning")],
            Kind::Quena => &[(Panel::Player, "Player"), (Panel::Horn, "Quena"), (Panel::Tuning, "Tuning")],
            Kind::Siku => &[(Panel::Player, "Player"), (Panel::Horn, "Pan flute"), (Panel::Tuning, "Tuning")],
            Kind::Kalyuka => &[(Panel::Player, "Player"), (Panel::Horn, "Kalyuka"), (Panel::Tuning, "Tuning")],
            Kind::Trumpet => &[(Panel::Player, "Player"), (Panel::Horn, "Trumpet"), (Panel::Tuning, "Tuning")],
            Kind::Trombone => &[(Panel::Player, "Player"), (Panel::Horn, "Trombone"), (Panel::Tuning, "Tuning")],
            Kind::Horn => &[(Panel::Player, "Player"), (Panel::Horn, "French horn"), (Panel::Tuning, "Tuning")],
            Kind::Tuba => &[(Panel::Player, "Player"), (Panel::Horn, "Tuba"), (Panel::Tuning, "Tuning")],
            Kind::Recorder | Kind::Ganassi => &[(Panel::Player, "Player"), (Panel::Horn, "Recorder"), (Panel::Tuning, "Tuning")],
            Kind::Fistula => &[(Panel::Player, "Player"), (Panel::Horn, "Flûtiau"), (Panel::Tuning, "Tuning")],
            Kind::Chindinkalu => &[(Panel::Player, "Player"), (Panel::Horn, "Chindinkalu"), (Panel::Tuning, "Tuning")],
            Kind::Fujara => &[(Panel::Player, "Player"), (Panel::Horn, "Fujara"), (Panel::Tuning, "Tuning")],
        }
    }
    /// The panels every instrument is followed by.
    const COMMON: [(Panel, &'static str); 4] = [(Panel::Effects, "Effects"), (Panel::Eq, "EQ"), (Panel::Room, "Room"), (Panel::Audio, "Audio")];
}

/// The words an instrument kind uses for its parts.
struct Words {
    upper: &'static str,
    vents: &'static str,
    neck: &'static str,
    /// What the player blows into, and the gap the air goes through.
    mouth: &'static str,
    gap: &'static str,
    straight: &'static str,
    #[allow(dead_code)]
    about: &'static str,
}

fn words(kind: Kind) -> Words {
    match kind {
        Kind::Trumpet | Kind::Trombone | Kind::Horn | Kind::Tuba => Words { upper: "", vents: "vents (it has none: valves and slide are a change of length)", neck: "leadpipe", mouth: "mouthpiece", gap: "", straight: "",
            about: "A brass instrument as physics: the tube with its mouthpiece cup and its bell, and the player's lips buzzing against it, solved sample by sample. The lips are tuned to the note and the tube answers with its nearest resonance. No reed, no samples, no oscillators." },
        Kind::Saxophone => Words { upper: "Upper register (relative to the lower)", vents: "octave vents", neck: "neck", mouth: "mouthpiece", gap: "Gap between reed tip and mouthpiece at rest, set by the lip. A looser lip opens it: louder, brighter, and flatter.", straight: "grey: a straight cone",
            about: "A saxophone as physics: the air column with its tone holes, the mouthpiece and the reed, solved sample by sample. No samples, no oscillators." },
        Kind::Oboe => Words { upper: "Second register (relative to the first)", vents: "octave vents", neck: "staple", mouth: "reed", gap: "Height of the slit between the two blades at the tip.", straight: "grey: a straight cone",
            about: "An oboe as physics: a narrow cone with its tone holes and bell, and a double reed on its staple, solved sample by sample. It overblows the octave. No samples, no oscillators." },
        Kind::Clarinet => Words { upper: "Clarion register (relative to the chalumeau)", vents: "register vent", neck: "barrel", mouth: "mouthpiece", gap: "Gap between reed tip and mouthpiece at rest, set by the lip. A looser lip opens it: louder, brighter, and flatter.", straight: "grey: a straight tube",
            about: "A clarinet as physics: a cylinder with its tone holes and bell, the mouthpiece and the reed, solved sample by sample. It overblows a twelfth because the tube is closed at the reed. No samples, no oscillators." },
        Kind::Duduk => Words { upper: "", vents: "register vents", neck: "body", mouth: "reed", gap: "Height of the slit at the flattened end of the cane, as the lips and the bridle hold it. A wet reed stands about 2 mm open by itself; the lips press it nearly shut. A looser lip opens it: louder and flatter.", straight: "grey: a straight tube",
            about: "A duduk as physics: a short cylinder with its tone holes and its reed, one wide tube of cane pressed flat at the end the player blows, with no mouthpiece, solved sample by sample. The reed is so slow that the pipe never jumps to a higher register: one octave on the horn, the rest by size. No samples, no oscillators." },
        Kind::Recorder | Kind::Ganassi | Kind::Fistula | Kind::Chindinkalu | Kind::Fujara => Words { upper: "Second register (relative to the first)", vents: "register vents (it has none)", neck: "block", mouth: "window", gap: "", straight: "grey: a straight tube",
            about: "A duct flute as physics: a tube with its tone holes, and the air jet from the windway crossing the window and splitting on its edge, solved sample by sample. No reed; the jet's speed chooses the register. No samples, no oscillators." },
        Kind::Flute | Kind::Kaval | Kind::Ney | Kind::Quena => Words { upper: "Second register (relative to the first)", vents: "register vents (a flute has none)", neck: "cork", mouth: "embouchure hole", gap: "", straight: "grey: a straight tube",
            about: "A flute as physics: a tube open at both ends with its tone holes, and the player's air jet crossing the embouchure hole and splitting on its edge, solved sample by sample. No reed; the jet's speed and length choose the register. No samples, no oscillators." },
        Kind::Siku => Words { upper: "Second register (it has none)", vents: "register vents (it has none)", neck: "top", mouth: "open top", gap: "", straight: "grey: a straight tube",
            about: "A pan flute as physics: a pipe stopped at the far end for every key, and the player's air jet crossing its open top and splitting on the rim, solved sample by sample. No reed, no tone holes. No samples, no oscillators." },
        Kind::Kalyuka => Words { upper: "Second register (the breath walks the harmonics)", vents: "register vents (it has none)", neck: "top", mouth: "open top", gap: "", straight: "grey: a straight tube",
            about: "A set of kalyukas as physics: a long open pipe for every key, and the player's air jet crossing its sharpened top edge, solved sample by sample. Soft breath sounds the pipe's own note; more breath walks up its harmonics, by the pipe itself. No reed, no tone holes. No samples, no oscillators." },
    }
}

struct App {
    sh: Arc<Shared>,
    chain: ChainParams,
    /// Presets. The first is the chain the app was started with and belongs to every instrument.
    presets: Vec<Preset>,
    /// The instruments to choose from: the horn the app was started with, or the built-in ones.
    instruments: Vec<Instrument>,
    inst: usize,
    preset: usize,
    chain_path: String,
    params: Params,
    params0: Params,
    volume: f64,
    bend_range: f64,
    vib: i32,
    transpose: i32,
    breath_pct: i32,
    /// Semitones the horn is scaled from its own size (0 = as built).
    resize: i32,
    listen: i32,
    buzz: i32,
    pad_db: i32,
    /// Fine tuning overlay on (off by default: the horn plays as it is).
    fine: bool,
    /// Basic shows what a player needs to choose a voice and play it; Advanced adds what makes or repairs a voice
    /// (owner, 2026-12-20: "time to start breaking down into basic/advanced"; Room and EQ stay in Basic).
    advanced: bool,
    /// The waveform and spectrum beside the controls (owner, 2026-12-21: "User does not have to view it"). They are
    /// left out in a window too narrow for both, whatever this says.
    scope_on: bool,
    /// The dialog that is open: 0 none, 1 audio, 2 MIDI controller, 3 about.
    dialog: u8,
    lip_on: bool,
    /// The lip toggle each instrument was left with (by instrument id); one not in here takes its kind's default.
    lip: std::collections::BTreeMap<String, bool>,
    /// What was last written to last.json, so that it is written only when something in it changes.
    remembered: String,
    status: String,
    /// Which page of controls is shown.
    tab: Panel,
    model_path: String,
    midi_name: String,
    model: Model,
    peak_hold: f64,
    /// The tuner: when it last measured, what it found (Hz; 0 = no steady pitch), and when it last wrote to the log.
    tuner_at: std::time::Instant,
    tuner_hz: f64,
    tuner_log: std::time::Instant,
    _stream: cpal::Stream,
    _midi: Option<midir::MidiInputConnection<()>>,
    /// On-screen keyboard: breath it plays with (0..127), octave shift of the computer keys, whether it is sounding.
    kb_breath: f64,
    /// A Force Touch trackpad pressed on a key: how hard (0..1) since the click; None with a mouse, or no press.
    kb_press: Option<f64>,
    kb_octave: i32,
    kb_on: bool,
    kb_vib: i32,
    kb_lung: f64,
    /// Saving presets: the folder saved presets live in (read again at the next start), and the name typed for "Save as".
    user_dir: String,
    save_name: String,
    /// The instrument and preset chosen when the app was last used, to be taken in the first frame.
    restore: Option<(usize, usize)>,
    /// Audio buffer in frames (48 kHz); the stream is reopened when it changes.
    buffer: u32,
    /// The outputs the chosen driver offers (Audio tab), read when the tab is first shown and on Refresh.
    out_devs: Option<Vec<(String, String)>>,
    /// The MIDI inputs listed for the selector.
    midi_ports: Option<Vec<String>>,
    /// First run: ask how the controller sends its breath. `asked_pick`: the user has chosen by hand, so what is detected no longer moves the choice.
    ask_breath: bool,
    asked_pick: bool,
    fft: Arc<dyn rustfft::Fft<f32>>,
    /// The start check (Horn tab): the one running or last run, if any.
    check: Option<Arc<CheckJob>>,
    /// Retuning after a change of reed (check::retune), running in the background: the reed strength it is for, and its
    /// answer when done.
    retune: Option<(f64, Arc<Mutex<Option<Params>>>)>,
}

/// A start check running in the background on a copy of the horn and player (openhorn_rt::check).
struct CheckJob {
    /// Which horn it checks: the instrument's name and its size (semitones), to tell when the results are of another.
    horn: (String, i32),
    total: usize,
    done: std::sync::atomic::AtomicUsize,
    stop: std::sync::atomic::AtomicBool,
    rows: Mutex<Option<Vec<check::Row>>>,
    secs: Mutex<f64>,
}

fn note_name(n: u8) -> String {
    const NAMES: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];
    format!("{}{}", NAMES[n as usize % 12], n as i32 / 12 - 1)
}

/// The Horn tab's start check: a button, its progress, and the grid of every note against every start.
fn check_view(ui: &mut egui::Ui, job: &mut Option<Arc<CheckJob>>, model: &Model, params: &Params, size: i32, name: &str) {
    use std::sync::atomic::Ordering;
    group(ui, "Does every note start cleanly?");
    ui.label(egui::RichText::new("Plays every note of this horn, with the player settings in use, silently: started five ways (breath stepped on, tongued, swelled over 20 ms, and two smooth rises) at soft, medium and full breath, and judges the first 0.4 s of each. Green: clean. Amber: a slip when the horn is pushed (full breath, an abrupt step, the smooth rises), kept as expression. Red: a fault in ordinary playing (tongued or swelled, soft or medium breath).").small().color(egui::Color32::from_gray(140)));
    let running = job.as_ref().map_or(false, |j| j.rows.lock().unwrap().is_none());
    ui.horizontal(|ui| {
        if running {
            let j = job.as_ref().unwrap();
            let d = j.done.load(Ordering::Relaxed);
            ui.add(egui::ProgressBar::new(d as f32 / j.total.max(1) as f32).desired_width(260.0).text(format!("{d} of {} starts", j.total)));
            if ui.button("Stop").clicked() { j.stop.store(true, Ordering::Relaxed) }
        } else if ui.button("Check how every note starts").on_hover_text("About half a minute; the sound keeps playing meanwhile (the check uses all but two of the computer's cores).").clicked() {
            let j = Arc::new(CheckJob { horn: (name.to_string(), size), total: check::count(model, size), done: Default::default(), stop: Default::default(), rows: Mutex::new(None), secs: Mutex::new(0.0) });
            let (m, p, jj) = (model.clone(), params.clone(), j.clone());
            let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).saturating_sub(2).max(1);
            std::thread::spawn(move || {
                let t0 = std::time::Instant::now();
                let rows = check::run(&check::Horn { model: &m, params: &p, size }, threads, &jj.done, &jj.stop);
                *jj.secs.lock().unwrap() = t0.elapsed().as_secs_f64();
                *jj.rows.lock().unwrap() = Some(rows);
            });
            *job = Some(j);
        }
    });
    let Some(j) = job.as_ref() else { return };
    let guard = j.rows.lock().unwrap();
    let Some(rows) = guard.as_ref() else { return };
    if rows.is_empty() { ui.label("Stopped before any start was judged."); return }
    let other = j.horn != (name.to_string(), size);
    let (wrong, faults) = (rows.iter().filter(|r| r.wrong()).count(), rows.iter().filter(|r| r.fault()).count());
    let ordinary = rows.iter().filter(|r| r.start.weight(r.breath) >= 1.0).count();
    ui.label(format!("{}{}: {faults} faults in ordinary playing (of {ordinary} starts); {wrong} wrong starts in all (of {}); weighted {:.1}.{}",
        j.horn.0, if j.horn.1 != 0 { format!(" at size {:+}", j.horn.1) } else { String::new() }, rows.len(), check::weighted(rows),
        if j.stop.load(std::sync::atomic::Ordering::Relaxed) { " Stopped early." } else { "" }))
        .on_hover_text(format!("Took {:.0} s. Weighted: a fault in ordinary playing counts 1, a slip at full breath or on a smooth rise 1/2, on an abrupt step 1/4; on the lowest seven notes a quarter of that, as they are unstable on a real saxophone too.", *j.secs.lock().unwrap()));
    if other { ui.label(egui::RichText::new("These results are of another horn or size: check again.").color(egui::Color32::from_rgb(230, 160, 60))); }
    // the grid: a row per note, highest at the top; a column per start and breath
    let notes: Vec<u8> = { let mut v: Vec<u8> = rows.iter().map(|r| r.note).collect(); v.dedup(); v.reverse(); v };
    let (cw, ch, lw, top) = (15.0f32, 12.0f32, 52.0f32, 30.0f32);
    let cols = check::STARTS.len() * check::BREATHS.len();
    let (resp, painter) = ui.allocate_painter(egui::vec2(lw + cols as f32 * cw + 4.0 * 6.0, top + notes.len() as f32 * ch), egui::Sense::hover());
    let o = resp.rect.min;
    let font = egui::FontId::proportional(10.0);
    let col_x = |si: usize, bi: usize| o.x + lw + (si * check::BREATHS.len() + bi) as f32 * cw + si as f32 * 6.0;
    for (si, st) in check::STARTS.iter().enumerate() {
        painter.text(egui::pos2(col_x(si, 0), o.y), egui::Align2::LEFT_TOP, st.name(), font.clone(), egui::Color32::from_gray(170));
        for (bi, b) in check::BREATHS.iter().enumerate() {
            painter.text(egui::pos2(col_x(si, bi) + cw / 2.0, o.y + 14.0), egui::Align2::CENTER_TOP, ["p", "m", "f"][bi], font.clone(), egui::Color32::from_gray(130));
            let _ = b;
        }
    }
    let mut hover = None;
    for (ri, &n) in notes.iter().enumerate() {
        let y = o.y + top + ri as f32 * ch;
        painter.text(egui::pos2(o.x, y), egui::Align2::LEFT_TOP, format!("{n} {}", note_name(n)), font.clone(), egui::Color32::from_gray(170));
        for r in rows.iter().filter(|r| r.note == n) {
            let si = check::STARTS.iter().position(|s| *s == r.start).unwrap();
            let bi = check::BREATHS.iter().position(|b| *b == r.breath).unwrap();
            let rect = egui::Rect::from_min_size(egui::pos2(col_x(si, bi), y), egui::vec2(cw - 2.0, ch - 2.0));
            let c = if !r.wrong() { egui::Color32::from_rgb(70, 150, 80) } else if r.fault() { egui::Color32::from_rgb(210, 70, 60) } else { egui::Color32::from_rgb(220, 160, 60) };
            painter.rect_filled(rect, 2.0, c);
            if resp.hover_pos().map_or(false, |p| rect.contains(p)) { hover = Some(*r); painter.rect_stroke(rect, 2.0, egui::Stroke::new(1.5, egui::Color32::WHITE)); }
        }
    }
    let line = match hover {
        Some(r) => format!("{} ({}), {}, breath {:.2}: {}", r.note, note_name(r.note), r.start.words(), r.breath, r.verdict.words()),
        None => "Point at a square for what happened.".into(),
    };
    ui.label(egui::RichText::new(line).small());
}

static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
const ACCENT: egui::Color32 = egui::Color32::from_rgb(214, 158, 72);     // brass
const LABEL_W: f32 = 250.0;
const SLIDER_W: f32 = 190.0;

/// What a control does, shown when the pointer rests on it.
fn help(label: &str) -> &'static str {
    match label {
        "volume" => "How loud the instrument is (also at the top of the window). The output passes a limiter after it: past the point where 'limiting' shows at the top, more volume squeezes the loud end.",
        "lip bend (semitones)" => "How far the lip sensor bends the pitch at full travel.",
        "breath vibrato (cents)" => "Cents of pitch for each 10 % the breath swings. Part of the voice: each preset has its own, and saving a preset keeps it. Turns a diaphragm vibrato into a pitch vibrato, as a jaw makes on a reed. The quick pulsing of the breath bends the pitch by this much for each tenth the breath swings; the slow rise and fall of a phrase does not. 0 is off. Negative makes the pitch fall as the breath pulses up.",
        "breath sensitivity (%)" => "The breath that arrives is multiplied by this before it blows the horn. Presets fitted to a recording set it above 100, so that ordinary breath reaches the recording's loud playing.",
        "transpose (key to sounding note)" => "Semitones from the MIDI note a key sends to the note that sounds. A wind controller sends each fingering an octave below where a saxophone writes it, so an alto is +3 (written to sounding would be -9).",
        "horn size (semitones from as built)" => "Scales the whole horn. Negative makes a larger, lower instrument; 0 is the instrument as it was measured.",
        "listening direction (0 = bell end)" => "Where the listener stands. The open holes and the bell are heard after their own travel times, so the tone changes with direction. 0 is from beyond the bell, 90 is square to the tube (dull), 180 is from behind the mouthpiece.",
        "lip position on the reed" => "Where the lip presses: the reed's free length, 1 = as fitted. Closer to the tip (smaller) makes the reed stiffer and quicker: firmer, the high notes hold. Further back (larger) frees more reed: looser and fuller, but the top notes fall.",
        "lip position on the palm keys x" => "How far the lip moves in for the palm-key notes, as a factor on the lip position. Players move in a little for the top.",
        "blowing pressure" => "Mouth pressure as a fraction of the pressure that shuts the reed. Higher is louder and brighter; too high chokes the note.",
        "reed opening (mm)" => "Gap between reed tip and mouthpiece at rest, set by the lip. A looser lip opens it: louder, brighter, and flatter.",
        "lip damping" => "How strongly the lip damps the reed. More damping gives a darker, steadier tone; less lets the reed ring and squeal.",
        "blowing pressure x" => "Upper register: blowing pressure relative to the lower register.",
        "aim follows the note (0 = one aim)" => "How the aim moves over the range: the angle above is the one at A4, and is multiplied by (the note's frequency / 440) to this power, between a third and three times. Above 0 the low notes are aimed straighter at the edge (purer) and the high ones further into the hole (more of the octave in the tone); below 0 the other way round.",
        "jet angle (degrees into the hole)" => "Where you aim the air: 0 is straight at the far edge of the hole, positive is down into the hole (rolled in), negative over it. A little off the edge gives the flute its second harmonic; too far and the note stops.",
        "jet travel (part of the note's period)" => "How long the jet takes from the lips to the edge, as a part of the note's period. The player keeps this by moving the lips nearer for higher notes. Larger is flatter and holds the low register; smaller is sharper and overblows.",
        "lip opening height (mm)" => "Height of the slit between the lips. A thinner jet grows faster on its way and saturates sooner: brighter, more edge. A thicker one is rounder and needs more air.",
        "lip opening width (mm)" => "Width of the slit between the lips: how much air the jet carries. Wider is louder.",
        "lips to edge, nearest (mm)" => "The closest the lips can come to the edge. It limits the highest notes at soft breath.",
        "lips to edge, farthest (mm)" => "The farthest the lips can be from the edge. It limits how hard a low note can be blown before it overblows.",
        "lips wider for low notes" => "Flute players open the lips wider for low notes: more air in the jet, a louder low register. 0 keeps one width.",
        "lips farther for low notes" => "Flute players draw the lips back from the edge for low notes: a longer jet, a fuller low register. Too much and the lowest notes jump up an octave.",
        "level balance (low notes up)" => "Not physics: a volume correction by note that raises the low register and lowers the top. 0 is the model as it is, where the low register is much the quieter.",
        "blowing pressure (Pa)" => "Mouth pressure at a medium breath on the reference note. Brass players use about 1 to 10 kPa.",
        "lip tuning (part of the note)" => "The lips' own resonance as a part of the note's frequency. Lips that open outward sound a little above their resonance, so this is under 1. It decides which partial of the tube the lips lock to.",
        "lip damping (quality factor)" => "How sharply the lips resonate. Higher holds a partial more firmly and speaks more slowly.",
        "lip mass (kg per square metre)" => "Mass of the lips per area the pressure acts on, at the reference note; lighter for higher notes. Heavier lips need more pressure.",
        "lips open at rest (mm)" => "The opening between the lips with no air. Wider is louder and needs more air.",
        "pressure rises with the note" => "How much harder the player blows for high notes: 1 is in proportion to the note's frequency.",
        "breath noise in the jet" => "Turbulence of the jet: the breathy part of a flute's tone.",
        "blowing pressure at A4 (Pa)" => "Mouth pressure for A4 at a medium breath. The pressure for other notes follows their frequency (about 0.8 Pa per Hz on a real flute).",
        "reed opening x" => "Upper register: reed opening relative to the lower register. Players close up for high notes.",
        "jet travel x" => "Upper register: the jet's travel from the lips to the edge relative to the lower register. Players bring the lips closer for high notes.",
        "lip damping x" => "Upper register: lip damping relative to the lower register. More holds high notes on pitch but they speak later.",
        "reed resonance (Hz)" => "The reed's own resonance. Lower is darker and more stable; near 3 kHz adds edge.",
        "reed stiffness (MPa/m; real about 10)" => "Pressure needed to close the reed by one metre of travel. Real reeds are near 10. A stiffer reed needs more breath and speaks later.",
        "closing against the lay (1 = abrupt)" => "How gradually the reed rolls onto the mouthpiece as it closes. Higher is softer closing and a rounder tone at loud playing.",
        "reed strength (closing pressure, Pa)" => "Older models: the pressure that shuts the reed, the same at every opening.",
        "breath noise at the reed" => "Turbulence of the air through the reed gap. 0.036 matches a real alto.",
        "reed slit width (mm)" => "Width of the gap the air flows through. Wider passes more air: louder and easier to overblow.",
        "wall loss (physical = 1)" => "Friction and heat loss at the bore wall. 1 is the theoretical value for a smooth tube.",
        "extra flat loss" => "Additional loss equal at all frequencies. Raises the breath needed to start a note.",
        "drive" => "How hard the enhancer is driven. Adds overtones that the instrument did not produce.",
        "drive from breath" => "Extra enhancer drive at full breath.",
        "mix" => "How much of the enhancer's overtones is added.",
        "works above (Hz)" => "The enhancer only adds overtones above this frequency.",
        "cutoff, no breath (Hz)" => "Low-pass filter cutoff with no breath. The bottom of the slider is the filter closed (a dull sound), not off: to take the filter out, raise both cutoffs to the top.",
        "cutoff, full breath (Hz)" => "Low-pass filter cutoff at full breath. The filter opens between the two. At the top (20000 Hz) it lets everything through; the bottom is the filter closed, not off.",
        "breath curve" => "How the filter opens with breath: below 1 opens early, above 1 opens late.",
        "resonance" => "Emphasis at the filter's cutoff.",
        "breath noise (dB)" => "Breath noise added after the instrument, in decibels against a loud note: far left (-60) is none, to the right is louder. The model has its own noise at the reed.",
        "pad sounds (dB)" => "The soft pop of a pad opening or closing, in decibels against a medium-loud note: far left (-60) is none, to the right is louder.",
        "mix " => "How much of the body resonator is added.",
        "ring" => "How long the body resonator rings.",
        "chain gain" => "Level after the effects, before the volume control.",
        "brighter as the breath swells (dB)" => "Inside a note a real reed instrument gets brighter as it gets louder. This tilts the tone towards the upper harmonics while the breath stands above its average over the last few seconds of playing, and towards the lower ones while it is below. The figure is the lift for a breath twice its average; a swell of a tenth gives a tenth of it.",
        "louder with breath (dB)" => "Extra loudness range driven directly by breath, on top of what the instrument does itself.",
        "reverb mix" => "How much room sound is added.",
        "room size" => "Length of the reverberation.",
        "damping" => "How quickly the room absorbs high frequencies.",
        "echo mix" => "Level of the echo.",
        "echo time (ms)" => "Delay between repeats.",
        "echo feedback" => "How much each repeat feeds the next.",
        _ => "",
    }
}

/// Pad sounds on the slider: dB below a medium-loud note. Measured on the four saxophones: a pad_pop of 0.01
/// puts the pop about 30 dB below the note. PAD_OFF and above: silent pads. Ours, to confirm (2026-12-16)
const PAD_OFF: i32 = 60;
const NOISE_OFF: i32 = 60;
fn noise_of(db: i32) -> f64 { if db >= NOISE_OFF { 0.0 } else { 0.04 * 10f64.powf((20 - db) as f64 / 20.0) } }
fn noise_db_of(n: f64) -> i32 { if n <= 0.0 { NOISE_OFF } else { ((20.0 - 20.0 * (n / 0.04).log10()).round() as i32).clamp(5, NOISE_OFF - 1) } }
fn pad_pop_of(db: i32) -> f64 { if db >= PAD_OFF { 0.0 } else { 0.01 * 10f64.powf((30 - db) as f64 / 20.0) } }
fn pad_db_of(pop: f64) -> i32 { if pop <= 0.0 { PAD_OFF } else { ((30.0 - 20.0 * (pop / 0.01).log10()).round() as i32).clamp(10, PAD_OFF - 1) } }

/// One control row: name on the left in a fixed column, then the slider with its travel filled, then the value.
fn row<N: egui::emath::Numeric>(ui: &mut egui::Ui, label: &str, v: &mut N, range: std::ops::RangeInclusive<N>, log: bool) -> bool {
    ui.horizontal(|ui| {
        let (rect, r) = ui.allocate_exact_size(egui::vec2(LABEL_W, 22.0), egui::Sense::hover());
        ui.painter().text(rect.left_center(), egui::Align2::LEFT_CENTER, label.trim(), egui::FontId::proportional(14.0), ui.visuals().text_color());
        ui.spacing_mut().slider_width = SLIDER_W;
        let s = ui.add(egui::Slider::new(v, range).logarithmic(log).trailing_fill(true).handle_shape(egui::style::HandleShape::Rect { aspect_ratio: 0.45 }));
        if !help(label).is_empty() { r.on_hover_text(help(label)); s.clone().on_hover_text(help(label)); }
        s.changed()
    })
    .inner
}

fn slider(ui: &mut egui::Ui, label: &str, v: &mut f64, range: std::ops::RangeInclusive<f64>, log: bool) -> bool {
    row(ui, label, v, range, log)
}

/// Gain in dB of one peaking band at frequency f (the same filter as chain.rs `Biquad::peaking`, 48 kHz).
fn band_db(band: &[f64; 3], f: f64) -> f64 {
    let a = 10f64.powf(band[1] / 40.0);
    let w0 = 2.0 * std::f64::consts::PI * band[0].clamp(20.0, 20000.0) / 48000.0;
    let al = w0.sin() / (2.0 * band[2].max(0.1));
    let (b0, b1, b2, a0, a1, a2) = (1.0 + al * a, -2.0 * w0.cos(), 1.0 - al * a, 1.0 + al / a, -2.0 * w0.cos(), 1.0 - al / a);
    let w = 2.0 * std::f64::consts::PI * f / 48000.0;
    let (c1, s1, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
    let num = (b0 + b1 * c1 + b2 * c2).powi(2) + (b1 * s1 + b2 * s2).powi(2);
    let den = (a0 + a1 * c1 + a2 * c2).powi(2) + (a1 * s1 + a2 * s2).powi(2);
    10.0 * (num / den).log10()
}

/// The equaliser as a curve: drag a handle sideways for frequency and up or down for gain; scroll over it for width.
/// Double-click a handle to set its gain to zero.
fn eq_graph(ui: &mut egui::Ui, eq: &mut [[f64; 3]; 5]) -> bool {
    const COLORS: [egui::Color32; 5] = [egui::Color32::from_rgb(232, 120, 96), egui::Color32::from_rgb(232, 190, 80), egui::Color32::from_rgb(130, 200, 110), egui::Color32::from_rgb(90, 180, 220), egui::Color32::from_rgb(180, 140, 230)];
    let (fmin, fmax, gmax) = (40.0f64, 16000.0f64, 18.0f64);
    // as wide as the panel, up to 900, and as tall in proportion (owner, 2026-12-21: the pictures stood piled at the left of a wider panel)
    let gw = ui.available_width().min(900.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(gw, 280.0 * (gw / 520.0).max(1.0).sqrt()), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let fx = |f: f64| rect.left() + ((f / fmin).ln() / (fmax / fmin).ln()) as f32 * rect.width();
    let xf = |x: f32| fmin * ((x - rect.left()) as f64 / rect.width() as f64 * (fmax / fmin).ln()).exp();
    let gy = |g: f64| rect.center().y - (g / gmax) as f32 * rect.height() / 2.0;
    let yg = |y: f32| (rect.center().y - y) as f64 / (rect.height() as f64 / 2.0) * gmax;
    p.rect_filled(rect, 4.0, egui::Color32::from_gray(14));
    let faint = egui::Stroke::new(1.0, egui::Color32::from_gray(44));
    for (f, name) in [(100.0, "100"), (200.0, ""), (500.0, ""), (1000.0, "1k"), (2000.0, ""), (5000.0, ""), (10000.0, "10k")] {
        p.line_segment([egui::pos2(fx(f), rect.top()), egui::pos2(fx(f), rect.bottom())], faint);
        if !name.is_empty() { p.text(egui::pos2(fx(f) + 3.0, rect.bottom() - 2.0), egui::Align2::LEFT_BOTTOM, name, egui::FontId::proportional(11.0), egui::Color32::from_gray(120)); }
    }
    for g in [-12.0, -6.0, 0.0, 6.0, 12.0] {
        p.line_segment([egui::pos2(rect.left(), gy(g)), egui::pos2(rect.right(), gy(g))], if g == 0.0 { egui::Stroke::new(1.0, egui::Color32::from_gray(90)) } else { faint });
        p.text(egui::pos2(rect.left() + 3.0, gy(g) - 1.0), egui::Align2::LEFT_BOTTOM, format!("{g:+.0}"), egui::FontId::proportional(11.0), egui::Color32::from_gray(120));
    }
    // handles first (so the curve is drawn from this frame's values)
    let mut changed = false;
    let mut hot: Option<usize> = None;
    for (i, band) in eq.iter_mut().enumerate() {
        let c = egui::pos2(fx(band[0]), gy(band[1]));
        let r = ui.interact(egui::Rect::from_center_size(c, egui::vec2(22.0, 22.0)), ui.id().with(("eq", i)), egui::Sense::click_and_drag());
        if r.dragged() {
            if let Some(m) = r.interact_pointer_pos() {
                band[0] = xf(m.x.clamp(rect.left(), rect.right())).clamp(fmin, fmax);
                band[1] = yg(m.y.clamp(rect.top(), rect.bottom())).clamp(-gmax, gmax);
                changed = true;
            }
        }
        if r.double_clicked() { band[1] = 0.0; changed = true }
        if r.hovered() || r.dragged() {
            hot = Some(i);
            let scroll = ui.input(|inp| inp.raw_scroll_delta.y);
            if scroll != 0.0 { band[2] = (band[2] * (1.0 + 0.002 * scroll as f64)).clamp(0.2, 8.0); changed = true }
        }
    }
    // each band's own curve, faint, then the sum
    let n = 160;
    let fs: Vec<f64> = (0..=n).map(|k| fmin * (fmax / fmin).powf(k as f64 / n as f64)).collect();
    for (i, band) in eq.iter().enumerate() {
        let pts: Vec<egui::Pos2> = fs.iter().map(|&f| egui::pos2(fx(f), gy(band_db(band, f)))).collect();
        p.add(egui::Shape::line(pts, egui::Stroke::new(1.0, COLORS[i].linear_multiply(if hot == Some(i) { 0.9 } else { 0.35 }))));
    }
    let sum: Vec<egui::Pos2> = fs.iter().map(|&f| egui::pos2(fx(f), gy(eq.iter().map(|b| band_db(b, f)).sum::<f64>().clamp(-gmax, gmax)))).collect();
    p.add(egui::Shape::line(sum, egui::Stroke::new(2.0, egui::Color32::from_gray(235))));
    for (i, band) in eq.iter().enumerate() {
        let c = egui::pos2(fx(band[0]), gy(band[1]));
        p.circle_filled(c, if hot == Some(i) { 8.0 } else { 6.5 }, COLORS[i]);
        p.circle_stroke(c, if hot == Some(i) { 8.0 } else { 6.5 }, egui::Stroke::new(1.5, egui::Color32::from_gray(20)));
    }
    let text = match hot {
        Some(i) => format!("{:.0} Hz   {:+.1} dB   width Q {:.2}", eq[i][0], eq[i][1], eq[i][2]),
        None => "drag: frequency and gain   scroll: width   double-click: flat".to_string(),
    };
    ui.label(egui::RichText::new(text).small().color(egui::Color32::from_gray(150)));
    changed
}

/// The instrument as it is in the model: the bore to scale with its tone holes (open ones light, following the
/// fingered note), the octave vents, the mouthpiece as its volume, and the reed at the opening the breath sets now.
/// Instruments that exist only in books: they get a menu of their own.
/// The menu's families: recorders; the flutes blown across the open end of the tube.
/// The panels an instrument brings: a bowed string instrument has its strings and the tuning (no reed, no air column).
fn panels(m: &Model) -> &'static [(Panel, &'static str)] {
    use openhorn_rt::control::Bowed;
    match m.bowed.as_ref().map(|b| b.instrument) {
        Some(Bowed::Violin) => &[(Panel::Horn, "Violin"), (Panel::Tuning, "Tuning")],
        Some(Bowed::Viola) => &[(Panel::Horn, "Viola"), (Panel::Tuning, "Tuning")],
        Some(Bowed::Cello) => &[(Panel::Horn, "Cello"), (Panel::Tuning, "Tuning")],
        Some(Bowed::Bass) => &[(Panel::Horn, "Double bass"), (Panel::Tuning, "Tuning")],
        None => Panel::of(m.kind),
    }
}

/// A bowed instrument's strings, nut to bridge, with the finger and the bow as they are now.
/// Typical sizes of the instruments (m), for the picture only; not measured on one instrument: the body's length, its
/// widths at the upper bout, the waist and the lower bout, the nut's distance from the body's upper edge, and the spread
/// of the strings at the nut and at the bridge.
fn body_sizes(b: openhorn_rt::control::Bowed) -> [f64; 7] {
    use openhorn_rt::control::Bowed::*;
    match b {
        Violin => [0.356, 0.168, 0.112, 0.208, 0.130, 0.0165, 0.034],
        Viola => [0.410, 0.195, 0.130, 0.240, 0.150, 0.0175, 0.037],
        Cello => [0.755, 0.340, 0.230, 0.440, 0.280, 0.022, 0.047],
        Bass => [1.110, 0.510, 0.365, 0.670, 0.465, 0.030, 0.078],
    }
}

/// Half the body's outline: (distance from the upper edge, half width), both as parts of the body's length, for a
/// violin; the zone says which of the three widths scales the point (0 upper bout, 1 waist, 2 lower bout).
const OUTLINE: [(f64, f64, u8); 20] = [
    (0.0, 0.0, 0), (0.0, 0.035, 0), (0.02, 0.12, 0), (0.08, 0.20, 0), (0.16, 0.236, 0), (0.26, 0.226, 0), (0.33, 0.195, 0), (0.375, 0.19, 0),
    (0.40, 0.165, 1), (0.45, 0.157, 1), (0.52, 0.158, 1), (0.58, 0.172, 1),
    (0.615, 0.218, 2), (0.66, 0.243, 2), (0.75, 0.285, 2), (0.83, 0.292, 2), (0.92, 0.27, 2), (0.975, 0.2, 2), (1.0, 0.08, 2), (1.0, 0.0, 2),
];

fn string_view(ui: &mut egui::Ui, b: &openhorn_rt::string::BowedModel, note: u32, breath: f64, lip: f64) {
    ui.label("The instrument from above, the scroll to the left. The key picks the string and where the finger stops it; the breath is the bow's speed and force; the lip moves the bow toward the bridge or away from it.");
    let w = ui.available_width().min(900.0);
    let [body, upper, waist, lower, neck, nut_w, bridge_w] = body_sizes(b.instrument);
    let len = b.strings.iter().map(|s| s.length).fold(0.0, f64::max);
    let head = 0.17 * len;                                            // pegbox and scroll
    let sc = (w as f64 - 24.0) / (head + neck + body);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, (lower * sc) as f32 + 52.0), egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, egui::Color32::from_gray(14));
    let yc = rect.top() + 12.0 + (lower * sc * 0.5) as f32;
    let x_nut = rect.left() as f64 + 12.0 + head * sc;
    let xr = x_nut + len * sc;                                        // the bridge
    let at = |from_bridge: f64| (xr - from_bridge * sc) as f32;
    let x_body = x_nut + neck * sc;
    let n = b.strings.len();
    // a string's height in the picture at a distance from the bridge: the strings fan out from the nut to the bridge,
    // the lowest at the bottom
    let ys = |i: usize, from_bridge: f64| {
        let spread = bridge_w + (nut_w - bridge_w) * (from_bridge / len).clamp(-0.3, 1.0);
        yc + ((n - 1) as f64 * 0.5 - i as f64) as f32 / (n.max(2) - 1) as f32 * (spread * sc) as f32
    };
    let on = if note == 255 { None } else { Some(openhorn_rt::control::string_place(b.instrument, note as u8)) };
    // the body: the outline through its points, widths as this instrument's
    let zone = [upper / body / 0.472, waist / body / 0.315, lower / body / 0.584];
    let cr = |k: usize, t: f64, f: &dyn Fn(usize) -> f64| {
        let g = |j: isize| f(j.clamp(0, OUTLINE.len() as isize - 1) as usize);
        let (p0, p1, p2, p3) = (g(k as isize - 1), g(k as isize), g(k as isize + 1), g(k as isize + 2));
        0.5 * (2.0 * p1 + (p2 - p0) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t * t * t)
    };
    let mut half: Vec<(f32, f32)> = Vec::new();
    for k in 0..OUTLINE.len() - 1 {
        for j in 0..8 {
            let t = j as f64 / 8.0;
            let u = cr(k, t, &|i| OUTLINE[i].0).clamp(0.0, 1.0);
            let h = cr(k, t, &|i| OUTLINE[i].1 * zone[OUTLINE[i].2 as usize]).max(0.0);
            half.push(((x_body + u * body * sc) as f32, (h * body * sc) as f32));
        }
    }
    half.push(((x_body + body * sc) as f32, 0.0));
    let wood = egui::Color32::from_rgb(78, 46, 24);
    for q in half.windows(2) {
        if q[1].0 - q[0].0 < 0.01 { continue }
        p.add(egui::Shape::convex_polygon(vec![egui::pos2(q[0].0, yc - q[0].1), egui::pos2(q[1].0, yc - q[1].1), egui::pos2(q[1].0, yc + q[1].1), egui::pos2(q[0].0, yc + q[0].1)], wood, egui::Stroke::NONE));
    }
    let edge: Vec<egui::Pos2> = half.iter().map(|q| egui::pos2(q.0, yc - q.1)).chain(half.iter().rev().map(|q| egui::pos2(q.0, yc + q.1))).collect();
    p.add(egui::Shape::closed_line(edge, egui::Stroke::new(1.5, egui::Color32::from_rgb(150, 100, 58))));
    // the sound holes beside the bridge
    let dark = egui::Color32::from_rgb(16, 11, 8);
    for side in [-1.0f32, 1.0] {
        let (a, c) = (egui::pos2(xr as f32 - (0.105 * body * sc) as f32, yc + side * (0.062 * body * sc) as f32), egui::pos2(xr as f32 + (0.105 * body * sc) as f32, yc + side * (0.165 * body * sc) as f32));
        p.line_segment([a, c], egui::Stroke::new((0.012 * body * sc).max(1.5) as f32, dark));
        p.circle_filled(a, (0.011 * body * sc).max(1.5) as f32, dark);
        p.circle_filled(c, (0.015 * body * sc).max(2.0) as f32, dark);
    }
    // pegbox and scroll, fingerboard, tailpiece
    let black = egui::Color32::from_rgb(34, 28, 26);
    let hw = |m: f64| (m * sc * 0.5) as f32;
    let x0 = rect.left() + 12.0;
    p.add(egui::Shape::convex_polygon(vec![egui::pos2(x0 + hw(nut_w), yc - hw(nut_w * 0.9)), egui::pos2(x_nut as f32, yc - hw(nut_w * 1.4)), egui::pos2(x_nut as f32, yc + hw(nut_w * 1.4)), egui::pos2(x0 + hw(nut_w), yc + hw(nut_w * 0.9))], wood, egui::Stroke::NONE));
    p.circle_filled(egui::pos2(x0 + hw(nut_w * 1.3), yc), hw(nut_w * 1.3), wood);
    let fb = 0.18 * len;                                              // the fingerboard ends this far from the bridge
    p.add(egui::Shape::convex_polygon(vec![egui::pos2(x_nut as f32, yc - hw(nut_w * 1.45)), egui::pos2(at(fb), yc - hw(bridge_w * 1.2)), egui::pos2(at(fb), yc + hw(bridge_w * 1.2)), egui::pos2(x_nut as f32, yc + hw(nut_w * 1.45))], black, egui::Stroke::NONE));
    let (after, x_end) = (len / 6.0, (x_body + body * sc) as f32);
    p.add(egui::Shape::convex_polygon(vec![egui::pos2(at(-after), yc - hw(bridge_w * 1.15)), egui::pos2(x_end - 2.0, yc - hw(bridge_w * 0.5)), egui::pos2(x_end - 2.0, yc + hw(bridge_w * 0.5)), egui::pos2(at(-after), yc + hw(bridge_w * 1.15))], black, egui::Stroke::NONE));
    // nut and bridge
    p.line_segment([egui::pos2(at(len), yc - hw(nut_w * 1.45)), egui::pos2(at(len), yc + hw(nut_w * 1.45))], egui::Stroke::new(2.5, egui::Color32::from_gray(170)));
    p.line_segment([egui::pos2(at(0.0), yc - hw(bridge_w * 1.3)), egui::pos2(at(0.0), yc + hw(bridge_w * 1.3))], egui::Stroke::new(3.5, egui::Color32::from_rgb(215, 180, 125)));
    for (i, s) in b.strings.iter().enumerate() {
        let playing = on.map_or(false, |o| o.string == i);
        let thick = ((0.7 + 1.6 * (s.mass / 0.016).sqrt().min(1.6)) * (sc / 1200.0).clamp(0.6, 1.3)) as f32;
        let col = if playing && breath > 0.01 { egui::Color32::from_rgb(255, 215, 120) } else { egui::Color32::from_gray(if playing { 225 } else { 150 }) };
        p.line_segment([egui::pos2(at(-after), ys(i, -after)), egui::pos2(at(0.0), ys(i, 0.0))], egui::Stroke::new(thick, egui::Color32::from_gray(95)));
        p.line_segment([egui::pos2(at(s.length), ys(i, s.length)), egui::pos2(at(0.0), ys(i, 0.0))], egui::Stroke::new(thick, col));
        let ly = yc + ((n - 1) as f32 * 0.5 - i as f32) * 13.0f32.max(ys(0, len) - ys(1.min(n - 1), len));
        p.text(egui::pos2(rect.left() + 8.0, ly + if i % 2 == 0 { 0.0 } else { 0.0 }), egui::Align2::LEFT_CENTER, note_name(s.open), egui::FontId::proportional(11.0), if playing { egui::Color32::from_gray(230) } else { egui::Color32::from_gray(140) });
    }
    let mut caption = String::from("no key");
    if let Some(o) = on {
        let s = &b.strings[o.string.min(n - 1)];
        let sounding = s.length * 2f64.powf(-(o.stop as f64) / 12.0);
        if o.stop > 0 { p.circle_filled(egui::pos2(at(sounding), ys(o.string, sounding)), (0.006 * sc).clamp(3.5, 7.0) as f32, egui::Color32::from_rgb(235, 120, 90)); }
        let bow = (b.bow_from_bridge * b.bow_reach.powf(-lip.clamp(-1.0, 1.0)) * 2f64.powf(-(o.stop as f64) / 12.0 * b.bow_follow)).min(0.5 * sounding);
        let x = at(bow);
        let lean = 8.0 * breath as f32;                               // the bow across the strings, leaning as it moves
        let reach = hw(lower * 0.94);
        p.line_segment([egui::pos2(x - lean, yc - reach), egui::pos2(x + lean, yc + reach)], egui::Stroke::new(3.0, egui::Color32::from_rgb(238, 236, 222)));
        caption = format!("{} on the {} string{}; sounding length {:.0} mm; bow {:.0} mm from the bridge", note_name(o.note), note_name(s.open),
                          if o.stop == 0 { ", open".to_string() } else { format!(", stopped {} semitone{} up", o.stop, if o.stop == 1 { "" } else { "s" }) }, sounding * 1000.0, bow * 1000.0);
        if o.scale != 0 { caption += &format!("; out of range: the string scaled {} semitone{} {}", o.scale.abs(), if o.scale.abs() == 1 { "" } else { "s" }, if o.scale < 0 { "longer" } else { "shorter" }) }
    }
    p.text(egui::pos2(rect.center().x, rect.bottom() - 8.0), egui::Align2::CENTER_BOTTOM, caption, egui::FontId::proportional(13.0), egui::Color32::from_gray(190));
    ui.label(egui::RichText::new(format!("{} strings, {:.0} mm from nut to bridge. Each string: its measured mass, stiffness and decay; the bow: the measured friction of rosin. The outline is a typical instrument's, drawn to scale; it is not what the model computes.", n, len * 1000.0)).small().weak());
    body_curve(ui, b, on.map(|o| 440.0 * 2f64.powf((o.note as f64 - 69.0) / 12.0)), w);
}

/// What the body does to the string's sound: its gain over frequency (the fitted resonances together), and where the
/// harmonics of the note being played fall on it.
fn body_curve(ui: &mut egui::Ui, b: &openhorn_rt::string::BowedModel, note_hz: Option<f64>, w: f32) {
    if b.body.is_empty() { return }
    ui.add_space(6.0);
    ui.label("The body: how strongly it radiates each frequency the bridge feeds it. The marks are the harmonics of the note played.");
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 150.0), egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, egui::Color32::from_gray(14));
    let open0 = b.strings.first().map_or(55.0, |s| 440.0 * 2f64.powf((s.open as f64 - 69.0) / 12.0));
    let (f0, f1) = (if open0 < 50.0 { 30.0f64 } else if open0 < 120.0 { 50.0 } else { 100.0 }, 10000.0f64);
    let (l, r, t, bot) = (rect.left() + 34.0, rect.right() - 10.0, rect.top() + 8.0, rect.bottom() - 20.0);
    let x_of = |hz: f64| l + ((hz / f0).ln() / (f1 / f0).ln()) as f32 * (r - l);
    let npt = (r - l) as usize / 2;
    let db: Vec<f64> = (0..=npt).map(|k| 20.0 * (openhorn_rt::string::body_gain(&b.body, b.direct, 48000.0, f0 * (f1 / f0).powf(k as f64 / npt as f64)) + 1e-12).log10()).collect();
    let top = db.iter().cloned().fold(f64::MIN, f64::max);
    let span = 50.0;
    let y_of = |d: f64| t + (((top - d) / span).clamp(0.0, 1.0) as f32) * (bot - t);
    let grid = egui::Stroke::new(1.0, egui::Color32::from_gray(40));
    for d in [0.0, 10.0, 20.0, 30.0, 40.0] {
        p.line_segment([egui::pos2(l, y_of(top - d)), egui::pos2(r, y_of(top - d))], grid);
        p.text(egui::pos2(l - 4.0, y_of(top - d)), egui::Align2::RIGHT_CENTER, format!("{}", -(d as i32)), egui::FontId::proportional(10.0), egui::Color32::from_gray(120));
    }
    for hz in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
        if hz < f0 { continue }
        p.line_segment([egui::pos2(x_of(hz), t), egui::pos2(x_of(hz), bot)], grid);
        p.text(egui::pos2(x_of(hz), bot + 3.0), if hz >= f1 { egui::Align2::RIGHT_TOP } else { egui::Align2::CENTER_TOP }, if hz >= 1000.0 { format!("{} kHz", hz as i32 / 1000) } else { format!("{} Hz", hz as i32) }, egui::FontId::proportional(10.0), egui::Color32::from_gray(120));
    }
    if let Some(hz) = note_hz {
        for h in 1..=40 {
            let f = hz * h as f64;
            if f > f1 { break }
            if f < f0 { continue }
            let d = 20.0 * (openhorn_rt::string::body_gain(&b.body, b.direct, 48000.0, f) + 1e-12).log10();
            p.line_segment([egui::pos2(x_of(f), bot), egui::pos2(x_of(f), y_of(d))], egui::Stroke::new(if h == 1 { 2.0 } else { 1.0 }, egui::Color32::from_rgba_unmultiplied(255, 215, 120, if h == 1 { 200 } else { 90 })));
        }
    }
    let line: Vec<egui::Pos2> = db.iter().enumerate().map(|(k, d)| egui::pos2(l + k as f32 * (r - l) / npt as f32, y_of(*d))).collect();
    p.add(egui::Shape::line(line, egui::Stroke::new(1.5, egui::Color32::from_rgb(120, 190, 255))));
    ui.label(egui::RichText::new(format!("{} resonances fitted to recordings of the instrument (University of Iowa); dB below the strongest.", b.body.len())).small().weak());
}

fn horn_view(ui: &mut egui::Ui, m: &Model, par: &Params, note: u32, breath: f64, lip: f64) {
    let n = m.n_cells;
    let (rp, vmp, t_hole): (Vec<f64>, f64, f64) = match &m.bore {
        Bore::Cone([r0, tan, th]) => ((0..=n).map(|i| r0 + tan * i as f64 * DX).collect(), std::f64::consts::PI * r0 * r0 * (r0 / tan) / 3.0, *th),
        Bore::Profile { rp, vmp, t_hole, .. } => (rp.clone(), *vmp, *t_hole),
    };
    let len = n as f64 * DX;
    let on = if note == 255 { None } else { Some(place(m.kind, note as u8, m.top())) };
    let (n_open, vented, on_horn) = match on { Some(p) => (holes(m.kind, p.on_horn) as usize, vent(m.kind, p.on_horn), Some(p.on_horn)), None => (0, false, None) };
    let brass = ACCENT;
    let dim = egui::Color32::from_gray(110);
    let wd = words(m.kind);
    ui.label("The air column the model solves. Its width is drawn three times too large to make the shape visible. Tone holes open as you finger.");
    let wide = 3.0;
    let size_r = 2f64.powf(m.oversize as f64 / 12.0);              // the file's tube is this much larger than the instrument
    let far_end = if wd.mouth == "window" { "foot" } else { "bell" };
    // ---- the tube, true proportions
    // as wide as the panel, up to 900, and as tall in proportion: the pictures keep their shape
    let w = ui.available_width().min(900.0);
    let tall = (w / 520.0).max(1.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 210.0 * tall), egui::Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 4.0, egui::Color32::from_gray(14));
    let mp_len = 0.075;                                            // room for the mouthpiece drawing
    let sc = (rect.width() - 24.0) as f64 / (len + mp_len);
    let x0 = rect.left() as f64 + 12.0 + mp_len * sc;
    let cy = rect.center().y as f64 + 4.0;
    let top: Vec<egui::Pos2> = rp.iter().enumerate().map(|(i, r)| egui::pos2((x0 + i as f64 * DX * sc) as f32, (cy - r * sc * wide) as f32)).collect();
    let bot: Vec<egui::Pos2> = rp.iter().enumerate().map(|(i, r)| egui::pos2((x0 + i as f64 * DX * sc) as f32, (cy + r * sc * wide) as f32)).collect();
    for i in 0..n {
        p.add(egui::Shape::convex_polygon(vec![top[i], top[i + 1], bot[i + 1], bot[i]], brass.linear_multiply(0.16), egui::Stroke::NONE));
    }
    p.add(egui::Shape::line(top.clone(), egui::Stroke::new(1.6, brass)));
    p.add(egui::Shape::line(bot, egui::Stroke::new(1.6, brass)));
    // mouthpiece: a chamber whose drawn area stands for its volume, and the reed underneath
    let r0 = rp[0] * wide;
    let (mx0, mx1) = (x0 - mp_len * sc, x0);
    let d = Player::drive_for(par, breath, lip, vented);
    let duct = m.reed_span > 1;                                    // the mouthpiece's interior is part of the bore: it is drawn with the tube
    if !duct && m.embouchure.is_none() {
        let beak = vec![egui::pos2(mx0 as f32, (cy + r0 * sc * 0.7) as f32), egui::pos2(mx1 as f32, (cy - r0 * sc) as f32), egui::pos2(mx1 as f32, (cy + r0 * sc) as f32)];
        p.add(egui::Shape::convex_polygon(beak, egui::Color32::from_gray(46), egui::Stroke::new(1.2, dim)));
        let gap = (d.h * 1000.0 * 6.0) as f32;                      // reed opening, exaggerated 6 px per mm
        p.line_segment([egui::pos2(mx0 as f32 - 2.0, (cy + r0 * sc * 0.7) as f32 + 2.0 + gap), egui::pos2(mx1 as f32 - 6.0, (cy + r0 * sc) as f32 + 2.0)], egui::Stroke::new(2.5, egui::Color32::from_rgb(222, 196, 140)));
    }
    // a flute: the embouchure hole near the stopped end, with the jet across it while the breath is on
    if let Some(e) = &m.embouchure {
        let c = egui::pos2((x0 + e.node as f64 * DX * sc) as f32, (cy - rp[e.node.min(n)] * sc * wide) as f32);
        p.rect_filled(egui::Rect::from_center_size(c, egui::vec2((2.0 * e.radius * sc).max(4.0) as f32, 5.0)), 1.0, egui::Color32::from_gray(240));
        if d.pm > 0.0 {
            p.line_segment([c + egui::vec2(-16.0, -9.0), c + egui::vec2(3.0, -3.0)], egui::Stroke::new(2.0, egui::Color32::from_rgb(120, 200, 255)));
        }
    }
    // tone holes (bell upward in the file) and vents, on the top wall
    for (j, h) in m.holes.iter().enumerate() {
        let c = egui::pos2((x0 + h.node as f64 * DX * sc) as f32, (cy - rp[h.node.min(n)] * sc * wide) as f32);
        // a recorder's chart names each hole (bit j from the foot): closed, half closed or open; else holes open in order
        let shade = match on_horn.and_then(|k| openhorn_rt::control::chart(m.kind, k)) {
            Some((closed, half)) => if half >> j & 1 == 1 { 150 } else if closed >> j & 1 == 1 { 70 } else { 240 },
            // a saxophone with real keywork: the holes its keys leave open for this note
            None if m.keys.as_deref() == Some("real") && m.kind == openhorn_rt::control::Kind::Saxophone => match on_horn { Some(k) if openhorn_rt::control::keyed(m.kind, k) >> j & 1 == 0 => 240, _ => 70 },
            None => if j < n_open && openhorn_rt::control::chart(m.kind, 0).is_none() { 240 } else { 70 },
        };
        let r = (h.radius * sc).max(1.5) as f32;
        p.rect_filled(egui::Rect::from_center_size(c, egui::vec2(2.0 * r, 4.0)), 1.0, egui::Color32::from_gray(shade));
    }
    // the buzzing membrane over its side hole, on the far wall
    if let Some(mb) = &m.membrane {
        let c = egui::pos2((x0 + mb.node as f64 * DX * sc) as f32, (cy + rp[mb.node.min(n)] * sc * wide) as f32);
        p.rect_filled(egui::Rect::from_center_size(c, egui::vec2((2.0 * mb.radius * sc).max(5.0) as f32, 4.0)), 1.0, egui::Color32::from_rgb(230, 170, 90));
        p.text(c + egui::vec2(0.0, 6.0), egui::Align2::CENTER_TOP, "membrane", egui::FontId::proportional(10.0), dim);
    }
    // each vent hole once (several notes may name the same hole): shut ones first, then the open one on top
    let mut places: Vec<usize> = m.vents.iter().map(|v| v.node).collect();
    places.sort();
    places.dedup();
    let names: Vec<u8> = m.vents.iter().map(|v| v.note).collect();
    let open_at = on_horn.and_then(|k| openhorn_rt::control::vent_of(m.kind, &names, k)).map(|i| m.vents[i].node);
    for pass in [false, true] {
        for node in places.iter().filter(|nd| (open_at == Some(**nd)) == pass) {
            let c = egui::pos2((x0 + *node as f64 * DX * sc) as f32, (cy - rp[(*node).min(n)] * sc * wide) as f32 - 6.0);
            p.circle_filled(c, if pass { 3.5 } else { 1.8 }, if pass { egui::Color32::from_rgb(120, 200, 255) } else { egui::Color32::from_gray(90) });
        }
    }
    p.text(rect.left_top() + egui::vec2(8.0, 6.0), egui::Align2::LEFT_TOP, if duct || m.embouchure.is_some() { wd.mouth } else if m.kind.brass() { "mouthpiece and lips" } else { "mouthpiece and reed" }, egui::FontId::proportional(11.0), dim);
    p.text(rect.right_top() + egui::vec2(-8.0, 6.0), egui::Align2::RIGHT_TOP, far_end, egui::FontId::proportional(11.0), dim);
    p.text(egui::pos2(rect.center().x, rect.bottom() - 6.0), egui::Align2::CENTER_BOTTOM, format!("{:.0} cm from the {} to the end, {} {:.0} mm across", len * 100.0 / size_r, if duct && m.kind == Kind::Duduk { "tip of the reed" } else if duct { "tip of the mouthpiece" } else { wd.neck }, far_end, rp[n] * 2000.0 / size_r), egui::FontId::proportional(11.0), dim);
    // ---- diameter along the tube, stretched, against a straight cone through its ends
    // ---- the mouthpiece close up, true proportions: the reed's side flat below, the roof (baffle, then the chamber and the
    // start of the neck) above; the reed stands open at the tip and the lip sits where it presses
    if duct && m.kind == Kind::Duduk {
        // a duduk's reed from the side: one tube of cane, round where it enters the body and pressed flat to a slit at
        // the tip; a bridle round its middle, the lips on the flat part. Its height is drawn from the bore's area on the
        // tube's own width (a pressed tube keeps its circumference), not measured.
        group(ui, "Reed (a cane tube pressed flat at the tip) and lips");
        let (rm, _) = ui.allocate_exact_size(egui::vec2(w, 150.0 * tall), egui::Sense::hover());
        let pm = ui.painter_at(rm);
        pm.rect_filled(rm, 4.0, egui::Color32::from_gray(14));
        let shown = 0.125f64.min(len);
        let s = (rm.width() - 40.0) as f64 / shown;
        let (xl, yc) = (rm.left() as f64 + 20.0, rm.center().y as f64 - 8.0);
        let nc = ((shown / DX) as usize).min(n);
        let round = (0..=nc).map(|i| rp[i]).fold(0.0f64, f64::max);                 // the tube where it is round
        let half = |i: usize| -> f64 {                                              // half the inside height at node i
            let (a, wflat) = (std::f64::consts::PI * rp[i] * rp[i], std::f64::consts::PI * round);
            let h = if i == 0 { d.h } else { (a / wflat).max(d.h) };               // at the tip: the slit as played now
            (0.5 * h).min(rp[i])
        };
        let cane = egui::Color32::from_rgb(222, 196, 140);
        let up: Vec<egui::Pos2> = (0..=nc).map(|i| egui::pos2((xl + i as f64 * DX * s) as f32, (yc - half(i) * s) as f32 - 2.0)).collect();
        let down: Vec<egui::Pos2> = (0..=nc).map(|i| egui::pos2((xl + i as f64 * DX * s) as f32, (yc + half(i) * s) as f32 + 2.0)).collect();
        pm.add(egui::Shape::line(up, egui::Stroke::new(3.5, cane)));
        pm.add(egui::Shape::line(down, egui::Stroke::new(3.5, cane)));
        let at = |x: f64| ((x / DX) as usize).min(nc);
        let xb = 0.055f64.min(shown);                                               // the bridle, where the flattening ends
        let hb = half(at(xb)) * s + 7.0;
        pm.line_segment([egui::pos2((xl + xb * s) as f32, (yc - hb) as f32), egui::pos2((xl + xb * s) as f32, (yc + hb) as f32)], egui::Stroke::new(5.0, egui::Color32::from_rgb(120, 72, 48)));
        let xlip = xl + 0.012 * s * d.lip_pos.clamp(0.4, 1.6);                      // about half an inch of the reed is in the mouth
        let hl = half(at(0.012)) * s + 16.0;
        let lipc = egui::Color32::from_rgb(196, 112, 112);
        pm.add(egui::Shape::ellipse_filled(egui::pos2(xlip as f32, (yc - hl) as f32), egui::vec2(15.0, 10.0), lipc));
        pm.add(egui::Shape::ellipse_filled(egui::pos2(xlip as f32, (yc + hl) as f32), egui::vec2(15.0, 10.0), lipc));
        pm.text(rm.left_top() + egui::vec2(8.0, 6.0), egui::Align2::LEFT_TOP, "slit", egui::FontId::proportional(11.0), dim);
        pm.text(egui::pos2((xl + xb * s) as f32, rm.top() + 6.0), egui::Align2::CENTER_TOP, "bridle", egui::FontId::proportional(11.0), dim);
        pm.text(rm.right_top() + egui::vec2(-8.0, 6.0), egui::Align2::RIGHT_TOP, "into the body", egui::FontId::proportional(11.0), dim);
        pm.text(egui::pos2(rm.center().x, rm.bottom() - 5.0), egui::Align2::CENTER_BOTTOM,
            format!("side view; slit {:.2} mm high as played, {:.0} mm wide; the two sides of the cane meet to shut it", d.h * 1000.0, par.wid * 1000.0), egui::FontId::proportional(11.0), dim);
    } else if duct && !m.kind.brass() {
        group(ui, "Mouthpiece, reed and lip");
        // The side section of the project's own mouthpiece drawing (hardware/mouthpiece/mouthpiece.py: an alto mouthpiece
        // of typical dimensions, in mm from the tip, z up), scaled to this horn by its bore. Owner, 2026-12-21: "the reed
        // is flat until pressed. The chamber and bore are INSIDE the mouthpiece. The beak does not move. You have the
        // drawings". Nothing of the body depends on what is played. From the model come only the opening at the tip as
        // played (the reed's free end bends up from the lip towards the tip rail) and the lip's place on the reed.
        const L: f64 = 95.0;
        const R_BODY: f64 = 12.2; const R_SHANK: f64 = 13.0;
        const R_BORE: f64 = 7.9; const BORE_FROM: f64 = 46.0;
        const TABLE_Z: f64 = -8.5; const TABLE_END: f64 = 70.0;
        const TIP_RAIL: f64 = 1.0; const BEAK_END: f64 = 44.0; const WINDOW_END: f64 = 32.0;
        let u = (w - 40.0) as f64 / L;                              // pixels per millimetre of the drawing
        let nc = ((0.095f64.min(len) / DX) as usize).min(n);
        let k = rp[..=nc].iter().cloned().fold(0.0, f64::max) * 1000.0 / R_BORE;       // this horn's mouthpiece against the drawing's
        let mm = |metres: f64| metres * 1000.0 / k.max(0.2);         // the model's lengths in the drawing's millimetres
        let (rm, _) = ui.allocate_exact_size(egui::vec2(w, (33.0 * u) as f32 + 74.0), egui::Sense::hover());
        let pm = ui.painter_at(rm);
        pm.rect_filled(rm, 4.0, egui::Color32::from_gray(14));
        let (xl, y0) = (rm.left() as f64 + 20.0, rm.top() as f64 + 22.0 + 15.5 * u);
        let px = |x: f64, z: f64| egui::pos2((xl + x * u) as f32, (y0 - z * u) as f32);
        // the opening the facing is cut for: this player's opening with no breath and the lip sensor at rest (from the
        // settings alone, so it does not change while playing). There the reed lies flat; a wider opening (a loud
        // breath, a relaxed lip) leaves it flat, a narrower one bends its free end up.
        let rest = mm(Player::drive_for(par, 0.0, 0.0, false).h.min(Player::drive_for(par, 0.0, 0.0, true).h)).clamp(0.8, 4.0);
        let facing = mm(m.reed_span as f64 * DX).clamp(12.0, 30.0);
        let facing_z = |x: f64| TABLE_Z + if x < facing { rest * ((facing - x) / facing).powi(2) } else { 0.0 };
        let body_r = |x: f64| R_BODY + (R_SHANK - R_BODY) * ((x - 30.0) / (L - 30.0)).clamp(0.0, 1.0);
        let top_z = |x: f64| { let z0 = facing_z(0.0) + TIP_RAIL; if x < BEAK_END { (z0 + (body_r(BEAK_END) - z0) * (x / BEAK_END).powf(0.9)).min(body_r(x)) } else { body_r(x) } };
        let roof_z = |x: f64| (top_z(x) - (TIP_RAIL + (2.4 - TIP_RAIL) * (x / 20.0).min(1.0))).min(7.0);
        let bottom_z = |x: f64| if x <= TABLE_END { facing_z(x) } else { -body_r(x) };
        // the reed: flat on the table; its free end, in front of the lip, bends up as the lip closes the opening
        let palm = on_horn.map_or(false, |key| m.kind.palm(key));
        let lp = (d.lip_pos * if palm { par.lip_palm } else { 1.0 }).clamp(0.4, 1.6);
        let free = mm(m.reed_span as f64 * DX * lp);
        let lift = (rest - mm(d.h)).clamp(0.0, rest);
        let reed_top = |x: f64| TABLE_Z - 0.02 + if x < free { lift * ((free - x) / free.max(1.0)).powi(2) } else { 0.0 };
        let reed_th = |x: f64| 0.12 + (2.8 - 0.12) * (x / 33.0).min(1.0).powf(1.2);
        let strip = |x0: f64, x1: f64, a: &dyn Fn(f64) -> f64, b: &dyn Fn(f64) -> f64, col: egui::Color32| {
            pm.add(egui::Shape::convex_polygon(vec![px(x0, a(x0)), px(x1, a(x1)), px(x1, b(x1)), px(x0, b(x0))], col, egui::Stroke::new(1.0, col)));
        };
        let (ebonite, air, edge) = (egui::Color32::from_gray(58), egui::Color32::from_rgb(92, 70, 28), egui::Color32::from_gray(130));
        let steps = 190;
        for i in 0..steps {
            let (x0, x1) = (L * i as f64 / steps as f64, L * (i + 1) as f64 / steps as f64);
            strip(x0, x1, &top_z, &bottom_z, ebonite);
            // the air inside: under the baffle it is open to the reed through the window; then the chamber, with a floor; then the bore
            if x0 >= 1.2 && x1 <= WINDOW_END { strip(x0, x1, &roof_z, &facing_z, air) }
            else if x0 >= WINDOW_END && x1 <= BORE_FROM { strip(x0, x1, &roof_z, &|_| TABLE_Z + 2.2, air) }
            else if x0 >= BORE_FROM { strip(x0, x1, &|_| R_BORE, &|_| -R_BORE, air) }
        }
        let line = |f: &dyn Fn(f64) -> f64, a: f64, b: f64, st: egui::Stroke| { pm.add(egui::Shape::line((0..=80).map(|i| { let x = a + (b - a) * i as f64 / 80.0; px(x, f(x)) }).collect(), st)); };
        line(&top_z, 0.0, L, egui::Stroke::new(1.2, edge));
        line(&bottom_z, 0.0, TABLE_END, egui::Stroke::new(1.2, edge));
        line(&bottom_z, TABLE_END + 0.01, L, egui::Stroke::new(1.2, edge));
        pm.line_segment([px(TABLE_END, TABLE_Z), px(TABLE_END, bottom_z(TABLE_END + 0.01))], egui::Stroke::new(1.2, edge));
        pm.line_segment([px(0.0, facing_z(0.0)), px(0.0, top_z(0.0))], egui::Stroke::new(1.2, edge));
        pm.line_segment([px(L, top_z(L)), px(L, R_BORE)], egui::Stroke::new(1.2, edge));
        pm.line_segment([px(L, -R_BORE), px(L, bottom_z(L))], egui::Stroke::new(1.2, edge));
        line(&roof_z, 1.2, BORE_FROM, egui::Stroke::new(1.4, brass));
        pm.line_segment([px(WINDOW_END, TABLE_Z), px(WINDOW_END, TABLE_Z + 2.2)], egui::Stroke::new(1.4, brass));
        pm.line_segment([px(WINDOW_END, TABLE_Z + 2.2), px(BORE_FROM, TABLE_Z + 2.2)], egui::Stroke::new(1.4, brass));
        pm.line_segment([px(BORE_FROM, TABLE_Z + 2.2), px(BORE_FROM, -R_BORE)], egui::Stroke::new(1.4, brass));
        pm.line_segment([px(BORE_FROM, roof_z(BORE_FROM)), px(BORE_FROM, R_BORE)], egui::Stroke::new(1.4, brass));
        pm.line_segment([px(BORE_FROM, R_BORE), px(L, R_BORE)], egui::Stroke::new(1.4, brass));
        pm.line_segment([px(BORE_FROM, -R_BORE), px(L, -R_BORE)], egui::Stroke::new(1.4, brass));
        let (cane, cane_held) = (egui::Color32::from_rgb(222, 196, 140), egui::Color32::from_rgb(170, 148, 104));
        for i in 0..66 {
            let (x0, x1) = (0.4 + 65.6 * i as f64 / 66.0, 0.4 + 65.6 * (i + 1) as f64 / 66.0);
            strip(x0, x1, &reed_top, &|x| reed_top(x) - reed_th(x), if x1 <= free { cane } else { cane_held });
        }
        // the ligature: a band round the body and the reed, seen cut above and below
        for (z0, z1) in [(13.2, 14.0), (-16.0, -15.2)] { pm.rect_filled(egui::Rect::from_two_pos(px(40.0, z1), px(60.0, z0)), 1.0, egui::Color32::from_gray(165)); }
        pm.text(px(50.0, 14.4), egui::Align2::CENTER_BOTTOM, "ligature", egui::FontId::proportional(11.0), dim);
        // the lip under the reed, and a tick at its fitted place
        let fitx = mm(m.reed_span as f64 * DX);
        pm.line_segment([px(fitx, reed_top(fitx) - reed_th(fitx) - 0.6), px(fitx, reed_top(fitx) - reed_th(fitx) - 1.6)], egui::Stroke::new(1.0, dim));
        let lipc = px(free, reed_top(free) - reed_th(free)) + egui::vec2(0.0, 15.0);
        pm.add(egui::Shape::ellipse_filled(lipc, egui::vec2(15.0, 12.0), egui::Color32::from_rgb(196, 112, 112)));
        pm.text(lipc, egui::Align2::CENTER_CENTER, "lip", egui::FontId::proportional(11.0), egui::Color32::from_gray(20));
        pm.text(rm.left_top() + egui::vec2(8.0, 6.0), egui::Align2::LEFT_TOP, "tip", egui::FontId::proportional(11.0), dim);
        pm.text(rm.right_top() + egui::vec2(-8.0, 6.0), egui::Align2::RIGHT_TOP, wd.neck, egui::FontId::proportional(11.0), dim);
        pm.text(px(20.0, top_z(20.0) + 1.2), egui::Align2::RIGHT_BOTTOM, "beak", egui::FontId::proportional(11.0), egui::Color32::from_gray(170));
        pm.text(px(16.0, 0.5 * (roof_z(16.0) + TABLE_Z)), egui::Align2::CENTER_CENTER, "baffle", egui::FontId::proportional(11.0), egui::Color32::from_gray(20));
        pm.text(px(39.0, 0.0), egui::Align2::CENTER_CENTER, "chamber", egui::FontId::proportional(11.0), egui::Color32::from_gray(20));
        pm.text(px(75.0, 0.0), egui::Align2::CENTER_CENTER, "bore", egui::FontId::proportional(11.0), egui::Color32::from_gray(20));
        pm.text(egui::pos2(rm.center().x, rm.bottom() - 19.0), egui::Align2::CENTER_BOTTOM,
            format!("free reed {:.0} mm{}; opening at the tip {:.2} mm; tick: the fitted place", m.reed_span as f64 * DX * lp * 1000.0, if palm && par.lip_palm != 1.0 { " (moved for the palm keys)" } else { "" }, d.h * 1000.0),
            egui::FontId::proportional(11.0), dim);
        pm.text(egui::pos2(rm.center().x, rm.bottom() - 5.0), egui::Align2::CENTER_BOTTOM, "side section of a typical mouthpiece, scaled to this horn's bore; only the reed and the lip move", egui::FontId::proportional(11.0), dim);
    }
    group(ui, "Bore diameter along the tube");
    let (rect2, _) = ui.allocate_exact_size(egui::vec2(w, 150.0 * tall), egui::Sense::hover());
    let p2 = ui.painter_at(rect2);
    p2.rect_filled(rect2, 4.0, egui::Color32::from_gray(14));
    let dmax = rp.iter().cloned().fold(0.0, f64::max) * 2000.0 / size_r * 1.15;   // the widest place (a recorder narrows to the foot)
    let px = |i: usize| rect2.left() + 8.0 + (i as f32 / n as f32) * (rect2.width() - 16.0);
    let py = |dmm: f64| rect2.bottom() - 16.0 - (dmm / dmax) as f32 * (rect2.height() - 28.0);
    for dmm in [5.0, 10.0, 20.0, 40.0, 60.0, 80.0, 100.0] {
        if dmm < dmax && dmm > dmax / 6.0 {
            p2.line_segment([egui::pos2(rect2.left(), py(dmm)), egui::pos2(rect2.right(), py(dmm))], egui::Stroke::new(1.0, egui::Color32::from_gray(40)));
            p2.text(egui::pos2(rect2.left() + 4.0, py(dmm) - 1.0), egui::Align2::LEFT_BOTTOM, format!("{dmm:.0} mm"), egui::FontId::proportional(10.0), dim);
        }
    }
    // The grey reference, by what the instrument is (owner, 2026-12-16: a sloping line drawn for every instrument was
    // "very confusing"): a cone through the neck end and a point before the bell for the conical reeds; a level line at
    // the body's usual width for the tubes; none for the brass, which are neither.
    if wd.straight.contains("cone") {
        let straight_end = (n as f64 * 0.8) as usize;
        let slope = (rp[straight_end] - rp[0]) / straight_end as f64;
        p2.add(egui::Shape::line((0..=n).map(|i| egui::pos2(px(i), py((rp[0] + slope * i as f64) * 2000.0 / size_r))).collect(), egui::Stroke::new(1.0, egui::Color32::from_gray(90))));
    } else if wd.straight.contains("tube") {
        let mut sorted = rp.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let y = py(sorted[sorted.len() / 2] * 2000.0 / size_r);
        p2.line_segment([egui::pos2(px(0), y), egui::pos2(px(n), y)], egui::Stroke::new(1.0, egui::Color32::from_gray(90)));
    }
    p2.add(egui::Shape::line((0..=n).map(|i| egui::pos2(px(i), py(rp[i] * 2000.0 / size_r))).collect(), egui::Stroke::new(2.0, brass)));
    p2.text(egui::pos2(rect2.right() - 6.0, rect2.bottom() - 3.0), egui::Align2::RIGHT_BOTTOM, wd.straight, egui::FontId::proportional(10.0), dim);
    // ---- numbers
    let (c, _) = air(m.air_c);
    group(ui, "Horn");
    ui.label(format!("{} cells of {:.2} mm; {} tone holes, {} {}", n, DX * 1000.0, m.holes.len(), m.vents.len(), wd.vents));
    ui.label(format!("{}", match &m.bore { Bore::Cone([r0, tan, _]) => format!("straight cone: {:.1} mm at the neck, widening {:.1} mm per 10 cm", r0 * 2000.0, tan * 200.0), Bore::Profile { .. } => "free profile (a radius at every cell)".to_string() }));
    if m.embouchure.is_none() { ui.label(format!("{} {:.1} cc; open-hole length {:.0} mm; bell end correction {:.2}", if m.kind == Kind::Duduk { "reed compliance as a volume" } else { "mouthpiece volume" }, vmp * 1e6, t_hole * 1000.0, m.end_corr)); } else { ui.label(format!("no reed: the end at the cork is stopped; open-hole length {:.0} mm; end correction {:.2}", t_hole * 1000.0, m.end_corr)); }
    ui.label(format!("air at {:.0} °C: sound travels at {:.0} m/s", m.air_c, c));
    if m.oversize != 0 { ui.label(format!("drawn {} semitones larger than the instrument: it is {:.0} mm long", m.oversize, len * 1000.0 / 2f64.powf(m.oversize as f64 / 12.0))); }
    if let (Some(f0), Some(k)) = (m.fundamental_hz, on_horn) {
        let ot = openhorn_rt::control::overtone(m.kind, k);
        if ot > 0 && openhorn_rt::control::scaled(m.kind) {
            let ratio = f0 * ot as f64 / 2.0 / (440.0 * 2f64.powf((k as f64 - 69.0) / 12.0));
            ui.label(format!("harmonic {} of the pipe, its length changed to {:.2} m ({:+.1} semitones)", ot / 2, len * ratio, -12.0 * ratio.log2()));
        }
    }
    if let Some(e) = &m.embouchure {
        // the jet as the engine sets it for the note fingered (rt/src/engine.rs)
        let f = on_horn.map_or(440.0, |k| 440.0 * 2f64.powf((k as f64 - 69.0 + m.pitch as f64) / 12.0));
        let j = &par.jet;
        let pj = d.pm * (f / 440.0).powf(j.rise);
        let uj = (2.0 * pj.max(0.0) / 1.2).sqrt();
        let w = (j.phase * (d.h / 1.0e-3) * d.lip_pos * j.conv * uj / f).clamp(j.w_min, j.w_max);
        group(ui, "Jet, at this breath");
        ui.label(format!("you blow {:.0} Pa: the jet leaves the lips at {:.0} m/s through a slit {:.1} mm high and {:.0} mm wide", pj, uj, j.h * 1000.0, j.b * 1000.0));
        ui.label(format!("lips to the edge {:.1} mm, crossed in {:.2} of the note's period; aimed {:.1} degrees into the hole, {:.2} mm off the edge", w * 1000.0, if uj > 1.0 { w / (j.conv * uj) * f } else { 0.0 }, j.angle, w * j.angle.to_radians().tan() * 1000.0));
        ui.label(format!("the hole is {:.1} mm across, a quarter under the lip", e.radius * 2000.0));
        return;
    }
    if m.kind.brass() {
        let l = &par.lips;
        group(ui, "Lips, at this breath");
        ui.label(format!("you blow {:.1} kPa at the note the lip mass is set for ({:.0} Hz); more for higher notes, less for lower", d.pm / 1000.0, l.mu_at));
        ui.label(format!("lips tuned to {:.2} of the note, {:.2} mm open at rest and {:.0} mm wide, quality factor {:.0}", l.ratio, l.h0 * 1000.0, l.width * 1000.0, l.q));
        ui.label(if l.tongue > 0.0 { format!("the tongue holds them shut below {:.1} kPa and lets go above {:.1} kPa", l.tongue / 2000.0, l.tongue / 1000.0) } else { "no tongue: a note grows from nothing".to_string() });
        return;
    }
    group(ui, "Reed, at this breath");
    let close = if par.k_reed > 0.0 { par.k_reed * d.h } else { par.pM };
    ui.label(format!("opening {:.2} mm; shuts at {:.1} kPa; you blow {:.1} kPa", d.h * 1000.0, close / 1000.0 * if par.lay_c > 1.0 { par.lay_c } else { 1.0 }, d.pm / 1000.0));
    ui.label(format!("resonance {:.0} Hz, lip damping {:.2}{}", par.fr, d.qr, if par.k_reed > 0.0 { format!(", stiffness {:.1} MPa/m", par.k_reed / 1e6) } else { String::new() }));
}

/// The pitch of a steady tone by autocorrelation (60 to 2500 Hz): the shortest period whose correlation is within a
/// tenth of the best; 0 when the sound is too quiet or has no clear period.
fn pitch_of(x: &[f32], fs: f64) -> f64 {
    let n = x.len();
    let mean = x.iter().sum::<f32>() / n as f32;
    let x: Vec<f32> = x.iter().map(|v| v - mean).collect();
    let e0: f32 = x.iter().map(|v| v * v).sum();
    if e0 / (n as f32) < 1e-6 { return 0.0 }
    let (l0, l1) = ((fs / 2500.0) as usize, (fs / 60.0) as usize);
    let half = n - l1 - 1;
    let ac: Vec<f32> = (0..=l1 + 1).map(|l| if l + 1 < l0 { 0.0 } else { (0..half).map(|i| x[i] * x[i + l]).sum::<f32>() }).collect();
    let base: f32 = (0..half).map(|i| x[i] * x[i]).sum();
    let peaks: Vec<usize> = (l0.max(1)..=l1).filter(|&l| ac[l] > ac[l - 1] && ac[l] >= ac[l + 1]).collect();
    let best = peaks.iter().map(|&l| ac[l]).fold(0.0f32, f32::max);
    if best < 0.5 * base { return 0.0 }
    let Some(&l) = peaks.iter().find(|&&l| ac[l] > 0.9 * best) else { return 0.0 };
    let d = (ac[l - 1] - ac[l + 1]) as f64 / (2.0 * (ac[l - 1] - 2.0 * ac[l] + ac[l + 1]) as f64 - 1e-20);
    fs / (l as f64 + d)
}

/// A group title inside a tab.
fn group(ui: &mut egui::Ui, title: &str) {
    ui.add_space(8.0);
    ui.label(egui::RichText::new(title).color(ACCENT).strong());
}

fn style(ctx: &egui::Context) {
    let mut st = (*ctx.style()).clone();
    st.spacing.item_spacing = egui::vec2(8.0, 5.0);
    st.spacing.slider_rail_height = 5.0;
    st.spacing.interact_size.y = 22.0;
    // the chosen entry of a menu: the system's calm blue with dark text; brass yellow on white read badly (owner, 2026-12-09)
    st.visuals.selection.bg_fill = egui::Color32::from_rgb(196, 222, 250);
    st.visuals.selection.stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(20, 60, 120));
    st.visuals.selection.stroke = egui::Stroke::new(1.0, egui::Color32::from_gray(20));
    st.visuals.widgets.inactive.bg_fill = egui::Color32::from_gray(52);
    st.visuals.widgets.inactive.rounding = egui::Rounding::same(3.0);
    st.visuals.widgets.hovered.rounding = egui::Rounding::same(3.0);
    st.visuals.widgets.active.rounding = egui::Rounding::same(3.0);
    st.visuals.panel_fill = egui::Color32::from_gray(24);
    st.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
    st.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
    st.text_styles.insert(egui::TextStyle::Heading, egui::FontId::proportional(19.0));
    ctx.set_style(st);
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(std::time::Duration::from_millis(33));
        if self.ask_breath {
            // until chosen by hand, follow what the controller is heard to send
            if !self.asked_pick {
                if let Some((i, _)) = BREATH_SEEN.iter().map(|c| c.load(Ordering::Relaxed)).enumerate().filter(|(_, c)| *c > 8).max_by_key(|(_, c)| *c) { BREATH_FROM.store(i as u32, Ordering::Relaxed) }
            }
            let mut done = false;
            egui::Window::new("Your wind controller").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.label("Wind controllers send the breath in different ways. Blow into yours now: the way it uses is marked and chosen.");
                ui.label(format!("MIDI input: {}", self.midi_name));
                ui.add_space(6.0);
                if breath_choice(ui) { self.asked_pick = true }
                ui.add_space(6.0);
                ui.label(egui::RichText::new("You can change this, and the MIDI input, on the Audio tab.").small().color(egui::Color32::from_gray(140)));
                if ui.button("Done").clicked() { done = true }
            });
            if done { self.ask_breath = false; self.remember() }
        }
        let sh = self.sh.clone();
        let note = sh.note.load(Ordering::Relaxed);
        let breath = sh.breath.load(Ordering::Relaxed) as f32 / 127.0;
        let lip = sh.bend.load(Ordering::Relaxed) as f32 / 8192.0;
        let pk = f64::from_bits(sh.peak.swap(0, Ordering::Relaxed));
        self.peak_hold = (self.peak_hold * 0.9).max(pk);
        let (mut chain_changed, mut params_changed) = (false, false);
        // a retune finished: the mouthpiece goes where it found, if the reed is still the one it was for
        if let Some((st, r)) = &self.retune {
            let got = r.lock().unwrap().take();
            if let Some(p) = got {
                if *st == self.params.reed_strength { self.params.cork_dv = p.cork_dv; params_changed = true }
                self.retune = None;
            }
        }

        let mut top_chain_changed = false;
        egui::TopBottomPanel::top("status").show(ctx, |ui| {
            // first row: the instrument and its preset, large, at the left (owner, 2026-12-09: "instrument overlays on out"); the bare switch at the right
            // a narrow window: the volume has a row of its own, and the indicators wrap (owner, 2026-12-21: "Top is overlapping with itself")
            let narrow = ctx.screen_rect().width() < 900.0;
            ui.horizontal(|ui| {
                    // Instrument, then its presets: one menu, two levels. A preset is a starting position for the same
                // knobs (effects, EQ, room, transposition); every knob keeps working from one. The first entry of
                // each instrument is the horn as built with the effects the app was started with.
                let mut pick: Option<(usize, usize)> = None;
                let title = format!("{}  ·  {}", self.instruments[self.inst].name, if self.preset == 0 { "Plain" } else { self.presets[self.preset].name.as_str() });
                // the choice of instrument is the first thing looked for (owner, 2026-12-09: "not prominent, hard to see it"): large, in the accent colour, with a mark that it opens
                ui.menu_button(egui::RichText::new(format!("{title}  ⏷")).size(20.0).strong(), |ui| {
                    let (inst, preset, presets) = (self.inst, self.preset, &self.presets);
                    // the soprano is offered through its presets only (owner, 2026-12-07: "As built does not make sense anymore")
                    let no_built: Vec<bool> = self.instruments.iter().map(|x| bank::NO_PLAIN.contains(&x.id)).collect();
                    let mut entry = |ui: &mut egui::Ui, i: usize, name: &str| {
                        let label = if i == inst { egui::RichText::new(format!("✔ {name}")).strong() } else { egui::RichText::new(name) };
                        ui.menu_button(label, |ui| {
                            for (j, pr) in presets.iter().enumerate() {
                                if j != 0 && pr.inst != Some(i) { continue }
                                if j == 0 && no_built[i] { continue }
                                if ui.selectable_label(i == inst && j == preset, if j == 0 { "Plain" } else { pr.name.as_str() }).clicked() { pick = Some((i, j)); ui.close_menu() }
                            }
                        });
                    };
                    // by family, each a menu of its own, its members from high to low (owner, 2026-12-22: "we need to
                    // reorganize the menu logically"; the recorders and the end-blown flutes had theirs since 2026-12-06)
                    for (g, ids) in bank::FAMILIES {
                        let members: Vec<usize> = ids.iter().filter_map(|id| self.instruments.iter().position(|x| x.id == *id)).collect();
                        if members.is_empty() { continue }
                        let on = members.contains(&inst);
                        ui.menu_button(if on { egui::RichText::new(format!("✔ {g}")).strong() } else { egui::RichText::new(g) }, |ui| {
                            for &i in &members { entry(ui, i, self.instruments[i].name) }
                        });
                    }
                    // an instrument of no family listed (a horn file named on the command line)
                    for (i, ins) in self.instruments.iter().enumerate() {
                        if !bank::FAMILIES.iter().any(|f| f.1.contains(&ins.id)) { entry(ui, i, ins.name) }
                    }
                }).response.on_hover_text("Choose an instrument, then one of its presets. A preset is a starting position for the same knobs: every knob keeps working from it.");
                // step to the previous or the next voice of this instrument (owner, 2026-12-19), round and round; to the right of the selector
                {
                    let voices: Vec<usize> = (0..self.presets.len()).filter(|&j| if j == 0 { self.instruments[self.inst].id != "soprano" } else { self.presets[j].inst == Some(self.inst) }).collect();
                    let at = voices.iter().position(|&j| j == self.preset).unwrap_or(0);
                    if voices.len() > 1 {
                        if ui.button(egui::RichText::new("<").size(18.0)).on_hover_text("The previous voice of this instrument.").clicked() { pick = Some((self.inst, voices[(at + voices.len() - 1) % voices.len()])) }
                        if ui.button(egui::RichText::new(">").size(18.0)).on_hover_text("The next voice of this instrument.").clicked() { pick = Some((self.inst, voices[(at + 1) % voices.len()])) }
                    }
                }
                if pick.is_none() { pick = self.restore.take() }
                if let Some((i, j)) = pick {
                    self.choose(i, j);
                    top_chain_changed = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.menu_button(egui::RichText::new("⚙").size(20.0), |ui| {
                        ui.set_min_width(220.0);
                        if ui.radio(!self.advanced, "Basic view").on_hover_text("What is needed to choose a voice and play it.").clicked() { self.advanced = false }
                        if ui.radio(self.advanced, "Advanced view").on_hover_text("Everything that makes a voice: the reed, lips or jet, the player, the effects, the horn's size.").clicked() { self.advanced = true }
                        ui.checkbox(&mut self.scope_on, "Waveform and spectrum").on_hover_text("The sound drawn beside the controls. Left out when the window is too narrow for both.");
                        ui.separator();
                        ui.checkbox(&mut self.fine, "Fine tuning").on_hover_text(if self.model.fine_cents.is_empty() { "This horn has no fine-tuning table: the switch does nothing." } else { "On: each note is brought in tune at every breath, by what was measured on this voice. Off: the horn plays as the physical model does, a little out of tune here and there like a real one. The horn itself is not changed." });
                        sh.fine.store(self.fine, Ordering::Relaxed);
                        ui.separator();
                        for (i, name) in [(1u8, "Audio…"), (2, "MIDI controller…"), (3, "About…")] { if ui.button(name).clicked() { self.dialog = i; ui.close_menu() } }
                    }).response.on_hover_text("Settings: view, fine tuning, audio, the MIDI controller, about.");
                    ui.add_space(8.0);
                    if !narrow { self.volume_ui(ui, true) }
                });
            });
            if narrow { ui.horizontal(|ui| self.volume_ui(ui, false)); }
            let peak_hold = self.peak_hold;
            let meters = |ui: &mut egui::Ui| {
                // Level meters, drawn as meters: flat bars with a scale, no knob (owner, 2026-12-20: the rounded bars
                // "look as a toggle or a slider"). Breath fills from the left; the lip from the middle, either way; the
                // output on a decibel scale, amber in its top 6 dB and red at full scale, its number beside it.
                let meter = |ui: &mut egui::Ui, w: f32, from: f32, to: f32, col: egui::Color32, ticks: usize, mid: bool| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(w, 12.0), egui::Sense::hover()); let p = ui.painter();
                    p.rect_filled(r, 1.0, egui::Color32::from_gray(30));
                    let x = |v: f32| r.left() + r.width() * v.clamp(0.0, 1.0);
                    if to > from { p.rect_filled(egui::Rect::from_x_y_ranges(x(from)..=x(to), r.top() + 1.0..=r.bottom() - 1.0), 0.0, col); }
                    for k in 1..ticks { let xx = x(k as f32 / ticks as f32); p.line_segment([egui::pos2(xx, r.top()), egui::pos2(xx, r.bottom())], egui::Stroke::new(1.0, egui::Color32::from_gray(18))); }
                    if mid { p.line_segment([egui::pos2(x(0.5), r.top() - 2.0), egui::pos2(x(0.5), r.bottom() + 2.0)], egui::Stroke::new(1.0, egui::Color32::from_gray(150))); }
                    p.rect_stroke(r, 1.0, egui::Stroke::new(1.0, egui::Color32::from_gray(70)));
                };
                let green = egui::Color32::from_rgb(110, 200, 130);
                ui.label("breath");
                meter(ui, 120.0, 0.0, breath, green, 10, false);
                ui.label("lip");
                let lm = (lip + 1.0) / 2.0;
                meter(ui, 80.0, lm.min(0.5), lm.max(0.5), egui::Color32::from_rgb(120, 170, 230), 8, true);
                ui.label("out");
                let db = (20.0 * (peak_hold + 1e-9).log10()).max(-99.0);
                meter(ui, 120.0, 0.0, ((db + 60.0) / 60.0) as f32, if db > -0.5 { egui::Color32::from_rgb(230, 90, 80) } else if db > -6.0 { egui::Color32::from_rgb(240, 170, 80) } else { green }, 10, false);
                ui.add_sized([64.0, 14.0], egui::Label::new(egui::RichText::new(format!("{:4.0} dBFS", db)).monospace().small()));
            };
            ui.horizontal(|ui| {
                let names = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];
                let txt = if note == 255 { "note --".to_string() } else {
                    let pl = place(self.model.kind, (note as i32 - self.size()).clamp(0, 127) as u8, self.model.top());
                    format!("{:<2}{}  (note {:>3}{})", names[note as usize % 12], note as i32 / 12 - 1, note, if pl.oct != 0 { format!(", octave {:+}", pl.oct) } else if pl.down != 0 { format!(", horn {} semitones larger", pl.down) } else if pl.up != 0 { format!(", horn {} semitones smaller", pl.up) } else { String::new() })
                };
                // every indicator in its own fixed place (owner, 2026-12-19: "otherwise one can't read them"): the note and
                // the tuner each get a cell wide enough for their longest text, filled or not, so the meters never move
                let cell = |ui: &mut egui::Ui, w: f32, add: &mut dyn FnMut(&mut egui::Ui)| {
                    ui.allocate_ui_with_layout(egui::vec2(w, ui.spacing().interact_size.y), egui::Layout::left_to_right(egui::Align::Center), |ui| { ui.set_min_width(w); ui.set_max_width(w); add(ui) });
                };
                // in a narrow window the note's cell takes what the tuner leaves
                let (note_w, tuner_w) = if narrow { ((ui.available_width() - 330.0).clamp(110.0, 330.0), 310.0) } else { (330.0, 370.0) };
                cell(ui, note_w, &mut |ui| { ui.add(egui::Label::new(egui::RichText::new(txt.clone()).monospace()).truncate()); });
                // the tuner: the pitch that actually leaves the engine, against the note asked for
                if self.tuner_at.elapsed().as_millis() >= 150 {
                    self.tuner_at = std::time::Instant::now();
                    let x: Vec<f32> = { let g = sh.scope.lock().unwrap(); let (buf, pos) = &*g; (0..SCOPE).map(|i| buf[(*pos + i) % SCOPE]).collect() };
                    self.tuner_hz = pitch_of(&x, 48000.0);
                    if self.tuner_hz == 0.0 && note != 255 && sh.breath.load(Ordering::Relaxed) > 0 && self.tuner_log.elapsed().as_millis() >= 250 {
                        self.tuner_log = std::time::Instant::now();
                        println!("tuner {} note {} breath {} bend {} no steady pitch (peak {:.4})", self.instruments[self.inst].name, note, sh.breath.load(Ordering::Relaxed), sh.bend.load(Ordering::Relaxed), self.peak_hold);
                    }
                    if self.tuner_hz > 0.0 && note != 255 && self.tuner_log.elapsed().as_millis() >= 250 {
                        self.tuner_log = std::time::Instant::now();
                        let st = 12.0 * (self.tuner_hz / (440.0 * 2f64.powf((note as f64 - 69.0) / 12.0))).log2();
                        println!("tuner {} note {} breath {} bend {} hz {:.1} off {:+.2} semitones", self.instruments[self.inst].name, note, sh.breath.load(Ordering::Relaxed), sh.bend.load(Ordering::Relaxed), self.tuner_hz, st);
                    }
                }
                let (tuner_hz, show) = (self.tuner_hz, self.tuner_hz > 0.0 && note != 255);
                cell(ui, tuner_w, &mut |ui| {
                    // a meter, not text: 50 cents flat to 50 sharp of the nearest note, in tune in the middle; the needle
                    // is green within 10 cents of the note asked for. The frame is always there, so nothing moves.
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(230.0, 18.0), egui::Sense::hover());
                    let p = ui.painter(); let (mid, y0, y1) = (rect.center().x, rect.top(), rect.bottom()); let half = rect.width() / 2.0 - 4.0;
                    p.rect_filled(rect, 3.0, egui::Color32::from_gray(38));
                    p.rect_filled(egui::Rect::from_x_y_ranges(mid - half * 0.2..=mid + half * 0.2, y0..=y1), 0.0, egui::Color32::from_rgb(34, 58, 42));
                    for k in -5i32..=5 { let x = mid + half * k as f32 / 5.0; let h = if k == 0 { 0.0 } else if k % 5 == 0 { 5.0 } else { 7.0 };
                        p.line_segment([egui::pos2(x, y0 + h), egui::pos2(x, y1 - h)], egui::Stroke::new(1.0, egui::Color32::from_gray(if k == 0 { 150 } else { 85 }))); }
                    let mut txt = String::new();
                    if show {
                        let st = 12.0 * (tuner_hz / (440.0 * 2f64.powf((note as f64 - 69.0) / 12.0))).log2();
                        let near = st.round();
                        let c = (st - near) * 100.0;
                        let col = if near == 0.0 && c.abs() < 10.0 { egui::Color32::from_rgb(120, 220, 140) } else { egui::Color32::from_rgb(240, 160, 90) };
                        let x = mid + half * (c as f32 / 50.0).clamp(-1.0, 1.0);
                        p.rect_filled(egui::Rect::from_x_y_ranges(x - 3.0..=x + 3.0, y0 + 1.0..=y1 - 1.0), 2.0, col);
                        txt = if near == 0.0 { format!("{:+4.0} c", c) } else { format!("{:+4.0} c {:+3.0} st", c, near) };
                        ui.add(egui::Label::new(egui::RichText::new(&txt).monospace().color(col)).truncate());
                    }
                    resp.on_hover_text(if show { format!("The pitch measured from the sound itself, against the note asked for: {:.1} Hz. The meter spans 50 cents flat to 50 sharp; the green band is 10 cents either side.", tuner_hz) } else { "The pitch measured from the sound itself, against the note asked for. The meter spans 50 cents flat to 50 sharp.".to_string() });
                    let _ = txt;
                });
                if !narrow { ui.separator(); meters(ui) }
            });
            if narrow { ui.horizontal(|ui| meters(ui)); }
        });

        // The three dialogs behind the wheel (owner, 2026-12-20: "I'd put about into a popup modal, same with Audio and MIDI"):
        // the rest of the window is dimmed, and a click outside or Escape closes the dialog.
        if self.dialog != 0 {
            let d = self.dialog; let mut open = true;
            let dim = egui::Area::new(egui::Id::new("dialog-dim")).order(egui::Order::Middle).fixed_pos(egui::Pos2::ZERO).show(ctx, |ui| {
                let r = ctx.screen_rect(); let resp = ui.allocate_rect(r, egui::Sense::click()); ui.painter().rect_filled(r, 0.0, egui::Color32::from_black_alpha(150)); resp.clicked()
            }).inner;
            egui::Window::new(match d { 1 => "Audio", 2 => "MIDI controller", _ => "About" }).open(&mut open).order(egui::Order::Foreground).collapsible(false).resizable(false).default_width(560.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height((ctx.screen_rect().height() - 140.0).max(300.0)).show(ui, |ui| {
                ui.set_min_width(520.0);
                if d == 1 {
                {
                    let was = OUT.lock().unwrap().clone();
                    let (mut hn, mut dn) = was.clone();
                    let hosts = audio_hosts();
                    if hosts.len() > 1 {
                        ui.horizontal(|ui| {
                            ui.label("Driver");
                            egui::ComboBox::from_id_salt("driver").selected_text(if hn.is_empty() { "System default".to_string() } else { hn.clone() }).show_ui(ui, |ui| {
                                ui.selectable_value(&mut hn, String::new(), "System default");
                                for h in &hosts { ui.selectable_value(&mut hn, h.clone(), h); }
                            });
                        });
                    }
                    if hn != was.0 { dn.clear(); self.out_devs = None }
                    if self.out_devs.is_none() { self.out_devs = Some(audio_devices(&hn)) }
                    ui.horizontal(|ui| {
                        ui.label("Output");
                        egui::ComboBox::from_id_salt("outdev").width(320.0).selected_text(if dn.is_empty() { "System default".to_string() } else { self.out_devs.iter().flatten().find(|d| d.0 == dn).map_or(dn.clone(), |d| d.1.clone()) }).show_ui(ui, |ui| {
                            ui.selectable_value(&mut dn, String::new(), "System default");
                            for d in self.out_devs.iter().flatten() { ui.selectable_value(&mut dn, d.0.clone(), &d.1); }
                        }).response.on_hover_text("Where the sound goes. The sound restarts when you change it.");
                        if ui.small_button("Refresh").on_hover_text("Look again for outputs (after plugging one in).").clicked() { self.out_devs = None }
                    });
                    if (hn.clone(), dn.clone()) != was {
                        *OUT.lock().unwrap() = (hn, dn.clone());
                        match build_stream(&sh, &self.model, &self.params, &self.chain, self.bend_range, self.buffer) {
                            Ok(st) => { self._stream = st; self.status = format!("output: {}; {}", if dn.is_empty() { "system default" } else { dn.as_str() }, openhorn_rt::rtprio::promote("cpal_alsa_out", 20)) }
                            Err(e) => { self.status = format!("output not opened: {e}"); *OUT.lock().unwrap() = was }
                        }
                    }
                }
                ui.horizontal(|ui| {
                    ui.label("Audio buffer");
                    let before = self.buffer;
                    egui::ComboBox::from_id_salt("buffer").selected_text(format!("{} frames ({:.1} ms)", self.buffer, self.buffer as f64 / 48.0)).show_ui(ui, |ui| {
                        for b in [64u32, 128, 256, 512, 1024, 2048] { ui.selectable_value(&mut self.buffer, b, format!("{b} frames ({:.1} ms)", b as f64 / 48.0)); }
                    }).response.on_hover_text("Smaller is quicker to respond but drops out if the computer cannot keep up (watch 'dropouts'). The sound restarts when you change it.");
                    if self.buffer != before {
                        match build_stream(&sh, &self.model, &self.params, &self.chain, self.bend_range, self.buffer) {
                            Ok(st) => { self._stream = st; self.status = format!("audio buffer {} frames; {}", self.buffer, openhorn_rt::rtprio::promote("cpal_alsa_out", 20)) }
                            Err(e) => { self.status = format!("buffer {} not accepted: {e}", self.buffer); self.buffer = before }
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Engine rate");
                    let before = ENGINE_RATE.load(Ordering::Relaxed);
                    let mut now = before;
                    egui::ComboBox::from_id_salt("enginerate").selected_text(RATE_NAMES[before as usize % 3]).show_ui(ui, |ui| {
                        for (i, name) in RATE_NAMES.iter().enumerate() { ui.selectable_value(&mut now, i as u32, *name); }
                    }).response.on_hover_text("How finely the physics is stepped. 96 kHz is what the instruments were built and tuned at. 48 kHz takes a third to a half of the work and is a little less exact: a few cents on the brass, more on the others. Automatic uses 48 kHz for the brass only. The sound restarts when you change it.");
                    ui.label(egui::RichText::new(format!("now {} kHz", if engine_coarse(&self.model) == 1.0 { 96 } else { 48 })).small().color(egui::Color32::from_gray(140)));
                    if now != before {
                        ENGINE_RATE.store(now, Ordering::Relaxed);
                        match build_stream(&sh, &self.model, &self.params, &self.chain, self.bend_range, self.buffer) {
                            Ok(st) => { self._stream = st; self.status = format!("engine rate: {}", RATE_NAMES[now as usize % 3]); self.remember() }
                            Err(e) => { self.status = format!("engine rate not changed: {e}"); ENGINE_RATE.store(before, Ordering::Relaxed) }
                        }
                    }
                });
                let load = sh.load.swap(0, Ordering::Relaxed);
                // a buffer that took longer to compute than it lasts is a dropout: macOS does not report one (the counter stayed at 0 while long horns crackled)
                {
                    use std::sync::atomic::AtomicU64;
                    static MAXL: AtomicU32 = AtomicU32::new(0); static LAST: AtomicU64 = AtomicU64::new(0);
                    MAXL.fetch_max(load, Ordering::Relaxed);
                    let now = T0.get_or_init(std::time::Instant::now).elapsed().as_secs();
                    if LAST.swap(now, Ordering::Relaxed) != now { let m = MAXL.swap(0, Ordering::Relaxed); let gp = sh.gaps.swap(0, Ordering::Relaxed); if gp > 0 { println!("gap at {now} s: {gp} buffers asked for late on {}", self.instruments[self.inst].name) } if m >= 30 { println!("load at {now} s: {m} % at worst in the last second") } }
                }
                if load > 100 { println!("late: audio load {load} % on {}", self.instruments[self.inst].name) }
                ui.label(egui::RichText::new(format!("audio load {:>3} %   dropouts {}   engine resets {}", load, sh.xruns.load(Ordering::Relaxed), sh.resets.load(Ordering::Relaxed))).color(if load > 100 { egui::Color32::from_rgb(230, 80, 60) } else { egui::Color32::from_gray(170) }));
                ui.label(egui::RichText::new("Load is the share of real time the model needs. Dropouts count the times the sound card ran dry.").small().color(egui::Color32::from_gray(140)));
                }
                if d == 2 {
                ui.horizontal(|ui| {
                    ui.label("MIDI input");
                    if self.midi_ports.is_none() { self.midi_ports = Some(midi_inputs()) }
                    let mut pick: Option<String> = None;
                    egui::ComboBox::from_id_salt("midiin").width(320.0).selected_text(self.midi_name.clone()).show_ui(ui, |ui| {
                        for p in self.midi_ports.iter().flatten() { if ui.selectable_label(*p == self.midi_name, p).clicked() { pick = Some(p.clone()) } }
                    });
                    if ui.small_button("Refresh").on_hover_text("Look again for inputs (after plugging a controller in).").clicked() { self.midi_ports = None }
                    if let Some(p) = pick {
                        self._midi = None;                 // close the old input first
                        match midi_open(&self.sh.clone(), &p, false) {
                            Ok((c, n)) => { self._midi = c; self.midi_name = n; *MIDI_WANT.lock().unwrap() = p; self.remember() }
                            Err(e) => self.midi_name = format!("none ({e})"),
                        }
                    }
                });
                ui.label("The MIDI input is played by");
                if played_choice(ui) { self.remember() }
                ui.label("Breath is read from");
                if breath_choice(ui) { self.remember() }
                ui.label(egui::RichText::new("Wind controllers differ in how they send the breath; blow, and the one yours sends is marked. The lip (or bite) is read from pitch bend. Without a controller, use the keyboard at the bottom.").small().color(egui::Color32::from_gray(140)));
                    if ui.checkbox(&mut self.lip_on, "The lip bends the pitch (pitch bend)").on_hover_text("Off: the pitch bend that arrives is left out. A WX5 sends its lip sensor as pitch bend; if the sensor's zero is off, or the lip tightens with a hard breath, every note goes sharp.").changed() { sh.lip_on.store(self.lip_on, Ordering::Relaxed); self.lip.insert(self.instruments[self.inst].id.to_string(), self.lip_on); }
                    if slider(ui, "lip bend (semitones)", &mut self.bend_range, 0.0..=12.0, false) { sh.bend_range.store(self.bend_range.to_bits(), Ordering::Relaxed) }
                }
                if d == 3 {
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("OpenHorn").size(26.0).color(ACCENT).strong());
                    ui.label(format!("version {}", env!("CARGO_PKG_VERSION")));
                    ui.add_space(6.0);
                    ui.label("OpenHorn plays wind instruments by solving their physics in real time: the differential equations of the air moving in the tube, and of the reed, the lips or the jet of air that drives it. The sound you hear is the solution. No samples, no oscillators.");
                    ui.add_space(6.0);
                    ui.label("Written by a physicist and programmer who plays a wind controller. A descendant in spirit of the physical-modelling instruments of the 1990s; it shares no method with them and is independent of any instrument maker.");
                    group(ui, "Credits");
                    {
                        static ALL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
                        let all = ALL.load(Ordering::Relaxed);
                        ui.label(egui::RichText::new("Measurements and published work the instruments are built on.").small().color(egui::Color32::from_gray(140)));
                        let list = |ui: &mut egui::Ui| { for c in CREDITS { ui.label(*c); } };
                        if all { list(ui) } else { egui::ScrollArea::vertical().id_salt("credits").max_height(96.0).auto_shrink([false, true]).show(ui, list); }
                        if ui.small_button(if all { "Show fewer" } else { "Show all" }).clicked() { ALL.store(!all, Ordering::Relaxed) }
                    }
                    group(ui, "Source and licence");
                    ui.hyperlink_to("github.com/gazillion101/openhorn", "https://github.com/gazillion101/openhorn");
                    ui.label("Apache License 2.0.");
                    group(ui, "The author");
                    ui.hyperlink_to("igorplotnikov.com: writing, on Substack", "https://igorplotnikov.com");
                    ui.hyperlink_to("How OpenHorn was built: A physical model of saxophone", "https://www.igorplotnikov.com/p/a-physical-model-of-saxophone");
                    ui.hyperlink_to("Pixtorium: an image editor", "https://pixtorium.com");
                    ui.hyperlink_to("Yovico: an AI management team", "https://yovico.ai");
                    ui.hyperlink_to("Seamless Speech: an accent tutor", "https://seamlessspeech.pixtorium.com");
                    group(ui, "This session");
                    ui.label(format!("instrument: {} ({})", self.instruments[self.inst].name, self.model_path));
                    ui.label(format!("chain: {}", self.chain_path));
                }
                });
            });
            if !open || dim || ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.dialog = 0 }
        }
        // the waveform and spectrum take what the controls leave; in a narrow window, or switched off, the controls take it all
        let scope = self.scope_on && ctx.screen_rect().width() >= 540.0 + 300.0;
        if !scope { self.keys_panel(ctx) }
        let controls = |ui: &mut egui::Ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let kind = self.model.kind;
                let wd = words(kind);
                sh.transpose.store(self.transpose, Ordering::Relaxed);
                sh.breath_pct.store(self.breath_pct, Ordering::Relaxed);
                sh.vib.store(self.vib, Ordering::Relaxed);
                sh.size.store(self.size(), Ordering::Relaxed);
                // the instrument's own panels, then the common ones
                // Basic: the keys and tuning, EQ, room, and the sound card; Advanced: the physical model and the effects as well
                let adv = self.advanced;
                let shown = move |p: Panel| p != Panel::Audio && (adv || matches!(p, Panel::Horn | Panel::Tuning | Panel::Eq | Panel::Room));     // the horn's picture too (owner: "cute, keep it in Basic")
                if !panels(&self.model).iter().chain(Panel::COMMON.iter()).any(|(p, _)| *p == self.tab && shown(*p)) { self.tab = if adv { panels(&self.model)[0].0 } else { Panel::Horn } }
                // one row, never two (owner, 2026-12-18): a size at which the tabs fit the panel's least width, and About
                // is not a tab among them but a small link at the row's end
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    for (p, name) in panels(&self.model) { if shown(*p) && tab_label(ui, self.tab == *p, name, 17.0) { self.tab = *p } }
                    ui.separator();
                    for (p, name) in Panel::COMMON.iter() { if shown(*p) && tab_label(ui, self.tab == *p, name, 17.0) { self.tab = *p } }
                });
                ui.separator();
                if self.tab == Panel::Tuning {
                    ui.label("How the keys map to notes, and the size of the instrument.");
                    group(ui, "Transposition");
                    row(ui, "transpose (key to sounding note)", &mut self.transpose, -36..=24, false);
                    row(ui, "breath sensitivity (%)", &mut self.breath_pct, 50..=250, false);
                    group(ui, "Vibrato from the breath");
                    row(ui, "breath vibrato (cents)", &mut self.vib, -15..=15, false);
                    if adv && self.model.bowed.is_none() {
                    group(ui, "Size");
                    row(ui, "horn size (semitones from as built)", &mut self.resize, -12..=12, false);
                    ui.label(egui::RichText::new("The same horn made larger or smaller: every length scaled, the fingerings unchanged.").small().color(egui::Color32::from_gray(140)));
                    }
                    sh.transpose.store(self.transpose, Ordering::Relaxed);
                    sh.size.store(self.size(), Ordering::Relaxed);
                } else if self.tab == Panel::Horn && self.model.bowed.is_some() {
                    if let Some(b) = &self.model.bowed { string_view(ui, b, note, breath as f64, lip as f64) }
                } else                 if self.tab == Panel::Horn {
                    if adv { row(ui, "listening direction (0 = bell end)", &mut self.listen, 0..=180, false); }
                    sh.listen.store(self.listen, Ordering::Relaxed);
                    if adv && !self.model.holes.is_empty() {
                        let mut lvl = -self.pad_db;                 // as a level: far left (-60) is none, to the right is louder
                        if row(ui, "pad sounds (dB)", &mut lvl, -PAD_OFF..=-10, false) { self.pad_db = -lvl }
                        sh.pad_db.store(self.pad_db, Ordering::Relaxed);
                    }
                    if adv && self.model.membrane.is_some() {
                        row(ui, "membrane buzz (0 = none)", &mut self.buzz, 0..=1000, false);
                        sh.buzz.store(self.buzz, Ordering::Relaxed);
                    }
                    // the picture shows what is fingered on the horn: the sounding note less the horn size
                    let fingered = if note == 255 { 255 } else { (note as i32 - self.size()).clamp(0, 127) as u32 };
                    horn_view(ui, &self.model, &self.params, fingered, breath as f64, lip as f64);
                    let name = self.instruments[self.inst].name;
                    let size = self.size();
                    if adv { check_view(ui, &mut self.check, &self.model, &self.params, size, &name); }
                } else if self.tab != Panel::Player {
                let (room, eq_tab) = (self.tab == Panel::Room, self.tab == Panel::Eq);
                ui.label(if room { "The space the instrument is heard in." } else if eq_tab { "Tone balance and level of what goes to the speakers." } else { "Effects applied after the instrument. They do not change how it plays." });
                let c = &mut self.chain;
                if eq_tab {
                chain_changed |= ui.checkbox(&mut c.enabled, "enabled (effects, EQ and room together)").changed();
                group(ui, "EQ");
                chain_changed |= eq_graph(ui, &mut c.eq);
                group(ui, "Level");
                ui.label(egui::RichText::new("The volume is at the top of the window.").small().color(egui::Color32::from_gray(140)));
                chain_changed |= slider(ui, "chain gain", &mut c.gain, 0.05..=4.0, true);
                chain_changed |= slider(ui, "louder with breath (dB)", &mut c.dyn_db, 0.0..=30.0, false);
                chain_changed |= slider(ui, "brighter as the breath swells (dB)", &mut c.swell_db, 0.0..=60.0, false);
                } else if !room {
                chain_changed |= ui.checkbox(&mut c.enabled, "enabled").on_hover_text("Off: the bare instrument, no effects, EQ or room.").changed();
                group(ui, "Enhancer (adds overtones)");
                chain_changed |= slider(ui, "drive", &mut c.enh_drive, 0.0..=20.0, false);
                chain_changed |= slider(ui, "drive from breath", &mut c.enh_drive_breath, 0.0..=100.0, false);
                chain_changed |= slider(ui, "mix", &mut c.enh_wet, 0.0..=3.0, false);
                chain_changed |= slider(ui, "works above (Hz)", &mut c.enh_hpf_hz, 100.0..=4000.0, true);
                group(ui, "Filter (opens with breath)");
                chain_changed |= slider(ui, "cutoff, no breath (Hz)", &mut c.filt_lo_hz, 100.0..=8000.0, true);
                chain_changed |= slider(ui, "cutoff, full breath (Hz)", &mut c.filt_hi_hz, 1000.0..=20000.0, true);
                chain_changed |= slider(ui, "breath curve", &mut c.filt_curve, 0.3..=4.0, false);
                chain_changed |= slider(ui, "resonance", &mut c.filt_q, 0.3..=5.0, false);
                // In dB, so that equal travel is an equal change in loudness (owner, 2026-12-16: "the scale of the slider is
                // completely wrong"; linear from 0 to 0.3 it had everything usable in its bottom tenth). 0.04 reads 20: about
                // that far below a loud note, measured on the tenor. Ours, to confirm (2026-12-16): the range, 60 = none.
                // shown as a level: far left (-60) is none, to the right is louder (owner, 2026-12-16: "Bad UX", of a slider whose
                // full right meant none and whose label ran under it)
                let mut ndb = -noise_db_of(c.noise);
                if row(ui, "breath noise (dB)", &mut ndb, -NOISE_OFF..=-5, false) { c.noise = noise_of(-ndb); chain_changed = true }
                group(ui, "Body resonator");
                chain_changed |= slider(ui, "mix ", &mut c.res_wet, 0.0..=1.5, false);
                chain_changed |= slider(ui, "ring", &mut c.res_fb, 0.0..=0.9, false);
                } else {
                chain_changed |= ui.checkbox(&mut c.enabled, "enabled (effects, EQ and room together)").changed();
                group(ui, "Reverb");
                chain_changed |= slider(ui, "reverb mix", &mut c.rev_mix, 0.0..=1.0, false);
                chain_changed |= slider(ui, "room size", &mut c.rev_size, 0.0..=1.0, false);
                chain_changed |= slider(ui, "damping", &mut c.rev_damp, 0.0..=1.0, false);
                group(ui, "Echo");
                chain_changed |= slider(ui, "echo mix", &mut c.echo_mix, 0.0..=1.0, false);
                chain_changed |= slider(ui, "echo time (ms)", &mut c.echo_ms, 30.0..=1500.0, true);
                chain_changed |= slider(ui, "echo feedback", &mut c.echo_fb, 0.0..=0.9, false);
                }
                if adv { ui.horizontal(|ui| {
                    if ui.button("Save chain file").on_hover_text("Write effects, EQ and room settings to the chain file the app was started with. To keep a preset, use Save preset below.").clicked() {
                        self.status = match serde_json::to_string_pretty(&*c).map_err(|e| e.to_string()).and_then(|s| std::fs::write(&self.chain_path, s).map_err(|e| e.to_string())) {
                            Ok(()) => format!("saved {}", self.chain_path),
                            Err(e) => format!("save failed: {e}"),
                        };
                    }
                    if ui.button("Reload").on_hover_text("Read the chain file again, dropping unsaved changes.").clicked() {
                        match chain::load(&self.chain_path) { Ok(p) => { *c = p; chain_changed = true; self.status = "reloaded".into() } Err(e) => self.status = e }
                    }
                    if ui.button("Defaults").on_hover_text("The built-in effect settings (the older, heavily produced sound).").clicked() { *c = ChainParams::default(); chain_changed = true }
                }); }

                } else {
                ui.label(if kind.brass() { "The physical model itself: what the player does, the lips, the air in the bore." } else if kind.jet() { "The physical model itself: what the player does, the jet of air, the air in the bore." } else { "The physical model itself: what the player does, the reed, the air in the bore." });
                if kind == Kind::Saxophone {
                    group(ui, "Reed and mouthpiece");
                    let st = if self.params.reed_strength > 0.0 { self.params.reed_strength } else { 3.0 };
                    let mut pick = st;
                    ui.horizontal(|ui| {
                        ui.label("Reed strength");
                        for v in [2.0, 2.5, 3.0, 3.5, 4.0] {
                            ui.selectable_value(&mut pick, v, if v == 3.0 { "3 (the horn's own)".to_string() } else { format!("{v}") })
                              .on_hover_text("Each half strength is 10 % stiffer, on the same mouthpiece and the same breath. Harder: needs more air to speak, holds more at the top, quieter at full breath. Softer: speaks sooner, shuts sooner when pushed. The mouthpiece is moved on the cork to keep the horn in tune.");
                        }
                    });
                    if pick != st {
                        self.params.reed_strength = if pick == 3.0 { 0.0 } else { pick };
                        self.params.cork_dv = 0.0;
                        params_changed = true;
                        if self.params.reed_strength > 0.0 {
                            let slot = Arc::new(Mutex::new(None));
                            let (m, p, s2, size) = (self.model.clone(), self.params.clone(), slot.clone(), self.size());
                            std::thread::spawn(move || { let q = check::retune(&m, &p, size); *s2.lock().unwrap() = Some(q) });
                            self.retune = Some((self.params.reed_strength, slot));
                        } else { self.retune = None }
                    }
                    let tip = 1.0 / self.params.reed_factor();
                    ui.label(egui::RichText::new(if self.retune.is_some() { "Retuning: moving the mouthpiece on the cork…".to_string() }
                        else if self.params.reed_strength > 0.0 { format!("Reed {:.0} % as stiff as the horn's own; tip opening {:.0} %; mouthpiece moved {} on the cork ({:+.2} cm³ of air) to keep the horn at pitch.", 100.0 / tip, 100.0 * tip, if self.params.cork_dv < 0.0 { "in" } else { "out" }, self.params.cork_dv * 1e6) }
                        else { "The reed and mouthpiece the horn was built with.".to_string() }).small().color(egui::Color32::from_gray(140)));
                }
                group(ui, if kind.brass() { "Player (what breath does to the lips)" } else if kind.jet() { "Player (what breath does to the jet)" } else { "Player (what breath does to the reed)" });
                let p = &mut self.params;
                ui.label(if p.g_thr > 0.0 { format!("Three anchors: soft (breath {:.0} %), medium ({:.0} %), full (100 %). The note starts to speak at {:.0} %.", p.b_pp * 100.0, p.b_mf * 100.0, p.b_thr * 100.0) } else { format!("Three anchors: soft (breath {:.0} %), medium ({:.0} %), full (100 %).", p.b_pp * 100.0, p.b_mf * 100.0) });
                egui::Grid::new("player").show(ui, |ui| {
                    ui.label(""); ui.label("soft"); ui.label("medium"); ui.label("full"); ui.end_row();
                    ui.label("blowing pressure").on_hover_text(if kind.brass() { "Mouth pressure at soft, medium and full breath, as a part of the blowing pressure under Lips. Higher is louder and brighter." } else if kind.jet() { "Mouth pressure at soft, medium and full breath, as a part of the blowing pressure under Jet. Higher is louder and leans to the upper register." } else { help("blowing pressure") });
                    for v in [&mut p.g_pp, &mut p.g_mf, &mut p.g_ff] { params_changed |= ui.add(egui::DragValue::new(v).range(0.1..=2.0).speed(0.005).max_decimals(3)).changed() }
                    ui.end_row();
                    if !kind.brass() {
                    ui.label(if kind == Kind::Duduk { "reed slit height (mm)" } else if kind.jet() { "jet travel (1 = as set)" } else { "reed opening (mm)" }).on_hover_text(if kind.jet() { "How long the jet takes from the lips to the edge, against the model's own setting. Longer (lips further back) is flatter and leans to the lower register; shorter is sharper and leans to the upper." } else { wd.gap });
                    for v in [&mut p.H_pp, &mut p.H_mf, &mut p.H_ff] {
                        let mut mm = *v * 1000.0;
                        if ui.add(egui::DragValue::new(&mut mm).range(0.05..=3.5).speed(0.005).max_decimals(3)).changed() { *v = mm / 1000.0; params_changed = true }
                    }
                    ui.end_row();
                    if !kind.jet() {        // the lip damps a reed; a jet has none
                    ui.label("lip damping").on_hover_text(help("lip damping"));
                    for v in [&mut p.qr_pp, &mut p.qr_mf, &mut p.qr_ff] { params_changed |= ui.add(egui::DragValue::new(v).range(0.02..=3.0).speed(0.005).max_decimals(3)).changed() }
                    ui.end_row();
                    }
                    }
                });
                if !kind.jet() && !kind.brass() { params_changed |= slider(ui, "lip position on the reed", &mut p.lip_pos, 0.5..=1.5, false); }
                if kind == Kind::Duduk { ui.label(egui::RichText::new("The lips cushion the flat end of the cane; there is no mouthpiece and nothing to bite against.").small().color(egui::Color32::from_gray(140))); }
                if kind == Kind::Saxophone { params_changed |= slider(ui, "lip position on the palm keys x", &mut p.lip_palm, 0.5..=1.2, false); }
                if kind != Kind::Duduk && !kind.brass() {       // a duduk has one register; brass has no register vent
                    group(ui, wd.upper);
                    params_changed |= slider(ui, "blowing pressure x", &mut p.vent_g, 0.5..=2.5, false);
                    if kind.jet() {
                        params_changed |= slider(ui, "jet travel x", &mut p.vent_h, 0.2..=1.5, false);
                    } else {
                        params_changed |= slider(ui, "reed opening x", &mut p.vent_h, 0.2..=1.5, false);
                        params_changed |= slider(ui, "lip damping x", &mut p.vent_qr, 0.3..=12.0, true);
                    }
                }
                if kind.brass() {
                    group(ui, "Lips");
                    params_changed |= slider(ui, "blowing pressure (Pa)", &mut p.pM, 500.0..=12000.0, true);
                    params_changed |= slider(ui, "lip tuning (part of the note)", &mut p.lips.ratio, 0.7..=1.05, false);
                    params_changed |= slider(ui, "lip damping (quality factor)", &mut p.lips.q, 2.0..=25.0, false);
                    params_changed |= slider(ui, "lip mass (kg per square metre)", &mut p.lips.mu, 1.0..=60.0, true);
                    let (mut h_mm, mut w_mm) = (p.lips.h0 * 1000.0, p.lips.width * 1000.0);
                    if slider(ui, "lips open at rest (mm)", &mut h_mm, 0.05..=1.5, false) { p.lips.h0 = h_mm / 1000.0; params_changed = true }
                    if slider(ui, "lip opening width (mm)", &mut w_mm, 4.0..=30.0, false) { p.lips.width = w_mm / 1000.0; params_changed = true }
                    params_changed |= slider(ui, "pressure rises with the note", &mut p.lips.rise, 0.0..=2.0, false);
                    params_changed |= slider(ui, "level balance (low notes up)", &mut p.lips.balance, 0.0..=2.5, false);
                    params_changed |= slider(ui, "tongue lets go at (Pa; 0 = no tongue)", &mut p.lips.tongue, 0.0..=5000.0, false);
                    params_changed |= slider(ui, "tongue burst (0 = none)", &mut p.lips.kick, 0.0..=25.0, false);
                    params_changed |= slider(ui, "brassiness (0 = none, 1 = as the physics gives)", &mut p.lips.brassy, 0.0..=4.0, false);
                }
                if kind.jet() {
                    group(ui, "Jet");
                    params_changed |= slider(ui, "blowing pressure at A4 (Pa)", &mut p.pM, 100.0..=1500.0, true);
                    params_changed |= slider(ui, "jet angle (degrees into the hole)", &mut p.jet.angle, -8.0..=8.0, false);
                    params_changed |= slider(ui, "aim follows the note (0 = one aim)", &mut p.jet.turn, -2.0..=3.0, false);
                    params_changed |= slider(ui, "jet travel (part of the note's period)", &mut p.jet.phase, 0.05..=0.5, false);
                    let (mut h_mm, mut b_mm) = (p.jet.h * 1000.0, p.jet.b * 1000.0);
                    if slider(ui, "lip opening height (mm)", &mut h_mm, 0.3..=2.0, false) { p.jet.h = h_mm / 1000.0; params_changed = true }
                    if slider(ui, "lip opening width (mm)", &mut b_mm, 4.0..=16.0, false) { p.jet.b = b_mm / 1000.0; params_changed = true }
                    let (mut w0, mut w1) = (p.jet.w_min * 1000.0, p.jet.w_max * 1000.0);
                    if slider(ui, "lips to edge, nearest (mm)", &mut w0, 1.5..=8.0, false) { p.jet.w_min = w0 / 1000.0; params_changed = true }
                    if slider(ui, "lips to edge, farthest (mm)", &mut w1, 6.0..=16.0, false) { p.jet.w_max = w1 / 1000.0; params_changed = true }
                    params_changed |= slider(ui, "breath noise in the jet", &mut p.jet.noise, 0.0..=1.0, false);
                    params_changed |= slider(ui, "lips wider for low notes", &mut p.jet.widen, 0.0..=2.0, false);
                    params_changed |= slider(ui, "lips farther for low notes", &mut p.jet.reach, 0.0..=2.0, false);
                    params_changed |= slider(ui, "level balance (low notes up)", &mut p.jet.balance, 0.0..=1.5, false);
                    ui.label(egui::RichText::new("A flute has no reed. The pressure rises with the note, in proportion to its frequency; the player keeps the jet's travel time a fixed part of the note's period.").small().color(egui::Color32::from_gray(140)));
                } else if !kind.brass() {
                group(ui, "Reed (can stop the note!)");
                params_changed |= slider(ui, "reed resonance (Hz)", &mut p.fr, 400.0..=8000.0, true);
                if p.k_reed > 0.0 {
                    let mut k = p.k_reed / 1e6;
                    if slider(ui, "reed stiffness (MPa/m; real about 10)", &mut k, 2.0..=40.0, true) { p.k_reed = k * 1e6; params_changed = true }
                    if p.lay_c > 1.0 { params_changed |= slider(ui, "closing against the lay (1 = abrupt)", &mut p.lay_c, 1.01..=4.0, false) }
                } else {
                    params_changed |= slider(ui, "reed strength (closing pressure, Pa)", &mut p.pM, 800.0..=9000.0, true);
                }
                params_changed |= slider(ui, "breath noise at the reed", &mut p.reed_noise, 0.0..=0.15, false);
                let mut wid_mm = p.wid * 1000.0;
                if slider(ui, "reed slit width (mm)", &mut wid_mm, 4.0..=26.0, false) { p.wid = wid_mm / 1000.0; params_changed = true }
                }
                group(ui, "Bore");
                params_changed |= slider(ui, "wall loss (physical = 1)", &mut p.a_phys, 0.2..=4.0, true);
                params_changed |= slider(ui, "extra flat loss", &mut p.a_lo, 0.005..=1.0, true);
                ui.horizontal(|ui| {
                    if ui.button("Reset to the fitted model").on_hover_text("Player and reed back to the values in the loaded model file.").clicked() { *p = self.params0.clone(); params_changed = true }
                    if ui.button("Save as a new model").on_hover_text("Write these player and reed settings, with the same horn, to a file ending in _edit.json.").clicked() {
                        // the horn stays as in the loaded file; only the player and reed settings are replaced
                        let out = self.model_path.trim_end_matches(".json").trim_end_matches("_edit").to_string() + "_edit.json";
                        let r = std::fs::read_to_string(&self.model_path).map_err(|e| e.to_string())
                            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).map_err(|e| e.to_string()))
                            .and_then(|mut v| { v["params"] = serde_json::to_value(&*p).map_err(|e| e.to_string())?; v["listen_deg"] = serde_json::json!(self.listen); serde_json::to_string_pretty(&v).map_err(|e| e.to_string()) })
                            .and_then(|t| std::fs::write(&out, t).map_err(|e| e.to_string()));
                        self.status = match r { Ok(()) => format!("saved {out}"), Err(e) => format!("save failed: {e}") };
                    }
                });
                }
                ui.separator();
                // A preset, whole: effects, EQ, room and echo, the player and reed (or lips, or jet), how dark the horn is
                // heard, transposition, size and breath sensitivity. Written to the presets folder, read at every start.
                ui.horizontal(|ui| {
                    if ui.add_enabled(self.preset != 0, egui::Button::new("Save preset")).on_hover_text("Write everything as it is now to this preset: effects, EQ, room, player and horn settings, transposition.").clicked() {
                        let n = self.presets[self.preset].name.clone();
                        self.status = self.save_preset(&n);
                    }
                    ui.add(egui::TextEdit::singleline(&mut self.save_name).hint_text("name for a new preset").desired_width(200.0));
                    if ui.add_enabled(!self.save_name.trim().is_empty(), egui::Button::new("Save as")).on_hover_text("Write everything as it is now to a new preset of this instrument, under the name typed.").clicked() {
                        let n = self.save_name.trim().to_string();
                        self.status = self.save_preset(&n);
                        self.save_name.clear();
                    }
                });
                ui.label(&self.status);

            });
        };
        if scope { egui::SidePanel::left("controls").min_width(540.0).show(ctx, controls); } else { egui::CentralPanel::default().show(ctx, controls); }

        if scope { self.keys_panel(ctx) }

        if scope { egui::CentralPanel::default().show(ctx, |ui| {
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
        }); }

        if chain_changed || top_chain_changed { *sh.new_chain.lock().unwrap() = Some(ChainParams { match_bare: true, ..self.chain.clone() }) }
        if params_changed { *sh.new_params.lock().unwrap() = Some(self.params.clone()) }
        if self.restore.is_none() { self.remember() }
    }
}

/// How hard a Force Touch trackpad is pressed, 0..1 from the click to a full press, read from the event the application
/// is handling (macOS reports it in pressure events, which the window toolkit drops). The pad reports two stages, the
/// click and the deep click, each 0..1; they are joined into one travel. None: the event at hand is not a pressure event
/// (the caller keeps its last value), or not a Mac. Ours, to confirm (2026-12-12): the two stages as halves of the travel.
#[cfg(target_os = "macos")]
fn pad_pressure() -> Option<f64> {
    use objc2::{class, msg_send, runtime::AnyObject};
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        if app.is_null() { return None }
        let ev: *mut AnyObject = msg_send![app, currentEvent];
        if ev.is_null() { return None }
        let kind: usize = msg_send![ev, type];
        if kind != 34 { return None }                         // NSEventTypePressure
        let (p, stage): (f32, isize) = (msg_send![ev, pressure], msg_send![ev, stage]);
        Some(if stage <= 0 { 0.0 } else { ((stage - 1) as f64 + p as f64) / 2.0 }.clamp(0.0, 1.0))
    }
}
#[cfg(not(target_os = "macos"))]
fn pad_pressure() -> Option<f64> { None }

impl App {
    /// The keyboard at the bottom: under the waveform when that is shown, else across the window.
    fn keys_panel(&mut self, ctx: &egui::Context) {
        let sh = self.sh.clone();
        egui::TopBottomPanel::bottom("keys").show(ctx, |ui| {
            // A keyboard to try the instrument without a controller. It does what a controller does: sets the fingered key,
            // the breath and the lip. Keys (mouse): press a key; dragging up from where you pressed bites the reed, down relaxes
            // it (the lip sensor), at the breath set by the slider. Computer keys: A W S E D F T G Y H U J K are one octave from C, Z and X shift the octave.
            let (lo, hi) = (48u32, 84u32);
            let wide = ui.available_width();                       // the window's width: a long row above must not push the keys past it
            ui.horizontal_wrapped(|ui| {
                ui.label("Keyboard");
                ui.spacing_mut().slider_width = if wide < 900.0 { 90.0 } else { 140.0 };       // a narrow window: shorter sliders, so that the three stay in one row
                ui.add(egui::Slider::new(&mut self.kb_breath, 10.0..=127.0).text("breath for the keys").fixed_decimals(0)).on_hover_text("How hard the keys blow, by mouse or computer keyboard. A MIDI keyboard's velocity blows softer or harder around this.");
                if wide < 800.0 { ui.end_row() }                     // a narrow window: the other two sliders on a row of their own
                let wheel = sh.kb_wheel.swap(-1, Ordering::Relaxed);
                if wheel >= 0 { self.kb_vib = wheel }
                ui.add(egui::Slider::new(&mut self.kb_vib, 0..=100).text("vibrato")).on_hover_text("The player's vibrato on a held key: it comes in after a moment and widens as the breath runs out. 0 is a straight tone.");
                ui.add(egui::Slider::new(&mut self.kb_lung, 2.0..=20.0).text("one breath (s)").fixed_decimals(0)).on_hover_text("How long a held key lasts before the player runs out of air and the note dies away. Louder notes use the air faster. The lungs fill again when all keys are up.");
                sh.kb_vib.store(self.kb_vib, Ordering::Relaxed);
                sh.kb_lung.store((self.kb_lung * 10.0) as u32, Ordering::Relaxed);
                sh.kb_base.store(self.kb_breath as u32, Ordering::Relaxed);
                if let Some(l) = self.kb_press { ui.label(egui::RichText::new(format!("pressure {:.0} %", l * 100.0)).small().color(ACCENT)); }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(format!("hold a key and drag up to tighten the lip, down to relax; on a trackpad press harder to blow harder   computer keys: A W S E D F T G Y H U J K, Z/X octave ({:+})", self.kb_octave)).small().color(egui::Color32::from_gray(140)));
            });
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(wide, 86.0), egui::Sense::click_and_drag());
            let p = ui.painter_at(rect);
            let whites: Vec<u32> = (lo..=hi).filter(|k| ![1, 3, 6, 8, 10].contains(&(k % 12))).collect();
            let ww = rect.width() / whites.len() as f32;
            let white_rect = |i: usize| egui::Rect::from_min_size(egui::pos2(rect.left() + i as f32 * ww, rect.top()), egui::vec2(ww - 1.0, rect.height()));
            let black_rect = |k: u32| { let i = whites.iter().position(|w| *w == k - 1).unwrap(); egui::Rect::from_min_size(egui::pos2(rect.left() + (i as f32 + 0.68) * ww, rect.top()), egui::vec2(ww * 0.64, rect.height() * 0.6)) };
            let mut want: Option<(u32, f64)> = None;               // key and breath asked for this frame
            let mut lip: i32 = 0;                                  // lip sensor asked for this frame (pitch-bend units)
            if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on()) {
                let black = (lo..=hi).filter(|k| [1, 3, 6, 8, 10].contains(&(k % 12))).find(|k| black_rect(*k).contains(pos));
                let key = black.or_else(|| whites.iter().enumerate().find(|(i, _)| white_rect(*i).contains(pos)).map(|(_, k)| *k));
                if let Some(k) = key {
                    let r = if black.is_some() { black_rect(k) } else { white_rect(whites.iter().position(|w| *w == k).unwrap()) };
                    // a trackpad that feels pressure blows harder the harder it is pressed: the click gives the slider's breath,
                    // a full press full breath (owner, 2026-12-12). A mouse sends no pressure and keeps the slider's breath.
                    if let Some(l) = pad_pressure() { self.kb_press = Some(l) }
                    want = Some((k, self.kb_breath + (127.0 - self.kb_breath) * self.kb_press.unwrap_or(0.0)));
                    ctx.request_repaint();
                    // the lip starts neutral wherever you press; dragging up from there bites the reed, down relaxes it
                    let y0 = resp.interact_pointer_pos().and(ui.input(|inp| inp.pointer.press_origin())).map(|o| o.y).unwrap_or(pos.y);
                    // the first sixth of the travel does nothing: a hand that wobbles on the key must not bite the reed
                    // (owner, 2026-12-07: low tenor notes "thrown into the high register" from the keyboard)
                    let d = ((y0 - pos.y) / (r.height() * 0.6)).clamp(-1.0, 1.0);
                    lip = (d.signum() * ((d.abs() - 0.17).max(0.0) / 0.83) * 8191.0) as i32;
                }
            }
            if want.is_none() { self.kb_press = None }
            if want.is_none() && !ctx.wants_keyboard_input() {
                use egui::Key::*;
                let typing = ctx.wants_keyboard_input();      // a name is being typed: the letters are not notes
                if !typing { ctx.input(|inp| {
                    if inp.key_pressed(Z) { self.kb_octave = (self.kb_octave - 1).max(-2) }
                    if inp.key_pressed(X) { self.kb_octave = (self.kb_octave + 1).min(2) }
                    for (i, k) in [A, W, S, E, D, F, T, G, Y, H, U, J, K].iter().enumerate() {
                        if inp.key_down(*k) { want = Some(((60 + 12 * self.kb_octave + i as i32) as u32, if inp.modifiers.shift { (self.kb_breath * 1.3).min(127.0) } else { self.kb_breath })) }
                    }
                }) }
            }
            match want {
                Some((k, b)) => { sh.kb_play.store(true, Ordering::Relaxed); sh.key.store(k, Ordering::Relaxed); sh.breath.store(b as u32, Ordering::Relaxed); sh.bend.store(lip, Ordering::Relaxed); self.kb_on = true }
                None => if self.kb_on { sh.breath.store(0, Ordering::Relaxed); sh.bend.store(0, Ordering::Relaxed); self.kb_on = false },
            }
            let held = if self.kb_on { Some(sh.key.load(Ordering::Relaxed)) } else { None };
            for (i, k) in whites.iter().enumerate() {
                p.rect_filled(white_rect(i), 2.0, if held == Some(*k) { ACCENT } else { egui::Color32::from_gray(225) });
                if k % 12 == 0 { p.text(white_rect(i).center_bottom() + egui::vec2(0.0, -3.0), egui::Align2::CENTER_BOTTOM, format!("C{}", k / 12 - 1), egui::FontId::proportional(10.0), egui::Color32::from_gray(90)); }
            }
            for k in (lo..=hi).filter(|k| [1, 3, 6, 8, 10].contains(&(k % 12))) {
                p.rect_filled(black_rect(k), 2.0, if held == Some(k) { ACCENT } else { egui::Color32::from_gray(20) });
            }
        });
    }

    /// The volume slider with its "limiting" mark: at the right of the top row (`rtl`), or on a row of its own.
    fn volume_ui(&mut self, ui: &mut egui::Ui, rtl: bool) {
        let sh = self.sh.clone();
        let level = (self.volume / VOLUME_0DB).min(1.0);
        let limiting = self.peak_hold / level > 0.76;       // the output is tanh(drive x sound): above 1 before it, 0.76 after
        let mark = |ui: &mut egui::Ui| {
            ui.add_sized([64.0, 18.0], egui::Label::new(egui::RichText::new(if limiting { "limiting" } else { "" }).small().color(egui::Color32::from_rgb(240, 160, 90))))
                .on_hover_text("The loudest moments are being held back by the output limiter: playing harder adds less loudness. That is part of each voice's sound at 0 dB; above 0 dB it grows.");
        };
        if rtl { ui.add_space(12.0); mark(ui) } else { ui.label("Volume"); }
        // in decibels, so that equal steps of the slider are equal steps of loudness
        let mut db = 20.0 * (self.volume / VOLUME_0DB).log10();
        if ui.add(egui::Slider::new(&mut db, -40.0..=10.0).fixed_decimals(0).suffix(" dB"))
            .on_hover_text("How loud the instrument is. Up to 0 dB it only turns the sound down and changes nothing else. Above 0 dB it is louder at the cost of the loud end, which the limiter squeezes. For more loudness without that, raise the computer's own volume.").changed() {
            self.volume = (VOLUME_0DB * 10f64.powf(db / 20.0)).clamp(0.03, 10.0);
            sh.volume.store(self.volume.to_bits(), Ordering::Relaxed);
            self.remember();
        }
        if rtl { ui.label("Volume"); } else { mark(ui) }
    }

    /// Semitones the horn in use is asked to sound against its family's reference (the voice's `size`): its own pitch
    /// and the resizing asked for.
    fn size(&self) -> i32 {
        self.model.pitch + self.resize
    }

    /// Take instrument `i` with preset `j` (0: the instrument as built, with the effects the app started with).
    fn choose(&mut self, i: usize, j: usize) {
        let sh = self.sh.clone();
        self.preset = j;
        let pr = self.presets[j].clone();
        self.chain = ChainParams { enabled: self.chain.enabled, ..pr.chain };
        // the horn as built: its own plain effects (bank::plain_chain)
        if j == 0 {
            let room = self.presets.iter().find(|p| p.inst == Some(i) && p.name == "Room").map(|p| p.chain.clone());
            self.chain = bank::plain_chain(&self.chain, self.instruments[i].id, self.instruments[i].model.kind, room.as_ref());
        }
        self.transpose = pr.transpose.unwrap_or(self.instruments[i].transpose);
        // a horn whose breath picks the harmonic (the fujara): the keys blow softly, so that a key sounds its own note
        // (breath 5 to 35 does; the keys' usual 90 sounds an overtone more than an octave up, loud: owner, 2026-12-17,
        // "it fucking screams. just press a key"). Back to the usual when another horn is taken.
        let soft = self.instruments[i].model.free_blow.is_some();
        if soft && self.kb_breath > 35.0 { self.kb_breath = 25.0 } else if !soft && self.kb_breath == 25.0 { self.kb_breath = 90.0 }
        // the lip toggle as this instrument was left; one never set: off for the flutes of all kinds (a flute's pitch is
        // not the lip sensor's to bend, and a WX5's rises with a hard breath: owner, 2026-12-17, "make the default off for
        // flutes of all kinds"), on for the rest
        self.lip_on = lip_of(&self.lip, self.instruments[i].id, self.instruments[i].model.kind);
        sh.lip_on.store(self.lip_on, Ordering::Relaxed);
        self.resize = pr.resize;
        self.breath_pct = pr.breath_pct;
        self.vib = pr.vib;
        sh.vib.store(self.vib, Ordering::Relaxed);
        let model = bank::preset_model(&bank::with_setup(&self.instruments[i].model, &pr.setup), &pr.model);
        if i != self.inst || model.params != self.params0 || model.out_lp_hz != self.model.out_lp_hz || model.hole_nl != self.model.hole_nl || model.note_voicing != self.model.note_voicing || model.tune != self.model.tune || model.fine_cents != self.model.fine_cents || model.fine_breaths != self.model.fine_breaths {
            self.inst = i;
            self.model = model;
            self.model_path = self.instruments[i].path.clone();
            self.params0 = self.model.params.clone();
            self.listen = self.model.listen_deg.round() as i32;
            sh.listen.store(self.listen, Ordering::Relaxed);
            self.buzz = self.model.membrane.map_or(0, |m| (m.amount * 1000.0).round() as i32);
            sh.buzz.store(self.buzz, Ordering::Relaxed);
            self.pad_db = pad_db_of(self.model.pad_pop);
            sh.pad_db.store(self.pad_db, Ordering::Relaxed);
            self.preset_params();
            *sh.new_params.lock().unwrap() = None;
            sh.transpose.store(self.transpose, Ordering::Relaxed);
            sh.size.store(self.size(), Ordering::Relaxed);
            match build_stream(&sh, &self.model, &self.params, &self.chain, self.bend_range, self.buffer) {
                Ok(st) => { self._stream = st; if cfg!(target_os = "linux") { openhorn_rt::rtprio::promote("cpal_alsa_out", 20); } self.status = format!("instrument: {}", self.instruments[i].name); println!("instrument at {:.4} {} preset {}", T0.get_or_init(std::time::Instant::now).elapsed().as_secs_f64(), self.instruments[i].name, if j == 0 { "Plain" } else { self.presets[j].name.as_str() }) }
                Err(e) => self.status = format!("instrument not started: {e}"),
            }
        } else {
            self.preset_params();
            *sh.new_params.lock().unwrap() = Some(self.params.clone());
        }
    }

    /// The player and reed of the horn in use, with the chosen preset's own values on top. A preset writes lengths
    /// (reed opening, slit width) and the reed's stiffness and resonance for the alto; they are scaled to this horn.
    /// Write the whole of what is set now as preset `name` of this instrument, into the presets folder, and take it
    /// (in place of the preset of that name, if this instrument has one). The reed's lengths, stiffness and resonance
    /// are written for the alto, as `preset_params` reads them.
    /// Note what is to be there again at the next start: the instrument and preset in use, each instrument's lip toggle,
    /// the volume, the lip bend's range, fine tuning, and whether the bare instrument is heard. Written when it changes.
    fn remember(&mut self) {
        let v = serde_json::json!({ "instrument": self.instruments[self.inst].id, "preset": if self.preset == 0 { "" } else { self.presets[self.preset].name.as_str() },
            "lip": self.lip, "volume": self.volume, "bend_range": self.bend_range, "fine": self.fine, "advanced": self.advanced, "scope": self.scope_on, "bare": !self.chain.enabled,
            "audio_driver": OUT.lock().unwrap().0.clone(), "audio_output": OUT.lock().unwrap().1.clone(), "midi_input": MIDI_WANT.lock().unwrap().clone(), "breath_from": BREATH_IDS[BREATH_FROM.load(Ordering::Relaxed) as usize % 4], "played_by": PLAYED_IDS[PLAYED_BY.load(Ordering::Relaxed) as usize % 3], "engine_rate": RATE_IDS[ENGINE_RATE.load(Ordering::Relaxed) as usize % 3] }).to_string();
        if v == self.remembered { return }
        let _ = std::fs::create_dir_all(format!("{}/..", self.user_dir)).and_then(|_| std::fs::write(format!("{}/../last.json", self.user_dir), &v));
        self.remembered = v;
    }

    fn save_preset(&mut self, name: &str) -> String {
        let r = 2f64.powf(self.model.pitch as f64 / 12.0);
        let mut params = serde_json::to_value(&self.params).unwrap_or_default();
        if let Some(o) = params.as_object_mut() {
            for (k, x) in o.iter_mut() {
                if let Some(f) = x.as_f64() {
                    if k.starts_with("H_") || k == "wid" { *x = serde_json::json!(f * r) } else if k == "fr" || k == "k_reed" { *x = serde_json::json!(f / r) }
                }
            }
        }
        let model = serde_json::json!({ "out_lp_hz": self.model.out_lp_hz, "hole_nl": self.model.hole_nl, "note_voicing": self.model.note_voicing, "tune": self.model.tune, "fine_breaths": self.model.fine_breaths, "fine_cents": self.model.fine_cents });
        let mut v = match serde_json::to_value(&self.chain) { Ok(v) => v, Err(e) => return format!("save failed: {e}") };
        let id = self.instruments[self.inst].id;
        v["name"] = serde_json::json!(name);
        v["instrument"] = serde_json::json!(id);
        v["transpose"] = serde_json::json!(self.transpose);
        v["resize"] = serde_json::json!(self.resize);
        v["breath_gain"] = serde_json::json!(self.breath_pct as f64 / 100.0);
        v["vib"] = serde_json::json!(self.vib);
        v["params"] = params.clone();
        v["model"] = model.clone();
        let file: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
        let path = format!("{}/{}_{}.json", self.user_dir, id, file);
        let w = std::fs::create_dir_all(&self.user_dir).map_err(|e| e.to_string())
            .and_then(|_| serde_json::to_string_pretty(&v).map_err(|e| e.to_string()))
            .and_then(|s| std::fs::write(&path, s).map_err(|e| e.to_string()));
        if let Err(e) = w { return format!("save failed: {path}: {e}") }
        let pr = Preset { name: name.to_string(), chain: self.chain.clone(), transpose: Some(self.transpose), resize: self.resize, breath_pct: self.breath_pct, vib: self.vib, params, model, setup: String::new(), inst: Some(self.inst) };
        match (1..self.presets.len()).find(|&j| self.presets[j].name == name && self.presets[j].inst == Some(self.inst)) {
            Some(j) => { self.presets[j] = pr; self.preset = j }
            None => { self.presets.push(pr); self.preset = self.presets.len() - 1 }
        }
        format!("saved {path}")
    }

    fn preset_params(&mut self) {
        if let Some(p) = bank::preset_params(&self.params0, self.model.pitch, &self.presets[self.preset].params) { self.params = p }
    }
}

/// Open the sound card with the given buffer (frames at 48 kHz) and start playing the model from the shared controls.

/// A tab: plain text, the chosen one bright with a line under it in the accent colour (owner, 2026-12-18: not the
/// toolkit's filled buttons). Returns true when clicked.
fn tab_label(ui: &mut egui::Ui, chosen: bool, text: &str, size: f32) -> bool {
    let font = egui::FontId::proportional(size);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, egui::Color32::WHITE);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + egui::vec2(0.0, 7.0), egui::Sense::click());
    let colour = if chosen { egui::Color32::from_gray(240) } else if resp.hovered() { egui::Color32::from_gray(200) } else { egui::Color32::from_gray(140) };
    ui.painter().galley_with_override_text_color(rect.min, galley, colour);
    if chosen { ui.painter().line_segment([rect.left_bottom() + egui::vec2(0.0, -1.0), rect.right_bottom() + egui::vec2(0.0, -1.0)], egui::Stroke::new(2.0, ACCENT)); }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// About: whose measurements and published work the instruments are built on (README.md has the full references).
const CREDITS: &[&str] = &[
    "Saxophone bores: M. Postma, sax.mpostma.nl, used with credit as his site allows.",
    "Saxophone bell: A. Lefebvre, thesis, McGill University, 2010.",
    "Saxophone resonances: J.-M. Chen, J. Smith and J. Wolfe, and the UNSW saxophone pages (2009).",
    "Reed and embouchure: fitted to the University of Iowa Musical Instrument Samples.",
    "Saxophone regimes and the reed's contact: T. Colinot, C. Vergez, P. Guillemain, J.-B. Doc and P. Sanchez (2020, 2021).",
    "Reed measured while playing: A. Munoz Arancon, B. Gazengel, J.-P. Dalmont and E. Conan (2016).",
    "Reed on the facing: F. Avanzini and M. van Walstijn (2004). Reed values: P. Gaillard, M. Koehl and B. Gazengel (2024).",
    "Tongue and blowing pressures: V. Chatziioannou, S. Schmutzhard, M. Pamies-Vila and A. Hofmann (2018, 2019).",
    "Wall losses: D. H. Keefe (1984).",
    "Clarinet bore: V. Debut, J. Kergomard and F. Laloe (2005). Its tone holes: E. Moers and J. Kergomard (2011).",
    "Flute tube and holes, and the flautist's lip: P. Dickens, thesis, UNSW, 2007.",
    "Recorders: a Poerschmann alto measured by T. Bergstroem (Danish Music Museum); the Vienna alto SAM 135 measured by A. Brown.",
    "Kaval hole places: the makers' tables of M. Slama and D. W. Papuga. Ney: K. van den Doel's table, persianney.com.",
    "Brass lips: S. Adachi and M. Sato (1996).",
    "Trumpet bore: E. Poirson, thesis, Nantes, 2005. Trombone bore: A. Braden, thesis, Edinburgh, 2006.",
    "Horn bore and mouthpiece: a double horn measured by Stefan Wachter (2008).",
    "Tuba resonances and lips: Matteoli and others (2021, 2022).",
    "Horn slurs: Logie, thesis, Edinburgh, 2013. Trombone resonances: Boutin and others (2015).",
    "Strings, their lengths and masses: K. Guettler, \"Some typical properties of bowed strings\" (2012).",
    "Strings, their stiffness and decay: G. Percival, thesis, Glasgow, 2013.",
    "The bow's friction and the string's twisting: J. Woodhouse, Euphonics (euphonics.org); J. H. Smith and J. Woodhouse (2000); M. E. McIntyre, R. T. Schumacher and J. Woodhouse (1983).",
    "Twisting of the double bass string: E. Bavu, J. Smith and J. Wolfe (2005).",
    "The string instruments' bodies: fitted to the University of Iowa Musical Instrument Samples.",
    "None of these authors has reviewed this project; any error in using their work is ours.",
    "The models are not copies of any maker's instrument and are not named after one.",
];

/// The sound output chosen on the Audio tab: (driver, device) by name. An empty name is the system's own choice.
static OUT: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
fn audio_hosts() -> Vec<String> { cpal::available_hosts().iter().map(|h| h.name().to_string()).collect() }
fn audio_host(name: &str) -> cpal::Host { cpal::available_hosts().into_iter().find(|h| h.name() == name).and_then(|id| cpal::host_from_id(id).ok()).unwrap_or_else(cpal::default_host) }
/// The outputs worth offering, as (the driver's name for it, the name shown). Linux's sound layer lists every route to
/// every socket (hw, plughw, dmix, surround51, ...): of those, one entry per socket of each card, under the card's and
/// the socket's own names, and the sound servers.
fn audio_devices(host: &str) -> Vec<(String, String)> {
    let names: Vec<String> = audio_host(host).output_devices().map(|it| it.filter_map(|d| d.name().ok()).collect()).unwrap_or_default();
    if !cfg!(target_os = "linux") { return names.into_iter().map(|n| (n.clone(), n)).collect() }
    // /proc/asound/cards: " 1 [Generic        ]: HDA-Intel - HD-Audio Generic"
    let cards: Vec<(String, String, String)> = std::fs::read_to_string("/proc/asound/cards").unwrap_or_default().lines().filter_map(|l| {
        let (a, b) = l.split_once('[')?; let (id, rest) = b.split_once(']')?;
        Some((a.trim().to_string(), id.trim().to_string(), rest.split_once(" - ").map_or(id.trim(), |x| x.1).trim().to_string()))
    }).collect();
    let mut out = Vec::new();
    for n in names {
        if n == "pipewire" { out.push((n, "PipeWire (sound server)".to_string())) }
        else if n == "pulse" { out.push((n, "PulseAudio (sound server)".to_string())) }
        else if n == "jack" { out.push((n, "JACK (sound server)".to_string())) }
        else if let Some(r) = n.strip_prefix("plughw:CARD=") {
            let (id, dev) = r.split_once(",DEV=").unwrap_or((r, "0"));
            let Some((num, _, long)) = cards.iter().find(|c| c.1 == id) else { continue };
            let pcm = std::fs::read_to_string(format!("/proc/asound/card{num}/pcm{dev}p/info")).ok()
                .and_then(|t| t.lines().find_map(|l| l.strip_prefix("name: ").map(|v| v.trim().to_string()))).unwrap_or_else(|| format!("output {dev}"));
            out.push((n.clone(), format!("{long}: {pcm} (direct)")));
        }
    }
    out
}

fn build_stream(sh: &Arc<Shared>, model: &Model, params: &Params, chain: &ChainParams, bend_range: f64, buffer: u32) -> Result<cpal::Stream, String> {
    let (hn, dn) = OUT.lock().unwrap().clone();
    let host = audio_host(&hn);
    let dev = if dn.is_empty() { host.default_output_device().ok_or("no output device")? } else {
        host.output_devices().map_err(|e| e.to_string())?.find(|d| d.name().ok().as_deref() == Some(dn.as_str())).ok_or(format!("output '{dn}' not found"))?
    };
    // 48 kHz stereo with the asked buffer where the card takes it; otherwise the card's own format (see Voice::rate)
    let want = cpal::StreamConfig { channels: 2, sample_rate: cpal::SampleRate(48000), buffer_size: cpal::BufferSize::Fixed(buffer) };
    let ok = dev.supported_output_configs().map(|mut it| it.any(|c| c.channels() == 2 && c.sample_format() == cpal::SampleFormat::F32 && c.min_sample_rate().0 <= 48000 && c.max_sample_rate().0 >= 48000
        && match c.buffer_size() { cpal::SupportedBufferSize::Range { min, max } => *min <= buffer && buffer <= *max, cpal::SupportedBufferSize::Unknown => false })).unwrap_or(false);
    let cfg = if ok { want } else { let d = dev.default_output_config().map_err(|e| e.to_string())?; cpal::StreamConfig { channels: d.channels(), sample_rate: d.sample_rate(), buffer_size: cpal::BufferSize::Default } };
    let ch = cfg.channels as usize;
    let (mut vb_fast, mut vb_slow, mut vb_on) = (0.0f64, 0.0f64, 0.0f64);
    let mut kp = KeyPlayer::default();
    let coarse = engine_coarse(model);
    println!("engine: {} kHz", if coarse == 1.0 { 96 } else { 48 });
    let mut voice = Voice::new_at(model, 3.0, bend_range, ChainParams { match_bare: true, ..chain.clone() }, coarse);
    voice.set_params(params);
    voice.rate = 48000.0 / cfg.sample_rate.0 as f64;
    let s3 = sh.clone();
    let mut listen = model.listen_deg.round() as i32;
    let mut local = vec![0f32; 0];
    let mut prev_start: Option<std::time::Instant> = None;
    let cfg_rate = cfg.sample_rate.0 as f64;
    println!("audio: {} Hz, {} channels, buffer {:?}", cfg.sample_rate.0, cfg.channels, cfg.buffer_size);
    let stream = dev.build_output_stream(&cfg, move |data: &mut [f32], _| {
        #[cfg(target_arch = "x86_64")]
        #[allow(deprecated)]
        unsafe { std::arch::x86_64::_mm_setcsr(std::arch::x86_64::_mm_getcsr() | 0x8040) }
        let t0 = std::time::Instant::now();
        // the system asked for this buffer later than a buffer lasts after the one before: the thread was held up (a dropout the load figure cannot see)
        let frames_now = data.len() as f64 / ch as f64;
        if let Some(p) = prev_start { if t0.duration_since(p).as_secs_f64() > 2.5 * frames_now / cfg_rate { s3.xruns.fetch_add(1, Ordering::Relaxed); s3.gaps.fetch_add(1, Ordering::Relaxed); } }
        prev_start = Some(t0);
        if let Ok(mut g) = s3.new_chain.try_lock() { if let Some(p) = g.take() { voice.chain.set_params(p) } }
        if let Ok(mut g) = s3.new_params.try_lock() { if let Some(p) = g.take() { voice.set_params(&p) } }
        voice.bend_range = f64::from_bits(s3.bend_range.load(Ordering::Relaxed));
        voice.size = s3.size.load(Ordering::Relaxed);
        voice.fine = s3.fine.load(Ordering::Relaxed);
        let l = s3.listen.load(Ordering::Relaxed);
        if l != listen { listen = l; voice.set_listen(l as f64) }
        voice.set_buzz(s3.buzz.load(Ordering::Relaxed) as f64 / 1000.0);
        voice.set_pad_pop(pad_pop_of(s3.pad_db.load(Ordering::Relaxed)));
        let volume = f64::from_bits(s3.volume.load(Ordering::Relaxed));
        let key = s3.key.load(Ordering::Relaxed);
        let note = if key == 255 { 255 } else { (key as i32 + s3.transpose.load(Ordering::Relaxed)).clamp(0, 127) as u32 };
        s3.note.store(note, Ordering::Relaxed);
        voice.set_note(if note == 255 { None } else { Some(note as u8) });
        let pct = s3.breath_pct.load(Ordering::Relaxed) as f64 / 100.0;
        let raw = s3.breath.load(Ordering::Relaxed) as f64 / 127.0;
        let b = (raw * pct).min(1.0);
        let lip0 = if s3.lip_on.load(Ordering::Relaxed) { s3.bend.load(Ordering::Relaxed) as f64 / 8192.0 } else { 0.0 };
        let keys = s3.kb_play.load(Ordering::Relaxed);
        let (kvib, klung) = (s3.kb_vib.load(Ordering::Relaxed) as f64 / 50.0, s3.kb_lung.load(Ordering::Relaxed) as f64 / 10.0);
        let dt = 1.0 / cfg_rate;
        let reed = voice.has_tongue();
        if !keys { voice.set_tongue(false); kp = KeyPlayer::default() }
        let mut pk = 0.0f64;
        local.clear();
        let vib = s3.vib.load(Ordering::Relaxed) as f64;
        for fr in data.chunks_mut(ch) {
            // Breath vibrato to pitch: the quick part of the breath (about 3 to 8 Hz) bends the pitch, as a jaw does. Held off while a note starts.
            vb_fast += (b - vb_fast) / (0.015 * 48000.0);
            vb_slow += (vb_fast - vb_slow) / (0.16 * 48000.0);
            vb_on = if b < 0.02 { 0.0 } else { vb_on + 1.0 / 48000.0 };
            let gate = ((vb_on - 0.15) / 0.15).clamp(0.0, 1.0);
            voice.extra = if vib == 0.0 { 0.0 } else { (gate * vib / 100.0 * (vb_fast - vb_slow) / vb_slow.max(0.1) / 0.1).clamp(-1.0, 1.0) };
            let (b, lip, g) = if keys { let (kb, cents, g, t) = kp.step(raw, key, dt, kvib, klung, reed); voice.set_tongue(t); ((kb * pct).min(1.0), lip0 + cents / 200.0, g) } else { (b, lip0, 1.0) };
            let (l, r) = voice.sample_stereo(b, lip);
            // Volume: up to 3 (0 dB, where the app starts) it only turns the finished sound down, after the limiter, so the
            // sound itself does not change; above, it pushes the sound harder into the limiter (louder, the loud end squeezed)
            let (drive, level) = if volume >= VOLUME_0DB { (volume, 1.0) } else { (VOLUME_0DB, volume / VOLUME_0DB) };
            let (l, r) = ((l * drive * g).tanh() * level, (r * drive * g).tanh() * level);
            pk = pk.max(l.abs()).max(r.abs());
            fr.fill(0.0);
            if ch == 1 { fr[0] = (0.5 * (l + r)) as f32 } else { fr[0] = l as f32; fr[1] = r as f32 }
            local.push((0.5 * (l + r)) as f32);
        }
        if let Ok(mut g) = s3.scope.try_lock() {
            let (buf, pos) = &mut *g;
            for v in &local { buf[*pos] = *v; *pos = (*pos + 1) % SCOPE }
        }
        let old = f64::from_bits(s3.peak.load(Ordering::Relaxed));
        if pk > old { s3.peak.store(pk.to_bits(), Ordering::Relaxed) }
        s3.resets.store(voice.resets(), Ordering::Relaxed);
        let pct = (t0.elapsed().as_secs_f64() / (data.len() as f64 / ch as f64 / 48000.0) * 100.0) as u32;
        s3.load.fetch_max(pct, Ordering::Relaxed);
        if pct > 100 { s3.xruns.fetch_add(1, Ordering::Relaxed); }
    }, { let s4 = sh.clone(); move |e| { s4.xruns.fetch_add(1, Ordering::Relaxed); eprintln!("audio: {e}") } }, None).map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(stream)
}

/// The MIDI inputs there are now, loop-backs left out.
fn midi_inputs() -> Vec<String> {
    midir::MidiInput::new("openhorn-list").map(|m| m.ports().iter().filter_map(|p| m.port_name(p).ok()).filter(|n| !n.contains("Through")).collect()).unwrap_or_default()
}
/// Listen to the MIDI input whose name contains `want`; with `any`, failing that, to the first input that is not a loop-back.
fn midi_open(sh: &Arc<Shared>, want: &str, any: bool) -> Result<(Option<midir::MidiInputConnection<()>>, String), String> {
    let midi = midir::MidiInput::new("openhorn-gui").map_err(|e| e.to_string())?;
    let ports = midi.ports();
    // the named input; with no name asked for, any input that is not a loop-back ("Through")
    let found = ports.iter().find(|p| !want.is_empty() && midi.port_name(p).map(|n| n.contains(want)).unwrap_or(false))
        .or_else(|| if any { ports.iter().find(|p| midi.port_name(p).map(|n| !n.contains("Through")).unwrap_or(false)) } else { None }).cloned();
    // a wind controller blows; a keyboard's keys are played with a breath of their own (player.rs `Controller`)
    let mut ctl = Controller::new();
    let s2 = sh.clone();
    // no instrument connected: the on-screen keyboard still plays
    Ok(match found {
        None => (None, format!("none (no input containing {want:?}): play the keyboard below")),
        Some(port) => {
            let name = midi.port_name(&port).map_err(|e| e.to_string())?;
            let c = midi.connect(&port, "openhorn-in", move |_, msg, _| {
                // a channel-pressure message has one data byte
                let whole: Option<[u8; 3]> = if msg.len() == 3 && msg[0] >= 0x80 && msg[0] < 0xF0 { Some([msg[0], msg[1], msg[2]]) } else if msg.len() == 2 && msg[0] >> 4 == 13 { Some([msg[0], msg[1], 0]) } else { None };
                if let Some(msg) = whole {
                    // which of the possible breath sources this controller uses (shown where the source is chosen)
                    for (i, f) in BreathFrom::ALL.iter().enumerate() {
                        if f.is_breath(msg[0] >> 4, msg[1]) && (if msg[0] >> 4 == 13 { msg[1] } else { msg[2] }) > 0 { BREATH_SEEN[i].fetch_add(1, Ordering::Relaxed); }
                    }
                    // what the controller sent, with its time, so that a passage that went wrong can be played again offline (replay)
                    let t = T0.get_or_init(std::time::Instant::now).elapsed().as_secs_f64();
                    println!("midi {t:.4} {} {} {}", msg[0], msg[1], msg[2]);
                    let before = (ctl.key, ctl.breath, ctl.keys, ctl.wheel, ctl.bend);
                    ctl.midi(t, PlayedBy::ALL[PLAYED_BY.load(Ordering::Relaxed) as usize % 3], BreathFrom::ALL[BREATH_FROM.load(Ordering::Relaxed) as usize % 4], s2.kb_base.load(Ordering::Relaxed) as f64, msg[0], msg[1], msg[2]);
                    if ctl.bend != before.4 { s2.bend.store((ctl.bend * 8192.0).round() as i32, Ordering::Relaxed) }
                    // the on-screen keyboard writes the same places: they are written here when the controller has moved them,
                    // and at every message of a wind controller, whose breath takes over from any keys
                    if ctl.wind || (ctl.key, ctl.breath, ctl.keys) != (before.0, before.1, before.2) {
                        s2.kb_play.store(ctl.keys, Ordering::Relaxed);
                        s2.breath.store((ctl.breath * 127.0).round() as u32, Ordering::Relaxed);
                        if let Some(k) = ctl.key { s2.key.store(k as u32, Ordering::Relaxed) }
                    }
                    // the modulation wheel moves the keys' vibrato (its slider follows)
                    if ctl.wheel != before.3 { if let Some(w) = ctl.wheel { s2.kb_wheel.store((w * 100.0).round() as i32, Ordering::Relaxed) } }
                }
            }, ()).map_err(|e| e.to_string())?;
            (Some(c), name)
        }
    })
}
/// The MIDI input chosen in the app (part of its name; empty: any), kept for the next run.
/// The volume at which the slider reads 0 dB: what the app has always started with.
const VOLUME_0DB: f64 = 3.0;
static MIDI_WANT: Mutex<String> = Mutex::new(String::new());
/// The engine's rate (owner, 2026-12-19: "either automate the sampling, or have a manual selector that goes to 48 from
/// 96"): 0 automatic, 1 always 96 kHz, 2 48 kHz wherever the horn can run at it.
/// Ours, to confirm (2026-12-19), from each built-in horn played at both rates (every third note at two breaths; the
/// brass and the flute every note at four): automatic takes 48 kHz for the brass only. There the pitch moves 4 to 10
/// cents at most and the octave bands 0.7 to 3.8 dB, for a third of the work; on the saxophones 13 to 18 cents and up
/// to 15 dB in a band, on clarinet, recorders, ney and pan flute 20 to 38 cents (their tuning tables were made at 96).
static ENGINE_RATE: AtomicU32 = AtomicU32::new(0);
const RATE_IDS: [&str; 3] = ["auto", "96", "48"];
const RATE_NAMES: [&str; 3] = ["Automatic", "96 kHz (reference)", "48 kHz (economy)"];
/// How coarse the engine runs for this horn (Engine::new_at): 2 is 48 kHz.
fn engine_coarse(model: &Model) -> f64 {
    let brass = matches!(model.kind, Kind::Trumpet | Kind::Trombone | Kind::Horn | Kind::Tuba);
    let want = match ENGINE_RATE.load(Ordering::Relaxed) { 1 => 1.0, 2 => 2.0, _ => if brass { 2.0 } else { 1.0 } };
    if model.coarse_ok(want) { want } else { 1.0 }
}
/// Where the breath is read from (an index into BreathFrom::ALL), and how many messages with a value above 0 each
/// possible source has sent since the app started.
static BREATH_FROM: AtomicU32 = AtomicU32::new(0);
static BREATH_SEEN: [AtomicU32; 4] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)];
const BREATH_IDS: [&str; 4] = ["cc2", "cc11", "cc7", "pressure"];
const BREATH_NAMES: [&str; 4] = ["Breath controller (CC 2)", "Expression (CC 11)", "Volume (CC 7)", "Aftertouch (channel pressure)"];
/// Who plays the MIDI input (an index into PlayedBy::ALL): found out from what it sends, or told.
static PLAYED_BY: AtomicU32 = AtomicU32::new(0);
const PLAYED_IDS: [&str; 3] = ["auto", "keys", "wind"];
const PLAYED_NAMES: [&str; 3] = ["Found out from what it sends", "A keyboard", "A wind controller"];
const PLAYED_HELP: [&str; 3] = [
    "Breath on controller 2 is a wind controller's. On the other sources, breath that comes together with a note is a wind controller's, and a note with no breath is a key.",
    "Every note is a key struck, played with a breath of its own. Breath that arrives, and pressing into the keys, swell the note; the pedal holds the breath; the modulation wheel sets the vibrato.",
    "The keys only finger: nothing sounds until it is blown. Also for a breath controller beside a keyboard."];
/// The choice of who plays, one line each. -> changed
fn played_choice(ui: &mut egui::Ui) -> bool {
    let was = PLAYED_BY.load(Ordering::Relaxed); let mut now = was;
    for (i, name) in PLAYED_NAMES.iter().enumerate() { ui.radio_value(&mut now, i as u32, *name).on_hover_text(PLAYED_HELP[i]); }
    PLAYED_BY.store(now, Ordering::Relaxed); now != was
}
/// The choice of the breath's source, one line each; a source the controller is sending now is marked. -> changed
fn breath_choice(ui: &mut egui::Ui) -> bool {
    let was = BREATH_FROM.load(Ordering::Relaxed); let mut now = was;
    for (i, name) in BREATH_NAMES.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.radio_value(&mut now, i as u32, *name);
            if BREATH_SEEN[i].load(Ordering::Relaxed) > 8 { ui.label(egui::RichText::new("your controller is sending this").small().color(ACCENT)); }
        });
    }
    BREATH_FROM.store(now, Ordering::Relaxed); now != was
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let model_path = args.iter().find(|a| a.ends_with(".json") && !a.contains("chain")).cloned().unwrap_or_else(|| "alto_v29.json".into());
    let chain_path = arg(&args, "--chain").unwrap_or_else(|| "chain.json".into());
    let buffer: u32 = arg(&args, "--buffer").map(|v| v.parse().unwrap()).unwrap_or(256);
    let want = arg(&args, "--midi").unwrap_or_else(|| "USB MIDI".into());
    let any_midi = arg(&args, "--midi").is_none();
    let given = args.iter().any(|a| a.ends_with(".json") && !a.contains("chain"));
    let chain0 = if std::path::Path::new(&chain_path).exists() { chain::load(&chain_path)? } else { serde_json::from_str(bank::CHAIN)? };
    // The instruments. A horn file named on the command line is the only one; otherwise the built-in ones (the alto
    // from the file beside the program, if there is one), starting on the alto.
    let built_in = |name: &'static str, id: &'static str, text: &str, transpose: i32| -> Result<Instrument, String> { Ok(Instrument { name, id, model: Model::parse(text, "built-in horn")?, transpose, path: "built-in horn".to_string() }) };
    let (instruments, start): (Vec<Instrument>, usize) = if given {
        let m = Model::load(&model_path)?;
        let (name, id, transpose) = match (m.kind, m.pitch) {
            (Kind::Clarinet, _) => ("Clarinet", "clarinet", 10 + m.pitch),
            (Kind::Oboe, _) => ("Oboe", "oboe", 12 + m.pitch),
            (Kind::Duduk, _) => ("Duduk", "duduk", 9 + m.pitch),
            (Kind::Flute, _) => ("Flute", "flute", 12 + m.pitch),
            (Kind::Kaval, _) => ("Kaval", "kaval", 12 + m.pitch),
            (Kind::Ney, _) => ("Persian ney", "ney", 12 + m.pitch),
            (Kind::Quena, _) => ("Quena", "quena", 12 + m.pitch),
            (Kind::Siku, _) => ("Pan flute", "siku", 12 + m.pitch),
            (Kind::Kalyuka, _) => ("Kalyuka set", "kalyuka", 12 + m.pitch),
            (Kind::Recorder, _) => ("Baroque recorder", "recorder", 12 + m.pitch),
            (Kind::Ganassi, _) => ("Renaissance recorder", "ganassi", 12 + m.pitch),
            (Kind::Fistula, _) => ("Flûtiau bourru", "fistula", 12 + m.pitch),
            (Kind::Chindinkalu, _) => ("Chindinkalu flute", "chindinkalu", 12 + m.pitch),
            (Kind::Fujara, _) => ("Fujara", "fujara", 12 + m.pitch),
            (Kind::Trumpet, _) => ("Trumpet", "trumpet", 12 + m.pitch),
            (Kind::Trombone, _) => ("Trombone", "trombone", m.pitch),
            (Kind::Horn, _) => ("French horn", "horn", m.pitch),
            (Kind::Tuba, _) => ("Tuba", "tuba", -12 + m.pitch),
            (Kind::Saxophone, 7) => ("Soprano saxophone", "soprano", 10),
            (Kind::Saxophone, -5) => ("Tenor saxophone", "tenor", -2),
            (Kind::Saxophone, -12) => ("Baritone saxophone", "baritone", -9),
            (Kind::Saxophone, p) => ("Alto saxophone", "alto", 3 + p),
        };
        (vec![Instrument { name, id, model: m, transpose, path: model_path.clone() }], 0)
    } else {
        let mut v = Vec::new();
        for (name, id, text, transpose) in bank::HORNS { v.push(built_in(name, id, text, transpose)?) }
        if std::path::Path::new(&model_path).exists() { v[bank::START].model = Model::load(&model_path)?; v[bank::START].path = model_path.clone() }
        (v, bank::START)
    };
    let (model, model_path) = (instruments[start].model.clone(), instruments[start].path.clone());
    // Presets: the built-in ones (rt/presets/), then every .json in --presets DIR. A preset is a chain file that may
    // also carry "name", "transpose", and the instrument it is for: "instrument" (alto, tenor, soprano, baritone,
    // clarinet, duduk) or, in older files, "size" (the saxophone's pitch against the alto).
    let mut presets = vec![Preset { name: "As started".to_string(), chain: chain0.clone(), transpose: None, resize: 0, breath_pct: 100, vib: 0, params: serde_json::Value::Null, model: serde_json::Value::Null, setup: String::new(), inst: None }];
    let mut add = |t: &str, fallback: &str| -> Result<(), Box<dyn std::error::Error>> {
        let (c, v): (ChainParams, serde_json::Value) = (serde_json::from_str(t)?, serde_json::from_str(t)?);
        let inst = match v["instrument"].as_str() {
            Some(id) => instruments.iter().position(|i| i.id == id),
            None => { let size = v["size"].as_i64().unwrap_or(0) as i32; instruments.iter().position(|i| i.model.kind == Kind::Saxophone && i.model.pitch == size) }
        };
        // a preset for an instrument that is not on offer is left out
        if inst.is_some() { presets.push(Preset { name: v["name"].as_str().unwrap_or(fallback).to_string(), chain: c, transpose: v["transpose"].as_i64().map(|t| t as i32), resize: v["resize"].as_i64().unwrap_or(0).clamp(-12, 12) as i32, vib: v["vib"].as_i64().unwrap_or(0).clamp(-15, 15) as i32, breath_pct: (v["breath_gain"].as_f64().unwrap_or(1.0) * 100.0).round().clamp(50.0, 250.0) as i32, params: v["params"].clone(), model: v["model"].clone(), setup: v["setup"].as_str().unwrap_or("").to_string(), inst }) }
        Ok(())
    };
    for t in bank::PRESETS { add(t, "preset")? }
    if let Some(dir) = arg(&args, "--presets") {
        let mut files: Vec<_> = std::fs::read_dir(&dir).map_err(|e| format!("{dir}: {e}"))?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "json")).collect();
        files.sort();
        for f in files { add(&std::fs::read_to_string(&f)?, &f.file_stem().unwrap().to_string_lossy())? }
    }
    // presets saved from the app (Save preset, Save as), read last: one with the name of an earlier preset of the same
    // instrument takes its place
    let user_dir = format!("{}/.openhorn/presets", std::env::var("HOME").unwrap_or_else(|_| ".".into()));
    if let Ok(rd) = std::fs::read_dir(&user_dir) {
        let mut files: Vec<_> = rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map_or(false, |x| x == "json")).collect();
        files.sort();
        for f in files { if let Ok(t) = std::fs::read_to_string(&f) { let _ = add(&t, &f.file_stem().unwrap().to_string_lossy()); } }
    }
    let mut i = 1;
    while i < presets.len() {
        match (1..i).find(|&j| presets[j].name == presets[i].name && presets[j].inst == presets[i].inst) {
            Some(j) => { let p = presets.remove(i); presets[j] = p }
            None => i += 1,
        }
    }
    // what the last use left (last.json): the settings, and the instrument and preset (those not when a horn file was
    // named on the command line)
    let last = std::fs::read_to_string(format!("{user_dir}/../last.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or_default();
    let volume = last["volume"].as_f64().filter(|v| (0.03..=10.0).contains(v)).unwrap_or(VOLUME_0DB);
    let bend_range = last["bend_range"].as_f64().filter(|v| (0.0..=12.0).contains(v)).unwrap_or(2.0);
    let fine0 = last["fine"].as_bool().unwrap_or(false);
    let advanced0 = last["advanced"].as_bool().unwrap_or(false);
    let scope0 = last["scope"].as_bool().unwrap_or(true);
    let lip: std::collections::BTreeMap<String, bool> = serde_json::from_value(last["lip"].clone()).unwrap_or_default();
    let lip0 = lip_of(&lip, instruments[start].id, instruments[start].model.kind);
    let chain0 = ChainParams { enabled: chain0.enabled && last["bare"].as_bool() != Some(true), ..chain0 };
    let restore: Option<(usize, usize)> = if instruments.len() < 2 { None } else {
        Some(&last).and_then(|v| {
            let i = instruments.iter().position(|x| Some(x.id) == v["instrument"].as_str())?;
            let name = v["preset"].as_str().unwrap_or("");
            let j = if name.is_empty() { 0 } else { (1..presets.len()).find(|&j| presets[j].name == name && presets[j].inst == Some(i))? };
            Some((i, j))
        })
    };
    let hold: u32 = arg(&args, "--hold-key").map(|v| v.parse().unwrap()).unwrap_or(255);
    let transpose0 = instruments[start].transpose;
    let sh = Arc::new(Shared {
        breath: AtomicU32::new(0), bend: AtomicI32::new(0), note: AtomicU32::new(255), key: AtomicU32::new(hold), transpose: AtomicI32::new(transpose0), breath_pct: AtomicI32::new(100), vib: AtomicI32::new(0), size: AtomicI32::new(model.pitch), listen: AtomicI32::new(model.listen_deg.round() as i32), buzz: AtomicI32::new(model.membrane.map_or(0, |m| (m.amount * 1000.0).round() as i32)), pad_db: AtomicI32::new(pad_db_of(model.pad_pop)), fine: std::sync::atomic::AtomicBool::new(fine0), lip_on: std::sync::atomic::AtomicBool::new(lip0), kb_play: std::sync::atomic::AtomicBool::new(false), kb_vib: AtomicI32::new(50), kb_wheel: AtomicI32::new(-1), kb_lung: AtomicU32::new(70), kb_base: AtomicU32::new(90),
        volume: AtomicU64::new(volume.to_bits()), bend_range: AtomicU64::new(bend_range.to_bits()), peak: AtomicU64::new(0),
        xruns: AtomicU32::new(0), resets: AtomicU32::new(0), load: AtomicU32::new(0), gaps: AtomicU32::new(0),
        new_chain: Mutex::new(None), new_params: Mutex::new(None), scope: Mutex::new((vec![0.0; SCOPE], 0)),
    });

    // the input named on the command line; else the one chosen last time; else any
    *MIDI_WANT.lock().unwrap() = last["midi_input"].as_str().unwrap_or("").to_string();
    ENGINE_RATE.store(last["engine_rate"].as_str().and_then(|r| RATE_IDS.iter().position(|i| *i == r)).unwrap_or(0) as u32, Ordering::Relaxed);
    // the breath's source chosen before; never chosen: the app asks once
    let breath_known = last["breath_from"].as_str().and_then(|b| BREATH_IDS.iter().position(|i| *i == b));
    BREATH_FROM.store(breath_known.unwrap_or(0) as u32, Ordering::Relaxed);
    PLAYED_BY.store(last["played_by"].as_str().and_then(|b| PLAYED_IDS.iter().position(|i| *i == b)).unwrap_or(0) as u32, Ordering::Relaxed);
    let (conn, midi_name) = if any_midi { let w = MIDI_WANT.lock().unwrap().clone(); midi_open(&sh, &w, true)? } else { midi_open(&sh, &want, false)? };

    // the output chosen last time; if it is gone (unplugged), the system's own
    *OUT.lock().unwrap() = (last["audio_driver"].as_str().unwrap_or("").to_string(), last["audio_output"].as_str().unwrap_or("").to_string());
    let stream = match build_stream(&sh, &model, &model.params, &chain0, bend_range, buffer) {
        Ok(s) => s,
        Err(e) => { eprintln!("audio: {e}; using the system's default output"); *OUT.lock().unwrap() = (String::new(), String::new()); build_stream(&sh, &model, &model.params, &chain0, bend_range, buffer)? }
    };
    let rt_status = if cfg!(target_os = "linux") { openhorn_rt::rtprio::promote("cpal_alsa_out", 20) } else { String::new() };

    let app = App {
        sh, presets, preset: 0, instruments, inst: start, chain: chain0, chain_path, params0: model.params.clone(), params: model.params.clone(), volume, bend_range, lip_on: lip0, lip, advanced: advanced0, scope_on: scope0, dialog: 0, remembered: String::new(), transpose: transpose0, breath_pct: 100, vib: 0, resize: 0, listen: model.listen_deg.round() as i32, buzz: model.membrane.map_or(0, |m| (m.amount * 1000.0).round() as i32), pad_db: pad_db_of(model.pad_pop), fine: fine0,
        out_devs: None,
        midi_ports: None, ask_breath: breath_known.is_none(), asked_pick: false,
        status: format!("{model_path}; MIDI in: {midi_name}; audio buffer {buffer} frames; {rt_status}"), kb_press: None, tab: Panel::Player, model_path, midi_name: midi_name.clone(), model: model.clone(), peak_hold: 0.0, tuner_at: std::time::Instant::now(), tuner_hz: 0.0, tuner_log: std::time::Instant::now(), _stream: stream, _midi: conn, kb_breath: 90.0, kb_octave: 0, kb_on: false, kb_vib: 50, kb_lung: 7.0, user_dir: user_dir.clone(), save_name: String::new(), restore, buffer,
        fft: rustfft::FftPlanner::new().plan_fft_forward(SCOPE),
        check: None,
        retune: None,
    };
    let opts = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([1250.0, 860.0]).with_title("OpenHorn").with_app_id("openhorn")
        .with_icon(egui::IconData { rgba: include_bytes!("../../assets/openhorn_256.rgba").to_vec(), width: 256, height: 256 }), ..Default::default() };
    eframe::run_native("OpenHorn", opts, Box::new(|cc| { style(&cc.egui_ctx); Ok(Box::new(app)) })).map_err(|e| e.to_string())?;
    Ok(())
}
