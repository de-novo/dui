#!/bin/sh
# One isolated Robolectric run. Reuses the installed SDK. Does not write license files,
# run sdkmanager, publish a port, or copy Gradle caches.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
out=$here/evidence
mkdir -p "$out/frames"
export GRADLE_USER_HOME=${GRADLE_USER_HOME:-/tmp/android-list-nav-independent-gradle}
export ANDROID_HOME=${ANDROID_HOME:-/home/user/android-sdk}
export ANDROID_SDK_ROOT="$ANDROID_HOME"
export LISTNAV_OUT="$out"

license_stamp() {
  if [ -d "$ANDROID_HOME/licenses" ]; then
    find "$ANDROID_HOME/licenses" -type f -print | sort | while read -r file; do
      wc -c "$file"
    done
  else
    echo absent
  fi
}
licenses_before=$(license_stamp)

java_major() {
  "$1/bin/java" -version 2>&1 | sed -n 's/.* version "\([0-9][0-9]*\).*/\1/p' | head -1
}
JAVA_HOME=""
for candidate in /usr/lib/jvm/java-21-openjdk-amd64 /usr/lib/jvm/java-17-openjdk-amd64 /tmp/temurin21 /home/user/temurin21; do
  if [ -x "$candidate/bin/java" ]; then
    major=$(java_major "$candidate")
    if [ "${major:-0}" -ge 17 ]; then
      JAVA_HOME=$candidate
      break
    fi
  fi
done
if [ -z "$JAVA_HOME" ]; then
  arch=$(uname -m)
  case "$arch" in
    aarch64|arm64) jarch=aarch64 ;;
    *) jarch=x64 ;;
  esac
  echo "downloading Temurin 21 $jarch"
  curl -fsSL -o /tmp/temurin21.tar.gz "https://api.adoptium.net/v3/binary/latest/21/ga/linux/$jarch/jdk/hotspot/normal/eclipse?project=jdk"
  mkdir -p /tmp/temurin21
  tar -xzf /tmp/temurin21.tar.gz -C /tmp/temurin21 --strip-components=1
  JAVA_HOME=/tmp/temurin21
fi
export JAVA_HOME
export PATH="$JAVA_HOME/bin:$PATH"

if [ ! -d "$ANDROID_HOME/platforms" ]; then
  echo "ANDROID_HOME platforms missing at $ANDROID_HOME" >&2
  exit 2
fi
printf 'sdk.dir=%s\n' "$ANDROID_HOME" > "$here/local.properties"

gradle_bin() {
  if command -v gradle >/dev/null 2>&1; then
    command gradle "$@"
    return
  fi
  if [ ! -x /tmp/gradle-8.12/bin/gradle ]; then
    curl -fsSL -o /tmp/gradle-8.12-bin.zip https://services.gradle.org/distributions/gradle-8.12-bin.zip
    unzip -q /tmp/gradle-8.12-bin.zip -d /tmp
  fi
  /tmp/gradle-8.12/bin/gradle "$@"
}

{
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  uname -a
  "$JAVA_HOME/bin/java" -version
  echo "JAVA_HOME=$JAVA_HOME"
  echo "ANDROID_HOME=$ANDROID_HOME"
  echo "GRADLE_USER_HOME=$GRADLE_USER_HOME"
  echo "platforms=$(ls "$ANDROID_HOME/platforms" 2>/dev/null || true)"
  echo "emulator=$(command -v emulator || true)"
  echo "kvm=$(ls -l /dev/kvm 2>/dev/null || echo absent)"
  echo "node=$(command -v node || true)"
  node -v
  node "$here/plan.mjs" "$out/plan.json"
  gradle_bin --version
} > "$out/host.txt" 2>&1

cd "$here"
set +e
gradle_bin --no-daemon --console=plain testDebugUnitTest --tests sh.dui.listnav.IndependentTest
code=$?
set -e
licenses_after=$(license_stamp)
{
  echo "gradle_exit=$code"
  if [ "$licenses_before" = "$licenses_after" ]; then
    echo "license_files_changed=no"
  else
    echo "license_files_changed=yes"
  fi
  echo "date_done=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
} >> "$out/host.txt"
exit "$code"
