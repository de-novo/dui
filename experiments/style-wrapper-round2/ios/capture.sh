#!/bin/sh
# Compile the paired probe and run it on the simulator named by ios_simulator.py.
# The manifest must match frozen-plan.json. Do not refresh that file from a score.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
out=$here/evidence
stage=$(mktemp -d "${TMPDIR:-/tmp}/style-wrapper-round2-ios.XXXXXX")
mkdir -p "$out"
node "$here/plan.mjs" "$stage/plan.json"
cmp -s "$stage/plan.json" "$here/frozen-plan.json"
cp "$stage/plan.json" "$out/plan.json"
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
  sw_vers
  uname -m
  xcodebuild -version
} > "$out/environment.txt"
rm -rf "$stage"
