English | [简体中文](../zh-CN/react-native-reference.md) | [한국어](../ko/react-native-reference.md)

# React Native stored reference crops

[UI map](react-native-ui.md) · [How the requests differ](react-native-visual-tests.md#requests) · [Text width](react-native-reference-text.md) · [Image effects](react-native-reference-images.md)

The pinned [RNTester sources](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L3) include `4` PNG references for [functional checks](react-native-visual-tests.md). They contain `605338` pixels. Their bytes, dimensions and visible marks are inspectable. Their original build, device, fonts, exact capture revision and correspondence to a current launch are `unverified`. No native app, test flow, simulator, emulator or viewer ran.

| Stored crop | Pixel dimensions | Inspect | Remains unknown |
| --- | --- | --- | --- |
| [Text, iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/text-width-mode-ios.png) | 960 × 489 | A narrower second background in the lower row. | Full third item and lower boundary. |
| [Text, Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/text-width-mode-android.png) | 238 × 172 | The third background enters the crop in the lower row. | Complete upper row width and third item. |
| [Prefetch, Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/image-blur-prefetch-android.png) | 238 × 110 | Success labels and a nonwhite image region. | Fetched bytes, cache hit and unblurred control. |
| [Color, Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/image-wide-gamut-android.png) | 238 × 289 | An opaque gray-backed composition and a uniform red patch. | Original display gamut and where color differences disappeared. |

<a id="read"></a>

## Recheck the files

1. Use [the file table](../evidence/react-native/0.89.1/reference/png.tsv). `tester/` means `packages/rn-tester/` at `83347d9dad0e9049beaa0ed77826832534af0bc2`. `crop` is a stored screenshot and `input` is a bundled or inline image. The inline digest covers decoded file bytes without the data URL prefix. Do not fetch any remote source. For dui comparisons use `b12b2fe853588a214c1574288ebd37ba506077f3`.
2. Check signature, chunk boundaries and checksums against [the PNG specification](https://www.w3.org/TR/png-3/). Record the set of chunk names. Hash original bytes, decompressed ICC profile if present and decoded RGBA rows separately with SHA-256. Decode at stored size, top to bottom, `8` bits per channel, straight alpha, no requested color conversion. FFmpeg and ImageMagick produced identical RGBA bytes for all `6` files. This checks sample decoding only.
3. Use pixel coordinates from the top left. Include `x0` and `y0` and exclude `x1` and `y1`. Record contact with the crop edge. Preserve a full-context capture, crop origin, status and navigation bars, viewport, device scale, text scale, environment and state separately in any new comparison. Compare on the same OS before interpreting differences between OSes.
