[English](../en/flutter-migration.md) | [简体中文](../zh-CN/flutter-migration.md) | 한국어

# Flutter 변환 경로와 제품 연결 범위

[#2033](https://github.com/de-novo/dui/issues/2033), [#2038](https://github.com/de-novo/dui/issues/2038)의 [대조 판본](https://github.com/de-novo/dui/tree/63b769c91f46447a412049166a4da6426f56e856)이다. CLI에 Flutter 경로 탐색이 있고 네이티브 스타일 변환기에는 별도 입증 경로가 있다. 탐색 보고서와 입증 도구 연결부 모두 실행된 Flutter 화면을 배포 렌더러에 공급하지 않는다. 소스와 매니페스트를 정적으로 검토했다.

[후속 대조 · 아이콘 방향](#icon-direction) · [첫 모바일 동작](mobile-comparison.md#trials)

## CLI와 입증 도구


- [지도 명령 분기](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui/src/screen_map.rs)는 명시 대상이 없으면 [네이티브 경로 탐색](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui/src/native_map.rs)을 선택할 수 있다. 프로필 제외 조건과 앱 루트를 먼저 확인한다. 같은 위치에 `pubspec.yaml`과 해당하는 네이티브 자바스크립트 패키지가 있으면 후자가 우선할 수 있다. [Dart 도구](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/flutter/bin/discover.dart)는 Flutter SDK 의존성을 요구하며 `lib` 아래 Dart 파일을 훑는다.
- [탐색 매니페스트](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/flutter/pubspec.yaml)는 analyzer 14.7.0을 고정한다. [SDK 조사](flutter-declarations.md)는 14.8.0을 쓴다. 실행 파일, 도구 잠금과 패키지 구성을 각각 기록한다. CLI는 Dart 버전 출력과 내장 파일을 해시하고 오프라인으로 잠긴 의존성 복원을 시도한 뒤 네트워크로 재시도할 수 있다. 빈 캐시는 별도 준비 조건이다. 이번 조사에서 두 복원 모두 실행하지 않았다.
- 아카이브에는 선언된 화면, 해결·미해결 관계, 한계와 별도 소스 미리보기가 들어간다. 이 경로의 `report.json`은 `cells` 목록이 비어 있다. 화면 선언만으로는 실행 상태, 확정 장식, 적중 결과와 픽셀 근거를 얻지 못한다.
- 모든 [워크스페이스 구성원](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/Cargo.toml)에서 [dui](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui/Cargo.toml)로부터 일반·빌드 로컬 의존성을 전이적으로 따른다. 선택 및 대상별 항목도 포함하고 개발 의존성은 제외한다. 이 넓은 범위에서도 17개 중 14개에 도달하며 [dui-native-map](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/Cargo.toml)은 빠진다. 바이너리 검사와 동적 실행은 하지 않았다.
- 입증 도구의 [오프라인 변환](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/scripts/platforms/convert.mjs)은 입력 순서, 맥락과 출처를 연결한다. [스타일 처리](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/style-facts.mjs)와 [객체 전달](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/inputs.mts)은 [WASM 연결부](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/rust.mts)와 [예시 진입점](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/examples/native-map-tools.rs)을 쓴다. 정확한 경로는 [Rust 선택과 쓰기](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/declarations/write.rs)를 따른다. 무단위, 알 수 없는 단위, 값 생략, 명시적 null, 불투명한 콜백과 미해결 결과는 표현이 다르다.

## 맥락 처리 동작


[주변 조건](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/rules/input/native-surroundings.v1.json)에서 분기 판단은 표와 동작, 연결은 동작과 전체 입력 경로, 구현은 파일과 함수로 식별한다. 옵션, 활성 조건, 기본값, 출력과 실패를 따로 남긴다. Rust로 옮길 때 고정된 동일 사례에서 기존 경로와 대체 경로를 비교한다. 제품 연결과 독립 비교를 추가 요건으로 기록한다. [스타일 리더 57개](flutter-conversion.md)와 별도 판단이다.

규칙 388개가 고유 입력 경로 427개에 대해 동작 74개를 고른다. 이 중 205개는 연결, 216개는 직접 변환 밖 판정, 3개는 쓰기 없는 등록, 3개는 스타일 목록 밖이다. `safeArea`는 Compose와, `barBackground`는 Android와 공유한다. 동작당 판단은 하나씩 두고 플랫폼 옵션을 붙인다.

마지막 3개는 [CarouselController.initialItem과 leadingItem](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart#L1900), [FlexibleSpaceBarSettings.isScrolledUnder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/flexible_space_bar.dart#L419)다. 초기 위치, 연결 후 스크롤 조회와 상속된 스크롤 상태를 구분한다. [조회 사례](flutter-traces.md)를 본다.

## Rust 진입점


[Flutter 분기표](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/mod.rs)는 [연결부](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/flutter.mts)를 통해 경로 265개에서 쓰는 동작 40개를 담는다. 함수는 고유 38개다. `limitWhenOpen`과 `sizeWhenOpen`, `flutterOpenType`과 `flutterTextStyle`이 각각 함수를 공유한다. 인자별 판단은 따로 확인한다.

| 동작 | 진입점 | ID | 연결 | 별도 판정 | 첫 표기 |
| --- | --- | --- | --- | --- | --- |
| `actionLine` | [`placement::action_line`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L236) | 2 | 0 | 2 | `material.SnackBar.actionOverflowThreshold` |
| `barRoom` | [`buttons::room`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L98) | 2 | 0 | 2 | `material.ButtonBar.layoutBehavior` |
| `behindBar` | [`placement::behind`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L216) | 2 | 0 | 2 | `material.Scaffold.extendBody` |
| `borderLayer` | [`defaults::border`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L222) | 2 | 0 | 2 | `material.Material.borderOnForeground` |
| `buttonText` | [`buttons::text_color`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L71) | 6 | 0 | 6 | `material.MaterialButton.textTheme` |
| `cellOrder` | [`defaults::cell`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L261) | 2 | 0 | 2 | `widgets.TwoDimensionalScrollView.mainAxis` |
| `chipCheck` | [`buttons::chip`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L179) | 1 | 0 | 1 | `material.ChipThemeData.brightness` |
| `cursorNotifier` | [`editing::notifier`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/editing.rs#L71) | 1 | 1 | 0 | `rendering.RenderEditable.showCursor` |
| `denser` | [`defaults::density`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L134) | 3 | 0 | 3 | `material.RawMaterialButton.visualDensity` |
| `displayCorners` | [`defaults::corners`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L279) | 1 | 0 | 1 | `dart:ui.FlutterView.displayCornerRadii` |
| `edgesInside` | [`placement::edges`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L71) | 1 | 0 | 1 | `widgets.RelativePositionedTransition.size` |
| `filterLayer` | [`defaults::filter`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L186) | 3 | 0 | 3 | `widgets.BackdropFilter.blendMode` |
| `flutterOpenType` | [`text_style::settings`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/text_style.rs#L235) | 2 | 2 | 0 | `painting.TextStyle.fontFeatures` |
| `flutterTextStyle` | [`text_style::settings`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/text_style.rs#L235) | 166 | 166 | 0 | `painting.TextStyle.decoration` |
| `freeChild` | [`buttons::free`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L279) | 1 | 0 | 1 | `widgets.InteractiveViewer.constrained` |
| `heightShadow` | [`buttons::shadow`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L145) | 1 | 0 | 1 | `material.DropdownButton.elevation` |
| `iconColors` | [`defaults::icon`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L253) | 1 | 0 | 1 | `widgets.ImageIcon.useOriginalColors` |
| `leftCursor` | [`defaults::cursor`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L246) | 2 | 0 | 2 | `widgets.EditableText.backgroundCursorColor` |
| `limitWhenOpen` | [`placement::constrained`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L31) | 4 | 0 | 4 | `rendering.RenderLimitedBox.maxWidth` |
| `lineColor` | [`buttons::line`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L195) | 1 | 0 | 1 | `material.TabBar.automaticIndicatorColorAdjustment` |
| `magnifierPlace` | [`defaults::magnifier`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L65) | 1 | 0 | 1 | `cupertino.CupertinoTextMagnifier.horizontalScreenEdgePadding` |
| `menuAligned` | [`buttons::menu`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L134) | 3 | 0 | 3 | `material.ButtonThemeData.alignedDropdown` |
| `middleAt` | [`defaults::middle`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L85) | 2 | 0 | 2 | `cupertino.CupertinoMenuItem.leadingMidpointAlignment` |
| `middleOfBar` | [`placement::middle`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L182) | 5 | 0 | 5 | `material.AppBar.centerTitle` |
| `movedEdge` | [`placement::moved`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L112) | 1 | 0 | 1 | `material.RefreshIndicator.edgeOffset` |
| `ownRoom` | [`placement::room`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L61) | 2 | 0 | 2 | `rendering.RenderConstrainedOverflowBox.fit` |
| `placeInParent` | [`placement::offset`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L174) | 1 | 0 | 1 | `rendering.BoxParentData.offset` |
| `raisedBar` | [`buttons::bar`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L252) | 2 | 0 | 1 | `material.SliverAppBar.forceElevated` |
| `raisedSurface` | [`buttons::surface`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/buttons.rs#L213) | 1 | 0 | 1 | `material.ThemeData.applyElevationOverlayColor` |
| `scrollbarOrientation` | [`wheel::orientation`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/wheel.rs#L80) | 2 | 2 | 0 | `material.Scrollbar.scrollbarOrientation` |
| `selectionControls` | [`editing::controls`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/editing.rs#L60) | 1 | 0 | 0 | `widgets.EditableText.selectionControls` |
| `shareOfChild` | [`placement::share`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L129) | 4 | 0 | 4 | `widgets.SizeTransition.sizeFactor` |
| `sizeWhenOpen` | [`placement::constrained`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L31) | 2 | 0 | 2 | `widgets.Placeholder.fallbackWidth` |
| `strutFont` | [`defaults::font`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L290) | 9 | 9 | 0 | `widgets.Text.strutStyle` |
| `tabMark` | [`placement::mark`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L224) | 3 | 0 | 3 | `material.TabBar.indicatorSize` |
| `tooltipPlace` | [`defaults::tooltip`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/defaults.rs#L30) | 5 | 0 | 5 | `widgets.TooltipPositionContext.target` |
| `treeStep` | [`placement::tree_step`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/placement.rs#L94) | 2 | 0 | 2 | `rendering.RenderTreeSliver.indentation` |
| `typography` | [`typography::styles`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/typography.rs#L51) | 1 | 0 | 1 | `material.ThemeData.typography` |
| `wheelBounds` | [`wheel::bounds`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/wheel.rs#L5) | 10 | 10 | 0 | `widgets.ListWheelScrollView.itemExtent` |
| `wheelLens` | [`wheel::lens`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/wheel.rs#L38) | 4 | 4 | 0 | `widgets.ListWheelScrollView.magnification` |

## 입증 스크립트의 진입점


나머지 경로 162개의 동작 34개는 [스크립트 처리기](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/surroundings.mjs#L26-L55)에서 시작한다. [그리기](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/drawing.mts#L127-L140)의 `notchedBar`, [컨트롤 해석](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/control-resolution.mjs#L1-L5)의 방향 계산 등 위임 호출도 따른다. 스크립트에 진입점이 있어도 동작 전체가 이전 대상으로 남는다고 볼 수 없다.

| 동작 | 진입점 | ID | 연결 | 별도 판정 | 첫 표기 |
| --- | --- | --- | --- | --- | --- |
| `barBackground` | [`android-windows.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/android-windows.mjs#L22) | 4 | 0 | 4 | `services.SystemUiOverlayStyle.systemNavigationBarContrastEnforced` |
| `boxInLine` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L51) | 2 | 2 | 0 | `painting.PlaceholderSpan.alignment` |
| `callback` | [`callback-results.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/callback-results.mjs#L15) | 27 | 2 | 25 | `rendering.RenderClipOval.clipper` |
| `callbackPlace` | [`callback-results.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/callback-results.mjs#L30) | 2 | 0 | 2 | `material.Tooltip.positionDelegate` |
| `carouselItems` | [`carousel-items.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/carousel-items.mjs#L7) | 5 | 0 | 3 | `material.CarouselView.flexWeights` |
| `clipMode` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L7) | 14 | 1 | 13 | `rendering.ClipRRectLayer.clipBehavior` |
| `clippedOverlap` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L89) | 4 | 0 | 4 | `rendering.RenderSliverClipRRect.clipOverlap` |
| `collapsingBackground` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L102) | 1 | 0 | 1 | `material.FlexibleSpaceBar.collapseMode` |
| `columnsByWidth` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L131) | 1 | 0 | 1 | `rendering.SliverGridDelegateWithMaxCrossAxisExtent.maxCrossAxisExtent` |
| `crossOrder` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L138) | 5 | 0 | 5 | `rendering.RenderViewportBase.crossAxisDirection` |
| `decodedSize` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L40) | 4 | 0 | 4 | `painting.ResizeImage.width` |
| `eachRow` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L71) | 1 | 0 | 1 | `rendering.RenderTable.rowDecorations` |
| `fillRemaining` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L72) | 1 | 0 | 1 | `widgets.SliverFillRemaining.hasScrollBody` |
| `imageCenter` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L29) | 4 | 1 | 3 | `painting.DecorationImage.centerSlice` |
| `keyboard` | [`screen-insets.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/screen-insets.mjs#L34) | 3 | 0 | 3 | `cupertino.CupertinoPageScaffold.resizeToAvoidBottomInset` |
| `lineOfFont` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L61) | 1 | 1 | 0 | `painting.TextStyle.decorationThickness` |
| `middleTitle` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L117) | 1 | 0 | 1 | `cupertino.CupertinoSliverNavigationBar.alwaysShowMiddle` |
| `notchedBar` | [`drawing.mts`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/drawing.mts#L127) | 3 | 0 | 3 | `material.BottomAppBar.shape` |
| `ownColumns` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L41) | 2 | 0 | 2 | `rendering.RenderTable.textDirection` |
| `ownOffset` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L58) | 1 | 0 | 1 | `widgets.SlideTransition.textDirection` |
| `ownOrder` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L29) | 5 | 0 | 5 | `rendering.RenderFlex.textDirection` |
| `ownPicture` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L48) | 4 | 0 | 4 | `widgets.Icon.textDirection` |
| `ownSides` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L24) | 14 | 0 | 14 | `rendering.RenderAligningShiftedBox.textDirection` |
| `pageEnds` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L62) | 2 | 0 | 2 | `widgets.PageView.padEnds` |
| `restingBackground` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L110) | 2 | 0 | 2 | `cupertino.CupertinoNavigationBar.automaticBackgroundVisibility` |
| `safeArea` | [`screen-insets.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/screen-insets.mjs#L16) | 16 | 0 | 16 | `widgets.SafeArea.left` |
| `scrollbarSide` | [`own-direction.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L63) | 1 | 0 | 1 | `widgets.ScrollbarPainter.textDirection` |
| `selectionToolbar` | [`toolbar-places.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/toolbar-places.mjs#L18) | 14 | 0 | 14 | `cupertino.CupertinoAdaptiveTextSelectionToolbar.anchors` |
| `shrinkingHeader` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L79) | 2 | 0 | 2 | `rendering.RenderSliverPersistentHeader.minExtent` |
| `shrinkingRow` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L124) | 1 | 0 | 1 | `cupertino.CupertinoSliverNavigationBar.bottomMode` |
| `sliverStack` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L142) | 4 | 4 | 0 | `rendering.RenderViewportBase.paintOrder` |
| `textScale` | [`paired-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/paired-facts.mjs#L16) | 2 | 0 | 0 | `widgets.Icon.applyTextScaling` |
| `viewLimits` | [`screen-insets.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/screen-insets.mjs#L26) | 4 | 0 | 4 | `dart:ui.ViewConstraints.minWidth` |
| `zeroOffset` | [`scroll-facts.mjs`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/scroll-facts.mjs#L51) | 5 | 0 | 5 | `material.ReorderableListView.anchor` |

## 다른 판단과 남은 과제


[값 선택](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/chosen-values.mjs#L54-L63)은 직접 목록 밖의 고유 키 8개와 동작 6개다. `animation`은 선택자 이름 공간이다. 표본마다 실제 API를 기록한다.

| 진입점 | 입력 |
| --- | --- |
| [`byAnimation`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/chosen-values.mjs#L44) | `animation` |
| [`byAppearance`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/chosen-values.mjs#L24) | `cupertino.CupertinoDynamicColor` |
| [`byProgress`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/flutter-choices.mjs#L27) | `animation.Tween` |
| [`byShade`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/chosen-values.mjs#L36) | `material.MaterialColor`, `material.MaterialAccentColor` |
| [`bySystem`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/chosen-values.mjs#L47) | `dart:ui.SystemColorPalette` |
| [`byTheme`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/flutter-choices.mjs#L24) | `material.ThemeData`, `material.ColorScheme` |

[그리기](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/scripts/platforms/drawing.mjs)에는 Flutter ID 38개와 [동작](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/rules/input/drawing.v1.json) 25개가 있다. 별도 판정된 셰이더 콜백 두 개가 스타일 목록과 겹치고 36개가 밖에 있다. 이 세 집합인 맥락, 선택과 그리기의 고유 키는 473개다. 값 선택자 등을 포함한 47개는 스타일 표기 3,740개 밖의 키다. 분석 단위가 다르다.

| 동작 | 입력 |
| --- | --- |
| `arc` | `dart:ui.Canvas.drawArc` |
| `background` | `rendering.RenderEditable.painter` |
| `calls` | `widgets.SnapshotWidget.painter` |
| `circle` | `dart:ui.Canvas.drawCircle` |
| `clipPath` | `dart:ui.Canvas.clipPath`, `dart:ui.Canvas.clipRRect`, `dart:ui.Canvas.clipRSuperellipse`, `rendering.ClipPathLayer.clipPath`, `rendering.ClipRRectLayer.clipRRect`, `rendering.ClipRSuperellipseLayer.clipRSuperellipse`, `rendering.ClipRectLayer.clipRect` |
| `clipRect` | `dart:ui.Canvas.clipRect` |
| `color` | `dart:ui.Canvas.drawColor`, `dart:ui.Canvas.drawPaint` |
| `concat` | `dart:ui.Canvas.transform` |
| `contentMask` | `rendering.RenderShaderMask.shaderCallback`, `rendering.ShaderMaskLayer.shader`, `widgets.ShaderMask.shaderCallback` |
| `foreground` | `rendering.RenderCustomPaint.foregroundPainter`, `rendering.RenderEditable.foregroundPainter`, `widgets.CustomPaint.foregroundPainter` |
| `image` | `dart:ui.Canvas.drawImage`, `dart:ui.Canvas.drawImageRect` |
| `line` | `dart:ui.Canvas.drawLine` |
| `oval` | `dart:ui.Canvas.drawOval` |
| `path` | `dart:ui.Canvas.drawPath`, `dart:ui.Canvas.drawRSuperellipse` |
| `points` | `dart:ui.Canvas.drawPoints` |
| `rect` | `dart:ui.Canvas.drawRect` |
| `restore` | `dart:ui.Canvas.restore` |
| `rotate` | `dart:ui.Canvas.rotate` |
| `roundRect` | `dart:ui.Canvas.drawRRect` |
| `save` | `dart:ui.Canvas.save` |
| `saveLayer` | `dart:ui.Canvas.saveLayer` |
| `scale` | `dart:ui.Canvas.scale` |
| `skew` | `dart:ui.Canvas.skew` |
| `translate` | `dart:ui.Canvas.translate` |
| `vertices` | `dart:ui.Canvas.drawVertices` |

[내용 동작](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/flutter/controls.rs) 7개(`tabItems`, `lying`, `fieldLines`, `spelling`, `panels`, `treeRows`, `wheelBands`)와 [컨트롤 대응](flutter-bindings.md), [모션](flutter-motion.md), [그리기 동작](flutter-paint.md), [의미 동작](flutter-semantics.md)은 따로 둔다. 이 기준은 분기와 구현 위치를 식별한다. 리더, 스크립트, 콜백과 렌더러 내부의 개별 조건에 대해 공통 이전·실행 판정은 아직 없다.

<a id="icon-direction"></a>

## 판독기 변경 전후의 뒤로 가기 화살표

위 표는 `63b769c91` 기준이다. 2026-12-29에 [`b6b67dd71`](https://github.com/de-novo/dui/tree/b6b67dd712a0822a1ef06f6228658c6e9181d36e)와 대조했다. [고정 입력](../evidence/flutter/3.50.4/effects/facts.tsv)이 같아도 다른 판독기를 거칠 수 있다. 후속 판본의 [`Cargo.toml`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/Cargo.toml#L1-L22)에서 [`dui`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/crates/dui/Cargo.toml#L1-L17)를 시작점으로 같은 방식으로 의존성을 따라가도 구성원 17개 중 14개에 도달하며 `dui-native-map`은 빠진다. [`native-source`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/crates/dui/src/native_map.rs#L222-L280) 기록과 증명 도구, 실행 중인 앱을 구별한다.

1. **선언.** Flutter 3.50.4의 [`Icons.arrow_back`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icons.dart#L2290-L2294)과 [해당 글꼴](flutter-icons.md)을 사용한다. [`Icon.textDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L260-L265)을 생략하면 주변 방향을 따른다. [`IconData`](https://api.flutter.dev/flutter/widgets/IconData/matchTextDirection.html)의 [`matchTextDirection`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon_data.dart#L43-L55) 기본값은 `false`이며 이 화살표는 `true`를 지정한다. 방향을 따르는 아이콘의 유효 방향이 RTL일 때만 중심 기준 [`Transform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L328-L352)을 적용한다. 좌우 반전은 입력 판정에 적용하지 않는다. 같은 코드 포인트와 글꼴로 이 값을 끈 경우도 대조한다.

2. **변환.** 이전 [`ownPicture`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/adapters/native-map/own-direction.mjs#L48-L55) 처리기는 계산을 [`direction::plan`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/resolution/controls/direction.rs#L70-L100)에 맡겼다. 두 판본에서 계산 파일은 바이트까지 같다. 후속 경로에서는 [`directionRules`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/adapters/native-map/visual-context.mts#L40-L46)에서 [`visual_context`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/adapters/native-map/visual-context.mts#L11-L22)를 호출한다. Rust가 주변 [`direction`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/crates/dui-native-map/examples/bridge/surroundings/visual/direction.rs#L167-L202)을 확인하고 마지막 [`.matchTextDirection`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/crates/dui-native-map/examples/bridge/surroundings/visual/direction.rs#L116-L143) 입력을 찾는다. 반전이 켜진 상태에서 두 방향이 다르면 [`direction::plan`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/crates/dui-native-map/src/resolution/controls/direction.rs#L70-L100)에서는 내부가 RTL일 때 중심 기준 좌우 반전을 요청하고 LTR일 때 추가 변환을 요청하지 않는다. 두 경우 모두 [`visual_edit`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/crates/dui-native-map/examples/bridge/surroundings/visual/direction.rs#L215-L229)에서 해당 입력의 반전 표시를 끈다. 자식이 두 번째 값을 제공할 때 특히 어느 입력이 변경됐는지 확인한다. 값 선택은 별도의 [`select`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/crates/dui-native-map/examples/bridge/surroundings/choices.rs#L66-L122)에서 시작한다.

3. **모델과 그리기.** [등록표](../evidence/flutter/3.50.4/registry/receivers.tsv)의 `fr3289`는 [`ownPicture`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/rules/input/native-surroundings.v1.json#L39-L41)을 거치고 `fr3293`은 [`contentMirroring`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/rules/input/native.v1.json#L15419-L15426)을 기록할 수 있다. 별도 [글리프 대조](flutter-icons.md)의 예상 키워드는 [`rtl`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/scripts/platforms/content.test.mjs#L90-L95)이다. GPUI는 [`symbol`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/adapters/render-gpui/src/shared/symbol_image.rs#L62-L78)을 준비해 [`image_content::apply`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/adapters/render-gpui/src/shared/symbol_image.rs#L125-L144)를 적용한다. 내용 조정에는 `writingDirection`, 이 키워드, [`imageOrientation`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/adapters/render-gpui/src/shared/image_content.rs#L121-L142)의 반전이 관여한다. 단위 검사는 [`flip`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/adapters/render-gpui/src/shared/image_content.rs#L278-L287)에 의한 상쇄를 다룬다. 바깥쪽 변환을 별도로 확인한다. 두 번 반전되면 원래 방향으로 보일 수 있다.

### 빠진 방향 조합 검증

[`FX47` 고정 사례](flutter-context-boxes.md#fx47) 4개는 모두 바깥쪽이 `ltr`, 내부가 `rtl`이며 반전을 허용한다. [`SC041`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/fixtures/native-surroundings/flutter.json#L44-L46), `SC042`, `SC043`은 각각 아이콘, 렌더 이미지, 이미지 구성을 사용한다. [`SC177`](https://github.com/de-novo/dui/blob/b6b67dd712a0822a1ef06f6228658c6e9181d36e/fixtures/native-surroundings/flutter.json#L180-L180)은 애니메이션 아이콘이다. 이 중 아이콘만 [시험 계획 12개](../evidence/flutter/3.50.4/direction/trials.tsv)의 `FX47-I05`와 대응한다. `ambient`는 별도의 내부 방향 지정이 없는 조건이다. [출처 판본](../evidence/flutter/3.50.4/direction/sources.tsv)을 고정해 대조한다.

- **`FX47-I05`.** [선언 6개](../evidence/flutter/3.50.4/effects/targets.tsv)의 순서를 보존한다. 원점의 두 축 모두 `0dp`에서 시작한다. 좌우 반전 뒤 두 축에 `50%`가 기록되고 `contentMirroring`에는 `none`이 들어간다. 크기가 있는 박스에서 최종 원점과 오른쪽을 향한 화살표를 대조한다. 고정 사례는 예상값만 제공한다.

- **`FX47-I07 → FX47-I09 → FX47-I11`.** 주변 RTL과 반전 허용을 유지한다. 상속, LTR 지정, RTL 지정 순으로 바꾼다. 오른쪽 → 왼쪽 → 오른쪽을 예상한다. `FX47-I09`에서는 자동 반전이 남는지 확인한다. 반전 허용을 끄면 6개 경우 모두 왼쪽을 예상한다. 별도로 증명 입력에서 주변 방향을 제거해 누락된 맥락을 기록한다.

- **독립 검증.** 먼저 방향을 따로 지정하지 않고 글리프와 방향을 확인한다. OS별로 같은 활성 뒤로 가기 컨트롤에 아이콘을 둔다. 경계를 고정해 레이블, 입력 영역과 실제 이동 대상을 대조한 뒤 비활성화한다. 같은 판본에서 원본 빌드와 GPUI 두 경로를 비교한다. 아이콘 자체에는 뒤로 가기 동작이 없다. 새 사례의 관측, 입력 전달, 렌더링과 반복 재현은 모두 `unverified`다.
