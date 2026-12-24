#!/bin/sh
# Downloads layoutlib, the renderer of Android Studio's layout preview, and unpacks what the host
# needs into a folder: about 190 MB to load and 420 MB on disk. It needs no Android SDK, no
# emulator and no licence to accept: layoutlib and its tools are under the Apache License 2.0,
# and kxml2 is under a BSD style licence. dui neither ships nor links any of it.
#   setup.sh ROOT          DUI_LAYOUTLIB_NATIVE names another machine than mac-arm, such as linux
set -eu
root=$1 native=${DUI_LAYOUTLIB_NATIVE:-mac-arm}
google=https://dl.google.com/dl/android/maven2 central=https://repo1.maven.org/maven2
layoutlib=17.1.1 tools=32.5.3
mkdir -p "$root/jars" "$root/platform" "$root/fonts"

# load URL [SHA256]: a file that is there with the right sum stays.
load() {
  file=$root/jars/$(basename "$1")
  [ -f "$file" ] || curl -fsSL --retry 2 -o "$file" "$1"
  [ -z "${2:-}" ] || echo "$2  $file" | shasum -a 256 -c - >/dev/null || { echo "$file has another sum" >&2; rm -f "$file"; exit 1; }
}
android=$google/com/android/tools
load $android/layoutlib/layoutlib/$layoutlib/layoutlib-$layoutlib.jar 2b1b06df7dba7d448023305afcef7a97652a17dc3e0f531d61f01e652ce50bb1
load $android/layoutlib/layoutlib-resources/$layoutlib/layoutlib-resources-$layoutlib.jar 8f117f5251016bb9587dda957940f48a3578c95c6249db278e5dbb7fa197a942
case $native in mac-arm) sum=fa907677f66635b6c348b9e35764e6ea7f1a620489eb49d08de3e269e3a419f3 ;; linux) sum=d5052615b36422dab8e9cc4f20885295f45d2793f6652b3ab049092aa06ec0df ;; *) sum= ;; esac
load $android/layoutlib/layoutlib-runtime/$layoutlib/layoutlib-runtime-$layoutlib-$native.jar $sum
load $android/layoutlib/layoutlib-api/$tools/layoutlib-api-$tools.jar 24d9d0877a956ebd6e586640147bc6bd52ce904f0e6ab740be0899271e354543
load $android/sdk-common/$tools/sdk-common-$tools.jar 1c31ae4dad5fd22d6cabc938cbd24a4842c133cd2452f9daf8ca32489c909b09
load $android/common/$tools/common-$tools.jar 5afc610d5f939fd47204da82a45974c38c6c72ce697059c1418ec65077236aea
load $android/ninepatch/$tools/ninepatch-$tools.jar 7d1681592cef8603d8eae1606907a3285a502b0b47f85f366d5a95a09ed7244f
load $central/net/sf/kxml/kxml2/2.3.0/kxml2-2.3.0.jar f264dd9f79a1fde10ce5ecc53221eff24be4c9331c830b7d52f2f08a7b633de2
load $central/com/google/guava/guava/33.4.0-jre/guava-33.4.0-jre.jar b918c98a7e44dbe94ebd9fe3e40cddaadb5a93e6a78eb6008b42df237241e538
load $central/com/google/guava/failureaccess/1.0.2/failureaccess-1.0.2.jar 8a8f81cf9b359e3f6dfa691a1e776985c061ef2f223c9b2c80753e1b458e8064
load $central/org/jetbrains/kotlin/kotlin-stdlib/2.2.10/kotlin-stdlib-2.2.10.jar 9c67cc79efd6b9215b49d2a4308f5f3433537376c7c88e89bdd6729bd096e61a
load $central/org/jetbrains/annotations/23.0.0/annotations-23.0.0.jar 7b0f19724082cbfcbc66e5abea2b9bc92cf08a1ea11e191933ed43801eb3cd05

unzip -qo "$root/jars/layoutlib-runtime-$layoutlib-$native.jar" -d "$root/platform"
unzip -qo "$root/jars/layoutlib-resources-$layoutlib.jar" 'res/*' -d "$root/platform"
# The font the comparison draws our pictures with is the one Android sets its texts in.
cp "$root/platform/data/fonts/Roboto-Regular.ttf" "$root/fonts/"
echo "layoutlib $layoutlib is in $root"
