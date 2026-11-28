#!/bin/sh
# Hosted macOS windows for five weak rows. Does not boot a simulator or use Boat.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
out=$here/evidence
mkdir -p "$out"
node "$here/plan.mjs" "$out/plan.json"
{
  echo "brand=$(sysctl -n machdep.cpu.brand_string)"
  echo "arch=$(uname -m)"
  sw_vers
  xcodebuild -version
  echo "sdkPath=$(xcrun --sdk macosx --show-sdk-path)"
  echo "sdkVersion=$(xcrun --sdk macosx --show-sdk-version)"
  swiftc --version | head -1
} > "$out/environment.txt"
swiftc -parse-as-library -O "$here/Probe.swift" -o /tmp/style-wrapper-round2-macos-hosted-probe
/tmp/style-wrapper-round2-macos-hosted-probe "$out"
swiftc -O "$here/score.swift" -o /tmp/style-wrapper-round2-macos-hosted-score
/tmp/style-wrapper-round2-macos-hosted-score "$out" "$out"
shasum -a 256 "$out/plan.json" "$out/results.json" "$here/../../platform-style-rules/platforms/macos-swiftui.json" "$here/../../platform-style-rules/platforms/appkit.json" > "$out/hashes.txt"
