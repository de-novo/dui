## SwiftUI system-font optical sizing

The iOS 26.5 simulator ran SwiftUI ImageRenderer on an M1 Pro running macOS 26.5.2. The reference uses SwiftUI's system font. Controls use the UIKit system font bridged into SwiftUI either directly or after setting its CoreText optical-size variation. The two strings, four sizes (13, 16, 20, 28 pt), regular weight, 1× scale, centered frame, and rendering code were shared. This experiment isolates the native reference behavior. The earlier GPUI result at optical size 21 was a calibration on a different rendering stack.

| SwiftUI candidate | Foreground pixels differing / union | Largest absolute right-edge error |
|---|---:|---:|
| UIKit default | 0 / 10,687 | 0 px |
| Optical size requested at point size | 0 / 10,687 | 0 px |
| Optical size fixed at 21 | 14,208 / 15,891 | 27 px |
| Optical size fixed at 28 | 8,006 / 13,384 | 25 px |

Each width (390×844 and 1440×920) independently produced these counts. The eight single-line samples were scored in fixed 370×48 strips. Foreground means grayscale below 235 in either frame. Differing pixels have a grayscale delta greater than 20. Each comparison plate contains the measured center crop at native resolution.

For point-size requests 13, 16 and 20, CoreText reported optical sizes 17, 17 and 20. At 28 pt it returned no explicit optical-size value, and the rendered reference matched explicit 28. The descriptor JSON for the system row describes its size-matched UIKit probe; the independent SwiftUI system reference is only compared by image. For a future GPUI comparison, use the platform-resolved optical size for each text run as the candidate, and measure tracking/shaping differences separately. This test covers Latin system-font text, regular weight, four sizes and a single simulator runtime.

From this directory with a booted iOS simulator, a scratch directory in STAGE and its UDID in DEVICE:

```sh
xcrun --sdk iphonesimulator swiftc -parse-as-library -O -target arm64-apple-ios18.0-simulator -sdk "$(xcrun --sdk iphonesimulator --show-sdk-path)" Probe.swift -o "$STAGE/probe"
xcrun simctl spawn "$DEVICE" "$STAGE/probe" "$STAGE"
python3 score.py "$STAGE" evidence
cp "$STAGE/descriptor.json" evidence/
```

Scoring requires Pillow. The simulator was shut down after capture.

Repeated on 2026-11-29 KST on the M1 Pro, iPhone 17 Pro simulator, iOS 26.5, with the checked-in probe. Both the per-sample scores and CoreText descriptor JSON matched the archived files byte-for-byte. Scores SHA-256 was `ea76f25adf91c5d7f14ef5995b9c3b0d622e618a953f3020a703602bdb6713f9`. The comparison plates above remain the evidence for this fixture.
