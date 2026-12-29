English | [简体中文](../zh-CN/flutter-native-scenarios.md) | [한국어](../ko/flutter-native-scenarios.md)

# Flutter native boundary scenarios

These are proposed checks for [#2033](https://github.com/de-novo/dui/issues/2033), [#1495](https://github.com/de-novo/dui/issues/1495), [#2038](https://github.com/de-novo/dui/issues/2038) and [#2048](https://github.com/de-novo/dui/issues/2048) against [this snapshot](flutter-audit.md). Execution, mobile platform effects and pixels are `unverified`. Use synthetic data and no live calls, account data, external services, real sharing or device access.

For each case capture the entrypoint, build, engine, messenger or controller, occurrence, environment, registration, time, direction, request ID, reply category, pending futures, frame and teardown. Preserve only safe summaries. Run initial, changed and restored conditions under identical clocks and constraints. Repeat on a fresh owner. Distinguish source predictions, [host observations](flutter-observations.md), injected replies, [conversion](flutter-conversion.md), approximate drawing and independent native verification. A mock cannot confirm a real platform effect.

## [Channels and codecs](flutter-channels.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| X01 | Send the same method on an ordinary and an optional channel with a raw null reply. | Expect `MissingPluginException` versus `null`. Record channel instance and call type. <a id="case-x01"></a> |
| X02 | Reply with encoded null, empty bytes, an error and a pending future. | Check null success, decode failure, platform error and no completion at the observation cutoff. Never turn timeout into data. <a id="case-x02"></a> |
| X03 | Return a valid value of the wrong type, then a JSON error with 3 or 4 fields. | Separate the Dart cast from envelope decoding and optional stack information. <a id="case-x03"></a> |
| X04 | Compare −2147483649, −2147483648, 2147483647, 2147483648 and a hexadecimal large integer. | For the first four check tags 4, 3, 3, 4. For Android tag 5 check the Dart string and return tag 7. <a id="case-x04"></a> |
| X05 | Use lengths 253, 254, 65535 and 65536. Add a multi-byte character and aligned typed data. | Prefixes occupy 1, 3, 3 and 5 bytes. Check units, buffer offsets, padding and truncation. <a id="case-x05"></a> |
| X06 | Deliver `A` and `B` before installing the handler with capacities 0, 1 and 2. | Check no queued delivery, only `B`, then both. Compare callback order with delivery and with direct test injection. <a id="case-x06"></a> |
| X07 | Subscribe twice to the same stream. Cancel in reverse order. Repeat with a custom messenger. | Count one activation and one final cancellation. Compare control and event endpoints, stream errors and raw null completion. <a id="case-x07"></a> |
| X08 | Replace a handler during delivery, then try a background listener. | Keep in-flight replies with their request. Check root-only listener registration and a separate background reply. <a id="case-x08"></a> |

## [Registration](flutter-plugins.md) and [Compass](flutter-compass-plugins.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| X09 | Use one default implementation, then an explicit direct replacement, then conflicting direct implementations. | Record the selected package or diagnostic separately in the Dart and platform passes. <a id="case-x09"></a> |
| X10 | Toggle the test target platform without changing the host OS. | Check widget changes independently of the generated registrant’s OS branch and native class availability. <a id="case-x10"></a> |
| X11 | Reattach an activity to a cached engine or attach a second iOS engine. | Compare registry, messenger, outstanding results and old callbacks. Require engine-specific evidence for effects. <a id="case-x11"></a> |
| X12 | Compare development and staging entrypoints with empty, populated and warm synthetic preferences. | Check which read was skipped, authentication flag, redirect and retained route after the await. <a id="case-x12"></a> |
| X13 | Omit the async preferences implementation, then register Dart with a missing host reply. | Separate `StateError` from a channel exception and successful absence. Check error handling before assigning a login state. <a id="case-x13"></a> |
| X14 | Remove a synthetic preference in a store with an unrelated entry. | Compare the async `clear` filter with the legacy method. The unrelated entry must remain. <a id="case-x14"></a> |
| X15 | Inject three normal share statuses, then a platform exception. | Expect normal command completion for each status. Check the retry prompt for the caught error. Keep delivery unknown. <a id="case-x15"></a> |
| X16 | Tap twice while pending. Compare missing booking and iOS popover with absent origin. | Separate running guard, disabled action and pre-presentation failure. Observe only synthetic responses. <a id="case-x16"></a> |

## [Platform view ownership](flutter-platform-views.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| X17 | Use a missing type, then a duplicate factory key and a duplicate live view ID. | Compare registration and creation diagnostics per platform. Do not synthesize a child view. <a id="case-x17"></a> |
| X18 | Omit creation data, omit its required codec, then encode a slice with a nonzero offset. | Compare absence, debug assertion, encoded span, transmitted span and factory decode separately. <a id="case-x18"></a> |
| X19 | Change parameters, then type, then key under the same parent. | Compare owner reuse, new ID, focus node and old controller disposal. Parameter change alone does not prove recreation. <a id="case-x19"></a> |
| X20 | Change a link’s view type before or after the original completion. Deliver the old response last. | Inspect cached surface, creation flag, callback ID, current owner and whether the replacement actually requested creation. <a id="case-x20"></a> |
| X21 | Place a sibling behind each hit behavior and tap inside and outside. | Record hit entries and return values separately. Confirm that only an arena decision can establish gesture routing. <a id="case-x21"></a> |
| X22 | Drag through a scroll parent. Replace recognizers with equal then different factory type sets. | Compare reuse, cancellation, cached events, acceptance and rejection. Check duplicate type assertions. <a id="case-x22"></a> |
| X23 | Change brightness, contrast, text scaling and direction one at a time. | Compare surrounding Flutter layout with native effective settings and focus. No automatic native theme or font claim. <a id="case-x23"></a> |
| X24 | Scroll, clip, overlay, exclude semantics and remove a focused view. | Compare bounds, coverage, sibling order, focus return and stale native nodes. Preserve unknown descendants. <a id="case-x24"></a> |

## [Android composition](flutter-android-views.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| X25 | Vary API 33 and 34, Impeller, Vulkan, swapchain and explicit HCPP setting independently. | Compare tool, manifest and effective query. Check first-channel creation redirected to the second controller. <a id="case-x25"></a> |
| X26 | With HCPP off compare plain and `SurfaceView` descendants. Toggle `hybridFallback`. | With hardware rendering compare TLHC, VD and HC. The last path can encode null after native −2. <a id="case-x26"></a> |
| X27 | Enable the software path, then use a detached texture registry. | Separate −1 wrapper result, registry error and actual texture availability. <a id="case-x27"></a> |
| X28 | Start with size zero. Grow, shrink both axes, then enlarge one during a pending resize. | Check creation count, request versus buffer, clip and final resize loop. Toggle `Clip.none`. <a id="case-x28"></a> |
| X29 | Use density 2 with length 10.25, then rotate during VD resize. | Check 21 physical pixels, actual response units, orientation, input lock and new surface. <a id="case-x29"></a> |
| X30 | Send hover, multi-touch, transformed positions and cancellation over a platform view. | Compare early return, pointer count, action index, event ID and VD or direct target. <a id="case-x30"></a> |
| X31 | Gain and clear focus on an HCPP descendant. Switch direction before and after creation. | Check ID delegation and both `viewFocused` endpoints, text client and accessibility focus independently. <a id="case-x31"></a> |
| X32 | Dispose while creating. Return success, failure or no reply in separate runs. | Compare disposed and created flags, cleared callbacks, disposal count, native removal and any later frame. <a id="case-x32"></a> |

## [iOS composition](flutter-uikit-views.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| X33 | Send a malformed type, missing registration, reused ID and invalid policy separately. | Record error category and whether the factory was invoked before rejection. <a id="case-x33"></a> |
| X34 | Delay creation, then unmount or change type before the reply. | Compare expanding placeholder, controller assignment, callback order, current ID and disposal. <a id="case-x34"></a> |
| X35 | Use plugin defaults with short and explicit registration forms. | Compare resolved policy to Dart recognizer selection. An eager Dart recognizer is an independent decision. <a id="case-x35"></a> |
| X36 | Reject before and after touch end under each explicit blocking policy. | Check immediate end, delayed end and no delaying recognizer. Compare sibling absorption and a late arena win. <a id="case-x36"></a> |
| X37 | Change LTR to RTL while keeping type and key. | Compare controller state, transmitted fields, Flutter alignment and native layout. <a id="case-x37"></a> |
| X38 | Apply scale 3, rotation, path clipping and blur with unequal axes. | Compare points and pixels, mutator order, intersection and horizontal sigma, then independent native appearance. <a id="case-x38"></a> |
| X39 | Move focus between Flutter input and a native text view. | Check the platform client, deferred first responder signal, visibility, accessibility container and keyboard independently. <a id="case-x39"></a> |
| X40 | Dispose a view still in the composition order, then submit a frame without it. | Distinguish acknowledged disposal, delayed removal, missing-ID response and current accessibility tree. <a id="case-x40"></a> |

## [Textures and frame evidence](flutter-textures.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| X41 | Supply a missing ID, a registered ID with no image, then a live frame. | Separate invalid lookup, empty paint and an imported frame. A valid rectangle can accompany each. <a id="case-x41"></a> |
| X42 | Freeze before first paint and again after a known frame. | Compare Android image, surface texture and iOS Metal refresh conditions. Record the cached image separately. <a id="case-x42"></a> |
| X43 | Keep the Flutter tree constant while the producer signals two frames before paint. | Compare notifications, replaced image, texture lookup, submitted frame and displayed frame. <a id="case-x43"></a> |
| X44 | Scale a synthetic edge through all filter qualities. | Check sampling index, destination rectangle and capture scale. Missing producer pixels remain unknown. <a id="case-x44"></a> |
| X45 | Compare API 28, 29, 34 and 35 during background trim and resume. | Check selected target, surface lifetime, cleanup, new surface and subsequent frame without assuming ID change. <a id="case-x45"></a> |
| X46 | Provide BGRA, bi-planar video range, full range, absent and unsupported buffers on iOS. | Compare conversion availability, previous image retention and independent color evidence per format. <a id="case-x46"></a> |
| X47 | Unregister, send a late signal, then attach another engine with the same numeric ID. | Check removal callbacks and per-engine lookup. Never reuse the earlier frame as new evidence. <a id="case-x47"></a> |
| X48 | Retain a known Flutter shell with unknown external content. Compare a wholly undrawable cell. | Check a located placeholder and `unverified` evidence independently from `unrenderable` with reason. No copied or invented pixels. <a id="case-x48"></a> |
