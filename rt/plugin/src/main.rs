//! The plug-in as a program of its own, to look at its window without a host (needs the `standalone` feature).
use nih_plug::prelude::*;

fn main() {
    nih_export_standalone::<openhorn::OpenHorn>();
}
