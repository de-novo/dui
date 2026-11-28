#!/bin/sh
# macOS SwiftUI reference and AppKit replay. Does not boot a simulator.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
out=$here/evidence
mkdir -p "$out"
node "$here/plan.mjs" "$out/plan.json" "$out/asset-marks.png"
{
  echo "brand=$(sysctl -n machdep.cpu.brand_string)"
  echo "arch=$(uname -m)"
  sw_vers
  xcodebuild -version
  echo "sdkPath=$(xcrun --sdk macosx --show-sdk-path)"
  echo "sdkVersion=$(xcrun --sdk macosx --show-sdk-version)"
  swiftc --version | head -1
} > "$out/environment.txt"
swiftc -parse-as-library -O "$here/Probe.swift" -o /tmp/style-wrapper-round2-macos-probe
/tmp/style-wrapper-round2-macos-probe "$out"
swiftc -O "$here/score.swift" -o /tmp/style-wrapper-round2-macos-score
/tmp/style-wrapper-round2-macos-score "$out" "$out"
shasum -a 256 "$out/plan.json" "$out/results.json" "$here/../../platform-style-rules/platforms/macos-swiftui.json" "$here/../../platform-style-rules/platforms/appkit.json" > "$out/hashes.txt"
