#!/bin/sh
# Compile the inline probe and run it on the simulator named by ios_simulator.py.
# Deletes nothing except the simulator that script created.
set -eu
arch=$(uname -m)
if [ "$arch" != "arm64" ]; then
  echo "This capture runs on arm64." >&2
  exit 1
fi
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
out=$here/evidence
stage=$(mktemp -d "${TMPDIR:-/tmp}/style-wrapper-round2-ios-inline.XXXXXX")
mkdir -p "$out"
node "$here/plan.mjs" "$out/plan.json"
sdk=$(xcrun --sdk iphonesimulator --show-sdk-path)
xcrun --sdk iphonesimulator swiftc -parse-as-library -O \
  -target arm64-apple-ios18.0-simulator \
  -sdk "$sdk" \
  "$here/Probe.swift" -o "$stage/probe"
xcrun simctl spawn "$DUI_IOS_UDID" "$stage/probe" "$out"
{
  echo "device=$DUI_IOS_DEVICE"
  echo "runtime=$DUI_IOS_RUNTIME"
  echo "udid=$DUI_IOS_UDID"
  echo "arch=$arch"
  sysctl -n machdep.cpu.brand_string
  sw_vers
  xcodebuild -version
} > "$out/environment.txt"
rm -rf "$stage"
