English | [简体中文](../zh-CN/flutter-traces.md) | [한국어](../ko/flutter-traces.md)

# Flutter evidence traces

For a complete project comparison plan see [the Compass control](flutter-search-model.md) and its [scenarios](flutter-search-scenarios.md).

These four comparisons cover [#2033](https://github.com/de-novo/dui/issues/2033) on the [model baseline](flutter-model.md). They are proposed checks for [#2038](https://github.com/de-novo/dui/issues/2038). The [route discovery and converter paths](flutter-migration.md) remain separate. No result below qualifies a shipped Flutter runtime.

Record the project and SDK revisions, host, build mode, selected screen, source span, declaration and occurrence IDs, part, state, ordered event, constraints, density, direction, locale, theme, text scaler, font files, clock, value and unit, side inputs, effective origin, model version and reference identity for every case. Keep the SDK reference independent from the facts fed to conversion. A comparison loses its claim when one of its controlling inputs changes.


<a id="case-t01"></a>

## T01 · Presentation and removal

| Step | Evidence and rejection conditions |
| --- | --- |
| Declaration | [TextField](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L291) with width omitted, 6 and 10. Fix selection, focus, blink phase, empty text, font, direction and density. Repeat with disabled, dark theme and larger text one at a time. |
| Observation | Compare the argument, [forwarded value](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1727), [EditableText](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L904) and post-layout caret rectangle. The widget default is 2.0, direct [render object](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L317) default 1.0. Do not collapse them. |
| Conversion | Follow `material.TextField.cursorWidth` through `dp` to `caretWidth` on the text part. Keep the Flutter logical value and unit conversion. Missing or unknown unit must stay unexplained until resolved. Compare other [paths](flutter-model.md) sharing the definition with their own defaults. |
| Layout and paint | Compare the layout line, baseline, metrics, content bounds and direction first. [Control text](../../adapters/render-gpui/src/shared/control_text.rs) supplies a first-line position. [Caret painting](../../adapters/render-gpui/src/shared/caret.rs) checks tag and focus marker and uses model width. Recheck a nonempty field, mid-line caret and RTL against the original. |
| Verification | The [earlier comparison](../../.github/pr-evidence/flutter-caret-proof/README.md) recorded exact controls at 390 × 844 and 1440 × 920, at 1× and 2×. Repeat by removing only the authored width and retaining the widget look. A bare field deletion tests a different default. Preserve the unverified radius and layer cases. |
| Conflict | Try −2 on creation and on update. [API commentary](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L1690) allows negative direction reversal. The [constructor](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L349) asserts nonnegative, the [setter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1083) lacks that assertion, and `dp` rejects negative values. Test debug and release independently. Never normalize to the absolute value. |

<a id="case-t02"></a>

## T02 · Readback and layout

| Step | Evidence and rejection conditions |
| --- | --- |
| Declaration | Choose [CarouselController](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart#L1900) with initial item 2. Fix weights [1,6,1], known item count and width. Vary `consumeMaxWeight` and infinite mode independently. |
| Observation | Record positions before attachment, after first layout, after scrolling, on resize and after detachment. [Read](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart#L1910) only with a single attached position. Zero or multiple positions are debug rejection cases. Preserve [weight correction and wrapping](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart#L1710). |
| Conversion | The [carousel handler](../../crates/dui-native-map/examples/bridge/around/scroll/viewport.rs) needs viewport and weights or extent. It can accept a missing offset if an initial or leading item is present. Keep initial declaration, observed index and measured offset distinct. Preserve partial edge items and each occurrence. |
| Layout and verification | Compare the [proposed scroll cases](flutter-scroll.md) and C48 with an independent list of item indices, rectangles, visible fractions and hit targets. Delete the live offset after scrolling. A plausible initial picture cannot verify current position. |

<a id="case-t03"></a>

## T03 · Controlled interaction

| Step | Evidence and rejection conditions |
| --- | --- |
| Declaration | [Slider](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L177), range [0,1], value 0.5, 4 divisions. Change only the callback, range, parent writeback or theme per trial. Include equal endpoints with a valid value. |
| Observation | Drag, cancel and release separately. Check [change filtering](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L717), start and end callbacks, value before rebuild, after writeback and after settling. The [_enabled getter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L666) checks callback presence. [Material render input](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L993) additionally requires `max > min`. Inspect appearance and actual enabled behavior independently. |
| Conversion | [Bindings](../../rules/controls/bindings.v1.json) associate null `onChanged` with disabled. Preserve effective range and state on the correct control part. [K01](flutter-conversion.md) gives 5 possible marks. `thumbColor` can reach `controlThumbColor` via a shared definition. No style route proves callback replay. |
| Verification | Compare thumb center, tick visibility, [increase and decrease actions](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L1957) and event trace. Withhold the parent update after the same gesture. Check the persistent value independently from a transient painted position. Repeat narrow and RTL. |

<a id="case-t04"></a>

## T04 · Accessible action

| Step | Evidence and rejection conditions |
| --- | --- |
| Declaration | Give [Semantics](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7871) a label, button flag and counted `onTap`. Compare a distinct pointer callback, omitted semantic callback, merged descendants, exclusion and a disabled control. |
| Observation | Enable semantics. Record [render annotation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7916), final exposed node, role, flags, action mask, rect, focus and order. Dispatch [tap by node ID](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L5327), then run pointer input separately. Reacquire the node after rebuild. |
| Conversion | Preserve many-to-many links between visual and [semantic nodes](flutter-semantics.md). Keep missing, false and true distinct. A visual `button` role alone cannot express a merged node with action target and label ownership. |
| Verification | Compare each action, callback count and resulting state to the original semantic tree. Allow unchanged pixels. Check platform accessibility bridge, focus traversal and spoken result separately on each OS. Keep unobserved OS behavior unconfirmed. |

## Decisions before relying on the traces


- [NativeFact](../../crates/dui-native-map/src/foundation/fact.rs) has `platform`, `path`, `value`, `unit`, `from` and `problem`. Decide how to keep occurrence, part, order, state, provenance and frame through the surrounding record. Require an explicit join before assigning a host result to a source ID.
- The [schema](../../schemas/source-model.v1.schema.json) has 10 `elementRole` choices and 11 `control.state` entries. Keep visual role and exposed semantics separate. Decide how to preserve ordered actions, traversal, role changes, callback effects and the before and after state.
- Preserve [conversion reasons](../../crates/dui-native-map/src/foundation/reason.rs) for unknown input, assessed exclusion, missing context, named value, unresolved value and failed read. Keep known properties with unresolved values distinct from unrepresentable winners. The latter belong in `unmodeledStyle` by the [roadmap](roadmap.md), but the current schema requires `cssProperty`. Decide how to encode native origin without inventing CSS or applying raw text.
- Record unavailable behavior as unconfirmed and missing reference evidence as `unverified`. A renderer that lacks a concept reports unsupported. Mark an undrawable case `unrenderable` with reason. Keep the exact stage and negative case even when a later screenshot happens to match.
