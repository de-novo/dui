#!/bin/bash
set -euo pipefail
out=${1:?output directory}
tool=${2:?path to draw-models}
proof=.github/pr-evidence/apple-inheritance
sed '/^func textKit(/,$d' .github/pr-evidence/appkit-ticks/typography.swift > "$out/Title.swift"
cat "$proof/Leading.swift" >> "$out/Title.swift"
xcrun --sdk macosx swiftc "$out/Title.swift" -o "$out/leading"
node "$proof/leading.mts" "$tool" "$out"
