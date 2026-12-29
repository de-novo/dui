#!/bin/bash
set -eu
out=${1:?provide a scratch directory}
here=.github/pr-evidence/apple-safe
sed '/^func capture(/,$d' .github/pr-evidence/apple-metrics/reference.swift > "$out/main.swift"
cat "$here/Overlay.swift" >> "$out/main.swift"
xcrun --sdk macosx swiftc "$out/main.swift" -o "$out/overlay"
xcrun --sdk macosx swiftc "$here/Safe.swift" -o "$out/safe"
