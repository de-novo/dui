English | [简体中文](../zh-CN/flutter-transitions.md) | [한국어](../ko/flutter-transitions.md)

# Flutter transition checks

Each ID refers to the [source-linked binding list](flutter-scenarios.md). Apply each row separately to every listed binding. Keep the original platform and actual supported actions. These are test designs. None ran here. Use [state resolution](flutter-state.md), [constructor omissions](flutter-bindings.md) and [boundary cases](flutter-boundaries.md) together.

1. Fix the route, content, keys, platform, constraints, enabled callbacks, fonts, locale, responses, clock and random seed. Capture initial state before the first input.
2. Record event order, callback argument and count, parent commit, next frame, settled result and disposal. For continuous animation sample a fixed elapsed time. Compare an accepted update with rejection or cancellation where possible.
3. Replay the same inputs independently. Compare keys, part, value, focus and semantic actions before geometry or pixels. Mark a missing callback or platform service unconfirmed. Do not replace it with a fabricated transition.

## Actions and selection

| ID | Starting point | Action | Independent observation |
| --- | --- | --- | --- |
| C01 | `onPressed / onLongPress` | Supply neither, each and both. Cancel outside. | Compare invocation counts and focus. Repeat a snack action after removal. |
| C02 | `IconButton / ExpandIcon` | Focus, hold, disable, then supply a custom action. | Track name, enabledness and expansion. A custom action must not also fire the default close or drawer action. |
| C03 | `Scaffold + FloatingActionButton` | Open keyboard, bottom bar and snack bar in sequence. | Compare anchor and hit rectangle across size variants. Detect stale overlap after close. |
| C04 | `root → detail` | Activate back, retry at root, then veto a pop. | Compare route identity, result and restored focus. Record a rejected pop without fabricating a new screen. |
| C05 | `CupertinoDialogAction` | Swap default and destructive flags. Tap with and without a callback. | Record style and actual pop result separately. A styled action alone cannot imply dismissal. |
| C06 | `CupertinoActionSheetAction` | Press, drag outside, then accept the same action. | Compare highlight lifetime, callback and result against the cancel slot. |
| C07 | `false / true / null` | Cycle with tri-state enabled. Reject one proposal, then disable. | Compare selected style, mixed semantics and parent value independently. |
| C08 | `value = false` | Tap, drag, reject an update, remove the callback. | Compare proposed value with thumb, track and semantic toggle after rebuild. Detect double writes from a row. |
| C09 | `RadioGroup<T> = A` | Select B, reselect B, then switch the group without rebuilding item keys. | Track selected value, nullable deselection and keyboard traversal per typed group. |
| C10 | `{A,B,C}` | Disable B, move from A to C, clear the last selection. | Distinguish Cupertino keys, Material sets and positional toggles. Check empty and multi-select policies. |
| C11 | `min = 0, max = 10, divisions = 5` | Drag between ticks, reverse direction, then collapse the range. | Capture start, proposed step, commit and end. Compare disabled behavior with a missing callback. |
| C12 | `[2,8] ⊂ [0,10]` | Approach the other thumb, overlap, reverse and release. | Preserve active thumb identity, ordered endpoints, separation rule and both semantic values. |

## Editing and text

| ID | Starting point | Action | Independent observation |
| --- | --- | --- | --- |
| C13 | `TextEditingValue` | Compose Korean, replace selection, paste and submit. Repeat read-only. | Record text, selection, composing range, focus and validation. For a decorator alone inspect label and error slots only. |
| C14 | `a → ab` | Return results out of order. Move highlight and commit with the keyboard. | Check which result set remains, the selected ID, overlay, field value and selected semantics. |
| C15 | `SearchBar / SearchAnchor.bar` | Type, clear, reopen, then choose a suggestion. | Separate field editing from route opening. Inspect controller reuse and any delayed suggestion after clear. |
| C16 | `isFullScreen = null / false / true` | Resize and pop an open search. Also test a concrete delegate. | Check anchor, keyboard and results after closure. Compare the lifetimes of both views under their common owner. |
| C17 | `Text / SelectableText` | Constrain mixed Arabic and Korean text. Toggle scaling and overflow. | Compare line and glyph positions, ellipsis, selectable range, copied text and semantic label. |
| C18 | `selection at line end` | Drag a handle across a line and the viewport edge, then release. | Record lens center, sampling offset, clipping and disappearance. Missing scene pixels remain unconfirmed. |
| C19 | `selection / caret / spelling error` | Open near each edge. Select a replacement, cancel and remove focus. | Check action availability, toolbar placement, text replacement and cleanup. Separate system menus from Flutter overlays. |

## Progress and modal routes

| ID | Starting point | Action | Independent observation |
| --- | --- | --- | --- |
| C20 | `0 / 0.5 / 1` | Vary direction and progress. Omit only the optional Material value. | Cupertino requires progress in 0…1. Material allows indeterminate progress. Compare filled length, track and announcement. |
| C21 | `animating / partiallyRevealed` | Freeze, advance, pause and dispose the indicator. | Compare arc or tick phase and repaint count. Separate a static partial reveal from continuous motion. |
| C22 | `idle → armed → refresh` | Pull below and beyond threshold. Hold the future, repeat and complete. | Check refresh count, extent and reset. Observe a standalone progress child without attributing a refresh action to it. |
| C23 | `AlertDialog / CupertinoAlertDialog` | Show long content and actions. Tap barrier, retry with explicit dismissal and system back. | Read dismissibility from the presentation call. Check action wrapping, focus trap and pop result. |
| C24 | `AboutDialog` | Supply and omit metadata. Open licenses and return. | Verify source of name, version, icon and route. Missing package data stays unknown. |
| C25 | `Dialog / SimpleDialog` | Constrain height, scroll choices and choose the last visible option. | Check actual result, padding, focus return and fullscreen variant independently. |
| C26 | `CupertinoActionSheet` | Show long message, actions and cancel. Scroll each available region. | Verify cancel separation, result identity, and that a drag did not activate a row. |
| C27 | `scrollOffset = 0 / middle` | Drag the sheet then the inner list. Cancel a dismissal. | Trace drag ownership, barrier, route result and remaining scroll position. Check platform views separately. |
| C28 | `CupertinoPopupSurface` | Change underlying content and surface painting, keeping the child fixed. | Compare clip, blur and opacity. A surface alone supplies no route or dismissal policy. |

## Menus and pickers

| ID | Starting point | Action | Independent observation |
| --- | --- | --- | --- |
| C29 | `anchor at edge` | Open a submenu, move the anchor, dismiss outside and reopen. | Compare overlay origin, retained focus, dismissal owner and hidden semantic nodes. |
| C30 | `MenuBar / PlatformMenuBar` | Navigate adjacent menus, disable an item and invoke a shortcut. | Check keyboard ownership and action count. Leave host-managed menus unconfirmed when unavailable. |
| C31 | `PopupMenuButton` | Open and cancel, then reopen and choose B. Repeat with a child. | Distinguish selection from cancellation, including enabled and expanded semantics. |
| C32 | `A / B / disabled C` | Activate an enabled item and attempt the disabled one. Repeat with checked and destructive variants. | Check item ID, checked state, callback order and route outcome for each menu family. |
| C33 | `item / divider / item` | Traverse in both directions and tap the divider. | Compare visual spacing with action and focus order. No selection should originate from a divider. |
| C34 | `value = B` | Open, reorder options without changing values, remove B and restore it. | Check selected value against stable item identity. Isolate a missing or duplicate match as an invalid configuration. |
| C35 | `initial = A` | Filter, pick B, validate, change initial input, then reset the form. | Compare displayed editor text, filtered list, parent selection, validation and reset. Apply form steps only to form variants. |
| C36 | `2024-02-29` | Choose an adjacent non-leap year. Disable a day and try it again. | Record normalized date, enabled days and visible month. Confirm which input controls the selected year. |
| C37 | `first = last` | Compare single day, range reversal, forbidden day and wheel interval boundaries. | Separate wheel updates from a dialog commit, rejected day and cancel result. Freeze time zone and locale. |
| C38 | `23:59 → 00:00` | Change hour cycle and entry mode. Repeat with a duration wheel. | Compare wall time, day period and duration separately. Check input-mode errors and interval alignment. |
| C39 | `index = 0` | Fling, interrupt, settle and replace the scroll controller. | Compare centered item, logical index, callback timing and magnification. Check looping separately. |
| C40 | `capStartEdge / capEndEdge` | Toggle each cap and reverse direction with the same wheel. | Compare logical and physical rounded edges and unchanged selected index. |

## Collections and grouped content

| ID | Starting point | Action | Independent observation |
| --- | --- | --- | --- |
| C41 | `[A,B,C]` | Drag A past C, accept, then reject a reorder after scrolling. | Preserve keyed state. Compare original index, proposed destination, committed order and proxy disposal. |
| C42 | `row + control` | Tap text and control separately. Disable the child and repeat. | Compare merged semantics, action count, row density, trailing part and validation. Guard against duplicate updates. |
| C43 | `base / insetGrouped` | Add and remove header, footer and final row. | Verify insets, separators and rounding independently of child identity. |
| C44 | `ExpansionPanelList / radio` | Open A then B. Tap B again and rebuild the parent. | Compare externally managed panels with radio ownership. Capture both closing and opening notifications. |
| C45 | `collapsed` | Expand, edit a child, collapse and reopen with and without retention. | Track child disposal, retained text, expansion semantics and controller replacement. |
| C46 | `GridTileBar` | Add a long title and both side slots. Reverse direction. | Check remaining text width, title truncation and icon bounds independently of the grid cell. |
| C47 | `row keys A…Z` | Select B, sort twice, change page and return. | Check keyed selection, order, sort indicator, paginator and data-source callbacks. |
| C48 | `CarouselView / weighted` | Scroll to both ends and resize while an edge card is shrinking. | Compare visible indices, weight distribution, hit targets and builder calls. |

## Navigation and steps

| ID | Starting point | Action | Independent observation |
| --- | --- | --- | --- |
| C49 | `expanded / pinned / floating` | Collapse a large title, reverse scroll and change the top inset. | Check leading and trailing slots, title handoff, elevation, search field and status-bar overlap. |
| C50 | `drawer closed` | Open by gesture, select a destination, then close with back and interrupt a second opening. | Check scrim hit testing, focus restoration, route count and retained destination separately. |
| C51 | `DrawerHeader` | Add a top inset, change theme and enlarge the header text. | Compare total height, decoration, child padding and heading semantics by package. |
| C52 | `destination A / divider / destination B` | Insert a header before A. Select B and attempt a disabled destination. | Map the callback index to destinations, preserving non-destination children separately. |
| C53 | `NavigationIndicator` | Change selection during the indicator animation. | Compare origin, intermediate width, shape and final alignment. The indicator adds no independent destination. |
| C54 | `NavigationRail` | Start with null selection. Select the last item, extend and shrink available height. | Compare labeling policy, scrolling, leading and trailing placement and active index. |
| C55 | `NavigationRailDestination` | Give distinct normal and selected icons. Change the parent index. | Follow the item through its parent. Check icon substitution, tooltip and accessible name. |
| C56 | `BottomAppBar + FloatingActionButton` | Move the floating action, detach it and vary the margin. | Compare notch origin, clipping, bottom inset and hit area beneath the cutout. |
| C57 | `3 → 4 items` | Omit type, then force fixed and shifting modes in portrait and landscape. | Check the effective mode, background, label policy and callback index. Preserve item identity across count changes. |
| C58 | `Tab` | Provide only an icon, only text, then a combined child. | Measure preferred height, icon margin and label position. Isolate the conflicting text and child arguments. |
| C59 | `0 / 1 / 2 items` | Isolate invalid counts, then select the last valid index and repeat it. | Use package-specific minima. Check index, indicator, callback and bottom inset. |
| C60 | `NavigationDestination` | Remove the selected icon, change label visibility and disable. | Check fallback icon, accessible label, parent selection and unavailable action. |
| C61 | `TabController + TabBar + TabBarView` | Swipe halfway, reverse, then select a distant tab. Vary controller length separately. | Compare controller index, offset, indicator rectangle and displayed page. Detect mismatched lengths. |
| C62 | `Scaffold / CupertinoPageScaffold / CupertinoTabScaffold` | Show keyboard, switch tab, pop nested routes, then hide keyboard. | Check per-tab history, focus, safe padding and body resize. Distinguish synthetic insets from keyboard evidence. |
| C63 | `TabPageSelector` | Advance one page, stop midway and complete. | Count markers, distinguish the indicator part from its parent and compare transition colors. |
| C64 | `Step` | Change active flag and completion or error state independently. | Use the owning stepper to check icon, title, connector and content visibility. |
| C65 | `currentStep = 0` | Continue, cancel and tap a disabled step. Delay parent commitment. | Check proposed and committed index, focus, scroll position and validation in both orientations. |

## Feedback, visuals and resources

| ID | Starting point | Action | Independent observation |
| --- | --- | --- | --- |
| C66 | `SnackBar A → B` | Queue both, activate an action, swipe and repeat with accessible navigation. | Compare queue order, timer, close reason and callback count. Keep timeout separate from user dismissal. |
| C67 | `MaterialBanner` | Add another action, force actions below, then hide and remove. | Check action row, body displacement, exit animation and next queued banner. |
| C68 | `Tooltip` | Hover and exit, long press, release and dismiss. Change the message format. | Compare wait, visible and exit phases, overlay hit behavior and semantic announcement. |
| C69 | `ErrorWidget / withDetails` | Use an isolated build failure and a custom error builder when available. | Preserve original error category and visible fallback separately. Redact stack data. A fallback does not verify the failed child. |
| C70 | `CircleAvatar` | Delay the foreground image, fail it and then fail the background image. | Record layer order, child visibility, fallback color, image errors and circular clip. |
| C71 | `Badge / Badge.count` | Change from a dot to a label, exceed the maximum, then hide. | Compare overflow wording, alignment after reversal, child bounds and semantic contribution. |
| C72 | `Action / Chip / Choice / Filter / Input / Raw` | Tap body, select, remove and disable only where supported. | Separate body and delete hit targets, selected checkmark, avatar and action semantics. Keep callback and visual enabledness independent. |
| C73 | `LTR / RTL` | Change icon theme, direction and animation progress independently. | Verify mirroring policy, painted bounds and inherited name. An icon alone need not handle activation. |
| C74 | `markOnly / horizontal / stacked` | Change arrangement with and without animation. | Compare decoration bounds, mark availability and progress. Leave missing drawing resources unconfirmed. |
| C75 | `Banner / BannerPainter / CheckedModeBanner` | Reverse corner and direction. Record build mode. | Check rotation, clipping, child paint order and debug-only visibility. Do not count the painter as a second banner. |
| C76 | `Card / MergeableMaterial` | Change shape and elevation. Insert and close a gap between keyed slices. | Compare outline continuity, clipping, shadow layers and child identity during the merge. |
| C77 | `Material + ink` | Press, move the child, change elevation and release during the transition. | Compare ink origin and clip with surface shape, tint and border order. Inspect missing material ancestry separately. |
| C78 | `Divider / VerticalDivider` | Set thickness to 0, then 1. Swap indentation and direction. | Measure occupied space separately from physical stroke width and end offsets. |
| C79 | `GridPaper` | Double divisions, vary subdivisions, then isolate a count of 0. | Compare line frequency and clipping. Both counts must be positive in debug. |
| C80 | `Placeholder` | Constrain both axes, free one axis, then supply a child. | Check fallback dimensions, actual constraints and child paint. Preserve the distinction from a missing dui rendering. |
| C81 | `Scrollbar / RawScrollbar / CupertinoScrollbar` | Scroll, pause, drag the thumb, then remove overflow. | Compare controller ownership, viewport fraction, minimum thumb size, fade and interactive track by platform. |
| C82 | `LicensePage` | Load a fixed local license set, choose a package, return and resize. | Check loading, entry ordering, selected detail, scroll and navigation. Keep unavailable license data explicit. |
