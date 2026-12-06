#!/bin/sh
# Saves a picture of one window of the Mind app, and of nothing else on the screen.
# Usage: scripts/window-shot.sh <out.png>   (the app must be open: cargo run -p mind-mac)
set -eu
out="$1"
pid=$(pgrep -n -x mind-mac) || { echo "mind-mac is not open" >&2; exit 1; }
id=$(swift - "$pid" <<'SWIFT'
import CoreGraphics
let pid = Int(CommandLine.arguments[1])!
let windows = CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID) as! [[String: Any]]
// Layer 0 holds the usual app windows; it leaves out the menu bar and overlays.
let window = windows.first { $0[kCGWindowOwnerPID as String] as? Int == pid && $0[kCGWindowLayer as String] as? Int == 0 }
if let id = window?[kCGWindowNumber as String] as? Int { print(id) }
SWIFT
)
[ -n "$id" ] || { echo "mind-mac has no window on the screen" >&2; exit 1; }
# -l takes one window by its ID, thus other apps are not in the picture. -o removes the shadow.
screencapture -x -o -l "$id" "$out"
