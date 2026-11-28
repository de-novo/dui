#!/bin/sh
# Render the paired overlay on this machine. Pixel measurement stays here.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
out=$here/evidence
mkdir -p "$out"
export JAVA_HOME=${JAVA_HOME:-/usr/lib/jvm/java-21-openjdk-amd64}
export PATH="$JAVA_HOME/bin:$PATH"
export ANDROID_HOME=${ANDROID_HOME:-/home/user/android-sdk}
export ANDROID_SDK_ROOT="$ANDROID_HOME"
export OVERLAY_OUT="$out"
mkdir -p "$ANDROID_HOME/licenses"
printf '%s\n' '24333f8a63b6825ea9c5514f83c2829b004d1fee' 'd56f5187479451eabf01fb78af6dfcb131a6481e' '24333f8a63b6825ea9c5514f83c2829b004d1fee' > "$ANDROID_HOME/licenses/android-sdk-license"
printf '%s\n' '84831b9409646168bb6196b2672c6865' > "$ANDROID_HOME/licenses/android-sdk-preview-license"
printf 'sdk.dir=%s\n' "$ANDROID_HOME" > "$here/local.properties"

{
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  uname -a
  "$JAVA_HOME/bin/java" -version
  gradle -v | sed -n '1,20p'
  echo "ANDROID_HOME=$ANDROID_HOME"
  echo "emulator=$(command -v emulator || true)"
  echo "adb=$(command -v adb || true)"
  echo "node=$(command -v node || true)"
  echo "kvm=$(ls -l /dev/kvm 2>/dev/null || echo absent)"
  echo "sdk_top=$(find "$ANDROID_HOME" /usr/lib/android-sdk -maxdepth 2 -type d 2>/dev/null | sort | head -40)"
} > "$out/host.txt" 2>&1

if command -v node >/dev/null 2>&1; then
  node "$here/plan.mjs" "$out/plan.json"
else
  cp "$here/frozen-plan.json" "$out/plan.json"
  echo "node absent; copied frozen-plan.json" >> "$out/host.txt"
fi

cd "$here"
gradle --no-daemon --console=plain testDebugUnitTest --tests sh.dui.overlay.OverlayPilotTest
