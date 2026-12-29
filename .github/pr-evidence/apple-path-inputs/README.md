# Apple path declarations

The 26.5 SDK inventories give 33 records for 20 newly linked input names and
eight enum cases. Five AppKit properties occur in both the Objective-C header
and the Swift symbol graph. [sdk.tsv](sdk.tsv) preserves both identities.
The input names reach 24 input/property pairs because each trim and dash call
writes two properties.

[Paths.swift](Paths.swift) exercises the SDKs offscreen. Run from this directory
on Apple silicon with the macOS and iPhoneOS 26.5 SDKs installed.

```sh
out=$(mktemp -d)
xcrun --sdk macosx swiftc -swift-version 6 Paths.swift -o "$out/AppKitPaths"
"$out/AppKitPaths"
xcrun --sdk iphoneos swiftc -swift-version 6 -target arm64-apple-ios26.0 -typecheck Paths.swift
sdk=$(xcrun --sdk macosx --show-sdk-path)
xcrun --sdk macosx swiftc -swift-version 6 -target arm64-apple-ios26.0-macabi \
  -Fsystem "$sdk/System/iOSSupport/System/Library/Frameworks" Paths.swift -o "$out/UIKitPaths"
"$out/UIKitPaths"
```

The AppKit and Mac Catalyst runs returned the following results. The iOS
device SDK check covered compilation only. No iOS runtime was used.

- The rectangle starts at (3, 4), proceeds to (43, 4), (43, 36) and
  (3, 36), then closes. SwiftUI's ellipse and UIKit's oval start at (43, 20)
  and use four cubic curves followed by a close. The conversion uses the
  model's existing quarter-arc approximation. It preserves the starting point
  and winding, with small floating-point differences in the control points.
- AppKit's oval starts near (37.1421, 8.6863) and has no closing element.
  Rounded rectangles also have different outlines across these SDKs. These
  constructors remain open. The resolved CGPath can still supply the elements.
- Trimming a 100-point horizontal line from 0.25 to 0.75 gave an origin of
  (25, 0) and a width of 50. Both arguments must be supplied. Reversed or
  out-of-range fractions remain unresolved.
- The first dash call read back [2, 5, 3] with phase -1, the second read
  [3, 4] with phase 6 from a three-element buffer, and the empty call
  cleared the list and returned phase 0. The converter rejects incomplete
  calls and invalid counts before writing either property. The probe never
  asks an SDK to read beyond a buffer.
- AppKit round-tripped the three cap styles, three join styles and two
  winding rules. Both hosts retained a line width of 3 and a miter limit of 6.

The conversion accepts only resolved local coordinates with a downward y axis.
UIKit supplies this convention. macOS facts must supply it explicitly. CGPath
facts carry absolute move, line, quadratic, cubic and close operations. Missing
geometry, implicit defaults and strings with path source stay unresolved.
