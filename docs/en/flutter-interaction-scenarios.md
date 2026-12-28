English | [简体中文](../zh-CN/flutter-interaction-scenarios.md) | [한국어](../ko/flutter-interaction-scenarios.md)

# Flutter mobile interaction scenarios

[Sources and comparison contract](flutter-interaction.md) · [Assistive actions](flutter-input.md) · [Editing](flutter-edit-scenarios.md)

All cases are proposed. Start each with clean pointer, key, focus and animation state. Fix clock, target platform, view, layout, fonts, locale, density and text scale. Unless a case overrides them, use density 1 and default tolerances. Sample before input, during recognition, after the event, after microtasks and at the next painted frame. Retain callbacks including cancellations, accepted state, geometry, semantics and model difference. Check native delivery separately on Android and iOS.

## [Packets](flutter-pointers.md) and [routing](flutter-recognition.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| I01 | Use physical (60, 30) at densities 1 and 3, then remove the view. | Compare logical (60, 30), (20, 10) and missing-view rejection. <a id="case-i01"></a> |
| I02 | Down without add, up at a changed position, remove during a second press. | Trace generated add, move, cancel, IDs and deltas. <a id="case-i02"></a> |
| I03 | Use radius input 12 at density 3 with pen tilt and pressure. | Check event radius 4 and original units separately. Compare fields missing on release. <a id="case-i03"></a> |
| I04 | Send a zero button mask, then primary plus secondary. | Compare touch, mouse, stylus and trackpad synthesis with recognizer filters. <a id="case-i04"></a> |
| I05 | Toggle resampling with irregular touch and mouse timestamps. | Check device grouping, interpolated values and synthetic flags. <a id="case-i05"></a> |
| I06 | Move a target and transform its ancestor during a press. | Compare cached route and transform to a new pointer hit. <a id="case-i06"></a> |
| I07 | Stack opaque and translucent regions, then remove their children. | Trace return value, hit entries, sibling visitation and winner separately. <a id="case-i07"></a> |
| I08 | Inject wheel, inertia cancel, scale and pan-zoom into nested scrollers. | Compare signal registration with pointer arena, non-finite scroll and no consumer. <a id="case-i08"></a> |

## [Recognition](flutter-recognition.md) and [binding](flutter-detectors.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| I09 | Use only `onTapMove`, add `onTap`, then use a direct recognizer. | Move by 1 after acceptance. Compare registration and delivery. <a id="case-i09"></a> |
| I10 | Nest tap in drag. Test 99, 100 and 101 ms. | Record tap down, early win, later drag and tap cancel order. <a id="case-i10"></a> |
| I11 | Resolve explicitly, leave one member, then force a sweep. | Compare accept and reject order, hold, release and microtask. <a id="case-i11"></a> |
| I12 | Put two recognizers on a team with and without a captain. | Separate team admission from selected member and competing parent. <a id="case-i12"></a> |
| I13 | Move by 17, 18 and 19 before and after acceptance. | Check strict comparisons and null post-limit. Repeat with touch tolerance 8. <a id="case-i13"></a> |
| I14 | Release at 499, 500 and 501 ms with each supported button. | Order deadline, long press, release, cancel and changed-button path. <a id="case-i14"></a> |
| I15 | Second down at 39, 40 and 41 ms from first down. | Release the first before each trial. Check timer execution and same-button reset. <a id="case-i15"></a> |
| I16 | Vary the wait after first up around 300 ms and start distance around 100. | Compare tap hold, deferred sweep, double-tap cancel and serial count. <a id="case-i16"></a> |

## [Motion](flutter-recognition.md) and [drop targets](flutter-drag.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| I17 | Move mouse by 1, 2 and 3. Repeat with touch. | Compare hit, pan, tap and early acceptance by each recognizer. <a id="case-i17"></a> |
| I18 | Move by 20, then reverse by 20 under a scaled parent. | Compare signed axis distance, accumulated pan and local deltas. <a id="case-i18"></a> |
| I19 | Drag with opposing fingers, lift the latest one. | Compare latest, boundary average, sum and independent contacts. <a id="case-i19"></a> |
| I20 | Try horizontal, vertical, pan and scale together. | Repeat with down-only drags. Distinguish constructor check and runtime entries. <a id="case-i20"></a> |
| I21 | Vary ratio near 1.05, then use trackpad pan −200. | Isolate span and focal motion. Toggle conversion and compare scale and rotation. <a id="case-i21"></a> |
| I22 | Use maximum pressure 1 then 2, interpolated values 0.4 and 0.85. | Probe just above each equality and record start, peak, update and end. <a id="case-i22"></a> |
| I23 | At low pressure and hit tolerance 18 send separate moves of 4 and 5. | Keep arena open to competition. Compare squared-distance rejection with ordinary drag. <a id="case-i23"></a> |
| I24 | Fling near 50 and 8000 with 2 or 3 samples and gaps around 40 ms. | Separate estimator, offset floor, speed limit and downstream physics. <a id="case-i24"></a> |
| I25 | Hit one member of a grouped tap region. | Toggle outside consumption and compare semantic tap, down and up paths. <a id="case-i25"></a> |
| I26 | Hold a pointer still and move a region beneath it. | Track exit, enter, hover, transform and cursor. Compare stylus and mouse. <a id="case-i26"></a> |
| I27 | Start two drags with limit 0, 1 and null. | Check replacement child, active count, feedback semantics and cleanup. <a id="case-i27"></a> |
| I28 | Shift feedback over a nested drop target. | Reproduce offsets (70, 70) and (85, 87) in the worked example. <a id="case-i28"></a> |
| I29 | Reject the inner target, accept its parent, then remove that parent. | Track candidate, rejected, moved, left, dropped and source result separately. <a id="case-i29"></a> |
| I30 | Drop null with no predicate, then with details-only acceptance. | Compare active target, acceptance flag and actual callbacks. <a id="case-i30"></a> |
| I31 | Release at 0.4, just above, or at velocity (700, 300). | Horizontal nonzero drag. Delay confirmation and vary threshold, RTL and background. <a id="case-i31"></a> |
| I32 | Move row 1 to slots 2 and 4 with stable keys. | Compare end index, adjusted callback, suppressed no-op and accepted order. <a id="case-i32"></a> |

## [Keys](flutter-key-events.md), [shortcuts](flutter-shortcuts.md) and [focus](flutter-focus.md)

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| I33 | Switch keyboard layout while holding the same physical key. | Compare pressed pair, repeats, character and release. <a id="case-i33"></a> |
| I34 | Android scan codes 256 and 288, then zero and unknown. | Trace shared physical identity, fallback and zero code pair. <a id="case-i34"></a> |
| I35 | iOS key 77 with and without `UIKeyInputEnd`. | Compare numeric, special and actual received key. <a id="case-i35"></a> |
| I36 | Use iOS keypad codes 182 and 183. | Separate raw lookup, native fallback and focused action. <a id="case-i36"></a> |
| I37 | Hold both shifts and toggle Caps Lock. | Compare physical set, collapsed aliases and lock changes across repeats. <a id="case-i37"></a> |
| I38 | Switch focus during a key press and resume. | Compare initial synchronization, synthesized release and native state. <a id="case-i38"></a> |
| I39 | Send synthesized events before and after queued data. | Observe immediate versus buffered dispatch and raw pairing. <a id="case-i39"></a> |
| I40 | Register conflicting single, set and character activators. | Vary extra keys, repeats, lock and null trigger order. <a id="case-i40"></a> |

| ID | Input and change | Expected comparison |
| --- | --- | --- |
| I41 | Press Enter on a button and in an editor. | Compare activation, text stop, native response and actual text insertion. <a id="case-i41"></a> |
| I42 | Use alt plus backspace near a word and line boundary. | Compare Android line, iOS word and inner interception before predicting deletion. <a id="case-i42"></a> |
| I43 | Disable the closest action, then use a modal manager. | Record lookup scope, enabled checks, invocation and result. <a id="case-i43"></a> |
| I44 | Return `skipRemainingHandlers` at early, child and late stages. | Check primary node, parent, late handler and final Boolean. Repeat without primary focus. <a id="case-i44"></a> |
| I45 | Request focus before attaching, then compete with autofocus. | Sample pending target, microtask, focused child and disposal. <a id="case-i45"></a> |
| I46 | Skip traversal, disable ancestor focus, then unfocus. | Compare direct requests and both history dispositions. <a id="case-i46"></a> |
| I47 | Reverse direction in nested scopes, then Tab at each edge. | Compare history, parent delegation, scroll, return value and text-field suppression. <a id="case-i47"></a> |
| I48 | Switch LTR to RTL, enlarge text and change from touch to keyboard. | Compare reading order, highlight, semantic focus, actual focus and next visible target. <a id="case-i48"></a> |
