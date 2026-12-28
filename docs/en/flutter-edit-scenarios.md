English | [简体中文](../zh-CN/flutter-edit-scenarios.md) | [한국어](../ko/flutter-edit-scenarios.md)

# Flutter editing scenarios

[Contract](flutter-editing.md) · [Evidence](flutter-edit-evidence.md)

These are source-derived checks, all unrun. Start each with a fresh enabled field and synthetic text. Repeat on Material and Cupertino with Android and iOS targets where available. Fix event order and time. Record controller and focus identity, value before and after filtering, listener order, channel and client, layout, semantics and model output. A test double can confirm a request. Check actual OS behavior independently.

## [Initial state and selection](flutter-editing.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| Y01 | Assign an empty string, then clear while unfocused. | Selection −1 then 0, both collapsed. Inspect focus correction separately. |
| Y02 | Focus `ab` with invalid selection, resume, then opt into select-all. | Default mobile end 2. Compare external focus to internal focus and resume. |
| Y03 | Reverse selection, then change affinity at a soft wrap. | Compare base and extent, equality, visual caret and channel response. |
| Y04 | Select inside, across and past composing text. | Check preservation, clearing and beyond-string exception separately. |
| Y05 | Toggle enabled, read-only, focusable and pointer suppression. | Contrast traditional and directional focus, hit, connection, copy and semantic edit. |
| Y06 | Try `maxLines` 0, 1 and null with expansion and masking. | Record the first rejecting layer, asserts enabled or disabled and downstream constraints. |
| Y07 | Add `가` then `😀` in masked synthetic input. | Lengths 1 and 3. Compare temporary reveal eligibility to the steady mask and semantic length. |
| Y08 | Invert brightness, double text scale and narrow width with an error. | Track error color, wraps, selection boxes, scroll offset, overlay and hit target. |

## [Filtering and composition](flutter-formatting.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| Y09 | Write `a1` via controller, then via user input with a digit filter. | Compare direct write with filtered `1` and count both listeners and callbacks. |
| Y10 | Allow digits, change `42` to `ab`. | Check predicted empty against documented fallback. Keep both sources. |
| Y11 | Compose `ㅎ` → `하` → `한`, then commit without changing text. | Check formatter calls on commit and whether the final string changes. |
| Y12 | Paste CR, LF, CRLF and a paragraph separator in a single line. | Check which units the built-in filter removes and subsequent offsets. |
| Y13 | Limit to 1 grapheme, enter `👩🏽‍💻a`. | With truncation verify intact cluster and caret at UTF-16 offset 7 from an end selection. |
| Y14 | At the exact limit, insert, replace and compose. | Cross collapsed and expanded old selection with valid and invalid composition in each enforcement mode. |
| Y15 | Lower the limit below current text, then edit. | Separate rebuild, later truncation, counter error, semantic maximum and form validation. |
| Y16 | Change text in a guarded listener and replay the same remote value. | Trace readback, formatter inputs and outgoing state. Stop on repeated re-entry. |

## [Keyboard](flutter-keyboard.md) · [IME](flutter-ime.md) · [Autofill](flutter-autofill.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| Y17 | Attach, detach, immediately focus another field. | Order client IDs, show, state, clear, deferred hide and focus ownership. |
| Y18 | Send a stale client update, tagged update and reattach. | Compare routing, including a detached interval and the debug −1 case. |
| Y19 | Change keyboard type and masking while attached, then reconnect. | Compare initial, updated and replayed arguments at stub, Android and iOS. |
| Y20 | Repeat a full value and a batch of deltas. | Check opt-in, old text for each delta, prefix and resulting selection. |
| Y21 | Cross keyboard type with single and multiline `newline`. | Separate requested action, native translation, inserted break and submission. |
| Y22 | Use `next`, `previous` and `done` with and without an editing-complete handler. | Observe composition, focus traversal, submitted text and restart after a callback. |
| Y23 | Reverse two autofill hints, then supply an explicit keyboard. | Compare inferred type, native hint order and first usable hint. |
| Y24 | Switch null and empty hints, then move one field between groups. | Inspect enabled configurations, tag membership and active connection. |
| Y25 | Fill active and peer clients with synthetic data. | Compare active edits, tagged peer dispatch, unknown IDs and selections. |
| Y26 | Remove inner and outer groups under commit and cancel. | Only topmost disposal requests finish. Actual save requires separate OS evidence. |

## [Menus, history and asynchronous results](flutter-edit-actions.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| Y27 | Copy a reversed selection with the toolbar. | Check Android collapse, iOS preservation, clipboard write and overlay. |
| Y28 | Fail a clipboard write while cutting. | Record local replacement, error report and undo entry independently. |
| Y29 | Delay paste and move selection or switch to read-only. | Compare final range, suppression and null clipboard. |
| Y30 | Settle initial history, edit twice, undo before and after 500 ms. | Inspect pending timer cancellation, redo, branch loss after another edit. |
| Y31 | Undo during Korean composition and again after commit. | Compare Android stored composition with iOS skipped entry and playback filters. |
| Y32 | Finish query B before A, then unmount. | Compare autocomplete and search results, highlight, controller and disposal. |
| Y33 | Change locale or mask while spell checking. | Observe eligibility, source text, late spans and toolbar. |
| Y34 | Try handwriting, then a synthetic content insertion. | Separate availability, selection, placeholder, MIME check, callback and refusal. |

## [Form state](flutter-forms.md) · [Restoration](flutter-restoration.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| Y35 | Edit one sibling with an error on another. | Cross the five form and field modes. Trace aggregate and local flags. |
| Y36 | Disable the child under field-level `always`. | Compare base enabled state and actual validator calls across wrappers. |
| Y37 | Blur a field, then call granular validation. | Record repeated calls, order, invalid set and focused or skipped fields. |
| Y38 | Force an error then clear it, reading validity each time. | Compare validator count, stored error, field value and interaction flags. |
| Y39 | Save invalid text and reset several fields. | Check saved payload without implicit validation. Count per-field and form notifications. |
| Y40 | Start at A, edit to B, rebuild with same controller and key, reset. | Check for divergence across controller, field, save and change callback before and after a frame. |
| Y41 | Swap controller ownership, remove the field and restore. | Compare retained text, lost selection or composition, restored errors and subscriptions. |
| Y42 | Correct the first error during the iOS announcement delay. | Compare stored error, semantic result, queued message and actual speech separately. |
| Y43 | Hide and reinsert a field in a long form. | Observe registration, focus, disposal, offscreen validation and callback count. |
| Y44 | With RTL and larger text, replace error text with a custom widget. | Compare occupied height, error semantics, scroll reach and next-field hit testing. |
