# Android source and plan isolation

Compose reads a frozen authored declaration. Android View reads the separately lowered fields. At each width the harness repaints the source after a candidate-only edit, then applies a different edit to the source. The source stays byte-identical after every candidate edit. Both edits change more than 30 whole-frame pixels in every row. Four repeated arms have maximum channel difference zero. The bitmaps come from Robolectric native software Canvas, SDK 33, density 1. Run the isolated Gradle project with `./run.sh` on a Linux host with the Android SDK. The older [shared-input study](../android-field-replay/README.md) records toolkit geometry and controls.

Counts below use maximum RGB channel difference above 20. They are the same at 390×844 and 1440×920. The second and third columns compare baseline Compose to baseline View and the edited View to baseline View, respectively.

| Meaning | Paired difference | View plan edit | Source edit |
|---|---:|---:|---:|
| flow.block | 0 | 1,920 | 1,440 |
| flow.inline | 24 | 156 | 192 |
| layout.axis | 1,159 | 960 | 1,152 |
| text.run | 1,120 | 1,607 | 805 |
| image.fit | 0 | 238 | 207 |
| control.edit | 15,769 | 171 | 305 |
| control.action | 940 | 160 | 2,098 |
| scroll.axis | 0 | 372 | 1,488 |
| style.winner | 0 | 2,640 | 2,448 |
| style.default | 320 | 320 | 320 |
| length.resolve | 0 | 960 | 1,280 |
| paint.order | 0 | 440 | 440 |

Two zero-pixel baselines have a semantic limitation. Reversing background and padding changes Compose by 2,448 pixels. The View setter-order control stays identical. Both length arms calculate a proportional width using the fixture's supplied parent width before setting the child size. The source applies the result as a Dp constant. A native proportional layout responding to a changed proposal remains unverified.

The inline drawer uses a ReplacementSpan for Compose inline content. The prior geometry trace found a 48px Compose label and a 40px View label in the horizontal row, while the icon starts at x=116 on both. At a fixed 90px text width the two text containers reported heights of 76 and 79px. Those observations locate the differences in text and layout. The exact contribution of text padding and glyph paint still needs an independent intervention. Material TextField and EditText have different decorations inside the same 200×80 frame. Material Button and the native View button also differ in their minimum size and appearance. Outside the provided CompositionLocal, the source uses its local default while the View uses the theme background.

[390 comparison](evidence/plate-source-native-390.png) · [1440 comparison](evidence/plate-source-native-1440.png) · [Field edits and raw counts](evidence/results.json) · [Recorded toolkit bounds](../android-field-replay/evidence/results.json)

The repository copy trims trailing whitespace in the two Gradle console logs. The checksums of the bitmaps and measurement JSON are the captured checksums.
