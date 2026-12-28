English | [简体中文](../zh-CN/flutter-records.md) | [한국어](../ko/flutter-records.md)

# Flutter SDK declaration lookup

[Decision rules](flutter-decisions.md) · [Operation columns](flutter-operation-fields.md) · [Worked cases](flutter-operation-cases.md)

[Scope](flutter-audit.md) · [Review rules](flutter-roles.md) · [Reference rules](flutter-consumers.md) · [Column guide](flutter-record-fields.md)

[dui `4c1b3ecc1`](https://github.com/de-novo/dui/tree/4c1b3ecc1c96b51a2786585e7e941bec8e514c62) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

Find a declaration by library, spelling and form. The 47,664 source identities have 37,785 distinct names. Of those names, 7,857 occur more than once. Matching by name alone would lose 9,879 identities. Open the [source table](../evidence/flutter/3.50.4/sources.tsv) to resolve a file key.

`sdk00001` means row `1` of the original reader output at this pin. Keep the [reader digest](flutter-audit.md), file and location when comparing another revision. Each table is a tab-separated text file with a single header. The tables contain analytical results and references. SDK code stays outside the repository.

## How to follow one input

1. In the [switch rows](../evidence/flutter/3.50.4/declarations/material-12.tsv), search for `material.Switch.value`. The two arguments `sdk26088` and `sdk26117` belong to different constructors. Both reach `sdk26145`. Read the [field](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L204), then the [consumer](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L637). Retain the selected constructor and the owning state update when checking a toggle.
2. For [`material.TextField.cursorWidth`](../evidence/flutter/3.50.4/declarations/material-13.tsv), follow `sdk26737` to `sdk26809`. The latter retains `unclassified` from the inventory but also a registered receiver, two body references and a [test read](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_field_test.dart#L1037). Only the [second use](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1727) forwards to the editor. The [first](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1055) reports a diagnostic. Check the [value and write](flutter-traces.md) independently.
3. Separate the [`RenderBox.size` getter and setter](../evidence/flutter/3.50.4/declarations/rendering-01.tsv) `sdk29872` and `sdk29873`. The getter has 582 body reads and the setter has 94 writes. Keep a write and the later read on the same layout pass. [`sdk40777`](../evidence/flutter/3.50.4/declarations/widgets-03.tsv) has no body use of `GestureDetector.onTapMove` here. Follow [recognizer wiring](flutter-detectors.md) before expecting a callback.

## Search by original ID or library

`Open` counts the original `unclassified` reason only. `Mobile` means a reached [source file](flutter-mobile-scope.md). `Export` means the declaration or its owner appeared in the [resolved export surface](flutter-roles.md). None of these counts is a support percentage.

| File | First | Last | Rows | Open | Mobile | Export |
| --- | --- | --- | --- | --- | --- | --- |
| [`dart-ui-01`](../evidence/flutter/3.50.4/declarations/dart-ui-01.tsv) · [Operations](../evidence/flutter/3.50.4/operations/dart-ui-01.tsv) | sdk00001 | sdk01550 | 1550 | 872 | 1550 | 1550 |
| [`dart-ui-02`](../evidence/flutter/3.50.4/declarations/dart-ui-02.tsv) · [Operations](../evidence/flutter/3.50.4/operations/dart-ui-02.tsv) | sdk01551 | sdk01910 | 360 | 239 | 360 | 360 |
| [`animation`](../evidence/flutter/3.50.4/declarations/animation.tsv) · [Operations](../evidence/flutter/3.50.4/operations/animation.tsv) | sdk01911 | sdk02355 | 445 | 240 | 445 | 445 |
| [`cupertino-01`](../evidence/flutter/3.50.4/declarations/cupertino-01.tsv) · [Operations](../evidence/flutter/3.50.4/operations/cupertino-01.tsv) | sdk02356 | sdk03905 | 1550 | 294 | 1550 | 1550 |
| [`cupertino-02`](../evidence/flutter/3.50.4/declarations/cupertino-02.tsv) · [Operations](../evidence/flutter/3.50.4/operations/cupertino-02.tsv) | sdk03906 | sdk05455 | 1550 | 507 | 1550 | 1550 |
| [`cupertino-03`](../evidence/flutter/3.50.4/declarations/cupertino-03.tsv) · [Operations](../evidence/flutter/3.50.4/operations/cupertino-03.tsv) | sdk05456 | sdk05893 | 438 | 230 | 438 | 438 |
| [`dart_plugin_registrant`](../evidence/flutter/3.50.4/declarations/dart_plugin_registrant.tsv) · [Operations](../evidence/flutter/3.50.4/operations/dart_plugin_registrant.tsv) | sdk05894 | sdk05894 | 1 | 0 | 0 | 0 |
| [`foundation`](../evidence/flutter/3.50.4/declarations/foundation.tsv) · [Operations](../evidence/flutter/3.50.4/operations/foundation.tsv) | sdk05895 | sdk06747 | 853 | 536 | 834 | 819 |
| [`gestures`](../evidence/flutter/3.50.4/declarations/gestures.tsv) · [Operations](../evidence/flutter/3.50.4/operations/gestures.tsv) | sdk06748 | sdk08054 | 1307 | 883 | 1307 | 1307 |
| [`material-01`](../evidence/flutter/3.50.4/declarations/material-01.tsv) · [Operations](../evidence/flutter/3.50.4/operations/material-01.tsv) | sdk08055 | sdk09604 | 1550 | 637 | 1550 | 1550 |
| [`material-02`](../evidence/flutter/3.50.4/declarations/material-02.tsv) · [Operations](../evidence/flutter/3.50.4/operations/material-02.tsv) | sdk09605 | sdk11154 | 1550 | 585 | 1550 | 1550 |
| [`material-03`](../evidence/flutter/3.50.4/declarations/material-03.tsv) · [Operations](../evidence/flutter/3.50.4/operations/material-03.tsv) | sdk11155 | sdk12704 | 1550 | 661 | 1550 | 1550 |
| [`material-04`](../evidence/flutter/3.50.4/declarations/material-04.tsv) · [Operations](../evidence/flutter/3.50.4/operations/material-04.tsv) | sdk12705 | sdk14254 | 1550 | 53 | 1550 | 1550 |
| [`material-05`](../evidence/flutter/3.50.4/declarations/material-05.tsv) · [Operations](../evidence/flutter/3.50.4/operations/material-05.tsv) | sdk14255 | sdk15804 | 1550 | 0 | 1550 | 1550 |
| [`material-06`](../evidence/flutter/3.50.4/declarations/material-06.tsv) · [Operations](../evidence/flutter/3.50.4/operations/material-06.tsv) | sdk15805 | sdk17354 | 1550 | 0 | 1550 | 1550 |
| [`material-07`](../evidence/flutter/3.50.4/declarations/material-07.tsv) · [Operations](../evidence/flutter/3.50.4/operations/material-07.tsv) | sdk17355 | sdk18904 | 1550 | 0 | 1550 | 1550 |
| [`material-08`](../evidence/flutter/3.50.4/declarations/material-08.tsv) · [Operations](../evidence/flutter/3.50.4/operations/material-08.tsv) | sdk18905 | sdk20454 | 1550 | 0 | 1550 | 1550 |
| [`material-09`](../evidence/flutter/3.50.4/declarations/material-09.tsv) · [Operations](../evidence/flutter/3.50.4/operations/material-09.tsv) | sdk20455 | sdk22004 | 1550 | 202 | 1550 | 1550 |
| [`material-10`](../evidence/flutter/3.50.4/declarations/material-10.tsv) · [Operations](../evidence/flutter/3.50.4/operations/material-10.tsv) | sdk22005 | sdk23554 | 1550 | 856 | 1550 | 1550 |
| [`material-11`](../evidence/flutter/3.50.4/declarations/material-11.tsv) · [Operations](../evidence/flutter/3.50.4/operations/material-11.tsv) | sdk23555 | sdk25104 | 1550 | 658 | 1550 | 1550 |
| [`material-12`](../evidence/flutter/3.50.4/declarations/material-12.tsv) · [Operations](../evidence/flutter/3.50.4/operations/material-12.tsv) | sdk25105 | sdk26654 | 1550 | 595 | 1550 | 1550 |
| [`material-13`](../evidence/flutter/3.50.4/declarations/material-13.tsv) · [Operations](../evidence/flutter/3.50.4/operations/material-13.tsv) | sdk26655 | sdk27832 | 1178 | 602 | 1178 | 1178 |
| [`painting-01`](../evidence/flutter/3.50.4/declarations/painting-01.tsv) · [Operations](../evidence/flutter/3.50.4/operations/painting-01.tsv) | sdk27833 | sdk29382 | 1550 | 984 | 1516 | 1492 |
| [`painting-02`](../evidence/flutter/3.50.4/declarations/painting-02.tsv) · [Operations](../evidence/flutter/3.50.4/operations/painting-02.tsv) | sdk29383 | sdk29584 | 202 | 128 | 202 | 202 |
| [`physics`](../evidence/flutter/3.50.4/declarations/physics.tsv) · [Operations](../evidence/flutter/3.50.4/operations/physics.tsv) | sdk29585 | sdk29698 | 114 | 74 | 114 | 114 |
| [`rendering-01`](../evidence/flutter/3.50.4/declarations/rendering-01.tsv) · [Operations](../evidence/flutter/3.50.4/operations/rendering-01.tsv) | sdk29699 | sdk31248 | 1550 | 1240 | 1550 | 1550 |
| [`rendering-02`](../evidence/flutter/3.50.4/declarations/rendering-02.tsv) · [Operations](../evidence/flutter/3.50.4/operations/rendering-02.tsv) | sdk31249 | sdk32798 | 1550 | 1072 | 1550 | 1550 |
| [`rendering-03`](../evidence/flutter/3.50.4/declarations/rendering-03.tsv) · [Operations](../evidence/flutter/3.50.4/operations/rendering-03.tsv) | sdk32799 | sdk33133 | 335 | 242 | 335 | 335 |
| [`scheduler`](../evidence/flutter/3.50.4/declarations/scheduler.tsv) · [Operations](../evidence/flutter/3.50.4/operations/scheduler.tsv) | sdk33134 | sdk33238 | 105 | 76 | 105 | 105 |
| [`semantics`](../evidence/flutter/3.50.4/declarations/semantics.tsv) · [Operations](../evidence/flutter/3.50.4/operations/semantics.tsv) | sdk33239 | sdk33935 | 697 | 499 | 697 | 697 |
| [`services-01`](../evidence/flutter/3.50.4/declarations/services-01.tsv) · [Operations](../evidence/flutter/3.50.4/operations/services-01.tsv) | sdk33936 | sdk35485 | 1550 | 414 | 1547 | 1547 |
| [`services-02`](../evidence/flutter/3.50.4/declarations/services-02.tsv) · [Operations](../evidence/flutter/3.50.4/operations/services-02.tsv) | sdk35486 | sdk36369 | 884 | 448 | 884 | 884 |
| [`web`](../evidence/flutter/3.50.4/declarations/web.tsv) · [Operations](../evidence/flutter/3.50.4/operations/web.tsv) | sdk36370 | sdk36449 | 80 | 56 | 0 | 0 |
| [`widget_previews`](../evidence/flutter/3.50.4/declarations/widget_previews.tsv) · [Operations](../evidence/flutter/3.50.4/operations/widget_previews.tsv) | sdk36450 | sdk36508 | 59 | 38 | 59 | 59 |
| [`widgets-01`](../evidence/flutter/3.50.4/declarations/widgets-01.tsv) · [Operations](../evidence/flutter/3.50.4/operations/widgets-01.tsv) | sdk36509 | sdk38058 | 1550 | 900 | 1486 | 915 |
| [`widgets-02`](../evidence/flutter/3.50.4/declarations/widgets-02.tsv) · [Operations](../evidence/flutter/3.50.4/operations/widgets-02.tsv) | sdk38059 | sdk39608 | 1550 | 916 | 1550 | 1549 |
| [`widgets-03`](../evidence/flutter/3.50.4/declarations/widgets-03.tsv) · [Operations](../evidence/flutter/3.50.4/operations/widgets-03.tsv) | sdk39609 | sdk41158 | 1550 | 937 | 1550 | 1550 |
| [`widgets-04`](../evidence/flutter/3.50.4/declarations/widgets-04.tsv) · [Operations](../evidence/flutter/3.50.4/operations/widgets-04.tsv) | sdk41159 | sdk42708 | 1550 | 933 | 1550 | 1550 |
| [`widgets-05`](../evidence/flutter/3.50.4/declarations/widgets-05.tsv) · [Operations](../evidence/flutter/3.50.4/operations/widgets-05.tsv) | sdk42709 | sdk44258 | 1550 | 942 | 1550 | 1550 |
| [`widgets-06`](../evidence/flutter/3.50.4/declarations/widgets-06.tsv) · [Operations](../evidence/flutter/3.50.4/operations/widgets-06.tsv) | sdk44259 | sdk45808 | 1550 | 1050 | 1550 | 1550 |
| [`widgets-07`](../evidence/flutter/3.50.4/declarations/widgets-07.tsv) · [Operations](../evidence/flutter/3.50.4/operations/widgets-07.tsv) | sdk45809 | sdk47358 | 1550 | 920 | 1550 | 1550 |
| [`widgets-08`](../evidence/flutter/3.50.4/declarations/widgets-08.tsv) · [Operations](../evidence/flutter/3.50.4/operations/widgets-08.tsv) | sdk47359 | sdk47664 | 306 | 179 | 306 | 306 |
| Total | sdk00001 | sdk47664 | 47664 | 20698 | 47463 | 46852 |
