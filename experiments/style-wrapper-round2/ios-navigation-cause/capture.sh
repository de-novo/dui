#!/bin/sh
# Compile the navigation-cause probe and run it on the simulator from ios_simulator.py.
# The manifest must match frozen-input.json. Do not refresh that file from a score.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
out=$here/evidence
stage=$(mktemp -d "${TMPDIR:-/tmp}/ios-navigation-cause.XXXXXX")
mkdir -p "$out"
node "$here/plan.mjs" "$stage/plan.json"
cmp -s "$stage/plan.json" "$here/frozen-input.json"
cp "$stage/plan.json" "$out/plan.json"
sdk=$(xcrun --sdk iphonesimulator --show-sdk-path)
xcrun --sdk iphonesimulator swiftc -parse-as-library -O \
  -target arm64-apple-ios18.0-simulator \
  -sdk "$sdk" \
  "$here/Probe.swift" -o "$stage/probe"
xcrun simctl spawn "$DUI_IOS_UDID" "$stage/probe" "$out"
{
  echo "command=python3 scripts/ios_simulator.py ios-navigation-cause -- experiments/style-wrapper-round2/ios-navigation-cause/capture.sh"
  echo "score=swiftc -O experiments/style-wrapper-round2/ios-navigation-cause/score.swift -o /tmp/ios-navigation-cause-score && /tmp/ios-navigation-cause-score experiments/style-wrapper-round2/ios-navigation-cause/evidence experiments/style-wrapper-round2/ios-navigation-cause/evidence"
  echo "device=$DUI_IOS_DEVICE"
  echo "runtime=$DUI_IOS_RUNTIME"
  echo "udid=$DUI_IOS_UDID"
  xcrun simctl list devices -j | python3 -c 'import json,os,sys; udid=os.environ["DUI_IOS_UDID"]; data=json.load(sys.stdin)
for devices in data["devices"].values():
    for device in devices:
        if device.get("udid")==udid:
            print("created="+device.get("name",""))
            print("state="+device.get("state",""))'
  sw_vers
  uname -m
  xcodebuild -version
} > "$out/environment.txt"
rm -rf "$stage"
