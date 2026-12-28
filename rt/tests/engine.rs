//! Unit tests of the engine, the player and the model files (no oracle needed).
use openhorn_rt::control::{holes, horn_valid, place, top_note, vent, vent_of, Kind, Place};
const SAX: Kind = Kind::Saxophone;
use openhorn_rt::engine::*;

fn model(name: &str) -> Model {
    Model::load(&format!("{}/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// Blow one note at a constant breath for `secs`; returns the engine's output.
fn blow(m: &Model, note: u8, breath: f64, secs: f64) -> Vec<f64> {
    let mut e = Engine::new(m, 0.0);
    e.set_fingering(holes(m.kind, note) as usize, if vent(m.kind, note) { Some(note) } else { None }, true);
    let d = Player::drive_for(&m.params, breath, 0.0, vent(m.kind, note));
    (0..(secs / DT) as usize).map(|_| e.step(d)).collect()
}

/// As `blow`, with the horn file's embouchure for that note (Model::note_voicing), as the player plays it.
fn blow_voiced(m: &Model, note: u8, breath: f64, secs: f64) -> Vec<f64> {
    let mut e = Engine::new(m, 0.0);
    e.set_fingering(holes(m.kind, note) as usize, if vent(m.kind, note) { Some(note) } else { None }, true);
    let mut d = Player::drive_for(&m.params, breath, 0.0, vent(m.kind, note));
    if let Some(v) = m.note_voicing.iter().find(|v| v.note == note) {
        d.pm *= v.g;
        d.h *= v.h;
        d.qr *= v.qr;
        // and the lip's place on the reed, as Player::drive applies it (the closing pressure follows it)
        if v.lip != 1.0 {
            d.lip_pos = (d.lip_pos * v.lip).clamp(0.4, 1.6);
            d.pm /= v.lip * v.lip;
        }
    }
    (0..(secs / DT) as usize).map(|_| e.step(d)).collect()
}

fn rms(x: &[f64]) -> f64 {
    (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt()
}

/// Strongest period by autocorrelation near the expected one -> frequency in Hz.
fn pitch(x: &[f64], expect: f64) -> f64 {
    let fs = 1.0 / DT;
    let (lo, hi) = ((fs / (expect * 1.3)) as usize, (fs / (expect * 0.77)) as usize);
    let n = x.len() - hi - 1;
    let best = (lo..=hi).max_by(|a, b| {
        let c = |l: usize| (0..n).map(|i| x[i] * x[i + l]).sum::<f64>();
        c(*a).partial_cmp(&c(*b)).unwrap()
    });
    fs / best.unwrap() as f64
}

#[test]
fn every_shipped_model_loads_and_is_valid() {
    let dir = std::fs::read_dir(env!("CARGO_MANIFEST_DIR")).unwrap();
    let mut n = 0;
    for f in dir.flatten() {
        let name = f.file_name().into_string().unwrap();
        if name.starts_with("alto_") && name.ends_with(".json") {
            let m = model(&name);
            assert!(m.valid(), "{name}");
            assert!((15..=20).contains(&m.holes.len()), "{name}");
            n += 1;
        }
    }
    assert!(n >= 3, "expected the alto models next to Cargo.toml");
}

#[test]
fn horn_rule_examples() {
    let h: Vec<usize> = (1..=15).rev().collect();
    assert!(horn_valid(SAX, 20, 0, 0, &h, &[]));
    assert!(horn_valid(SAX, 20, 21, 20, &h, &[7, 7]));
    assert!(!horn_valid(SAX, 20, 20, 20, &h, &[]), "radius table one short");
    assert!(!horn_valid(SAX, 15, 0, 0, &h, &[]), "a hole at the bell end");
    assert!(!horn_valid(SAX, 20, 0, 0, &h[1..], &[]), "14 holes");
    assert!(!horn_valid(SAX, 20, 0, 0, &h, &[0]), "a vent at the mouthpiece end");
    let mut up = h.clone();
    up.reverse();
    assert!(!horn_valid(SAX, 20, 0, 0, &up, &[]), "holes listed from the mouthpiece");
}

#[test]
fn a_broken_file_is_refused() {
    let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(format!("{}/alto_v14.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    v["holes"].as_array_mut().unwrap().pop();
    let p = std::env::temp_dir().join("openhorn_broken_horn.json");
    std::fs::write(&p, v.to_string()).unwrap();
    assert!(Model::load(p.to_str().unwrap()).is_err());
}

#[test]
fn no_breath_no_sound() {
    let m = model("alto_v14.json");
    let x = blow(&m, 55, 0.0, 0.2);
    assert!(rms(&x) == 0.0, "silent horn must stay exactly silent, rms {}", rms(&x));
}

#[test]
fn first_register_plays_in_tune_and_stays_finite() {
    let m = model("alto_v14.json");
    for note in [49u8, 55, 58, 61, 64] {
        let x = blow(&m, note, 0.6, 0.5);
        assert!(x.iter().all(|v| v.is_finite()), "note {note}");
        let tail = &x[x.len() / 2..];
        assert!(rms(tail) > 1e-3 * rms(&blow(&m, 55, 0.6, 0.5)), "note {note} is silent");
        let f = pitch(tail, 440.0 * 2f64.powf((note as f64 - 69.0) / 12.0));
        let cents = 1200.0 * (f / (440.0 * 2f64.powf((note as f64 - 69.0) / 12.0))).log2();
        assert!(cents.abs() < 60.0, "note {note}: {cents:.0} cents (before the tuning table)");
    }
}

#[test]
fn full_breath_does_not_blow_up() {
    for name in ["alto_v5.json", "alto_v9.json", "alto_v14.json"] {
        let m = model(name);
        for note in [49u8, 57, 64, 70] {
            let x = blow(&m, note, 1.0, 0.4);
            let peak = x.iter().fold(0.0f64, |a, v| a.max(v.abs()));
            assert!(peak.is_finite() && peak < 1e6, "{name} note {note}: peak {peak}");
        }
    }
}

#[test]
fn louder_breath_is_louder() {
    let m = model("alto_v14.json");
    for note in [52u8, 60] {
        let (a, b, c) = (rms(&blow(&m, note, 0.2, 0.5)[24000..]), rms(&blow(&m, note, 0.6, 0.5)[24000..]), rms(&blow(&m, note, 1.0, 0.5)[24000..]));
        assert!(a < b && b < c, "note {note}: {a} {b} {c}");
    }
}

#[test]
fn same_input_same_output() {
    let m = model("alto_v14.json");
    assert_eq!(blow(&m, 57, 0.8, 0.1), blow(&m, 57, 0.8, 0.1));
}

#[test]
fn a_cone_written_as_a_table_is_the_same_horn() {
    let m = model("alto_v14.json");
    let Bore::Cone([r0, tan, th]) = m.bore else { panic!("v14 is a cone") };
    let n = m.n_cells;
    let mut t = m.clone();
    t.bore = Bore::Profile {
        rp: (0..=n).map(|i| r0 + tan * i as f64 * DX).collect(),
        rh: (0..n).map(|i| r0 + tan * (i as f64 + 0.5) * DX).collect(),
        x0: r0 / tan,
        vmp: std::f64::consts::PI * r0 * r0 * (r0 / tan) / 3.0,
        t_hole: th,
        t_closed: None,
    };
    assert!(t.valid());
    assert_eq!(blow(&m, 55, 0.6, 0.1), blow(&t, 55, 0.6, 0.1));
}

#[test]
fn breath_maps_to_the_three_fitted_embouchures() {
    let p = model("alto_v14.json").params;
    let close = |h: f64| p.k_reed * h;
    for (b, g, h, qr) in [(0.2, p.g_pp, p.H_pp, p.qr_pp), (0.6, p.g_mf, p.H_mf, p.qr_mf), (1.0, p.g_ff, p.H_ff, p.qr_ff)] {
        let d = Player::drive_for(&p, b, 0.0, false);
        assert!((d.h - h).abs() < 1e-12 && (d.qr - qr).abs() < 1e-12 && (d.pm - g * close(h)).abs() < 1e-6, "breath {b}");
    }
    assert_eq!(Player::drive_for(&p, 0.0, 0.0, false).pm, 0.0);
    // biting closes the reed, relaxing opens it
    assert!(Player::drive_for(&p, 0.6, 1.0, false).h < Player::drive_for(&p, 0.6, 0.0, false).h);
    assert!(Player::drive_for(&p, 0.6, -1.0, false).h > Player::drive_for(&p, 0.6, 0.0, false).h);
}

#[test]
fn notes_outside_the_horn_are_placed_on_it() {
    for n in 0u8..128 {
        // without palm keys the horn tops at 76 (the second register as far as the first one's fingerings go);
        // with five palm-key holes at 81
        for (n_holes, top) in [(15usize, 76u8), (20, 81)] {
            let p = place(SAX, n, top_note(SAX, n_holes));
            assert!((49..=top).contains(&p.on_horn), "note {n}");
            assert!((holes(SAX, p.on_horn) as usize) <= n_holes);
        }
        assert_eq!(place(SAX, 76, 76), Place { on_horn: 76, oct: 0, down: 0, up: 0 });
        assert_eq!(place(SAX, 77, 76), Place { on_horn: 65, oct: 1, down: 0, up: 0 });
        assert_eq!(vent_of(SAX, &[65, 71], 70), Some(0));
        assert_eq!(vent_of(SAX, &[65, 71], 76), Some(1));
        assert_eq!(vent_of(SAX, &[65, 71], 64), None);
    }
}

#[test]
fn twenty_degrees_is_the_old_air_exactly() {
    assert_eq!(air(20.0), (C, RHO));
    let (c27, rho27) = air(27.0);
    assert!((c27 - 347.07).abs() < 0.02 && (rho27 - 1.172).abs() < 0.001);
}

#[test]
fn warmer_air_plays_sharper_by_the_speed_of_sound() {
    let m = model("alto_v14.json");
    let mut w = m.clone();
    w.air_c = 27.0;
    assert!(w.valid());
    let f0 = 440.0 * 2f64.powf((55.0 - 69.0) / 12.0);
    let (a, b) = (blow(&m, 55, 0.6, 0.6), blow(&w, 55, 0.6, 0.6));
    let cents = 1200.0 * (pitch(&b[b.len() / 2..], f0) / pitch(&a[a.len() / 2..], f0)).log2();
    assert!((cents - 20.5).abs() < 8.0, "27 against 20 degrees: {cents:.1} cents, expected about 20.5");
    let mut hot = m.clone();
    hot.air_c = 45.1;
    assert!(!hot.valid());
    hot.air_c = -0.1;
    assert!(!hot.valid());
}

#[test]
fn a_shorter_bell_end_correction_plays_the_bell_note_sharper() {
    let m = model("alto_v14.json");
    assert_eq!(m.end_corr, 0.61);
    let mut w = m.clone();
    w.end_corr = 0.2;
    assert!(w.valid());
    let f0 = 440.0 * 2f64.powf((49.0 - 69.0) / 12.0);
    let (a, b) = (blow(&m, 49, 0.6, 0.8), blow(&w, 49, 0.6, 0.8));
    let cents = 1200.0 * (pitch(&b[b.len() / 2..], f0) / pitch(&a[a.len() / 2..], f0)).log2();
    assert!(cents > 5.0 && cents < 40.0, "end correction 0.2 against 0.61 on the bell note: {cents:.1} cents");
    w.end_corr = 0.04;
    assert!(!w.valid());
    w.end_corr = 1.01;
    assert!(!w.valid());
}

#[test]
fn square_on_listening_is_the_old_sound_exactly_and_other_directions_are_a_delayed_sum() {
    let m = model("alto_v16.json");
    let mut sq = m.clone();
    sq.listen_deg = 90.0;
    assert_eq!(blow(&m, 59, 0.6, 0.2), blow(&sq, 59, 0.6, 0.2));
    // from beyond the bell the same flows arrive spread over the tube's length: same pitch, different waveform,
    // and nothing is heard before the sound has travelled
    let mut front = m.clone();
    front.listen_deg = 30.0;
    assert!(front.valid());
    let (a, b) = (blow(&m, 59, 0.6, 0.5), blow(&front, 59, 0.6, 0.5));
    assert!(b.iter().all(|v| v.is_finite()));
    assert!(a != b);
    let (pa, pb) = (pitch(&a[24000..], 246.9), pitch(&b[24000..], 246.9));
    assert!((pa - pb).abs() < 1.0, "{pa} {pb}");
    front.listen_deg = 181.0;
    assert!(!front.valid());
}

#[test]
fn turning_the_listener_while_running_gives_the_horn_built_for_that_direction() {
    let mut sq = model("alto_v16.json");
    sq.listen_deg = 90.0;
    let mut front = sq.clone();
    front.listen_deg = 20.0;
    let mut e = Engine::new(&sq, 0.0);
    e.set_listen(20.0);
    e.set_fingering(holes(SAX, 59) as usize, None, true);
    let d = Player::drive_for(&sq.params, 0.6, 0.0, false);
    let a: Vec<f64> = (0..9600).map(|_| e.step(d)).collect();
    assert_eq!(a, blow(&front, 59, 0.6, 0.1));
    // and back to square-on
    let mut e = Engine::new(&front, 0.0);
    e.set_listen(90.0);
    e.set_fingering(holes(SAX, 59) as usize, None, true);
    let b: Vec<f64> = (0..9600).map(|_| e.step(d)).collect();
    assert_eq!(b, blow(&sq, 59, 0.6, 0.1));
}

#[test]
fn bare_instrument_can_be_played_as_loud_as_the_effects_and_is_exact_when_not_asked_to() {
    use openhorn_rt::chain::{Chain, ChainParams};
    let x: Vec<f64> = blow(&model("alto_v17.json"), 59, 0.7, 4.0).iter().step_by(2).map(|v| v / 60.0).collect();
    let loud = |p: ChainParams| { let mut c = Chain::new(p); let y: Vec<f64> = x.iter().map(|v| { let (l, r) = c.process_stereo(*v, 0.7); 0.5 * (l + r) }).collect(); rms(&y[y.len() / 2..]) };
    let fx = loud(ChainParams::default());
    let bare = loud(ChainParams { enabled: false, ..ChainParams::default() });
    let matched = loud(ChainParams { enabled: false, match_bare: true, ..ChainParams::default() });
    assert!((bare / rms(&x[x.len() / 2..]) - ChainParams::default().gain).abs() < 1e-12);
    assert!((20.0 * (fx / bare).log10()).abs() > 3.0, "the test needs a chain that changes the level: {fx} {bare}");
    assert!((20.0 * (matched / fx).log10()).abs() < 2.0, "{matched} {fx}");
    assert_eq!(loud(ChainParams { match_bare: true, ..ChainParams::default() }), fx);
}

#[test]
fn soprano_and_tenor_horns_sound_their_own_pitch_with_the_altos_fingerings() {
    // spec/HornFile.agda: a horn file says how far from the alto it sounds; the fingerings are the alto's
    for (file, semis) in [("soprano_v2.json", 7), ("soprano_v1.json", 7), ("tenor_v1.json", -5)] {
        let m = model(file);
        assert!(m.valid() && m.pitch == semis);
        for note in [52u8, 57, 61] {
            let want = 440.0 * 2f64.powf((note as f64 + semis as f64 - 69.0) / 12.0);
            let x = blow(&m, note, 0.6, 0.5);
            let got = pitch(&x[24000..], want);
            assert!((1200.0 * (got / want).log2()).abs() < 70.0, "{file} fingering {note}: {got} Hz, wanted {want}");
        }
    }
    let mut far = model("tenor_v1.json");
    far.pitch = 25;
    assert!(!far.valid());
}

#[test]
fn two_register_vents_serve_the_whole_second_register() {
    // A real saxophone has a body vent and a neck vent, each a small hole serving several notes. The horn files still
    // name a vent for every vented note; in the current horns those are two holes.
    for (file, semis) in [("alto_v24.json", 0), ("alto_v25.json", 0), ("alto_v26.json", 0), ("alto_v27.json", 0), ("alto_v28.json", 0), ("alto_v29.json", 0), ("baritone_v3.json", -12), ("baritone_v4.json", -12), ("baritone_v5.json", -12), ("soprano_v9.json", 7), ("soprano_v10.json", 7), ("alto_v23.json", 0), ("soprano_v6.json", 7), ("soprano_v7.json", 7), ("soprano_v8.json", 7), ("tenor_v7.json", -5), ("tenor_v13.json", -5), ("tenor_v14.json", -5), ("tenor_v8.json", -5), ("tenor_v9.json", -5), ("tenor_v10.json", -5), ("tenor_v11.json", -5), ("tenor_v5.json", -5), ("baritone_v2.json", -12), ("soprano_v5.json", 7), ("tenor_v4.json", -5), ("alto_v22.json", 0), ("baritone_v1.json", -12), ("alto_v18.json", 0), ("soprano_v3.json", 7), ("tenor_v2.json", -5)] {
        let m = model(file);
        let mut places: Vec<(usize, u64)> = m.vents.iter().map(|v| (v.node, (v.radius * 1e9) as u64)).collect();
        places.sort();
        places.dedup();
        assert_eq!(places.len(), 2, "{file}");
        for note in [65u8, 68, 70, 71, 73] {
            let want = 440.0 * 2f64.powf((note as f64 + semis as f64 - 69.0) / 12.0);
            // plain, or with the horn file's embouchure for that note (older files were checked plain)
            let off = |x: Vec<f64>| pitch(&x[24000..], want);
            let plain = off(blow(&m, note, 0.7, 0.5));
            let got = if (1200.0 * (plain / want).log2()).abs() < 90.0 { plain } else { off(blow_voiced(&m, note, 0.7, 0.5)) };
            assert!((1200.0 * (got / want).log2()).abs() < 90.0, "{file} note {note}: {got} Hz, wanted {want} (the octave below is {})", want / 2.0);
        }
    }
}

#[test]
fn a_blow_up_does_not_silence_the_instrument_for_good() {
    use openhorn_rt::chain::ChainParams;
    use openhorn_rt::voice::Voice;
    let m = model("alto_v18.json");
    let mut v = Voice::new(&m, 3.0, 2.0, ChainParams::default());
    v.set_note(Some(60));
    for _ in 0..4800 { v.sample_stereo(0.7, 0.0); }
    // poison the effects as a horn does just before it is reset: an enormous sample
    let (l, _) = v.chain.process_stereo(1e300, 0.7);
    assert!(!(l.abs() < 1e3));
    let mut peak: f64 = 0.0;
    for i in 0..48000 { let (l, r) = v.sample_stereo(0.7, 0.0); assert!(l.is_finite() && r.is_finite()); if i > 24000 { peak = peak.max(l.abs()) } }
    assert!(peak > 1e-3 && peak < 10.0, "{peak}");
}

#[test]
fn where_the_lip_presses_changes_the_reed_and_leaves_the_fitted_place_untouched() {
    let m = model("alto_v22.json");
    assert_eq!(m.params.lip_pos, 1.0);
    let at = |lp: f64| { let mut x = m.clone(); x.params.lip_pos = lp; blow(&x, 57, 0.7, 0.5) };
    // at the fitted place nothing changes, bit for bit; elsewhere the reed is another reed
    assert_eq!(at(1.0), blow(&m, 57, 0.7, 0.5));
    let (near, far) = (at(0.8), at(1.25));
    assert!(near != at(1.0) && far != at(1.0));
    assert!(near.iter().chain(far.iter()).all(|v| v.is_finite()));
    // closer to the tip the reed is stiffer: the same breath (a fraction of the closing pressure) blows harder
    let (dn, df) = (Player::drive_for(&{ let mut p = m.params.clone(); p.lip_pos = 0.8; p }, 0.7, 0.0, false), Player::drive_for(&{ let mut p = m.params.clone(); p.lip_pos = 1.25; p }, 0.7, 0.0, false));
    assert!(dn.pm > df.pm);
}

/// The built-in clarinet is a valid horn of its kind: 18 tone holes, a top note of 82, and its registers a twelfth apart.
#[test]
fn clarinet_model_loads() {
    let m = Model::parse(include_str!("../clarinet_v1.json"), "clarinet").unwrap();
    assert_eq!(m.kind, Kind::Clarinet);
    assert_eq!((m.holes.len(), m.top()), (18, 82));
    assert_eq!(place(m.kind, 83, m.top()), Place { on_horn: 82, oct: 0, down: 0, up: 1 });
    assert_eq!((holes(m.kind, 68), vent(m.kind, 68)), (18, false));
    assert_eq!((holes(m.kind, 69), vent(m.kind, 69)), (0, true));
    assert_eq!(vent_of(m.kind, &[69], 82), Some(0));
}

/// The built-in duduk: 17 tone holes, the real range on the horn (54 to 71), no vent ever, the rest by size.
#[test]
fn duduk_model_loads() {
    let m = Model::parse(include_str!("../duduk_v1.json"), "duduk").unwrap();
    assert_eq!(m.kind, Kind::Duduk);
    assert_eq!((m.holes.len(), m.top(), m.vents.len()), (17, 71, 0));
    assert_eq!(place(m.kind, 72, m.top()), Place { on_horn: 60, oct: 1, down: 0, up: 0 });
    assert_eq!((holes(m.kind, 71), vent(m.kind, 71)), (17, false));
    assert_eq!(vent_of(m.kind, &[], 71), None);
}

/// The built-in flute: no reed and no vent, an embouchure hole inside the bore, 13 tone holes, two registers by the jet.
#[test]
fn flute_model_loads() {
    let m = Model::parse(include_str!("../flute_v1.json"), "flute").unwrap();
    assert_eq!(m.kind, Kind::Flute);
    assert!(m.embouchure.as_ref().map_or(false, |e| e.node > 0 && e.node < m.n_cells));
    assert_eq!((m.holes.len(), m.top(), m.vents.len()), (13, 85, 0));
    assert_eq!((holes(m.kind, 73), vent(m.kind, 73)), (13, false));
    assert_eq!((holes(m.kind, 74), vent(m.kind, 74)), (2, true));
    assert_eq!(vent_of(m.kind, &[], 80), None);
    assert_eq!(place(m.kind, 86, m.top()), Place { on_horn: 85, oct: 0, down: 0, up: 1 });
}

/// The built-in kaval and ney: rim-blown, fewer holes than semitones, half holes and the lip for the notes between.
#[test]
fn kaval_and_ney_load() {
    use openhorn_rt::control::{half, lip_up};
    let k = Model::parse(include_str!("../kaval_v1.json"), "kaval").unwrap();
    assert_eq!((k.kind, k.holes.len(), k.top(), k.vents.len()), (Kind::Kaval, 11, 85, 0));
    assert!(k.embouchure.is_some());
    assert_eq!((holes(k.kind, 62), half(k.kind, 62), holes(k.kind, 63), half(k.kind, 63)), (3, false, 3, true));
    assert_eq!((holes(k.kind, 73), lip_up(k.kind, 73), holes(k.kind, 74), vent(k.kind, 74)), (11, 2, 3, true));
    let n = Model::parse(include_str!("../ney_v1.json"), "ney").unwrap();
    assert_eq!((n.kind, n.holes.len(), n.top(), n.vents.len()), (Kind::Ney, 6, 83, 0));
    assert_eq!((holes(n.kind, 69), half(n.kind, 68), lip_up(n.kind, 71), holes(n.kind, 72)), (6, true, 2, 0));
    assert_eq!(place(n.kind, 84, n.top()), Place { on_horn: 83, oct: 0, down: 0, up: 1 });
}

/// The built-in quena: a notch flute in G, 7 holes (the thumb hole the highest), G major by the holes, half holes between.
#[test]
fn quena_loads() {
    use openhorn_rt::control::{half, lip_up};
    let q = Model::parse(include_str!("../quena_v1.json"), "quena").unwrap();
    assert_eq!((q.kind, q.holes.len(), q.top(), q.vents.len()), (Kind::Quena, 7, 91, 0));
    assert!(q.embouchure.is_some());
    assert_eq!((holes(q.kind, 67), half(q.kind, 67), holes(q.kind, 68), half(q.kind, 68)), (0, false, 0, true));
    assert_eq!((holes(q.kind, 72), half(q.kind, 73), holes(q.kind, 78), holes(q.kind, 79), vent(q.kind, 79), lip_up(q.kind, 79)), (3, true, 6, 7, false, 0));
    assert_eq!((holes(q.kind, 80), half(q.kind, 80), vent(q.kind, 80), holes(q.kind, 91)), (0, true, true, 7));
    assert_eq!(place(q.kind, 92, q.top()), Place { on_horn: 91, oct: 0, down: 0, up: 1 });
}

/// The built-in siku (pan flute): one stopped pipe, scaled to every key from E4 to E6; no holes, no vents; it speaks its note.
#[test]
fn siku_loads() {
    use openhorn_rt::control::{half, overtone, scaled, stopped};
    use openhorn_rt::{chain::ChainParams, voice::Voice};
    let s = Model::parse(include_str!("../siku_v1.json"), "siku").unwrap();
    assert_eq!((s.kind, s.holes.len(), s.top(), s.vents.len()), (Kind::Siku, 0, 88, 0));
    assert!(s.embouchure.is_some() && s.fundamental_hz.is_some() && s.free_blow.is_none());
    for n in 64..=88u8 { assert_eq!((overtone(s.kind, n), stopped(s.kind, n), holes(s.kind, n), half(s.kind, n), vent(s.kind, n)), (1, true, 0, false, false)) }
    assert!(scaled(s.kind) && !stopped(Kind::Quena, 70));
    assert_eq!(place(s.kind, 52, s.top()), Place { on_horn: 64, oct: 0, down: 12, up: 0 });
    assert_eq!(place(s.kind, 89, s.top()), Place { on_horn: 77, oct: 1, down: 0, up: 0 });
    // A4 at a middle breath sounds A4: count the cycles of the held note
    let mut v = Voice::new(&s, 3.0, 2.0, ChainParams { enabled: false, ..ChainParams::default() });
    v.set_note(Some(69));
    let x: Vec<f64> = (0..48000).map(|i| v.sample((i as f64 / 960.0).min(1.0) * 0.6, 0.0)).collect();
    let tail = &x[24000..];
    let mean = tail.iter().sum::<f64>() / tail.len() as f64;
    let ups = tail.windows(2).filter(|w| w[0] - mean < 0.0 && w[1] - mean >= 0.0).count() as f64;
    assert!(tail.iter().map(|y| (y - mean).abs()).fold(0.0, f64::max) > 1e-3, "the siku does not speak");
    assert!((ups * 2.0 - 440.0).abs() < 12.0, "the siku's A4 sounds {} Hz", ups * 2.0);
}

/// The built-in brass drafts: no holes, no vents; the slide and the partial from the chart; each speaks.
#[test]
fn brass_models_load() {
    use openhorn_rt::control::slide;
    for (text, kind, top) in [(include_str!("../trumpet_v1.json"), Kind::Trumpet, 86), (include_str!("../trombone_v1.json"), Kind::Trombone, 74), (include_str!("../horn_v1.json"), Kind::Horn, 77), (include_str!("../tuba_v1.json"), Kind::Tuba, 58)] {
        let m = Model::parse(text, "brass").unwrap();
        assert_eq!((m.kind, m.holes.len(), m.vents.len(), m.top()), (kind, 0, 0, top));
        assert_eq!((slide(kind, kind.second_partial()), slide(kind, kind.low_note()), holes(kind, top), vent(kind, top)), (0, 6, 0, false));
    }
    assert_eq!((slide(Kind::Trumpet, 69), slide(Kind::Trumpet, 72), slide(Kind::Trombone, 45)), (1, 2, 1));
}

/// The gnus fistula (a fictitious instrument): the recorder's chart, a soprano by its size, and a buzzing membrane
/// that puts energy into the upper harmonics and can be switched off.
#[test]
fn fistula_buzzes() {
    use openhorn_rt::control::chart;
    use openhorn_rt::chain::ChainParams;
    use openhorn_rt::voice::Voice;
    let m = Model::parse(include_str!("../fistula_v1.json"), "fistula").unwrap();
    assert_eq!((m.kind, m.holes.len(), m.pitch, m.oversize, m.top()), (Kind::Fistula, 8, 7, 7, 89));
    assert!(m.membrane.is_some() && m.embouchure.is_some());
    assert_eq!(chart(Kind::Fistula, 65), chart(Kind::Recorder, 65));
    // roughness of the waveform: the mean square of the second difference against the mean square
    let rough = |buzz: f64| {
        let mut v = Voice::new(&m, 3.0, 2.0, ChainParams { enabled: false, ..ChainParams::default() });
        v.set_buzz(buzz);
        v.set_note(Some(77));
        let x: Vec<f64> = (0..48000).map(|_| v.sample(0.7, 0.0)).collect();
        let s = &x[24000..];
        assert!(s.iter().all(|a: &f64| a.is_finite()));
        let e: f64 = s.iter().map(|a| a * a).sum();
        assert!(e > 1e-6, "silent");
        s.windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).powi(2)).sum::<f64>() / e
    };
    let (with, without) = (rough(1.0), rough(0.0));
    assert!(with > 2.0 * without, "the membrane should add upper harmonics: {with} against {without}");
}

/// The oboe: 15 holes, two octave vents; a note of each register sounds at its pitch.
#[test]
fn oboe_plays_both_registers() {
    use openhorn_rt::chain::ChainParams;
    use openhorn_rt::voice::Voice;
    let m = Model::parse(include_str!("../oboe_v1.json"), "oboe").unwrap();
    assert_eq!((m.kind, m.holes.len(), m.vents.len(), m.top()), (Kind::Oboe, 15, 2, 82));
    for note in [58u8, 69, 79] {
        let mut v = Voice::new(&m, 3.0, 2.0, ChainParams { enabled: false, ..ChainParams::default() });
        v.set_note(Some(note));
        let x: Vec<f64> = (0..48000).map(|_| v.sample(0.7, 0.0)).collect();
        let s = &x[28000..];
        assert!(s.iter().map(|a: &f64| a * a).sum::<f64>() > 1e-4, "note {note} is silent");
        let want = 440.0 * 2f64.powf((note as f64 - 69.0) / 12.0);
        let corr = |hz: f64| { let l = (48000.0 / hz).round() as usize; (0..s.len() - 1000).map(|i| s[i] * s[i + l]).sum::<f64>() / (0..s.len() - 1000).map(|i| s[i] * s[i]).sum::<f64>() };
        assert!(corr(want) > 0.7 && corr(want) > corr(want * 1.06) && corr(want) > corr(want / 1.06), "note {note}: {} at its period, {} and {} a semitone away", corr(want), corr(want * 1.06), corr(want / 1.06));
    }
}

/// The fujara as we play it: no fingering; every note sounds in tune on the harmonic nearest to it, the pipe's
/// length changed for the remainder.
#[test]
fn fujara_plays_every_note_in_tune() {
    use openhorn_rt::chain::ChainParams;
    use openhorn_rt::control::{overtone, scaled, stopped};
    use openhorn_rt::voice::Voice;
    let m = Model::parse(include_str!("../fujara_v1.json"), "fujara").unwrap();
    assert_eq!((m.kind, m.holes.len(), m.top(), m.harm_db.len()), (Kind::Fujara, 0, 86, 20));
    assert!(scaled(Kind::Fujara) && scaled(Kind::Chindinkalu) && !scaled(Kind::Flute));
    assert_eq!((overtone(Kind::Fujara, 67), overtone(Kind::Fujara, 69), stopped(Kind::Fujara, 69), overtone(Kind::Fujara, 86)), (8, 10, false, 24));
    // G3 (2nd harmonic), A4 (5th, lengthened), E5 (7th, shortened), C6 (11th)
    for note in [55u8, 69, 76, 84] {
        let mut v = Voice::new(&m, 3.0, 2.0, ChainParams { enabled: false, ..ChainParams::default() });
        v.set_note(Some(note));
        let x: Vec<f64> = (0..48000).map(|_| v.sample(0.55, 0.0)).collect();
        let s = &x[28000..];
        assert!(s.iter().map(|a: &f64| a * a).sum::<f64>() > 1e-4, "note {note} is silent");
        // the wave repeats after the tempered note's period, and not after that of a note a semitone away
        let want = 440.0 * 2f64.powf((note as f64 - 69.0) / 12.0);
        let corr = |hz: f64| { let l = (48000.0 / hz).round() as usize; (0..s.len() - 1000).map(|i| s[i] * s[i + l]).sum::<f64>() / (0..s.len() - 1000).map(|i| s[i] * s[i]).sum::<f64>() };
        assert!(corr(want) > 0.4 && corr(want) > corr(want * 1.06) && corr(want) > corr(want / 1.06), "note {note}: {} at its period, {} and {} a semitone away", corr(want), corr(want * 1.06), corr(want / 1.06));
    }
    // the chindinkalu follows the same scheme from G4 up
    let m = Model::parse(include_str!("../chindinkalu_v1.json"), "chindinkalu").unwrap();
    assert_eq!((m.kind, m.holes.len(), m.top(), overtone(Kind::Chindinkalu, 67), overtone(Kind::Chindinkalu, 69), stopped(Kind::Chindinkalu, 69)), (Kind::Chindinkalu, 0, 86, 8, 10, false));
    for note in [67u8, 69, 76, 86] {
        let mut v = Voice::new(&m, 3.0, 2.0, ChainParams { enabled: false, ..ChainParams::default() });
        v.set_note(Some(note));
        let x: Vec<f64> = (0..48000).map(|_| v.sample(0.55, 0.0)).collect();
        let s = &x[28000..];
        assert!(s.iter().map(|a: &f64| a * a).sum::<f64>() > 1e-4, "note {note} is silent");
        // the wave repeats after the tempered note's period, and not after that of a note a semitone away
        let want = 440.0 * 2f64.powf((note as f64 - 69.0) / 12.0);
        let corr = |hz: f64| { let l = (48000.0 / hz).round() as usize; (0..s.len() - 1000).map(|i| s[i] * s[i + l]).sum::<f64>() / (0..s.len() - 1000).map(|i| s[i] * s[i]).sum::<f64>() };
        assert!(corr(want) > 0.4 && corr(want) > corr(want * 1.06) && corr(want) > corr(want / 1.06), "note {note}: {} at its period, {} and {} a semitone away", corr(want), corr(want * 1.06), corr(want / 1.06));
    }
}

/// The built-in recorders: 8 holes, a window as the embouchure hole, fingerings from the chart (forks, a pinched thumb).
#[test]
fn recorder_models_load() {
    use openhorn_rt::control::chart;
    for (text, kind, top) in [(include_str!("../recorder_v1.json"), Kind::Recorder, 89), (include_str!("../recorder_v2.json"), Kind::Recorder, 89), (include_str!("../ganassi_v1.json"), Kind::Ganassi, 84), (include_str!("../ganassi_v2.json"), Kind::Ganassi, 84)] {
        let m = Model::parse(text, "recorder").unwrap();
        assert_eq!((m.kind, m.holes.len(), m.vents.len(), m.top()), (kind, 8, 0, top));
        assert!(m.embouchure.is_some());
        assert_eq!(chart(kind, kind.low_note()), Some((255, 0)));
    }
    assert_eq!((chart(Kind::Recorder, 70), chart(Kind::Recorder, 81), chart(Kind::Flute, 70)), (Some((251, 0)), Some((124, 128)), None));
}

/// Open holes that radiate and closed holes that lose through their throat (Model::hole_rad, closed_loss): the
/// resonances stand lower (the energy of a pulse of flow dies away sooner), and a note still plays, without a reset.
#[test]
fn hole_losses_lower_the_resonances() {
    use openhorn_rt::{chain::ChainParams, voice::Voice};
    let base = Model::parse(include_str!("../tenor_v5.json"), "tenor").unwrap();
    let ring = |m: &Model, n_open: usize| -> f64 {
        let mut e = Engine::new(m, 0.0);
        e.set_params(&m.params);
        e.set_fingering(n_open, None, true);
        e.tongue_on = true;
        let d = Drive { pm: 0.0, h: m.params.H_mf, qr: m.params.qr_mf, lip_pos: 1.0 };
        let mut late = 0.0;
        for k in 0..(0.3 * FS) as usize {
            e.probe_u = if k < 8 { 1e-6 } else { 0.0 };
            e.step(d);
            if k as f64 > 0.1 * FS { late += e.p0() * e.p0() }
        }
        late
    };
    let mut lossy = base.clone();
    lossy.hole_rad = true;
    lossy.closed_loss = 0.2;
    for n_open in [1usize, 7, 14] {
        assert!(ring(&lossy, n_open) < 0.8 * ring(&base, n_open), "{n_open} holes open");
    }
    let m = Model::parse(include_str!("../tenor_v7.json"), "tenor").unwrap();
    assert!(m.hole_rad && m.closed_loss > 0.0);
    for note in [48u8, 60, 72] {
        let mut v = Voice::new(&m, 3.0, 2.0, ChainParams { enabled: false, ..ChainParams::default() });
        v.set_note(Some(note));
        let x: Vec<f64> = (0..48000).map(|_| v.sample(0.6, 0.0)).collect();
        assert!(x.iter().all(|a| a.is_finite()) && x[24000..].iter().map(|a| a * a).sum::<f64>() > 1e-4, "note {note}");
        assert_eq!(v.resets(), 0, "note {note}");
    }
}

#[test]
fn pads_pop_only_when_the_horn_asks() {
    // Model::pad_pop: a moving pad sweeps air into the bore. Nobody blows; two pads close.
    let quiet = |pop: f64| {
        let mut m = model("alto_v24.json");
        m.pad_pop = pop;
        let mut e = Engine::new(&m, 0.003);
        e.set_fingering(8, None, true);
        let d = Player::drive_for(&m.params, 0.0, 0.0, false);
        e.set_fingering(6, None, false);
        let x: Vec<f64> = (0..(0.2 / DT) as usize).map(|_| e.step(d)).collect();
        x.iter().fold(0f64, |a, v| a.max(v.abs()))
    };
    assert_eq!(quiet(0.0), 0.0);
    let (soft, loud) = (quiet(0.01), quiet(0.02));
    assert!(soft > 0.0 && soft.is_finite());
    assert!((loud / soft - 2.0).abs() < 0.2, "twice the air, about twice the pop: {soft} {loud}");
}

// ---- bowed strings (rt/src/string.rs)

fn cello() -> openhorn_rt::string::BowedModel {
    let m = openhorn_rt::engine::Model::load("cello_v1.json").expect("cello file");
    m.bowed.expect("a bowed instrument")
}

/// The fundamental of a steady stretch, by the strongest spectral line near the note expected.
fn pitch_near(x: &[f64], fs: f64, expect: f64) -> f64 {
    let n = x.len() as f64;
    let power = |f: f64| -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n).cos();
            let ph = 2.0 * std::f64::consts::PI * f * i as f64 / fs;
            re += v * w * ph.cos();
            im += v * w * ph.sin();
        }
        re * re + im * im
    };
    let mut best = (0.0, expect);
    for k in -60..=60 {
        let f = expect * 2f64.powf(k as f64 / 1200.0);
        let p = power(f);
        if p > best.0 { best = (p, f) }
    }
    best.1
}

#[test]
fn open_strings_sound_their_notes() {
  for file in ["violin_v1.json", "viola_v1.json", "cello_v1.json", "bass_v1.json"] {
    let m = Model::load(file).unwrap().bowed.unwrap();
    assert!(m.valid(), "{file}");
    for (i, s) in m.strings.iter().enumerate() {
        let mut v = openhorn_rt::string::BowedVoice::new(&m);
        v.finger(s.open);
        let x: Vec<f64> = (0..96000).map(|_| v.sample(0.4, 0.0, 1.0)).collect();
        let want = 440.0 * 2f64.powf((s.open as f64 - 69.0) / 12.0);
        let got = pitch_near(&x[57600..96000], 48000.0, want);
        let cents = 1200.0 * (got / want).log2();
        assert!(cents.abs() < 25.0, "{file} string {i}: {got:.2} Hz for {want:.2} Hz ({cents:+.0} cents)");
        let rms = (x[57600..].iter().map(|v| v * v).sum::<f64>() / 38400.0).sqrt();
        assert!(rms > 1e-3 && rms.is_finite(), "{file} string {i} is silent or broken: rms {rms}");
    }
  }
}

#[test]
fn cello_bow_stopped_on_the_string_quiets_it() {
    let m = cello();
    let mut v = openhorn_rt::string::BowedVoice::new(&m);
    v.finger(60);
    let loud: f64 = (0..48000).map(|_| v.sample(0.5, 0.0, 1.0)).skip(24000).map(|x| x * x).sum::<f64>() / 24000.0;
    let quiet: f64 = (0..24000).map(|_| v.sample(0.0, 0.0, 1.0)).skip(14400).map(|x| x * x).sum::<f64>() / 9600.0;
    assert!(quiet < 0.01 * loud, "0.3 s after the breath stops the note is {:.1} dB down", 10.0 * (quiet / loud).log10());
}

#[test]
fn string_file_with_another_tuning_is_refused() {
    let text = std::fs::read_to_string("cello_v1.json").unwrap().replace("\"open\": 36", "\"open\": 35");
    assert!(openhorn_rt::engine::Model::parse(&text, "test").is_err());
    let mut m = cello();
    m.strings.pop();
    assert!(!m.valid());
}

/// A preset that names a setup of its horn is played on that setup: the tenor's "dark" is tenor_v13's reed, player and
/// per-note embouchure on the same tube, and the horn as its file has it is left alone for the presets that name none.
#[test]
fn a_preset_takes_its_horns_named_setup() {
    let bank = openhorn_rt::bank::Bank::load().unwrap();
    let old = Model::parse(include_str!("../tenor_v13.json"), "tenor_v13").unwrap();
    let new = Model::parse(include_str!("../tenor_v14.json"), "tenor_v14").unwrap();
    let dark = openhorn_rt::bank::with_setup(&new, "dark");
    assert_eq!(dark.params, Params { air: 0.0, unsteady: 0.0, breath_gain: 1.0, ..old.params.clone() });
    assert!(dark.note_voicing == old.note_voicing && dark.fine_cents == old.fine_cents && dark.out_lp_hz == old.out_lp_hz && dark.hole_nl == old.hole_nl);
    // the presets fitted to a player are played on it, each with its own reed on top
    let tenor = bank.horns.iter().position(|h| h.id == "tenor").unwrap();
    for name in ["Rock", "Sonny Rollins", "Coleman Hawkins", "Breathy"] { assert!(bank.presets.iter().any(|p| p.inst == tenor && p.name == name && p.setup == "dark"), "{name}") }
    let room = bank.setup(bank.find("Tenor saxophone: Room").expect("the tenor's Room"));
    assert_eq!(room.params, new.params);
    assert!(room.model.note_voicing == new.note_voicing && room.model.fine_cents == new.fine_cents);
    // a setup the horn does not have: the horn as it is
    assert!(openhorn_rt::bank::with_setup(&new, "none such").params == new.params);
}
