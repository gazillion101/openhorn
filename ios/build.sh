#!/usr/bin/env bash
# Builds the iPhone and iPad app on a Mac with Xcode, Rust and XcodeGen (brew install xcodegen).
# usage: ios/build.sh [xcode|simulator|archive]
#   xcode: builds the engine, makes the Xcode project and opens it: choose your team under Signing & Capabilities,
#          then run on "My Mac (Designed for iPad)", an iPhone or iPad on the cable, or a simulator
#   simulator (default): compiles the app for the simulator, unsigned: does everything build?
#   archive: an unsigned archive for devices in ios/build/OpenHorn.xcarchive (signing and TestFlight: the workflow)
set -euo pipefail
cd "$(dirname "$0")"
what=${1:-simulator}
rustup target add aarch64-apple-ios aarch64-apple-ios-sim >/dev/null
(cd core && cargo build --release --target aarch64-apple-ios --target aarch64-apple-ios-sim)
xcodegen generate --quiet
case "$what" in
  xcode) open OpenHorn.xcodeproj ;;
  simulator)
    xcodebuild -project OpenHorn.xcodeproj -scheme OpenHorn -configuration Release -sdk iphonesimulator -arch arm64 \
      -derivedDataPath build/derived CODE_SIGNING_ALLOWED=NO build ;;
  archive)
    xcodebuild -project OpenHorn.xcodeproj -scheme OpenHorn -configuration Release -destination "generic/platform=iOS" \
      -derivedDataPath build/derived -archivePath build/OpenHorn.xcarchive CODE_SIGNING_ALLOWED=NO archive ;;
  *) echo "usage: ios/build.sh [xcode|simulator|archive]" >&2; exit 2 ;;
esac
