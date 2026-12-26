#!/bin/bash
set -euo pipefail
out=${1:?scratch directory}
p=.github/pr-evidence/apple-lines
# Keep the full RGBA bytes, losslessly compressed in scratch storage.
scaffold() {
  sed -e "$1" -e '/try Data(bytes:/s/try Data(bytes: ctx.data!, count: \(.*\))/try NSData(bytes: ctx.data!, length: \1).compressed(using: .zlib)/' \
      -e 's/\.rgba"/.deflate"/' "$2" > "$out/main.swift"
}
scaffold '/^struct Panel/,$d' .github/pr-evidence/apple-proof/Surfaces.swift
cat "$p/Glass.swift" >> "$out/main.swift"
xcrun --sdk macosx swiftc "$out/main.swift" -o "$out/glass"
scaffold '/^func textKit(/,$d' .github/pr-evidence/appkit-ticks/typography.swift
cat "$p/Lines.swift" >> "$out/main.swift"
xcrun --sdk macosx swiftc "$out/main.swift" -o "$out/lines"
