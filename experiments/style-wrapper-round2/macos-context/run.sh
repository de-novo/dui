#!/bin/sh
# M1 offscreen SwiftUI reference and AppKit replay for style.default and length.resolve.
# Does not boot a simulator, order a window, or call Boat.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
case "$here" in
  */experiments/style-wrapper-round2/macos-context) ;;
  *) echo "refusing $here" >&2; exit 2 ;;
esac
out=$here/evidence
rm -rf "$out"
mkdir -p "$out"
brand=$(sysctl -n machdep.cpu.brand_string)
arch=$(uname -m)
{
  echo "brand=$brand"
  echo "arch=$arch"
  sw_vers
  xcodebuild -version
  echo "sdkPath=$(xcrun --sdk macosx --show-sdk-path)"
  echo "sdkVersion=$(xcrun --sdk macosx --show-sdk-version)"
  swiftc --version | head -1
  echo "simulator=not-started"
  echo "boat=not-used"
  echo "window=not-ordered"
} > "$out/environment.txt"
[ "$arch" = arm64 ] || { echo "refusing $arch" >&2; exit 2; }
echo "$brand" | grep -q 'Apple M1' || { echo "refusing $brand" >&2; exit 2; }
node "$here/plan.mjs" "$out/plan.json"
swiftc -parse-as-library -O "$here/Probe.swift" -o /tmp/macos-context-probe
/tmp/macos-context-probe "$out"
swiftc -O "$here/score.swift" -o /tmp/macos-context-score
/tmp/macos-context-score "$out" "$out"
shasum -a 256 "$out/plan.json" "$out/results.json" \
  "$here/../../platform-style-rules/platforms/macos-swiftui.json" \
  "$here/../../platform-style-rules/platforms/appkit.json" \
  > "$out/hashes.txt"
