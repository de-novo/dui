English | [简体中文](../zh-CN/react-native-visual-tests.md) | [한국어](../ko/react-native-visual-tests.md)

# React Native visual checkpoints and their limits

[UI map](react-native-ui.md) · [Catalog](react-native-catalog.md) · [Route checks](react-native-catalog-cases.md) · [Visual checks](react-native-visual-tests.md)

The [upstream visual workflow](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/README.md#L7) uses [an Android emulator](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/.github/workflows/visual-capture-rntester.yml#L56) (Pixel `7`, API `35`) and [an iOS simulator](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/.github/workflows/visual-capture-rntester.yml#L101) (iPhone `17` Pro, iOS `26.2`). These jobs are outside the [default path](react-native-host.md). No devices, workflows, flow commands or app code ran here. The tables describe requested evidence. The run, images for this revision, model conversion and both viewer comparisons remain `unverified`.

<a id="requests"></a>

## From flow to crop

| Lookup | Count | How to interpret |
| --- | --- | --- |
| [Visual requests](../evidence/react-native/0.89.1/catalog/crops.tsv) | 52 | `12` flow files, `37` distinct named targets. `51` shared requests and `1` restricted to iOS yield `103` OS-specific crops. |
| [Visual selectors](../evidence/react-native/0.89.1/catalog/selectors.tsv) | 262 | Platform rows for waits, taps, visibility assertions and crops. Record `54` distinct ID strings. A source match is a candidate only. |
| [Explicit route requests](../evidence/react-native/0.89.1/catalog/routes.tsv) | 123 | `73` visual and `50` functional OS rows. Functional requests include `6` module-only rows. Keep the platform conditions on each request. |
| [Functional flow declarations](../evidence/react-native/0.89.1/catalog/functional.tsv) | 49 | `48` main files. [One file](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/flatlist-maintainvisible.yml#L89) contains a second YAML configuration and command pair. Keep that pair separate. Its execution is unknown. |

Parse each YAML document with positions. Count command declarations under platform guards, once at their source. Keep tags. Do not inline the `3` functional helpers or the [visual helper](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/helpers/open-example.yml#L3). Exclude the guard wrapper from command totals. Direct-link counts omit manual searches. A visual checkpoint starts at the latest launch or previous crop. `order` covers actions in this interval. `allTaps` accumulates from the launch. `waitOrAssert` lists targets in order. A settle request with a timeout provides no timestamp for the final painted frame.

For selectors, inspect literal `testID` values within the selected module and its relative JS dependencies, plus the single-example parent. Keep `204` single literal matches, `32` mutually exclusive parent candidates resolved by [`scrollable`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L84), `10` scroll controls narrowed by the example handler, `12` forwarded labels and `4` text-only checks. `firstSource` identifies the selected source or the start of a forwarding path. Check the mounted tree, active branch, accessibility projection, clipping and uniqueness again.

<a id="rn91"></a>

## RN91 · Find checks missing from the suite list

The `10` suite summaries list `35` example keys. All have a corresponding flow. [The text suite](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/suites/text.md#L3) covers `6`, while [width mode](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/text-width-mode.yml#L6) and [last-line clipping](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/text-last-line-clipping.yml#L6) add `2` further keys. Both wait for content without a separate animation wait before the crop. Compare line ends, baseline, descenders and last visible pixels. A text assertion can succeed while a descender is clipped.

<a id="rn92"></a>

## RN92 · Follow the target through a wrapper

[The text input flow](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/text-input.yml#L44) requests `6` style snapshots with `5` taps. [The example](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/TextInput/TextInputSharedExamples.js#L685) starts at offset `0`. Track `cycle-styles` on the button and `cycle-styles-label` through `textTestID` into [the nested text](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterButton.js#L31). The crop starts below the button. The assertion checks its label outside the crop. Add a sixth tap to verify wraparound and inspect the actual fields, placeholder, multiline clipping and focus after scaling text.

<a id="rn93"></a>

## RN93 · Scroll a sticky header and invert it

[The test](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/scroll-view.yml#L51) selects `invertStickyHeaders` and uses the end and start buttons. [The initial setting](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ScrollView/ScrollViewExample.js#L1279) is `false`. [The toggle](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ScrollView/ScrollViewExample.js#L1297) is a different control and is absent from the tap sequence. Keep these baseline crops. Then propose a separate toggle followed by the same scroll sequence. Compare the active edge, visible header bounds and the first unobscured row. Record actual offsets.

Disambiguate repeated button IDs with the [vertical](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ScrollView/ScrollViewExample.js#L238), [horizontal](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ScrollView/ScrollViewExample.js#L841) or [header](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ScrollView/ScrollViewExample.js#L1291) owner and its ref. Check direction, viewport, content size and actual remaining distance before assigning an endpoint.

<a id="rn94"></a>

## RN94 · Pressed state versus a result after release

- [Touch feedback](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/touchable.yml#L17) requests a tap, assertion and settle before its second crop. Capture press-in, release and the resulting event log separately. Check [event order](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Touchable/TouchableExample.js#L172), highlight and cancellation. A path ending in `pressed` does not prove a held-state frame.
- [The switch test](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L21) changes both controls before checking the pair. Add a checkpoint after the first tap. Compare [indicators](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L20), owner values, thumb positions, track colors and accessible checked states independently. [Disabled controls](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L40) need an attempted action to test refusal. The crop covers only their initial appearance.

<a id="rn95"></a>

## RN95 · Inspect crop boundaries and tolerances

Compare [stacking](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/view.yml#L48), [borders](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/border.yml#L3), [button labels](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/button.yml#L3), [images](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/image.yml#L3) and [transforms](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/transform.yml#L3). Use both full context and crop. Retain ancestor clipping, elevation, occluders, transformed hit regions, scale and asset identity. Missing pixels outside a selected crop remain unknown.

[Upstream defaults](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/config.json#L2) include antialiased pixels, with color threshold `0` and `0` differing pixels allowed. The `3` named transform exceptions use `0.1`, exclude antialiasing and allow up to `100`. [Dimension mismatch](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/.github/workflow-scripts/visual/compare.js#L42) is separate. Pin the policy by ID. Do not transfer those thresholds to dui, resize the reference to hide differences or treat a missing baseline as a pass.

<a id="rn96"></a>

## RN96 · Keep functional baselines separate

[Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/.github/workflows/e2e-android-rntester.yml#L72) and [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/.github/workflows/e2e-ios-rntester.yml#L83) also reference functional flows. [Text width](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/text-width-mode.yml#L21), [Android image blur](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/image-blur-prefetch.yml#L38) and [Android wide gamut](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/image-wide-gamut.yml#L45) use `assertScreenshot` with `thresholdPercentage` of `95`. Retain those `4` stored platform references separately. Check original dimensions, comparison tool, source revision, locale, typeface and device profile. Neither a stored PNG nor the configured percentage supplies measured agreement with the app or the viewer.
