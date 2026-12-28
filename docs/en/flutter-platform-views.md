English | [简体中文](../zh-CN/flutter-platform-views.md) | [한국어](../ko/flutter-platform-views.md)

# Flutter platform views and model boundaries

[Arguments](flutter-native-arguments.md) · [Android](flutter-android-views.md) · [iOS](flutter-uikit-views.md) · [Textures](flutter-textures.md) · [Scenarios](flutter-native-scenarios.md)

Use Flutter `fd84ba6db81a704a5cc59ea539c3ecc244c930b3` with dui `fdc6ff05ae4fe5a5888e26085f716e6c835c793f`. Associate a source occurrence with a mounted owner, engine, view type, creation attempt and frame. A texture identifier and a platform view identifier belong to different registries. Either may survive multiple frames. Neither is a stable source identity.

## Create and replace

| Boundary | What to compare |
| --- | --- |
| [`AndroidView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L76) · [`UiKitView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L317) | Both require `viewType`. Non-null `creationParams` requires a codec by assertion. Both default to `opaque` hit testing. Android defaults to `Clip.hardEdge` and iOS delegates gesture blocking policy to the plugin by default. Check bounded size, direction and ambient changes independently of factory data. |
| [`getNextPlatformViewId`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L52) | The framework counter starts at 0 and asserts an upper limit of 2147483647 before incrementing. Distinguish the engine target view, native view, platform view instance, render object, layer and optional external texture. A fresh engine or restart can change associations. |
| [Android](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1382) · [iOS](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L283) | Creation parameters are encoded before the outer method call. Both sites construct a byte view from buffer offset 0 and the encoded length. For a custom codec returning a slice beginning at byte 2 of `[9, 8, 1, 2]` with length 2, compare expected `[1, 2]` with the constructed `[9, 8]`. This is a static boundary prediction. Inspect the native factory codec and avoid retaining contents. |
| [`PlatformViewLink`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1273) | If no controller exists the build expands an empty box. Before creation, nonempty layout can trigger `create` when the controller is waiting. The [surface factory](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1289) is cached. Follow `onCreatePlatformView`, callback wiring, first nonempty size, creation reply, surface construction and paint individually. |
| [Replacement](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1308) | Changing `viewType` schedules old disposal and clears the cached surface. This path leaves `_platformViewCreated` unchanged. The [completion](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1329) checks `mounted` but does not compare the callback ID to the current ID. Compare already-created and still-pending replacements, late completion, key change and removal. Visible consequences are unverified. |

## Hit testing, gesture decisions and accessibility


Compare the [platform surface](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L852) and [Darwin branch](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L358) for an in-bounds point. Outside the box neither adds an entry. A positive hit can stop a parent from visiting siblings behind. A hit entry alone gives no gesture win.

| `PlatformViewHitTestBehavior` | Add entry | Return |
| --- | --- | --- |
| `opaque` | `true` | `true` |
| `translucent` | `true` | `false` |
| `transparent` | `false` | `false` |

The [recognizer update](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L824) asserts unique factory types and can skip replacement for an unchanged type set. Try a new factory of the same type and then a different set during a drag. The [pointer cache](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L656) flushes on acceptance and discards on rejection, with a separate rejection callback for a gesture identifier other than 0. Compare the [iOS decision](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L560) separately.

The [generic render box](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L796) and [Darwin render box](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L395) mark a semantic boundary with `platformViewId` and transparent semantics hit testing. Verify exposed native descendants, traversal, focus, actions and transforms independently. Never infer a native role or label from the factory name.

## Map only supported evidence

| Stage | dui decision proposal |
| --- | --- |
| [Declaration](https://github.com/de-novo/dui/blob/fdc6ff05ae4fe5a5888e26085f716e6c835c793f/crates/dui-core/src/source_model/tree.rs#L269) | Preserve the source site, parent branch, slot, key, declared constraints and factory reference where representable. A [style layer](https://github.com/de-novo/dui/blob/fdc6ff05ae4fe5a5888e26085f716e6c835c793f/crates/dui-core/src/source_model/tree.rs#L594) records a style operation. It carries no platform registry or engine handle. |
| [Observation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1024) | Correlate box, transforms, clipping, paint order, focus, semantics, creation and disposal. Trace [scene placement](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/compositing.dart#L1057) separately from a native frame. A channel fixture and Flutter layer can demonstrate a requested rectangle without showing native content. |
| [Conversion](flutter-conversion.md) | A common representation for externally composed content would need an occurrence, bounds, transforms, clip, stack order, lifetime, producer class and evidence state. Track missing interaction, lifecycle and accessibility concepts separately. Reserve `unmodeledStyle` for actual unresolved vocabulary gaps in winning style facts. |
| [Rendering](https://github.com/de-novo/dui/blob/fdc6ff05ae4fe5a5888e26085f716e6c835c793f/crates/dui-core/src/source_model/tree.rs#L830) | Render representable surrounding geometry through the model. Use a labeled placeholder with a location and reason for unresolved content. A placeholder alone carries no measured rectangle. Keep actual system sheets, maps, cameras, ads and video frames absent unless independently supplied. |
| [Verification](https://github.com/de-novo/dui/blob/fdc6ff05ae4fe5a5888e26085f716e6c835c793f/crates/dui-core/src/model/capture/cell.rs#L30) | Keep missing confirmation `unverified`. If the target cell cannot be drawn use `unrenderable` with a reason and [no image blob](https://github.com/de-novo/dui/blob/fdc6ff05ae4fe5a5888e26085f716e6c835c793f/crates/dui-core/src/model/capture/cell.rs#L113). Distinguish a visible shell with an unresolved region from a wholly undrawable cell. A native view ID must never trigger a renderer-side plugin call. |
