#!/bin/sh
# Clip isolation measurement. Does not touch experiments/style-wrapper-round2/android.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
out=$here/evidence
mkdir -p "$out"
export JAVA_HOME=${JAVA_HOME:-/usr/lib/jvm/java-21-openjdk-amd64}
export PATH="$JAVA_HOME/bin:$PATH"
export ANDROID_HOME=${ANDROID_HOME:-/home/user/android-sdk}
export ANDROID_SDK_ROOT="$ANDROID_HOME"
export CLIP_OUT="$out"

{
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  uname -a
  "$JAVA_HOME/bin/java" -version
  gradle -v | sed -n '1,16p'
  echo "ANDROID_HOME=$ANDROID_HOME"
  echo "emulator=$(command -v emulator || true)"
  echo "kvm=$(ls -l /dev/kvm 2>/dev/null || echo absent)"
  echo "plan=$(sha256sum "$here/plan/clip-plan.json")"
} > "$out/host.txt" 2>&1

cd "$here"
gradle --no-daemon --console=plain testDebugUnitTest --tests sh.dui.clipisolate.ClipIsolateTest > "$out/isolate-gradle.txt" 2>&1
gradle --no-daemon --console=plain testDebugUnitTest --tests sh.dui.clipisolate.ClipHostStudyTest > "$out/study-gradle.txt" 2>&1
