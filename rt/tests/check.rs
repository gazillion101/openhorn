//! The start check's judge (openhorn_rt::check::judge) on tones whose register is known.
use openhorn_rt::check::{judge, Window, FS};

fn tone(f: f64, harmonics: &[f64]) -> Vec<f64> {
    (0..1920).map(|k| { let t = k as f64 / FS; harmonics.iter().enumerate().map(|(h, a)| a * (2.0 * std::f64::consts::PI * f * (h + 1) as f64 * t).sin()).sum::<f64>() * 0.1 }).collect()
}

#[test]
fn judge_tells_the_register() {
    let f0 = 116.5;                                                   // the tenor's low B flat
    // the note with a weak fundamental, as a low tenor note radiates: still right
    assert_eq!(judge(&tone(f0, &[0.1, 1.0, 0.8, 0.5]), f0), Some(Window::Ok));
    assert_eq!(judge(&tone(2.0 * f0, &[1.0, 0.5]), f0), Some(Window::Up));      // the octave above
    assert_eq!(judge(&tone(3.0 * f0, &[1.0, 0.5]), f0), Some(Window::Up));      // the twelfth above
    assert_eq!(judge(&tone(f0 / 2.0, &[1.0, 0.3, 0.6]), f0), Some(Window::Low)); // the register below
    assert_eq!(judge(&vec![0.0; 1920], f0), None);                              // silence
}

#[test]
fn reed_strength_keeps_the_mouthpiece_and_the_breath() {
    use openhorn_rt::engine::{Model, Player};
    let m = Model::load("tenor_v5.json").unwrap();
    let own = m.params.clone();
    assert_eq!(own.as_played(), own);                                           // 0: the horn's own reed, unchanged
    let hard = openhorn_rt::engine::Params { reed_strength: 4.0, ..own.clone() }.as_played();
    let soft = openhorn_rt::engine::Params { reed_strength: 2.0, ..own.clone() }.as_played();
    for p in [&hard, &soft] {
        // the tip opening stays; the mass stays (resonance^2 / stiffness)
        assert_eq!((p.H_pp, p.H_mf, p.H_ff, p.tip_open), (own.H_pp, own.H_mf, own.H_ff, own.tip_open));
        assert!((p.fr * p.fr / p.k_reed / (own.fr * own.fr / own.k_reed) - 1.0).abs() < 1e-12);
        // every breath gives the same blowing pressure in pascals
        for b in [0.05, 0.2, 0.4, 0.6, 0.9, 1.0] {
            let (x, y) = (Player::drive_for(p, b, 0.0, false), Player::drive_for(&own, b, 0.0, false));
            assert!((x.pm / y.pm - 1.0).abs() < 1e-12, "breath {b}: {} against {} Pa", x.pm, y.pm);
        }
    }
    assert!(hard.k_reed > own.k_reed && soft.k_reed < own.k_reed);
    assert!((hard.k_reed / own.k_reed - 1.1f64.powi(2)).abs() < 1e-12);
}

#[test]
fn a_horn_loaded_with_a_reed_plays_that_reed() {
    // a preset or horn file that names a reed (or a cork setting) sounds as if it had been chosen while playing
    use openhorn_rt::{engine::Model, voice::Voice, chain::ChainParams};
    let mut m = Model::load("tenor_v5.json").unwrap();
    let play = |v: &mut Voice| -> Vec<f64> { v.set_note(Some(60)); (0..4800).map(|_| v.sample(0.6, 0.0)).collect() };
    let mut own = Voice::new(&m, 3.0, 2.0, ChainParams::default());
    let a = play(&mut own);
    m.params.reed_strength = 4.0;
    m.params.cork_dv = 0.4e-6;
    let mut loaded = Voice::new(&m, 3.0, 2.0, ChainParams::default());
    let mut chosen = Voice::new(&Model { params: Model::load("tenor_v5.json").unwrap().params, ..m.clone() }, 3.0, 2.0, ChainParams::default());
    chosen.set_params(&m.params);
    let (b, c) = (play(&mut loaded), play(&mut chosen));
    assert_eq!(b, c);
    assert_ne!(a, b);
}
