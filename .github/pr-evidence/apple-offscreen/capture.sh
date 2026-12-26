#!/usr/bin/env bash
# Use only installed Catalyst and macOS SDKs. No application or window is opened.
set -euo pipefail
out=${1:?pass a fresh destination}
src=.github/pr-evidence/apple-offscreen
sdk=$(xcrun --sdk macosx --show-sdk-path)
xcrun --sdk macosx swiftc "$src/Type.swift" -o "$out/appkit"
for name in Arrows Type Leading; do
  app="$out/$name.app"
  mkdir -p "$app/Contents/MacOS"
  cp scripts/platforms/uikit-host/Info.plist "$app/Contents/Info.plist"
  set -- "$src/$name.swift"
  if [ "$name" = Arrows ];then set -- scripts/platforms/value-host/PopoverBackground.swift "$@";fi
  xcrun --sdk macosx swiftc -target arm64-apple-ios26.0-macabi \
    -Fsystem "$sdk/System/iOSSupport/System/Library/Frameworks" "$@" -o "$app/Contents/MacOS/uikit-host"
  codesign --force --sign - "$app"
done
"$out/Leading.app/Contents/MacOS/uikit-host" > "$out/leading.txt"
for w in 390 1440;do
  h=844
  if [ "$w" = 1440 ];then h=920;fi
  for scale in 1 2;do
    for host in appkit catalyst arrows;do
      case "$host" in
        appkit) tool="$out/appkit";;
        catalyst) tool="$out/Type.app/Contents/MacOS/uikit-host";;
        arrows) tool="$out/Arrows.app/Contents/MacOS/uikit-host";;
      esac
      dir="$out/$host-$w-$scale"
      mkdir "$dir"
      "$tool" "$dir" "$w" "$h" "$scale"
      for n in 2 3;do
        mkdir "$dir-$n"
        "$tool" "$dir-$n" "$w" "$h" "$scale"
        diff -qr "$dir" "$dir-$n"
      done
    done
  done
done
