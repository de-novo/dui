#!/usr/bin/env bash
# Stream only the precompiled Compose inputs and Kotlin compiler cache.
# Run on the machine holding the installed Android and Gradle caches.
set -euo pipefail
cd "${1:?expected directory containing android-host and compose-host}"
cache=compose-host/gradle-home/caches/modules-2
export COPYFILE_DISABLE=1
tar -cf - android-host/compose/{classes,numbers.txt} android-host/compose/files/*.jar \
  android-host/compose/libraries/*/classes.jar android-host/compose/libraries/*/res \
  "$cache"/metadata-2.107 "$cache"/files-2.1/{org.jetbrains,org.jetbrains.kotlin*,com.google.code.gson,com.google.errorprone,com.google.guava,org.jspecify,org.sonatype.oss}
