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
