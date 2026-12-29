#!/bin/bash
set -euo pipefail
out=${1:?scratch directory}
sed -e '/^func textKit(/,$d' -e '/try Data(bytes:/s/try Data(bytes: ctx.data!, count: \(.*\))/try NSData(bytes: ctx.data!, length: \1).compressed(using: .zlib)/' \
    -e 's/\.rgba"/.deflate"/' .github/pr-evidence/appkit-ticks/typography.swift > "$out/main.swift"
cat .github/pr-evidence/apple-glyphs/Glyphs.swift >> "$out/main.swift"
xcrun --sdk macosx swiftc "$out/main.swift" -o "$out/glyphs"
