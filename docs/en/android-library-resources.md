English | [简体中文](../zh-CN/android-library-resources.md) | [한국어](../ko/android-library-resources.md)

# Android Views · A control’s style and state colors

[Libraries](android-libraries.md) · [Library calls](android-library-ui-calls.md) · [Host inputs](android-view-host.md) · [Model](mobile-model.md) · [Drawables and motion](android-library-artwork.md)

**Trace a pressed switch.** For `Widget.Material3.CompoundButton.MaterialSwitch` open `styles.tsv` line 1430. Its 12 items include `thumbTint`. Follow `@color/mtrl_switch_thumb_tint` to `selectors.tsv` line 266. In `states.tsv` take the rows with `selectorRow=266`. Read the bits in checked, enabled, pressed order.

[`styles.tsv`](../evidence/android/library-resources/styles.tsv) · [`items.tsv`](../evidence/android/library-resources/items.tsv) · [`chains.tsv`](../evidence/android/library-resources/chains.tsv) · [`selectors.tsv`](../evidence/android/library-resources/selectors.tsv) · [`states.tsv`](../evidence/android/library-resources/states.tsv) · [`scalars.tsv`](../evidence/android/library-resources/scalars.tsv) · [`refs.tsv`](../evidence/android/library-resources/refs.tsv)

| Bits | First item | Theme input through the macro | Check |
| --- | --- | --- | --- |
| `000`, `001` | 1 | `?attr/colorOnSurface` | Disabled and unchecked. Keep the alpha reference. |
| `100`, `101` | 2 | `?attr/colorSurface` | Disabled and checked. The pressed bit has no effect here. |
| `111` | 3 | `?attr/colorPrimaryContainer` | Held down while checked. |
| `110` | 4 | `?attr/colorOnPrimary` | Checked at rest. |
| `011` | 5 | `?attr/colorOnSurfaceVariant` | Pressed while unchecked. |
| `010` | 6 | `?attr/colorOutline` | Unchecked at rest. |

`chains.tsv` follows rows 1430 → 433 → 270 before the framework boundary. With unqualified parents there are 17 distinct attribute names, 5 inherited and 3 earlier entries overridden. The icon size points to 16dp. Check the separate icon, track and decoration tints, then the animation in [LC01](android-library-ui-calls.md). The switch may build its own state arrays. Verify those arrays and the theme values before predicting a color.

## Resolve inputs in context

[dui `dc5ea8a846d1daf25f51649f1b7f9ffcc350ec92`](https://github.com/de-novo/dui/commit/dc5ea8a846d1daf25f51649f1b7f9ffcc350ec92) · [Android 37.2](../evidence/android/entry/archives.tsv) · [AAR](../evidence/android/libraries/modules.tsv) · [`dui.tsv`](../evidence/android/library-resources/dui.tsv) · [`files.tsv`](../evidence/android/library-resources/files.tsv) · [`other-pins.tsv`](../evidence/android/library-resources/other-pins.tsv) · [`sources.tsv`](../evidence/android/library-resources/sources.tsv)

Check the app’s merged resources, active theme and overlays at the control’s context. Select each resource for the actual configuration. When reading styled attributes, check the direct XML value, the view’s style, its default style and the theme in that order. `defStyleRes` is a fallback when `defStyleAttr` is 0 or absent from the theme. Inspect later setters and spans separately. Preserve namespace, unit, `@null`, `@empty` and an omitted value.

[Resources.Theme](https://developer.android.com/reference/android/content/res/Resources.Theme) · [Styles and themes](https://developer.android.com/develop/ui/views/theming/themes) · [Configuration](https://developer.android.com/guide/topics/resources/providing-resources) · [ColorStateList](https://developer.android.com/guide/topics/resources/color-list-resource)

| Scope | `pin` | `compare` | What to count |
| --- | --- | --- | --- |
| Styles | 1762 | 1756 | A name in one module and configuration. 1513 names in each set, including parents, themes and text appearances. |
| Parents | 1070 / 322 / 201 / 169 | 1070 / 320 / 199 / 167 | Named library, inferred from dotted name, named framework, explicitly empty. |
| `Widget.*` | 503 + 26 | 503 + 24 | Unqualified plus qualified declarations. Core moves the notification action styles out of a separate API 21 variant. |
| Items | 7872 | 7868 | One name and value per style entry. A style with no items can change the parent. |
| Scalars | 2704 | 2700 | Dimensions, colors, macros, integers, booleans and drawable values in `values*` files. Keep units and format, including floats stored under `dimen`. |
| Color lists | 273 / 872 | 265 / 847 | Files and ordered items. The 29 additional [host archives](android-view-host.md) supply no more style declarations or color lists. |

The 17 library modules span 31 versions. `both` shares equal recorded declarations even when source files differ. File and table lines start at 1, including TSV headers. Follow `pinFile` or `compareFile` to the archive and member digest. For each widget, `baseRows` starts with its selected declaration and walks unqualified parents. `allRows` also includes alternatives. Of 529 pinned roots, 257 have multiple structural paths. Configuration rules can rule out entire paths. No parent walk selects a winner in an app.

Of 4844 reference keys, 529 match framework fields, 1011 have [attribute candidates](../evidence/android/libraries/attributes.tsv), 3102 point into these style, value or color tables and 200 stop at a library `R.txt` symbol (module and line). `?attr/android:textColorPrimary` and `?attr/android:textColorSecondary` in selector 272 have an unusual namespace order. Keep both spellings pending a check of the compiled resource. `-` means absent or inapplicable.

## Check selectors without assuming app states

Take each file separately. For each listed flag in `bitOrder` test absent (0) and present (1). Find the first item whose required flags are present and excluded flags are absent. `*` covers the single assignment with no flags. Color, alpha and `lStar` are value inputs in this comparison. Verify attribute IDs, inflater, API level and supplied states against the original build. Keep Android and compatibility alpha fields separate.

There are 2091 assignments on the pin and 1997 in comparison. Each set has 24 entries preceded by a more general or equal condition across 9 lists. 15 lists have no unconditional item. Of these, 13 cover every assignment and 2 leave one each. A no-match calls for checking the caller’s fallback in [getColorForState](https://developer.android.com/reference/android/content/res/ColorStateList). These are static predicates. Reachability, default color and final pixels require separate evidence.

| Case | Table and lines | Change one input and compare |
| --- | --- | --- |
| LR01 | `styles.tsv` 1351, 510, 586 | `TabLayout` uses fill in the base and center in landscape and at the 600dp smallest-width threshold. Test 599dp and 600dp, rotate, then inspect the indicator width and selected tab. |
| LR02 | `styles.tsv` 1644, 579 | For the action bar `PrimarySurface`, both item counts are 0. Night changes the parent from `Primary` to `Surface`. Compare background, title and icon tint after recreation. |
| LR03 | `styles.tsv` 1501, 511 | Rotate the calendar with a long selection. Landscape declares `32sp` as the automatic size ceiling and `0dp` top padding. Increase font scale separately and record line count, clipping and focus. |
| LR04 | `styles.tsv` 1373, 608 | Check bottom navigation on either side of API 28. Both outline shadow colors reference transparent in the qualified style. Preserve elevation, shape and selection independently. |
| LR05 | `selectors.tsv` 119, 138 | For the list overline distinguish `android:checked` (`0x01010106`) and `android:state_checked` (`0x010100a0`). Disable after selection. For the radio tint compare positions 1 and 2, then 3 and 7. Record effective state IDs and chosen item. |
| LR06 | `selectors.tsv` 142, 172 | Look for `000` on the simple item ripple and `10` on the time picker button background. Record the supplied fallback and whether that state can occur. Repeat with a different theme. |

Capture the winning source and value, converted concept, measured geometry, painted result and independent comparison separately. No app, host or viewer ran for this analysis. All replay and support conclusions remain unverified.
