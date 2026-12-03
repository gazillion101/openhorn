//! Openhorn real-time prototype. `engine`: the cone alto physical model (port of synth/cone/alto.py).
//! `chain`: the post chain (enhancer, dynamic filter, EQ, body resonator), the always-playable knobs.
//! `control`: MIDI decoding and fingering rules, specified in spec/WxControl.agda.
pub mod chain;
pub mod control;
pub mod engine;
#[cfg(not(target_arch = "wasm32"))]
pub mod rtprio;
pub mod voice;
#[cfg(target_arch = "wasm32")]
pub mod web;
