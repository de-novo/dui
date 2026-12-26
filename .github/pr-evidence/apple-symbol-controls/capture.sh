#!/bin/bash
set -euo pipefail
proof=.github/pr-evidence/apple-symbol-controls
out=${1:?fresh output directory}
tool=${2:?path to draw-models}
app="$out/symbols.app"
mkdir -p "$app/Contents/MacOS"
cp scripts/platforms/uikit-host/Info.plist "$app/Contents/Info.plist"
sdk=$(xcrun --sdk macosx --show-sdk-path)
xcrun --sdk macosx swiftc -target arm64-apple-ios26.0-macabi \
  -Fsystem "$sdk/System/iOSSupport/System/Library/Frameworks" "$proof/Symbols.swift" -o "$app/Contents/MacOS/uikit-host"
codesign --force --sign - "$app"
for w in 390 1440; do
  h=844
  if [ "$w" = 1440 ];then h=920;fi
  for s in 1 2; do
    dir="$out/${w}x$h-$s"
    mkdir "$dir"
    "$app/Contents/MacOS/uikit-host" "$dir" "$w" "$h" "$s"
    node "$proof/check.mts" "$dir" "$tool" "$3"
  done
done
node "$proof/summary.mts" "$out"
