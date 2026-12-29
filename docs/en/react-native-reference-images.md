English | [简体中文](../zh-CN/react-native-reference-images.md) | [한국어](../ko/react-native-reference-images.md)

# React Native image inputs and stored output

[Original references](react-native-reference.md) · [File summaries](../evidence/react-native/0.89.1/reference/png.tsv) · [Measured patches](../evidence/react-native/0.89.1/reference/images.tsv) · [Image API](https://reactnative.dev/docs/image)

`rgba` is an exact byte selection, with `!` for exclusion. `fromY` is inclusive, `untilY` exclusive. Bounds enclose the selected pixels. `rectValues` and the rectangle digest cover every pixel inside those bounds. No image fetch, app launch, blur operation or color conversion was requested.

<a id="rn100"></a>

## RN100 · Prefetch and blur have separate outcomes

1. [The example](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L973) uses a clock-dependent remote URI retained for a mount. Both statuses start pending. A fulfilled prefetch allows the image to mount. A rejection leaves it absent. Cleanup prevents a late prefetch result from updating this owner. [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/image/ImageLoaderModule.kt#L302) requests a disk prefetch. A later load or error is a separate signal. Check cold, warm, missing, late and superseded sources with pinned bytes and a fixed clock. Keep live network off.
2. [The requested radius](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1002) is `15`. [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageView.kt#L207) converts to pixels, truncates, then uses integer division by `2`. Zero removes that processor. At proposed densities `1` and `3` this yields `7` and `22` respectively. Inspect [processor attachment](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageView.kt#L471). In [iOS Fabric](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L175) a positive radius above the epsilon threshold starts asynchronous work. [Image scale](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/RCTImageBlurUtils.mm#L52) affects the kernel. Compare source replacement before completion and inspect which image finally appears.
3. In [the crop](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/image-blur-prefetch-android.png), the nonwhite band at `[4,68)` by `[23,87)` contains `2059` distinct RGBA values. There is no paired unblurred source at that URI. The amount and cause of blur are `unverified`. Compare the same bytes with radius omitted, zero and nonzero, keeping [size](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1072), crop, decoder and cache state fixed.

<a id="rn101"></a>

## RN101 · Transparent source and opaque composition

[The local asset](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L32) is `1280` × `625`. It contains `320177` fully transparent, `5113` partially transparent and `474710` opaque samples. [The example](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1028) draws it over [a solid gray background](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1326). Its style name can suggest a checkerboard. The declared color is `#cccccc` with padding `4`. Within the `80` × `80` region starting at `(0,31)`, `3331` pixels match that gray exactly. All stored output pixels are opaque.

Keep the input alpha plane, [resize selection](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L304), clipping and resolved background. Compare transparent and partially covered edges with a second background and a no-image control. The stored composite cannot recover the original alpha at an arbitrary pixel.

<a id="rn102"></a>

## RN102 · A loaded image can lose color distinctions

- [The inline source](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L52) has `17` distinct RGBA values, the `kCGColorSpaceDisplayP3` ICC name and `cICP` bytes `12,13,0,1`. In [the stored crop](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/image-wide-gamut-android.png), all `4096` samples in `[86,150)` by `[183,247)` are `#ff0000ff`. The crop contains neither `iCCP` nor `cICP`. These facts do not identify the lossy step. [The adjacent image](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1041) has a different source, so it cannot serve as an identical-content color control.
- [Android wide color](https://developer.android.com/training/wide-color-gamut) depends on capability and window configuration. The [activity declaration](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/android/app/src/main/AndroidManifest.xml#L67) supplies no explicit wide-color request there. Check the merged manifest and actual window, decoded bitmap, destination format, display, capture API and output profile before attributing loss. [Load assertions](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/image-wide-gamut.yml#L31) do not compare color. Use equivalent tagged sources, retain unconverted samples and compare again in a declared color space.

<a id="rn103"></a>

## RN103 · Missing data and stale completion

[`blurRadius`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L191) is a component input. The [pinned dui style registry](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/rules/input/native.v1.json#L22673) includes image sizing and tint mappings but no direct React Native entry for this prop. Do not assume a general filter models an image-only effect or an RGBA tuple preserves a profile. Track the source, decoded identity, alpha convention, color information, effect stage, owner state and any missing evidence separately.

Compare initial placeholder, resolved, error, source replacement and unmount. Deliver an earlier result after a later one in an isolated future check. Preserve the selected state's bounds. Reject stale verification. If a required resource is absent, show the gap. Where drawing is impossible report `unrenderable` with the reason. Keep any missing independent comparison `unverified`.
