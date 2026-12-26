#!/bin/bash
set -euo pipefail
out=${1:?output directory}
here=.github/pr-evidence/apple-proof
sed '/^func capture(/,$d' .github/pr-evidence/apple-metrics/reference.swift > "$out/main.swift"
cat "$here/Controls.swift" >> "$out/main.swift"
xcrun --sdk macosx swiftc "$out/main.swift" -o "$out/controls"
xcrun --sdk macosx swiftc "$here/Surfaces.swift" -o "$out/surfaces"
xcrun --sdk macosx swiftc "$here/Layers.swift" -o "$out/layers"
