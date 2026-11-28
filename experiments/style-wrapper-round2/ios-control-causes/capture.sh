#!/bin/sh
# Compile the control probe and run it on the simulator named by ios_simulator.py.
# The UI test installs only on that simulator. The wrapper deletes the simulator.
set -eu
arch=$(uname -m)
if [ "$arch" != "arm64" ]; then
  echo "This capture runs on arm64." >&2
  exit 1
fi
brand=$(sysctl -n machdep.cpu.brand_string)
case "$brand" in
  *M1*) ;;
  *) echo "This capture runs on M1. Found $brand" >&2; exit 1 ;;
esac
if [ -z "${DUI_IOS_UDID:-}" ]; then
  echo "DUI_IOS_UDID is required. Use scripts/ios_simulator.py." >&2
  exit 1
fi
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
out=$here/evidence
stage=$(mktemp -d "${TMPDIR:-/tmp}/ios-control-causes.XXXXXX")
mkdir -p "$out"
node --test "$here/plan.test.mjs"
node "$here/plan.mjs" "$out/plan.json"
python3 - "$DUI_IOS_UDID" <<'PY'
import json, subprocess, sys
udid = sys.argv[1]
devices = json.loads(subprocess.check_output(["xcrun", "simctl", "list", "devices", "-j"], text=True))["devices"]
found = None
for runtime, rows in devices.items():
    for row in rows:
        if row.get("udid") == udid:
            found = (runtime, row)
if found is None:
    sys.exit("owned simulator is not in simctl list")
runtime, row = found
identifier = row.get("deviceTypeIdentifier", "")
if identifier != "com.apple.CoreSimulator.SimDeviceType.iPhone-17":
    sys.exit(f"refusing device type {identifier}")
if "iOS-26-5" not in runtime:
    sys.exit(f"refusing runtime {runtime}")
print(f"owned {row.get('name')} {identifier} {runtime}")
PY
sdk=$(xcrun --sdk iphonesimulator --show-sdk-path)
xcrun --sdk iphonesimulator swiftc -parse-as-library -O \
  -target arm64-apple-ios18.0-simulator \
  -sdk "$sdk" \
  "$here/Probe.swift" -o "$stage/probe"
xcrun simctl spawn "$DUI_IOS_UDID" "$stage/probe" "$out"
rm -f /tmp/ios-control-causes-uitest.json
set +e
xcodebuild test \
  -project "$here/uitest/TapHost.xcodeproj" \
  -scheme TapHost \
  -destination "platform=iOS Simulator,id=$DUI_IOS_UDID" \
  -derivedDataPath "$stage/dd" \
  -only-testing:TapHostUITests/TapTests/testDispatch \
  -parallel-testing-enabled NO \
  CODE_SIGNING_ALLOWED=NO \
  > "$out/uitest.log" 2>&1
uitest_status=$?
set -e
if [ -f /tmp/ios-control-causes-uitest.json ]; then
  cp /tmp/ios-control-causes-uitest.json "$out/uitest.json"
fi
xcrun simctl uninstall "$DUI_IOS_UDID" sh.dui.ios-control-causes || true
swiftc -O "$here/score.swift" -o "$stage/score"
"$stage/score" "$out" "$out"
{
  echo "device=$DUI_IOS_DEVICE"
  echo "runtime=$DUI_IOS_RUNTIME"
  echo "udid=$DUI_IOS_UDID"
  echo "arch=$arch"
  echo "cpu=$brand"
  echo "uitest_status=$uitest_status"
  sw_vers
  xcodebuild -version
} > "$out/environment.txt"
rm -rf "$stage"
if [ "$uitest_status" -ne 0 ] && [ ! -f "$out/uitest.json" ]; then
  echo "UI test failed and wrote no JSON. See $out/uitest.log" >&2
  exit "$uitest_status"
fi
