#!/usr/bin/env bash
set -euo pipefail
src=.github/pr-evidence/apple-text-metrics
out=${1:?provide a fresh directory}
app="$out/type.app"
mkdir -p "$app/Contents/MacOS"
cp scripts/platforms/uikit-host/Info.plist "$app/Contents/Info.plist"
sdk=$(xcrun --sdk macosx --show-sdk-path)
xcrun --sdk macosx swiftc -target arm64-apple-ios26.0-macabi \
  -Fsystem "$sdk/System/iOSSupport/System/Library/Frameworks" "$src/Text.swift" -o "$app/Contents/MacOS/uikit-host"
codesign --force --sign - "$app"
for w in 390 1440; do
  h=844
  if [ "$w" = 1440 ];then h=920;fi
  for s in 1 2; do
    dir="$out/${w}x$h-$s"
    for suffix in "" -2 -3; do
      mkdir "$dir$suffix"
      "$app/Contents/MacOS/uikit-host" "$dir$suffix" "$w" "$h" "$s"
      if [ -n "$suffix" ];then diff -qr "$dir" "$dir$suffix";fi
    done
  done
done
