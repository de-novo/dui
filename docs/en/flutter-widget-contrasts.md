English | [简体中文](../zh-CN/flutter-widget-contrasts.md) | [한국어](../ko/flutter-widget-contrasts.md)

# Flutter widget arguments missing from direct examples

[Scenarios](flutter-widget-runs.md) · [All positions](../evidence/flutter/3.50.4/contrasts/axes.tsv) · [Comparison values](../evidence/flutter/3.50.4/contrasts/pairs.tsv) · [Input checks](flutter-widget-roles.md)

Start with `TextFormField.maxLines`. The samples omit it 147 times and pass `null` 2 times. None specifies a line count. Compare a second line before drawing conclusions about height or scrolling.

[dui `f45cfbbd0`](https://github.com/de-novo/dui/tree/f45cfbbd0b40964e1c117914a456e1a94e89741a) · Flutter `3.50.4` · Dart `3.14.4` · analyzer `14.8.0` · [#2033](https://github.com/de-novo/dui/issues/2033)

## Read the missing combinations

Join `input` to the [formal argument](flutter-input-paths.md), `case` to the [entry](../evidence/flutter/3.50.4/ui/entries.tsv) and sites to the [source file](../evidence/flutter/3.50.4/sources.tsv). Use the exact named constructor. The 696 public constructors of widgets and companions have 7,526 positions. The framework scope `WC45295` adds no public call. Count direct test, example and SDK expressions only. An expression may evaluate to null.

| `missing` | Positions | Missing comparison |
| --- | --- | --- |
| `V` | 2,052 | No expression other than literal null. 1,990 omitted in every call, 60 across 10 constructors with no direct call, 2 with only null supplies. |
| `O` | 189 | Optional with no omitted example. 149 always supplied plus 40 in uncalled constructors. Never omit a required argument. |
| `N` | 4,979 | Of 5,065 positions accepting a null literal, 86 have one. Try null separately, including 45 required positions lacking that sample. A later assertion may reject the call. |
| `T` | 7 | Bind the required radio value to its actual generic type. Check nullability with that type and the enclosing group. |
| `-` | 1,954 | All applicable argument forms appear. No claim about evaluation, reachability or visible results. |

Letters can overlap. A total of 5,572 positions in 691 constructors need a comparison. The 2,201 with `V` or `O` span 557 constructors and 66 checks. The other 3,364 need only `N` and 7 need `T`. The pairs file gives two proposed inputs for each of the 2,201. Keep `givenAt`, `omittedAt` and the original [call records](flutter-widget-runs.md) for the controls. `given` includes `nulls`.

## Compare the two null-only supplies

**`lineLimit` · [`sdk26851.27`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L139-L207)** — Fix width, focus and font. With `expands` and `obscureText` false and `minLines` null, enter three short lines. Compare omission (1), explicit 1, 2 and `null`. Capture visible lines, caret, scroll offset and field bounds after each edit. Repeat at double text scale. With `expands` true both line limits must be null. With obscuring enabled the maximum must be 1. Probe 0 and a minimum above the maximum only as assertion controls.

**`collapse` · [`sdk39258.10`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L576-L604)** — 8 omissions and 3 explicit nulls. Dismiss the middle of three keyed rows after confirmation. Null skips the resize controller and calls the dismissal handler after movement. Compare omission (300 ms), explicit 300 ms and 100 ms. At movement end, halfway through resize and completion, record row size, the next row’s offset and callback order. Remove the item in the handler. A rejected dismissal must not enter this path.

## Set up the 10 constructors without direct calls

Supply the 20 required positions first. Choose one optional position at a time from the other 40. Use separate legal owners for controllers and keys.

| Case | Initial state → change → inspection |
| --- | --- |
| [`WC02406`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/adaptive_text_selection_toolbar.dart#L147-L161) · [`WC08281`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/adaptive_text_selection_toolbar.dart#L157-L173) | With [selectable content](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L302-L342), collapse the selection, then select a range. Copy needs a range. Select all follows content. Material requires the `onShare` argument but accepts null. A non-null callback adds Share before Select all for a range on Android. iOS suppresses it. Cupertino supplies null internally. Check anchors and actual button actions. |
| [`WC42736`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overlay.dart#L1897-L1907) | Show a portal inside nested overlays. The named constructor targets the root. Move the inner overlay, then hide the portal. Compare clip, stacking and the next hit with a nearest-overlay control. |
| [`WC45704`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L501-L522) | Set maximum extent 100, spacing 8 and aspect ratio 1. At widths 216 and 217 the column counts are 2 and 3. Cross extents are 104 and 67. Compare first wrap and next hit. Do not cap each tile to 100 after layout. |
| [`WC45924`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_prototype_extent_list.dart#L143-L160) | Keep children fixed. Change the prototype height from 24 to 48. Compare every visible row and the scroll extent. Repeat with a text prototype at larger scale. |
| [`WC45663` · `WC45672`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L625-L670) | Use the same 3 items with alternating extents 24 and 48. Compare builder and list at offsets 23, 24 and 25. Reorder stable keys and record the builder index callback separately. |
| [`WC38428`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4515-L4538) | Keep a visible child action. Change the properties label, then isolate child exclusion and action blocking. Compare the semantics nodes, action delivery and unchanged paint separately. |
| [`WC41560`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L588-L598) | Toggle visibility with a focused child. The [maintain branch](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L709-L717) preserves space and keeps semantics and interactivity enabled. Measure paint, hit response and focus independently. Compare a normal replacement sliver. |
| [`WC25094`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search.dart#L154-L162) | Use a concrete search delegate with the same query and suggestions. Vary field style and decoration theme in separate runs. Supplying both violates an assertion. Check the search action, hint and suggestion selection apart from OS keyboard output. |

## Select controls without inventing defaults

Use `sampleA` and `sampleB` as design points. Each needs a legal containing tree. Keep `declaration` and [omission behavior](flutter-omitted-inputs.md) separate. For 180 pairs follow `conditions` before supplying neighbors. Check [branches](../evidence/flutter/3.50.4/branches/inputs.tsv) at both the formal argument and receiving field. A matching name alone proves no path.

| Input | Control |
| --- | --- |
| `enum` · `binary` | For 213 enum inputs follow all public [variants](../evidence/flutter/3.50.4/variants.tsv) of the 51 exact owners, retaining deprecations. The proposed two are a starting pair. Repeat booleans under enabled and disabled controls where possible. |
| `measure` · `extent` · `range` | Use logical pixels for geometry, explicit units for time and scale. Keep the [slider](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L253-L262) at 0.5 with a maximum of 1, bound the secondary track by the same range. For [wheel](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L603-L611) perspective test the open lower bound 0 as invalid and 0.01 as valid. Keep [zoom](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L134-L142) minimum finite and positive, maximum at least the minimum and friction positive. |
| `pair` · `count` · `date` | Keep a legal neighboring bound, enough children and matching semantics counts. Center year tests on 2024 and hold time zone fixed. Isolate invalid combinations from visual comparisons. |
| `identity` · `owner` · `callback` | Compare reuse with replacement across rebuilds. Never attach a global key twice. Use the declared callback result type, count entries and compare the next enabled action. Control-only changes need no pixel difference. |
| `state` · `paint` · `text` · `slot` | Fix theme and text scale first. Change the local input, then light to dark, then text scale alone. Preserve direction, local assets and target unless explicitly varied. Check before input, during interaction, at rest and after reset. |

Keep ignored, diagnostic, desktop and unavailable host paths visible in the ledger. Use `protocol` and `scenario` relative to the current language directory. Compare a future official host observation with an independent platform reference, then check model conversion, layout and each renderer separately. No host ran here. No support verdict changed.
