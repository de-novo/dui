[English](../en/flutter-access-paths.md) | [简体中文](../zh-CN/flutter-access-paths.md) | 한국어

# Flutter 공개 접근 경로 조회

[연결 규칙](flutter-access-rules.md) · [상속한 정의](flutter-access-bases.md) · [사례](flutter-access-cases.md) · [원래 선언](flutter-records.md)

[dui `6b830816f`](https://github.com/de-novo/dui/tree/6b830816f712b2d1431c2505f60347ad2fcce82a) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

앱에서 사용한 가져오기로 시작한다. 해당 내보내기 표에서 이름의 `id`를 찾는다. **선언한** 라이브러리의 멤버 표에서 그 ID와 `owner`를 대조한다. 의존성 소유자는 [의존성 표](../evidence/flutter/3.50.4/access/dependencies.tsv)를 사용한다. 읽기와 쓰기를 구분한다. `indexName`이 비어 있으면 선택한 [API 색인](flutter-index.md)에 이 접근 경로가 없다는 뜻이다.

예를 들어 [`material.TextEditingController`](../evidence/flutter/3.50.4/exports/material.tsv)는 `sdk39513`이다. [위젯 표](../evidence/flutter/3.50.4/access/widgets-11.tsv)에서 `TextEditingController.value`와 `TextEditingController.value=`를 찾는다. 읽기는 `x0302`, 쓰기는 `sdk39520`으로 연결된다. 전자는 [외부 표](../evidence/flutter/3.50.4/external-targets.tsv), 후자는 [선언 기록](flutter-records.md)에서 찾는다.

## 라이브러리별 내보내기

내보내기 6,572개가 가리키는 고유 토큰은 2,974개다. 이 중 29개는 의존성이나 Dart 라이브러리에서 온다. 같은 대상이 여러 라이브러리에 있을 수 있다. 게터와 세터가 한 변수 토큰을 공유하기도 한다.

| 내보내기 | 행 | 대상 | 판독 범위 밖 |
| --- | --- | --- | --- |
| [`animation`](../evidence/flutter/3.50.4/exports/animation.tsv) | 64 | 64 | 0 |
| [`cupertino`](../evidence/flutter/3.50.4/exports/cupertino.tsv) | 1491 | 1472 | 14 |
| [`dart:ui`](../evidence/flutter/3.50.4/exports/dart-ui.tsv) | 194 | 194 | 0 |
| [`foundation`](../evidence/flutter/3.50.4/exports/foundation.tsv) | 178 | 172 | 25 |
| [`gestures`](../evidence/flutter/3.50.4/exports/gestures.tsv) | 206 | 201 | 1 |
| [`material`](../evidence/flutter/3.50.4/exports/material.tsv) | 1894 | 1875 | 14 |
| [`painting`](../evidence/flutter/3.50.4/exports/painting.tsv) | 194 | 187 | 0 |
| [`physics`](../evidence/flutter/3.50.4/exports/physics.tsv) | 12 | 12 | 0 |
| [`rendering`](../evidence/flutter/3.50.4/exports/rendering.tsv) | 625 | 596 | 1 |
| [`scheduler`](../evidence/flutter/3.50.4/exports/scheduler.tsv) | 30 | 26 | 0 |
| [`semantics`](../evidence/flutter/3.50.4/exports/semantics.tsv) | 61 | 60 | 1 |
| [`services`](../evidence/flutter/3.50.4/exports/services.tsv) | 246 | 243 | 3 |
| [`widget_previews`](../evidence/flutter/3.50.4/exports/widget_previews.tsv) | 9 | 9 | 0 |
| [`widgets`](../evidence/flutter/3.50.4/exports/widgets.tsv) | 1368 | 1349 | 14 |

## 선언 라이브러리별 멤버

대소문자를 구별해 첫 이름과 마지막 이름을 포함한 범위다. 큰 소유자는 연속 파일에 걸칠 수 있다. SDK 소유자 2,268개의 경로 72,631개와 의존성 소유자 17개의 경로 788개를 구분한다. SDK 대조에는 전자만 넣는다. 각 탭 구분 파일에는 헤더가 있다.

| 멤버 | 첫 소유자 | 마지막 소유자 | 행 | 색인 | 상속 | 쓰기 |
| --- | --- | --- | --- | --- | --- | --- |
| [`animation`](../evidence/flutter/3.50.4/access/animation.tsv) | `AlwaysStoppedAnimation` | `TweenSequenceItem` | 799 | 333 | 482 | 25 |
| [`cupertino-01`](../evidence/flutter/3.50.4/access/cupertino-01.tsv) | `CupertinoActionSheet` | `CupertinoIcons` | 1550 | 1153 | 386 | 4 |
| [`cupertino-02`](../evidence/flutter/3.50.4/access/cupertino-02.tsv) | `CupertinoIcons` | `CupertinoSlidingSegmentedControl` | 1550 | 952 | 678 | 13 |
| [`cupertino-03`](../evidence/flutter/3.50.4/access/cupertino-03.tsv) | `CupertinoSlidingSegmentedControl` | `RestorableCupertinoTabController` | 772 | 370 | 368 | 1 |
| [`dart-ui-01`](../evidence/flutter/3.50.4/access/dart-ui-01.tsv) | `AccessibilityFeatures` | `SceneBuilder` | 1550 | 858 | 599 | 38 |
| [`dart-ui-02`](../evidence/flutter/3.50.4/access/dart-ui-02.tsv) | `SceneBuilder` | `ViewPadding` | 779 | 384 | 289 | 15 |
| [`dependencies`](../evidence/flutter/3.50.4/access/dependencies.tsv) | `ByteData` | `ValueNotifier` | 788 | 0 | 464 | 23 |
| [`foundation`](../evidence/flutter/3.50.4/access/foundation.tsv) | `AbstractNode` | `WriteBuffer` | 1368 | 454 | 893 | 7 |
| [`gestures-01`](../evidence/flutter/3.50.4/access/gestures-01.tsv) | `BaseTapAndDragGestureRecognizer` | `PointerMoveEvent` | 1550 | 500 | 1077 | 130 |
| [`gestures-02`](../evidence/flutter/3.50.4/access/gestures-02.tsv) | `PointerMoveEvent` | `VerticalMultiDragGestureRecognizer` | 1204 | 285 | 943 | 96 |
| [`material-01`](../evidence/flutter/3.50.4/access/material-01.tsv) | `AboutDialog` | `ChipThemeData` | 1550 | 849 | 696 | 0 |
| [`material-02`](../evidence/flutter/3.50.4/access/material-02.tsv) | `ChipThemeData` | `DropdownMenuCloseBehavior` | 1550 | 846 | 683 | 3 |
| [`material-03`](../evidence/flutter/3.50.4/access/material-03.tsv) | `DropdownMenuCloseBehavior` | `Icons` | 1550 | 1029 | 565 | 0 |
| [`material-04`](../evidence/flutter/3.50.4/access/material-04.tsv) | `Icons` | `Icons` | 1550 | 1550 | 0 | 0 |
| [`material-05`](../evidence/flutter/3.50.4/access/material-05.tsv) | `Icons` | `Icons` | 1550 | 1549 | 1 | 0 |
| [`material-06`](../evidence/flutter/3.50.4/access/material-06.tsv) | `Icons` | `Icons` | 1550 | 1548 | 1 | 0 |
| [`material-07`](../evidence/flutter/3.50.4/access/material-07.tsv) | `Icons` | `Icons` | 1550 | 1549 | 1 | 0 |
| [`material-08`](../evidence/flutter/3.50.4/access/material-08.tsv) | `Icons` | `Icons` | 1550 | 1549 | 1 | 0 |
| [`material-09`](../evidence/flutter/3.50.4/access/material-09.tsv) | `Icons` | `MaterialBannerThemeData` | 1550 | 1122 | 410 | 13 |
| [`material-10`](../evidence/flutter/3.50.4/access/material-10.tsv) | `MaterialBannerThemeData` | `PaginatedDataTable` | 1550 | 782 | 852 | 18 |
| [`material-11`](../evidence/flutter/3.50.4/access/material-11.tsv) | `PaginatedDataTable` | `SegmentedButtonState` | 1550 | 807 | 726 | 7 |
| [`material-12`](../evidence/flutter/3.50.4/access/material-12.tsv) | `SegmentedButtonState` | `TextTheme` | 1550 | 795 | 707 | 5 |
| [`material-13`](../evidence/flutter/3.50.4/access/material-13.tsv) | `Theme` | `ZoomPageTransitionsBuilder` | 719 | 418 | 282 | 2 |
| [`painting-01`](../evidence/flutter/3.50.4/access/painting-01.tsv) | `Accumulator` | `RoundedSuperellipseBorder` | 1550 | 951 | 626 | 7 |
| [`painting-02`](../evidence/flutter/3.50.4/access/painting-02.tsv) | `RoundedSuperellipseBorder` | `WordBoundary` | 409 | 258 | 136 | 13 |
| [`physics`](../evidence/flutter/3.50.4/access/physics.tsv) | `BoundedFrictionSimulation` | `Tolerance` | 123 | 58 | 61 | 7 |
| [`rendering-01`](../evidence/flutter/3.50.4/access/rendering-01.tsv) | `AlignmentGeometryTween` | `OpacityLayer` | 1550 | 581 | 1100 | 89 |
| [`rendering-02`](../evidence/flutter/3.50.4/access/rendering-02.tsv) | `OpacityLayer` | `RenderAppKitView` | 1550 | 378 | 1327 | 80 |
| [`rendering-03`](../evidence/flutter/3.50.4/access/rendering-03.tsv) | `RenderAppKitView` | `RenderConstrainedOverflowBox` | 1550 | 178 | 1418 | 88 |
| [`rendering-04`](../evidence/flutter/3.50.4/access/rendering-04.tsv) | `RenderConstrainedOverflowBox` | `RenderFittedBox` | 1550 | 297 | 1253 | 126 |
| [`rendering-05`](../evidence/flutter/3.50.4/access/rendering-05.tsv) | `RenderFittedBox` | `RenderIntrinsicHeight` | 1550 | 317 | 1359 | 104 |
| [`rendering-06`](../evidence/flutter/3.50.4/access/rendering-06.tsv) | `RenderIntrinsicHeight` | `RenderOpacity` | 1550 | 405 | 1310 | 87 |
| [`rendering-07`](../evidence/flutter/3.50.4/access/rendering-07.tsv) | `RenderOpacity` | `RenderRepaintBoundary` | 1550 | 317 | 1370 | 105 |
| [`rendering-08`](../evidence/flutter/3.50.4/access/rendering-08.tsv) | `RenderRepaintBoundary` | `RenderSliverCrossAxisGroup` | 1550 | 158 | 1419 | 100 |
| [`rendering-09`](../evidence/flutter/3.50.4/access/rendering-09.tsv) | `RenderSliverCrossAxisGroup` | `RenderSliverList` | 1550 | 84 | 1466 | 76 |
| [`rendering-10`](../evidence/flutter/3.50.4/access/rendering-10.tsv) | `RenderSliverList` | `RenderSliverWithKeepAliveMixin` | 1550 | 113 | 1437 | 83 |
| [`rendering-11`](../evidence/flutter/3.50.4/access/rendering-11.tsv) | `RenderSliverWithKeepAliveMixin` | `RenderingFlutterBinding` | 1550 | 373 | 1271 | 99 |
| [`rendering-12`](../evidence/flutter/3.50.4/access/rendering-12.tsv) | `RenderingFlutterBinding` | `WrapParentData` | 1182 | 461 | 742 | 77 |
| [`scheduler`](../evidence/flutter/3.50.4/access/scheduler.tsv) | `PerformanceModeRequestHandle` | `TickerProvider` | 145 | 98 | 57 | 3 |
| [`semantics`](../evidence/flutter/3.50.4/access/semantics.tsv) | `AccessibilityFocusBlockType` | `TooltipSemanticsEvent` | 732 | 542 | 199 | 105 |
| [`services-01`](../evidence/flutter/3.50.4/access/services-01.tsv) | `AndroidMotionEvent` | `PhysicalKeyboardKey` | 1550 | 978 | 528 | 6 |
| [`services-02`](../evidence/flutter/3.50.4/access/services-02.tsv) | `PhysicalKeyboardKey` | `UiKitViewGestureBlockingPolicy` | 1550 | 1010 | 553 | 6 |
| [`services-03`](../evidence/flutter/3.50.4/access/services-03.tsv) | `UiKitViewGestureBlockingPolicy` | `UndoManagerClient` | 40 | 16 | 21 | 1 |
| [`widget_previews`](../evidence/flutter/3.50.4/access/widget_previews.tsv) | `MultiPreview` | `PreviewThemeData` | 74 | 44 | 30 | 8 |
| [`widgets-01`](../evidence/flutter/3.50.4/access/widgets-01.tsv) | `AbsorbPointer` | `CallbackShortcuts` | 1550 | 539 | 1047 | 9 |
| [`widgets-02`](../evidence/flutter/3.50.4/access/widgets-02.tsv) | `CallbackShortcuts` | `DraggableScrollableActuator` | 1550 | 469 | 1057 | 4 |
| [`widgets-03`](../evidence/flutter/3.50.4/access/widgets-03.tsv) | `DraggableScrollableActuator` | `FractionalTranslation` | 1550 | 655 | 882 | 24 |
| [`widgets-04`](../evidence/flutter/3.50.4/access/widgets-04.tsv) | `FractionalTranslation` | `ListView` | 1550 | 523 | 1015 | 6 |
| [`widgets-05`](../evidence/flutter/3.50.4/access/widgets-05.tsv) | `ListWheelChildBuilderDelegate` | `OrientationBuilder` | 1550 | 728 | 899 | 10 |
| [`widgets-06`](../evidence/flutter/3.50.4/access/widgets-06.tsv) | `OrientationBuilder` | `RawAutocomplete` | 1550 | 427 | 1114 | 15 |
| [`widgets-07`](../evidence/flutter/3.50.4/access/widgets-07.tsv) | `RawAutocomplete` | `RenderTwoDimensionalViewport` | 1550 | 404 | 1236 | 62 |
| [`widgets-08`](../evidence/flutter/3.50.4/access/widgets-08.tsv) | `RenderTwoDimensionalViewport` | `ScrollHoldController` | 1550 | 558 | 1087 | 26 |
| [`widgets-09`](../evidence/flutter/3.50.4/access/widgets-09.tsv) | `ScrollHoldController` | `SliverClipRRect` | 1550 | 658 | 915 | 23 |
| [`widgets-10`](../evidence/flutter/3.50.4/access/widgets-10.tsv) | `SliverClipRRect` | `TapRegion` | 1550 | 517 | 1123 | 7 |
| [`widgets-11`](../evidence/flutter/3.50.4/access/widgets-11.tsv) | `TapRegion` | `WidgetSpan` | 1550 | 777 | 855 | 38 |
| [`widgets-12`](../evidence/flutter/3.50.4/access/widgets-12.tsv) | `WidgetSpan` | `Wrap` | 735 | 334 | 492 | 21 |

## 저장소 루트에서 반복

첫 명령은 두 접근 방향을 반환한다. 둘째 명령은 SDK 경로, 색인에 있는 SDK 경로, 색인에 없는 SDK 경로와 기타 소유자 경로 순으로 `72631 33888 38743 788`을 출력한다.

```sh
awk -F '\t' '$1=="sdk39513" && ($2=="TextEditingController.value" || $2=="TextEditingController.value=")' docs/evidence/flutter/3.50.4/access/*.tsv
awk -F '\t' 'FNR>1 && $1~/^sdk/ {n++; i+=($11!="-")} FNR>1 && $1~/^x/ {x++} END {print n,i,n-i,x}' docs/evidence/flutter/3.50.4/access/*.tsv
```
