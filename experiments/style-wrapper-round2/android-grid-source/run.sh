#!/bin/sh
# Grid source measurement. Uses the installed SDK only. Does not download platforms or accept a license.
set -eu
here=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
out=$here/evidence
mkdir -p "$out"
if [ -x /tmp/temurin21/bin/java ]; then
  export JAVA_HOME=/tmp/temurin21
elif [ -d /usr/lib/jvm/java-21-openjdk-amd64 ]; then
  export JAVA_HOME=/usr/lib/jvm/java-21-openjdk-amd64
elif [ -d /usr/lib/jvm/java-17-openjdk-amd64 ]; then
  export JAVA_HOME=/usr/lib/jvm/java-17-openjdk-amd64
fi
if [ -n "${JAVA_HOME:-}" ]; then
  export PATH="$JAVA_HOME/bin:$PATH"
fi
if [ -d /home/user/android-sdk ]; then
  export ANDROID_HOME=/home/user/android-sdk
  export ANDROID_SDK_ROOT="$ANDROID_HOME"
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
  node --test "$here/plan.test.mjs"
  node "$here/plan.mjs" "$out/plan.json"
} > "$out/host.txt" 2>&1

cd "$here"
set +e
"$gradle" --no-daemon --console=plain testDebugUnitTest --tests sh.dui.gridsource.GridSourceTest > "$out/gradle.txt" 2>&1
status=$?
set -e
echo "$status" > "$out/gradle-exit.txt"
echo "gradle_exit=$status"
exit "$status"
