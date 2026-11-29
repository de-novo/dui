#!/bin/sh
# Grid source measurement. Uses the installed SDK only. Does not download platforms or accept a license.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
if [ "$#" -gt 1 ] || { [ "$#" -eq 1 ] && [ "$1" != --plan-only ]; }; then
  echo "usage: $0 [--plan-only]" >&2
  exit 2
fi
scratch=$(CDPATH= cd -- "${TMPDIR:-/tmp}" && pwd)
out=$(mktemp -d "$scratch/dui-grid-source.XXXXXXXX")
printf 'Grid output: %s\n' "$out"
node --test "$here/plan.test.mjs" > "$out/plan-test.txt" 2>&1
node "$here/plan.mjs" "$out/plan.json"
if [ "${1:-}" = --plan-only ]; then
  exit 0
fi
if [ -z "${JAVA_HOME:-}" ]; then
  if [ -x /tmp/temurin21/bin/java ]; then
    export JAVA_HOME=/tmp/temurin21
  elif [ -d /usr/lib/jvm/java-21-openjdk-amd64 ]; then
    export JAVA_HOME=/usr/lib/jvm/java-21-openjdk-amd64
  elif [ -d /usr/lib/jvm/java-17-openjdk-amd64 ]; then
    export JAVA_HOME=/usr/lib/jvm/java-17-openjdk-amd64
  fi
fi
if [ -n "${JAVA_HOME:-}" ]; then
  export PATH="$JAVA_HOME/bin:$PATH"
fi
if [ -z "${ANDROID_HOME:-}" ]; then
  if [ -n "${ANDROID_SDK_ROOT:-}" ]; then
    export ANDROID_HOME="$ANDROID_SDK_ROOT"
  elif [ -d /home/user/android-sdk ]; then
    export ANDROID_HOME=/home/user/android-sdk
  fi
fi
export GRID_SOURCE_OUT="$out"
if [ -x /tmp/gradle-9.3.1/bin/gradle ]; then
  gradle=/tmp/gradle-9.3.1/bin/gradle
else
  gradle=$(command -v gradle)
fi

{
  echo "date=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  uname -a
  java -version
  echo "gradleBin=$gradle"
  "$gradle" -v | sed -n '1,16p'
  echo "ANDROID_HOME=${ANDROID_HOME:-unset}"
  echo "platforms=$(ls "${ANDROID_HOME:-/home/user/android-sdk}/platforms" 2>/dev/null | tr '\n' ' ')"
  echo "buildTools=$(ls "${ANDROID_HOME:-/home/user/android-sdk}/build-tools" 2>/dev/null | tr '\n' ' ')"
  echo "JAVA_HOME=${JAVA_HOME:-unset}"
  echo "sdkDownload=false"
} > "$out/host.txt" 2>&1

cd "$here"
set +e
"$gradle" --no-daemon --console=plain testDebugUnitTest --tests sh.dui.gridsource.GridSourceTest > "$out/gradle.txt" 2>&1
status=$?
set -e
echo "$status" > "$out/gradle-exit.txt"
echo "gradle_exit=$status"
if [ "$status" -ne 0 ]; then exit "$status"; fi
node -e '
  const fs = require("node:fs");
  const result = JSON.parse(fs.readFileSync(process.argv[1], "utf8"));
  if (result.status !== "recorded") {
    console.error("Grid capture incomplete:", result.status, result.errors);
    process.exitCode = 1;
  }
' "$out/results.json"
