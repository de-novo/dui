#!/bin/sh
# Isolated Robolectric run. Reuses the installed SDK and a copied Gradle cache.
# Does not write license files, run sdkmanager, publish a port, or start a VM.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
out=$here/evidence
mkdir -p "$out"
export ANDROID_HOME=${ANDROID_HOME:-/home/user/android-sdk}
export ANDROID_SDK_ROOT="$ANDROID_HOME"
export FIELD_INDEPENDENT_OUT="$out"
export JAVA_HOME=${JAVA_HOME:-/tmp/temurin21}
export PATH="$JAVA_HOME/bin:${NODE_BIN:-/home/user/.nvm/versions/node/v24.22.1/bin}:$PATH"
if [ -z "${GRADLE_USER_HOME:-}" ]; then
  export GRADLE_USER_HOME=/home/user/scratch/field-independent-gradle
fi
if [ ! -d "$GRADLE_USER_HOME/caches" ] && [ -d /tmp/android-list-nav-independent-gradle/caches ]; then
  mkdir -p "$GRADLE_USER_HOME"
  cp -a /tmp/android-list-nav-independent-gradle/. "$GRADLE_USER_HOME/"
fi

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

if [ ! -x "$JAVA_HOME/bin/java" ]; then
  echo "JDK missing at $JAVA_HOME" >&2
  exit 2
fi
if [ ! -d "$ANDROID_HOME/platforms" ]; then
  echo "ANDROID_HOME platforms missing at $ANDROID_HOME" >&2
  exit 2
fi
printf 'sdk.dir=%s\n' "$ANDROID_HOME" > "$here/local.properties"

gradle_bin() {
  if [ -x /tmp/gradle-8.12/bin/gradle ]; then
    /tmp/gradle-8.12/bin/gradle "$@"
    return
  fi
  command gradle "$@"
}

{
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  uname -a
  "$JAVA_HOME/bin/java" -version
  echo "JAVA_HOME=$JAVA_HOME"
  echo "ANDROID_HOME=$ANDROID_HOME"
  echo "GRADLE_USER_HOME=${GRADLE_USER_HOME:-unset}"
  echo "platforms=$(ls "$ANDROID_HOME/platforms" 2>/dev/null || true)"
  echo "emulator=$(command -v emulator || true)"
  echo "kvm=$(ls -l /dev/kvm 2>/dev/null || echo absent)"
  node -v
  node --test "$here/plan.test.mjs"
  node "$here/plan.mjs" "$out/plan.json"
  gradle_bin --version
} > "$out/host.txt" 2>&1

cd "$here"
set +e
gradle_bin --no-daemon --offline --console=plain testDebugUnitTest --tests sh.dui.fieldreplay.IndependentTest > "$out/gradle-run.log" 2>&1
code=$?
if [ "$code" -ne 0 ] && grep -E -q "No cached version|Could not resolve|offline mode" "$out/gradle-run.log"; then
  echo "offline_exit=$code" >> "$out/host.txt"
  gradle_bin --no-daemon --console=plain testDebugUnitTest --tests sh.dui.fieldreplay.IndependentTest > "$out/gradle-run-online.log" 2>&1
  code=$?
  echo "gradle_mode=online-retry" >> "$out/host.txt"
else
  echo "gradle_mode=$([ "$code" -eq 0 ] && echo offline || echo offline-failed)" >> "$out/host.txt"
fi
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

cd "$out"
find . -type f ! -name 'sha256sum.txt' -print0 | sort -z | xargs -0 sha256sum > sha256sum.txt
sha256sum -c sha256sum.txt
exit "$code"
