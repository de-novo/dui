#!/usr/bin/env bash
# On the render Mac after extraction, with JAVA_HOME and DUI_GRADLE set.
# The SDK checkout, its jars and the regular Gradle user home stay read-only.
set -euo pipefail
inputs=${1:?absolute path to a private extraction of stage.sh}
jars=${2:?absolute path to installed layoutlib jars}
out=${3:?new absolute directory for SDK and results}
[[ "$inputs" == /* && "$jars" == /* && "$out" == /* && ! -e "$out" ]]
here=.github/pr-evidence/compose-style-controls
export DUI_ANDROID_HOST="$out/host" GRADLE_USER_HOME="$inputs/compose-host/gradle-home"
export DUI_DRAW_FONTS="$DUI_ANDROID_HOST/compose/drawn/fonts"
export ORIGINAL_GRADLE=${DUI_GRADLE:?use the installed Gradle executable}
mkdir -p "$DUI_ANDROID_HOST/"{jars,compose} "$out/bin"
for jar in "$jars"/*.jar;do ln -s "$jar" "$DUI_ANDROID_HOST/jars/";done
printf '#!/bin/sh\necho "Missing offline layoutlib jar" >&2\nexit 1\n' > "$out/bin/curl"
export DUI_GRADLE="$out/bin/offline-gradle"
printf '#!/bin/sh\nexec "$ORIGINAL_GRADLE" --offline --max-workers=2 "$@"\n' > "$DUI_GRADLE"
chmod 700 "$out/bin/curl" "$DUI_GRADLE"
PATH="$out/bin:$PATH" sh scripts/platforms/android-host/setup.sh "$DUI_ANDROID_HOST"
for f in classes numbers.txt files libraries;do
  ln -s "$inputs/android-host/compose/$f" "$DUI_ANDROID_HOST/compose/$f"
done
node "$here/capture.mjs" --compose
node "$here/native-check.mjs" "$DUI_ANDROID_HOST/compose/drawn"
node adapters/render-gpui/scripts/android-lengths/host.mts "$out/android" > "$out/geometry.txt"
diff -qr .github/pr-evidence/android-lengths/source "$out/android"
cmp .github/pr-evidence/android-lengths/geometry.txt "$out/geometry.txt"
echo "Both SDK captures match"
