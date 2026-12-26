# Flutter chip avatars

The icon's requested size, its paragraph and the space reserved next to the label can all differ. The Flutter 3.50.4 host reports a 20 × 20 stack and an 18 × 18 icon at (18, 23) for the plain chip. A 12 dp theme moves the icon to (21, 26) without moving the label. At 28 dp, Flutter constrains the paragraph to 20 × 20 at (17, 22) and paints the larger glyph from that origin. A 24 dp explicit icon with a 12 dp theme also fills the 20 × 20 paragraph. A tight 16 dp slot yields a 16 × 16 paragraph at (17, 24). Removing the avatar leaves no icon even with an explicit theme or a tight box.

The [converter rules](../../../rules/input/content/flutter-icons.v1.json) select the widget theme or the app's chip theme before filling in defaults. The model keeps the icon font size separate from the slot's limits. GPUI paints the glyph at its declared size from the constrained origin and handles the parent opacity once, including symbols inside composited groups. A Flutter input chip needs a callback to be interactive.

## What changed

The pinned main baseline is 2a0aed16f0049a5f56e1a7b8add377b65f8631b6. The candidate is 8a16eb907d6803e8e09e2e7f36309c3c70a438d1, including the signed merge of 4d3e3185a74f6cc55ae79bf918233670c39edd61. The candidate mapper and expander used a clean target directory. The GPUI build recompiled the workspace crates. The independently built baseline and candidate used identical official source and image files.

The original 15 probes have identical source trees, host frames and reference PNGs to the independent run on 2a0aed16f. The [Flutter source](https://github.com/flutter/flutter/blob/3.50.4/packages/flutter/lib/src/material/input_chip.dart) distinguishes a widget's own enabled flag from whether it has an action. The latter controls interaction and fading. The former selects the theme. A passive chip uses the ordinary outline outside the fade and dims the regular label and avatar ink. A disabled chip gets different ink. At both scales the measured passive border RGB values match Flutter exactly, (73, 69, 79) dark and (202, 196, 208) light. The most common non-background label color matches in dark, (89, 86, 94). In light it is (185, 179, 188) versus Flutter's (184, 178, 187).

| Comparison with main | Fewer differing pixels | Equal count | More differing pixels |
| --- | ---: | ---: | ---: |
| Original 60 crops | 46 | 14 | 0 |
| Additional 16 crops | 11 | 5 | 0 |
| 28 windows | 24 | 4 | 0 |
| 36 existing input controls | 0 | 36 | 0 |

The icon rectangle or its absence matches within 0.001 logical pixels in 56 of the original 56 checks, up from 12. With the extra probes, 72 of 72 match, up from 20. The trailing delete icon is checked separately. A definite content height lets the child resolve its maximum height even when the requested font is larger than the slot. Centering the constrained box leaves the ink origin at its top left. The icon font now uses GPUI's existing glyph coverage treatment. At 1× in dark mode the differing pixel count fell from 196 to 194 on the default and roomy chips and to 186 on the enabled input. The earlier intermediate renderer had 200 on all three. For the passive input the dark and light counts fell from 384 and 375 to 177 and 178 at 1×, and from 1106 and 1094 to 398 and 373 at 2×.

The standard comparator calls all 76 probe crops equal, with no open items. It skips height checks for 32 text entries per scale. The independent rectangle check above uses the actual host and GPUI boxes. The 36 existing input pictures are byte-identical to main. Their standard verdicts remain 18 equal at 1× and 17 equal and one near at 2×. The removable inputs still report 32 instances of a look-supplied close glyph across the two scales. The checks cover settled states and do not establish animation fidelity or exact edge coverage.

### Historical delete-icon check

All four delete-only crops are byte-identical to main. Relative to 61081dea1, 38 shared avatar crops improve and ten tie. Relative to cb26a069d, 40 shared crops improve, ten tie and the two 1× delete-only crops still have four extra differing pixels. The earlier [line-box correction](../rounded-line-boxes/README.md) changed the slot from 25.7143 to 26 logical pixels. Flutter's slot begins at (69.8746, 19) and GPUI's at (69.875, 19). The right edge of the chip now falls at 104.875 instead of 104.5893, compared with 104.8746 in Flutter. Every changed pixel at 1× lies in the right border strip, x from 98 through 104 and y from 10 through 53. The label and delete icon pixels are unchanged. The dark and light raw counts rose from 281 and 286 to 285 and 290 while the absolute RGB sums fell from 9486 and 17364 to 8020 and 16060. At 2× the counts fell from 644 and 663 to 604 and 616. The rounded line height and the pixel threshold are unchanged here.

## Window captures

Each link opens an original, unscaled PNG. The clips show the same three columns in sequence across seven configurations per theme, light then dark. The order is absent, default, 12 dp theme, 28 dp theme, 16 dp slot, disabled and styled. Each frame holds for one second. These are separate settled states, without interpolated motion. Decoding the lossless clips reproduces each source image's RGB pixels.

| Size and theme | Flutter | Main | GPUI | State comparison |
| --- | --- | --- | --- | --- |
| 390 × 844 light | [Host](390-light-flutter.png) | [Before](390-light-main.png) | [After](390-light-gpui.png) | [Both themes](390-states.mp4) |
| 390 × 844 dark | [Host](390-dark-flutter.png) | [Before](390-dark-main.png) | [After](390-dark-gpui.png) | |
| 1440 × 920 light | [Host](1440-light-flutter.png) | [Before](1440-light-main.png) | [After](1440-light-gpui.png) | [Both themes](1440-states.mp4) |
| 1440 × 920 dark | [Host](1440-dark-flutter.png) | [Before](1440-dark-main.png) | [After](1440-dark-gpui.png) | |

### Original 2× dark crops

| Configuration | Flutter | Main | GPUI |
| --- | --- | --- | --- |
| Styled | ![Host](chip_avatar-flutter.png) | ![Before](chip_avatar-main.png) | ![After](chip_avatar-gpui.png) |
| Default | ![Host](bare-flutter.png) | ![Before](bare-main.png) | ![After](bare-gpui.png) |
| 28 dp theme | ![Host](large-flutter.png) | ![Before](large-main.png) | ![After](large-gpui.png) |
| 16 dp slot | ![Host](tight-flutter.png) | ![Before](tight-main.png) | ![After](tight-gpui.png) |
| Disabled | ![Host](disabled-flutter.png) | ![Before](disabled-main.png) | ![After](disabled-gpui.png) |
| Delete only | ![Host](chip_removed-flutter.png) | ![Before](chip_removed-main.png) | ![After](chip_removed-gpui.png) |

## Measurement

Copy [avatar_test.dart](avatar_test.dart) beside the existing [Flutter host test](../../../scripts/platforms/flutter-host/test/host_test.dart) in a temporary host package. Set `DUI_FLUTTER_OUT` to a fresh directory and run `flutter test test/avatar_test.dart` there with Flutter 3.50.4 (framework fd84ba6db8). It records the source trees, viewports, 1× and 2× crops and host boxes. The first 15 probes reproduce the previous cohort. Four additional probes omit the avatar with a tight box, combine a 12 dp theme with 14 and 30 dp slot widths, and put a 16 dp explicit icon in a 26 dp wide slot.

In each isolated build use the host's `cases.json` as the cases in a temporary copy of the measured Flutter styles table. Use the same official crop files for both revisions. Run [compare-platform-pictures](../../../adapters/render-gpui/scripts/compare-platform-pictures.mjs) for `flutter-styles` filtered to `part.` and `flutter` filtered to `chip.input` at both scales with `DUI_DRAW_BOXES=1`. For each viewport render the expanded model through draw-models at 1× with only the root viewport width and height changed. The source facts and checked-in measured tables stay intact.

[Build hashes](builds.txt) identify the mapper, expander and renderer. [Geometry](geometry.json) lists the host hierarchy and the expanded model's boxes in logical pixels, ordered as x, y, width, height. The two widths agree in Flutter and both device scales agree in GPUI. [Per-image measurements](samples.tsv) count pixels where any RGB channel differs from Flutter by more than two, with alpha, summed absolute RGB error, diagnostic counts and SHA-256 digests recorded separately. [Historical measurements](previous.tsv) pair identical host PNGs with earlier renders. The earlier case called enabled lacked an action and corresponds to passive here.
