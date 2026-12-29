English | [简体中文](../zh-CN/android-attribute-owners.md) | [한국어](../ko/android-attribute-owners.md)

# Android XML · follow the owner to the screen

[SDK](android-sdk.md) · [View trials](android-views.md) · [Host limits](android-host.md) · [Controls](android-controls.md) · [Programmatic calls](android-view-calls.md)

Start with `onClick` in [`uses.tsv`](../evidence/android/attribute-owners/uses.tsv). Rows 1380 and 1381 lead to different handlers. Search by attribute **and** owner, follow `trial` below, then take the first failing observation to `probe` in the View trials. 157 names span multiple trials even after removing standalone declarations. These are proposed comparisons. All app results remain unverified.

## What the documents establish

2026-12-29 · [dui `34ba9592be59d174866332416a0fbcdf07c081f2`](https://github.com/de-novo/dui/commit/34ba9592be59d174866332416a0fbcdf07c081f2) · [Google `37.2-r2` · `37.2-r1`](../evidence/android/entry/archives.tsv) · [`R.attr`](https://developer.android.com/reference/android/R.attr) · [`dui.tsv`](../evidence/android/attribute-owners/dui.tsv) · [`java.tsv`](../evidence/android/attribute-owners/java.tsv) · [`leads.tsv`](../evidence/android/attribute-owners/leads.tsv) · [`other-files.tsv`](../evidence/android/attribute-owners/other-files.tsv)

[`attributes.tsv`](../evidence/android/sdk/attributes.tsv) · [`owners.tsv`](../evidence/android/sdk/owners.tsv) · [`options.tsv`](../evidence/android/sdk/options.tsv) · [`sources.tsv`](../evidence/android/sdk/sources.tsv) · [`uses.tsv`](../evidence/android/attribute-owners/uses.tsv)

| Earlier match | Names | XML uses | Names with Java sites | Matching uses | Extra leads by name |
| --- | --- | --- | --- | --- | --- |
| Exact path | 660 | 965 | 518 | 737 | — |
| Other clue | 438 | 717 | 261 | 436 | — |
| `screen` · `no-hint` | 250 | 405 | 223 | 328 | 7 |
| `gated` · `no-hint` | 219 | 395 | 191 | 271 | 3 |
| `xml-only` | 34 | 37 | 26 | 26 | 1 |
| Total | 1601 | 2519 | 1219 | 1798 | 11 |

Join `ownerRow` to the 1-based physical line of `owners.tsv`, then use file, attribute line and owner for `options.tsv`. `since` and `deprecated` describe the field. Check the selected class, API, target, style and resource separately. `local` marks a format or options on 1,646 uses. `other` points to another declaration on 869. `untyped` covers 4. Follow `syntaxAt` before inferring a value. For `label` the general declaration allows a reference or string, while `AndroidManifestAttribution` specifies a string. Preserve both.

A missing owner is `-`. Of 161 standalone occurrences, 4 belong to XML-only names. Only `allowUpdateOwnership`, `featureFlag`, `keySet`, `use32bitAbi`, `x` and `y` have no named owner anywhere in this table. `context` checks `internal` first for all XML-only names, then `standalone`, `package`, `host` or `view`. These labels select a comparison. No internal name becomes public from a source hit.

In the pinned source archive search all 16,893 Java files for `R.styleable.Owner_attr` tokens outside comments and quoted text. The 2,482 matches in 213 files start at the lines in `java`. Read across line breaks in 85 cases. Match the ID to `java.tsv`. This lexical pass can miss imported fields, native paths, generated code and omitted files. It proves neither execution nor the resolved value.

Recheck the 27 + 28 + 8 names without a site in the last 3 groups. `leads.tsv` retains 194 XML attributes, 59 style entries, 2 field mentions, 3 documentation references, 1 resource ID and 1 symbol declaration. The last two include an unrelated `accountPreferences` ID and a `touchscreenBlocksFocus` symbol. `resizeMode` has only a comment in this pass. `other-files.tsv` identifies the 111 inputs with hits. No second search was made for the first 2 groups.

## Boundaries to check first

| Input · source lines | Source behavior and independent check |
| --- | --- |
| [`onClick`](https://developer.android.com/reference/android/R.attr#onClick) · `J096` 6537–6546, 7020–7042 · `J093` 233–260, 442, 499–505 | Field since API 4, deprecated at 31. A view resolves a public handler taking `View` on the first click. A menu resolves a `MenuItem` handler during setup. Try the wrong parameter and a restricted context separately. Compare setup failure, delivery and the next screen. |
| [`allowClickWhenDisabled`](https://developer.android.com/reference/android/view/View#attr_android:allowClickWhenDisabled) · `J096` 6394–6395, 18773–18785 | API 31. The read fallback is `false`. A disabled clickable target can consume a touch while suppressing a click. Compare the consumed result, callback counter and changed label under both settings. |
| `labelFor` · `supplementalDescription` · `J096` 6454–6456, 6782–6785 | The label reference falls back to `NO_ID`. For the description introduced in API 36, check the runtime feature guard too. Compare the relation and additional text separately after replacing the editor. |
| [`RatingBar`](https://developer.android.com/reference/android/widget/RatingBar#setStepSize%28float%29) · `J152` 98, 117–133, 245–264, 353–359 | Hold 5 stars and no style override. Omitted or negative XML step selects 0.5. Explicit 0 reaches a setter that returns without changing the existing step. For 0.6 the integer maximum becomes 8 and the step reads back as 0.625. Check the thumb, star fill and rounded value at the same touch position. |
| `autoSizePresetSizes` · `J165` 1608–1616, 2249–2258, 2315–2332 | No explicit format or options in either occurrence. The reader expects a positive resource ID and reads dimensions as pixel sizes. Compare an empty array and one with duplicate and nonpositive sizes. Check the sorted unique positive candidates and the final fitting size after scaling. |
| `solidColor` · `J147` 658, 1223 | The framework picker reads a color with fallback 0. There is no corresponding public field here. Inspect the framework-selected style and compare the returned color with the painted region. Do not propose the XML as a public app input. |
| [`ViewGroup`](https://developer.android.com/reference/android/view/ViewGroup) · [`AppWidgetProviderInfo`](https://developer.android.com/reference/android/appwidget/AppWidgetProviderInfo) · [`compatible-screens`](https://developer.android.com/guide/topics/manifest/compatible-screens-element) | No `ViewGroup.java` here. Compare parent and child states and touch recipients in a real hierarchy. Check widget limits in a widget host. Check screen filters against distribution eligibility separately from measured bounds. Preserve missing host evidence. |

For each of the 57 trials, pin the built resources and variant, locale, API, target and owner chain. Start without the override. Change one input, undo it, then repeat under a new theme and text scale separately. Test each declared enum choice, flag alone, 0 and meaningful combinations. Check a rejected value only at the layer that accepts it. Distinguish absent, explicit null, unresolved and restored. Compare an independent reference to the actual event, model value, geometry, accessibility and both renderer outputs. Never fill a missing observation from these tables.

## On the view and its parent

| `trial` | Uses | Change one input and compare |
| --- | --- | --- |
| `declaration` | 161 | Locate a consuming owner first. A top-level format alone supplies no view. Keep `x` and `y` separate from coordinates reported after layout. |
| `identity` | 10 | Inflate a stub after first paint. Compare the replacement ID, tag, focus and restored selection across recreation. |
| `theme` | 211 | Resolve a preference child in two themed contexts. Change just the child style. Compare the selected layout, background and final drawable state. |
| `layout` | 105 | Measure the same child in two parents. Reverse direction and shrink the width past wrapping. Record margins, baseline, clip and painted bounds. |
| `paint` | 24 | Overlap siblings. Vary the layer, then the parent clip. Compare actual shadow, occlusion and hit target under the same input. |
| `state` | 45 | Press only the child. Try copying parent state and collecting child state separately before trying both. Compare selected colors and any failure. |
| `touch` | 9 | Tap while disabled, then enable. Repeat with an obscured target and two contacts. Log recipient, consumption, callback and first changed frame separately. |
| `pointer` | 4 | Move over a custom pointer image. Place its hotspot just inside the last pixel and at the far edge. Compare resolution, rejection and hit point. |
| `gesture` | 12 | Draw just under and over the stroke threshold. Change interception alone. Check the child’s cancellation, trail and fade order. |
| `focus` | 15 | Traverse from a cluster into a child and back. Remove the referenced target. Compare focus owner and highlight with keyboard and touch separately. |
| `semantics` | 9 | Point a label at the editor, then at a missing ID. Change the pane title while focused. Compare the label relation, traversal and emitted event. |
| `tooltip` | 1 | Long press, hover, leave and remove the anchor. Check text, clipping, dismissal and overlap with the next action. |
| `exposure` | 3 | Use synthetic text. Compare the on-screen view, accessibility output and permitted capture separately with sensitivity changed. Do not retain protected content. |

## Text, editing and suggestions

| `trial` | Uses | Change one input and compare |
| --- | --- | --- |
| `text` | 137 | Change buffer type, then enlarge text in a two-line row. Record actual lines, ellipsis, baseline and selection after a rebind. |
| `font` | 10 | Compare a packaged face with a provider miss and delayed local result. Pin the chosen face and remeasure the last line on replacement. |
| `edit` | 28 | Paste a multi-unit character at the length limit. Undo, refocus and recreate. Check filtering, selection and link actions after each step. |
| `editor` | 5 | Change the action ID and label independently. Compare the requested flags, shown key and resulting callback for single and multiple lines. |
| `search` | 50 | Enter one character below and then at the suggestion threshold. Return zero then two local matches. Choose the second and verify destination and restored query. |
| `keyboard` | 30 | In an app keyboard hold and release a repeatable modifier. Check painted state, repeated output and cancellation at the row edge. |
| `ime` | 46 | Switch the selected subtype or physical layout and back. Compare the picker entry, input language, action row and actual inset. |
| `handwriting` | 5 | Start a stylus stroke just inside and outside the expanded bounds. Check focus, actual input destination and fallback without a capable service. |
| `autofill` | 19 | Focus two fields with synthetic data. Offer, cancel, accept and clear a suggestion. Separate provider UI from the value actually committed. |

## Controls, layers and movement

| `trial` | Uses | Change one input and compare |
| --- | --- | --- |
| `selection` | 27 | Bind mutually exclusive items, select another, then remove the selected ID. Compare checked nodes, indicator and listener order. |
| `range` | 35 | Set the maximum below progress and restore it. Compare primary and secondary tracks and whether a drag can change the value. |
| `rating` | 4 | With a fixed star count compare an omitted step, 0 and an uneven step. Drag again in indicator mode. Read actual step, progress, stars and callback. |
| `time` | 60 | Start at a date limit, then cross a year boundary. For a countdown cross 0 with a fixed clock. Compare display, wrapping and callbacks. |
| `preference` | 48 | Toggle a dependency around a stored value. Recycle and reopen the row. Compare selectable, enabled and persisted states independently. |
| `scroll` | 86 | Filter a list at its end, append and clear the filter. Compare selected IDs, first visible offset and nested scroll recipient. Check both spinner presentations. |
| `navigation` | 67 | Collapse an action and scroll until the bar hides. Reverse, then inspect the navigation label, icon and restored child focus. |
| `menu` | 42 | Move an item into overflow. Compare tap, shortcut and grouped check state. Remove the provider, reopen and verify command ownership. |
| `popup` | 19 | Place the anchor on the last visible row. Open, resize and dismiss. Capture window bounds, focus handoff and the next tap recipient. |
| `image` | 15 | Use a wide resource in a square box. Switch density and force a missing resource. Compare intrinsic size, crop, tint and fallback. |
| `drawable` | 181 | Change state and level on opposite sides of a shared limit. Compare selected child, intrinsic size, playback and the gap between entries. |
| `vector` | 40 | Bind a named path and then remove the target. Compare clip, transformed stroke and which part moves in the middle frame. |
| `motion` | 189 | Sample start, mid-transition and completion. Interrupt and detach. Check active child, hit target and final frame after reattachment. |

## Entry, resources and window

| `trial` | Uses | Change one input and compare |
| --- | --- | --- |
| `entry` | 33 | Compare direct launch and alias or fragment selection. Change eligibility. Record the actual component or a refusal before first paint. |
| `intent` | 54 | Change one URI part or shortcut. Test one matching and one neighboring nonmatching input. Check resolver, chosen route and first visible state. |
| `task` | 25 | Open twice, press Back, relaunch and change configuration. Compare instance identity, task history, restored content and next action. |
| `viewport` | 34 | Change available width across the declared bound and enter multi-window when eligible. Record display eligibility, actual window and letterboxing separately. |
| `window` | 105 | Open the keyboard, cover the activity and resume. Compare actual insets, system bars, overlay order and interactive region. |
| `locale` | 4 | Switch between an offered locale and the system setting. Compare selected string, direction, line count and retained focus after recreation. |
| `overlay` | 8 | Compare enabled and absent resource overlays on the same build. Resolve the winning resource ID and its actual effect after a theme change. |
| `metadata` | 6 | Follow the app reader from a literal or resource to a displayed field. Remove the entry. A missing reader leaves the effect unknown. |
| `shell` | 61 | Switch locale or icon density in the launcher or system chooser. Check the selected label and icon separately from the app title. |
| `restoration` | 14 | Compare a clean start with allowed restoration of synthetic data. Note the first visible difference, then clear the state and retry. |
| `availability` | 49 | Check the selected artifact at the required version and just below it. Record exclusion or a real first frame with its installed resources. |
| `boundary` | 88 | With a permitted local fixture compare available and denied content. Record the user-visible refusal, empty row or next action if reached. |
| `package` | 100 | Keep build and process metadata as context. Follow only a demonstrated start failure or resource difference, then retry with the original package. |

## Only with a matching host

| `trial` | Uses | Change one input and compare |
| --- | --- | --- |
| `service` | 30 | Compare an announced change and a timed action with the selected accessibility service present and absent. Separate service metadata from node events. |
| `widget` | 19 | Resize around each declared bound in the actual widget host. Compare supported spans, selected child and next automatic change after configuration. |
| `wallpaper` | 17 | Compare preview and applied state with a second display or changed fold state if available. Identify who draws metadata and overlays. |
| `settings` | 34 | With a synthetic account or managed option change the allowed entries. Observe the settings row, selected value and effect after returning to the app. |
| `speech` | 20 | With local sample results compare cancel and accept. Inspect the chooser, active indicator and resulting field. Leave unavailable providers unverified. |
| `media` | 22 | Compare an absent and available route or capability. Record chooser rows, selected route, enabled controls and fallback on removal. |
| `contactless` | 27 | Only if a service exposes a system choice, compare its label, banner and availability in the two allowed device states. Stop at the choice. |
| `games` | 6 | With an actual mode change inspect surface size, scale and hit coordinates. Keep a declaration with no visible consequence as context. |
| `external` | 11 | Compare the real provider surface with its unavailable state. Check labels, fallback and next focus. Do not infer pixels from a service name or key. |
