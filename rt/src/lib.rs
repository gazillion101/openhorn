//! Openhorn real-time prototype. `engine`: the cone alto physical model (port of synth/cone/alto.py).
//! `chain`: the post chain (enhancer, dynamic filter, EQ, body resonator), the always-playable knobs.
//! `check`: the start check (does every note speak cleanly), for the app and `speaks`.
//! `control`: MIDI decoding and fingering rules, specified in spec/WxControl.agda.
#[cfg(not(target_arch = "wasm32"))]
pub mod bank;
pub mod chain;
#[cfg(not(target_arch = "wasm32"))]
pub mod check;
pub mod control;
pub mod engine;
#[cfg(not(target_arch = "wasm32"))]
pub mod player;
#[cfg(not(target_arch = "wasm32"))]
pub mod rtprio;
pub mod string;
pub mod voice;
#[cfg(target_arch = "wasm32")]
pub mod web;
