#!/bin/bash
# Compile the actual fixture background and its CGRect extension in the same
# source file as the offscreen harness. Exclude presentation and its delegate.
set -euo pipefail
out=${1:?provide a fresh directory}
app="$out/arrow.app"
mkdir -p "$app/Contents/MacOS"
cp scripts/platforms/uikit-host/Info.plist "$app/Contents/Info.plist"
sed '/^\/\/\/ Keeps a popover/,$d' scripts/platforms/value-host/Popovers.swift > "$out/Host.swift"
grep -q '^private final class Background:' "$out/Host.swift"
if grep -Eq 'UIApplication|UIWindow|\.present\(' "$out/Host.swift";then exit 1;fi
cat .github/pr-evidence/apple-arrows/Arrows.swift >> "$out/Host.swift"
sdk=$(xcrun --sdk macosx --show-sdk-path)
xcrun --sdk macosx swiftc -parse-as-library -target arm64-apple-ios26.0-macabi \
  -Fsystem "$sdk/System/iOSSupport/System/Library/Frameworks" "$out/Host.swift" -o "$app/Contents/MacOS/uikit-host"
codesign --force --sign - "$app"
for w in 390 1440;do
  h=844
  if [ "$w" = 1440 ];then h=920;fi
  for scale in 1 2;do
    dir="$out/${w}x$h-$scale"
    for suffix in "" -2 -3;do
      mkdir "$dir$suffix"
      "$app/Contents/MacOS/uikit-host" "$dir$suffix" "$w" "$h" "$scale"
      if [ -n "$suffix" ];then diff -qr "$dir" "$dir$suffix";fi
    done
  done
done
