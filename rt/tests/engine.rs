//! Unit tests of the engine, the player and the model files (no oracle needed).
use openhorn_rt::control::{holes, horn_valid, place, vent};
use openhorn_rt::engine::*;

fn model(name: &str) -> Model {
    Model::load(&format!("{}/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// Blow one note at a constant breath for `secs`; returns the engine's output.
fn blow(m: &Model, note: u8, breath: f64, secs: f64) -> Vec<f64> {
    let mut e = Engine::new(m, 0.0);
    e.set_fingering(holes(note) as usize, if vent(note) { Some(note) } else { None }, true);
    let d = Player::drive_for(&m.params, breath, 0.0, vent(note));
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
            assert_eq!(m.holes.len(), 15, "{name}");
            n += 1;
        }
    }
    assert!(n >= 3, "expected the alto models next to Cargo.toml");
}

#[test]
fn horn_rule_examples() {
    let h: Vec<usize> = (1..=15).rev().collect();
    assert!(horn_valid(20, 0, 0, &h, &[]));
    assert!(horn_valid(20, 21, 20, &h, &[7, 7]));
    assert!(!horn_valid(20, 20, 20, &h, &[]), "radius table one short");
    assert!(!horn_valid(15, 0, 0, &h, &[]), "a hole at the bell end");
    assert!(!horn_valid(20, 0, 0, &h[1..], &[]), "14 holes");
    assert!(!horn_valid(20, 0, 0, &h, &[0]), "a vent at the mouthpiece end");
    let mut up = h.clone();
    up.reverse();
    assert!(!horn_valid(20, 0, 0, &up, &[]), "holes listed from the mouthpiece");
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
        let p = place(n);
        assert!((49..=73).contains(&p.on_horn), "note {n}");
        assert!((holes(p.on_horn) as usize) <= 15);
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
