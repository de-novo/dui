English | [简体中文](../zh-CN/flutter-registry-cases.md) | [한국어](../ko/flutter-registry-cases.md)

# Flutter registry comparison scenarios

[Registered inputs](flutter-registry.md) · [Table guide](flutter-registry-fields.md) · [Read and write](flutter-registry-access.md) · [Field paths](flutter-registry-storage.md) · [Type changes](flutter-registry-values.md) · [Model writes](flutter-registry-writes.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

These are proposed checks for the [registered inputs](flutter-registry.md). Hold project, SDK, locale, font bytes, dimensions, pixel ratio and time constant. Change one input per step. Save the source binding, host observation, model fact, GPUI output and [independent comparison](flutter-evidence.md) separately. These local IDs supplement the [scenario index](flutter-scenario-index.md). No case here was executed.

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| RGP01 | `caretWidth` · `fr0139` · `fr0207` · `fr1982` · `fr2267` · `fr2759` · `fr3203` | Create distinct owners with equal widths. Remove the explicit value from one owner at a time. Check `dv121` only where declared. A matching pixel cannot substitute for the correct owner and slot. |
| RGP02 | `fs04330` · `rx07673` · `rx07674` | Compare before [building](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L216) and after mounting. Focus, disable, re-enable, then change just the width. Preserve input, builder capture, effective caret, blink phase and selection separately. |
| RGP03 | `fr2593` · `fs05107` · `fs04727` · `fs04728` | Trace the [public factory](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1586), selected [mobile target](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_io.dart#L24) and excluded alternative. Change scale in a local fixture. Reject an observation attributed to the other source file. |
| RGP04 | `fr3519` · `fr3520` · `fr3674` | For [`RichText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6544) compare the default scaler, an older scale input alone and a nonlinear scaler alone. Supply competing nondefaults as an assertion control. Compare `12` and `24` font sizes independently before using a single ratio. |
| RGP05 | `sdk38812.55` · `rx10809` · `rx17509` | Toggle [`Semantics.onTap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7871). Trace `sdk33553` and `u556:4278C29` separately. Check the merged semantics node and an explicit accessibility action. Distinguish a pointer tap and a callback captured but never called. |
| RGP06 | `fr2345` · `fr0946` | Change a theme wrapper to equivalent data, then change a single border. Compare the component override with the inherited value. Do not substitute `InputDecoration` for `InputDecorationThemeData` on type spelling alone. |
| RGP07 | `fr3489` · `fr3481` | Set a distinct thumb radius and track radius. Drag then release with the track visible. Record which part receives each corner. Flag any proof that only compares their combined bounds. |
| RGP08 | `fr2273` · `ra185` · `ra186` | Switch `obscureText` off, on and off again with synthetic text. Verify visible masking, accessibility disclosure and removal of the winning mask. Keep the skipped write distinct from a missing condition. |
| RGP09 | `fr2921` · `sdk31448.1` | Change the supplied matrix after [assignment](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2617), then perform a fresh assignment. Observe the copy, paint and semantics invalidation separately. Keep an unknown hit transform open. |
| RGP10 | `fr2813` · `fr2914` | Switch image bytes while keeping dimensions, then compare missing bytes. Independently clear table decorations. Preserve resource absence and the `eachRow` dependency as different outcomes. |
