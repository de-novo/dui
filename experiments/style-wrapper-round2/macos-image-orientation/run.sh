#!/bin/sh
# Native macOS image-orientation diagnosis. No simulator and no focus change.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
if grep -E 'orderFront|makeKey|ignoringOtherApps|NSApp\.run|activate\(' "$here/Probe.swift"; then
  echo "Probe.swift names a focus or foreground API" >&2
  exit 1
fi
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
  echo "assetSha256=$(shasum -a 256 "$out/asset-marks.png" | awk '{print $1}')"
  echo "matrixAssetSha256=$(shasum -a 256 "$here/../macos/evidence/asset-marks.png" | awk '{print $1}')"
} > "$out/environment.txt"
swiftc -parse-as-library -O "$here/Probe.swift" -o /tmp/style-wrapper-round2-macos-image-orientation-probe
/tmp/style-wrapper-round2-macos-image-orientation-probe "$out"
swiftc -O "$here/score.swift" -o /tmp/style-wrapper-round2-macos-image-orientation-score
/tmp/style-wrapper-round2-macos-image-orientation-score "$out" "$out"
