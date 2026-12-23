#!/bin/sh
# Builds the iPhone app: the Swift package of the Rust core, the Xcode project, and the app for the
# simulator. `ios/build.sh test` also runs the tests of the app. Run it from any folder.
#
# It needs Xcode, the Rust targets aarch64-apple-ios and aarch64-apple-ios-sim, xcodegen, and
# boltffi_cli with the version of the boltffi crate in Cargo.lock.
set -eu
cd "$(dirname "$0")"

# The C code of SQLite must run on each iOS that the app runs on. Keep it equal to project.yml.
export IPHONEOS_DEPLOYMENT_TARGET=26.0

# The package has its own target folder: BoltFFI keeps a record of the API there, and a normal
# `cargo` command with an old record fails.
(cd ../crates/mind-ffi && CARGO_TARGET_DIR=../../target/ios boltffi pack apple --release)

xcodegen generate --quiet

device="${MIND_SIMULATOR:-iPhone 18 Pro Max}"
xcodebuild "${1:-build}" -project Mind.xcodeproj -scheme Mind \
    -destination "platform=iOS Simulator,name=$device" \
    -derivedDataPath ../target/ios/xcode -quiet
