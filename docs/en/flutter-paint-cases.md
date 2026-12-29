English | [简体中文](../zh-CN/flutter-paint-cases.md) | [한국어](../ko/flutter-paint-cases.md)

# Flutter screen comparisons for editing and layout

[Findings](flutter-paint-evidence.md) · [Value checks](flutter-paint-values.md) · [Lines and baselines](flutter-paint-text.md) · [Editing and selection](flutter-paint-controls.md) · [Table guide](flutter-paint-fields.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Proposals, all `unverified`. Use a real [search screen](flutter-search.md) where the control exists. Use a separate focused control for features absent there. No fixture extends the application's feature list. The [archived numbers](flutter-paint-evidence.md) describe only their original inputs.

Fix revision, ordered responses, locale, direction, font files, focus, logical size, device ratio, text scaler, time and motion. Hold blink visible in a positive sample and invisible in a control. Compare 390×844 and 1440×920 at 1× and 2× separately. First collect the official widget, render object, semantics and original frame. Keep those comparisons outside the converted input. Compare the model, layout and both GPUI viewers from the same saved state.

## Focus, editing and selection

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| FP01 | First paint an empty field, focus by tap, move focus away and return. | Match field, hint, border, caret phase, accessibility value, focus owner and next enabled action at every step. Compare disabled and read-only separately. |
| FP02 | Type `水水水`, set offsets 0, 1, 2, 3. Repeat with `Hello` at 0, 2, 5. | Compare the SDK caret relative to the field, then in window coordinates. Insert a character in the middle and check the next value and caret. Keep field and glyph differences separate. |
| FP03 | Use `A한😀é`, compose and commit, then wrap in a narrow field. | Check [offsets](flutter-paint-controls.md), affinity at a line break and horizontal or vertical scrolling. Split surrogate and invalid selection are negative controls. |
| FP04 | Compare a 7×13 bar at radii 0, 1, 3 and unequal axes, then a 24×24 bar. | Check `pv3262`, snapped edges, corner residuals and clipping. Keep an unsupported radius visible in the report. |
| FP05 | Overlap a glyph with a wide caret, toggle above and below, remove the override. | Check `pv3530` against the widget default, then against removal of all context. Change only the layer in the first comparison. |
| FP06 | Long press, extend across lines and reverse the drag. Repeat via keyboard. | Compare selected text, active endpoint, highlight fragments, reading order, actions and handles. A keyboard change may suppress handles while keeping the range. |
| FP07 | Switch between Material and Cupertino controls, then collapse and clear. | Check `pv3622` and `pv3623`. Count visible marks and hit areas independently. Repeat in RTL with a mixed run. |
| FP08 | Set a distinct handle color, remove it, change theme, return. | For `pv3627` choose different primary, text and override colors. Check both handles and the highlight separately. Keep selection fixed. |
| FP09 | Compare `max`, `tight` and `strut` over mixed-size runs. | For `pv3284` compare height, first and last endpoints and clipping. Remove `max` and use a contrasting explicit value as a second control. |

## Layout, overlays and layers

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| FP10 | Change paragraph distribution from `even` to `proportional` in place, fresh and restored. | Compare all three baselines and the next control position. If SDK states differ, require the actual sequence before selecting an expected result. |
| FP11 | Vary only strut weight 400 → 700 and slant `normal` → `italic`, then reverse separately. | Keep visible glyphs fixed, use distinguishable faces, log fallback. Compare minimum and forced height, line advance and clipping. |
| FP12 | Change leading 0 → 0.3 → absent, height 1.5 → absent, distribution alone. | Compare [SDK omission, model deletion and restoration](flutter-paint-text.md). Try missing distribution with explicit height. Keep the resulting gap. |
| FP13 | Open autocomplete with 100 dp below, then 99, 100 and 101 dp above. Change keyboard inset. | Under `mostSpace` expect down, down, up after applying the coordinate transform. Check a room smaller than the minimum, next highlighted item, selection and dismissal. |
| FP14 | Scroll vertically in RTL and horizontally in both directions. Swap sides with a visible thumb. | Measure track, thumb, insets, gutter, range and drag result. Test the default side by contrast. Keep an invalid axis separate. |
| FP15 | Press a raised control at elevations 0, 1, 6 dp and release. | With outline and color fixed, compare the settled shadow and a fixed transition time. Then vary theme tint separately. |
| FP16 | Use the 13 saved layer modes. Remove one at a time, then restore it. | Check source and destination, sibling order, parent opacity and unchanged neighbors. Require the missing single deletion images for an independent pixel check. |
| FP17 | Run the same action before and after changing light to dark, then text scaling 1.0 → 2.0. | Hold viewport and device density. Keep the effective scaled sizes per run, wrapping, focus, overlay position and next enabled action. Restore one factor at a time. |

**For each independently repeatable case**, record the initial state, action, updated model, layout, visible difference, focus, semantics and next action. Where live save is available, retain the current selection across a style-only save, check the newest revision, introduce a failed save control and recover. Record resets when identity changes. A stale frame or missing capture leaves the case open.
