#!/bin/bash
# Lays the built library out as CLAP, VST3 and (on macOS) Audio Unit bundles in target/release.
# Run after `cargo build --release`:   ./bundle.sh target/release/libopenhorn.dylib
#
# On macOS it also gives the Audio Unit a name of the form "Maker: Name". The bundler writes the plain name, and a host
# that files instruments under the part before the colon (Logic Pro) then does not list the plug-in at all, though
# Apple's validator passes it. The bundle is signed again after the change (ad hoc, as the bundler signs it).
set -euo pipefail
cd "$(dirname "$0")"
lib="${1:?the built library, e.g. target/release/libopenhorn.dylib}"
if [ "$(uname)" = Darwin ]; then id=(--auv2-id aumu:OHrn:Pixt); else id=(); fi
cargo run --release --manifest-path bundler/Cargo.toml -- ${id[@]+"${id[@]}"} "$lib"
if [ "$(uname)" = Darwin ]; then
  au=target/release/OpenHorn.component
  /usr/libexec/PlistBuddy -c 'Set :AudioComponents:0:name "OpenHorn: OpenHorn"' "$au/Contents/Info.plist"
  codesign --force --deep -s - "$au"
fi
