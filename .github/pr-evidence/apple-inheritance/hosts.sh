#!/bin/bash
set -euo pipefail
out=${1:?output directory}
proof=.github/pr-evidence/apple-inheritance
reference=.github/pr-evidence/apple-metrics/reference.swift
xcrun --sdk macosx swiftc "$reference" -o "$out/alignment"
sed '/^func capture(/,$d' "$reference" > "$out/main.swift"
cat "$proof/Placement.swift" >> "$out/main.swift"
xcrun --sdk macosx swiftc "$out/main.swift" -o "$out/placement"
