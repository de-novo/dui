[English](../en/flutter-fixture-style.md) | [简体中文](../zh-CN/flutter-fixture-style.md) | 한국어

# Flutter 스타일 표본과 별칭 대조

SDK에서 재현하려면 [표본 520행의 값](flutter-sample-values.md), [대조 절차](flutter-sample-controls.md)와 [별칭 2,251개 전체의 값 타입](flutter-alias-types.md)을 확인한다.

[범위와 집계](flutter-fixtures.md) · [간접 일치](flutter-fixture-joins.md) · [경로 474개](flutter-fixture-cases.md) · [추가 확인 431개](flutter-fixture-followup.md)

[dui `407ff46a8`](https://github.com/de-novo/dui/tree/407ff46a829cc8149581c5be4fab4f71f5559528) · [Flutter `3.50.4`](flutter-audit.md)

[변환 등록부](flutter-conversion.md)에서 가능한 쓰기를 찾는다. 표본은 한 가지 입력 조합을 기술한다. 변화의 원인을 정하려면 생성기가 보충하는 입력을 보고 입력 하나를 뺀 대조군과 비교해야 한다. 아래는 저장된 입력과 검증 도구의 조건을 정적으로 대조한 결과다. 새 실행이나 렌더러 결과는 없다.

## 스타일 520행 대조

[스타일 표본](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json)에서 Flutter 520행의 고유 입력은 352개다. [호스트 판정 기록](flutter-model.md) 520개와 구분한다. [인벤토리 판독기](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/tools/check/src/inventory/evidence.rs#L208)는 `unresolved`가 양수면 해당 표본 전체를 건너뛴다. `kind`가 문자열이고 `unresolved`가 아닌 속성과 원본 전체 배열의 첫 행부터 센 번호를 남긴다. 입력과 속성을 함께 [조회](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/tools/check/src/inventory/evidence.rs#L282)한다.

| 행 | 저장된 출력 | 조회 결과 |
| --- | --- | --- |
| 508 | 비어 있지 않고 `unresolved = 0` | 위치 866개, 고유 입력·속성 쌍 665개, 입력 343개, 속성 198개다. |
| 6 | 비어 있고 `unresolved = 0` | 모두 직접 쓰기가 없는 정의에 속한다. 색인에 넣을 속성이 없다. |
| 3 | [SM1018](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L26775) · [SM1144](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29739) · [SM1153](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29875) | `magnification = 1.5`로 행마다 `lensMagnification` 값 하나는 해소되고 하나는 미해결이다. 이 조회에서는 둘 다 빠진다. |
| 3 | [SM1021](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L26825) · [SM1147](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29789) · [SM1156](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29925) | `perspective = 1.5`로 행마다 스타일은 비고 미해결 항목이 하나다. 유효 범위는 따로 확인한다. |

남은 속성을 [등록 쌍 8,474개](flutter-model.md)와 대조한다. 주 입력에 먼저 연결하고 이어서 `with`에 저장된 입력과 대조한다. 나머지는 별도 확인 대상으로 둔다. 직접 일치 622개는 이 파일에 한정한다. 다른 테스트와 생성 별칭이 더 많은 쌍을 다룰 수 있다. 여기서 찾은 속성 이름 198개에는 `fillLayers`와 `scrollbarInsetStart`가 없다.

| 처음 일치한 출처 | 위치 수 | 고유 쌍 |
| --- | --- | --- |
| 주 입력 | 792 | 622 |
| `with` | 68 | 37 |
| 그 밖의 쌍 | 6 | 6 |
| 합계 | 866 | 665 |

## 남은 여섯 쌍의 재현 조건

[보조 입력](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/native-samples.mjs#L305)은 주 입력 앞에 [생성된 사실](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/native-samples.mjs#L330)로 들어간다. [저장한 행](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/native-samples.mjs#L356)은 `with`에 `others`만 남긴다. 관련 Flutter 표본 아홉 개에는 모두 `with`가 없다. 재현 시 [입력 정의](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json)를 보고 빠진 선행 조건을 포함한다.

| 행 | 주 입력 | 생성된 맥락 | 추가 속성 |
| --- | --- | --- | --- |
| [SM884](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L23511) | `material.Material.surfaceTintColor` | `Material.color` = `255/255/255/255`, `Material.elevation` = `2 dp` | `elevationLight`, `elevation` |
| [SM963](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L25358) | `painting.BoxDecoration.shape` | `SizedBox.width` = `40 dp`, `SizedBox.height` = `40 dp` | `width`, `height` |
| [SM993](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L26012) | `painting.TextStyle.height` | `TextStyle.leadingDistribution` | `leadingDistribution` |
| [SM1249](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L32173) | `widgets.Text.overflow` | `Text.maxLines` | `maxLines` |

[SM795](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L21286), [SM1018](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L26775), [SM1144](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29739)와 [SM1153](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29875)에는 `useMagnifier`를, [SM984](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L25781)에는 `Inter`로 설정한 `fontFamily`를 유지한다. 대조군에서는 주 입력만 제거하고 방향, 단위, 대상, 부모, 순서와 보조 입력을 보존한다. 선택 후 값을 비교한다. 별도 스타일 사례에서 방향 누락([ST2](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/flutter.json#L64)), 크기를 보존하는 표시 노드([ST8](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/flutter.json#L544))와 너비가 영인 실선([ST15](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/flutter.json#L726))을 확인한다. 방향 누락, 의도한 빈 스타일과 일부 변환은 각각 다르게 판정한다.

미해결 원근 표본은 [렌더 객체](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/list_wheel_viewport.dart#L168), [스크롤 뷰](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L604)와 [뷰포트](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L1032) 생성자 단언 범위를 벗어난 값을 쓴다. 잘못된 입력 사례로 남긴다. 단언을 켠 조건에서 `0`, [기본값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/list_wheel_viewport.dart#L193) `0.003`, `0.01`과 `1.5`를 `0 < perspective ≤ 0.01`에 대조한다. 릴리스 동작은 별도 기록한다. 유효한 원근과 고정한 항목 크기에서 `magnification = 1.5`로 두고 `useMagnifier`를 껐다 켜서 비교한다. 두 쓰기를 모두 확인한 뒤 최종값을 판정한다.

## 직접 쓰기가 없는 정의와 묶음

정의 여섯 개와 별칭 43개에는 직접 쓰기 목록이 비었다. 선택값을 링크한 정의의 전체 `noEffect` 목록과 대조한다. 이 중 세 경로는 주변 조건 라벨도 있다. 선택 컨트롤과 아이콘 배율은 [SE1](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-edit-scroll.json#L4), [SC78](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L81)과 [SC79](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L82)에서 확인한다.

| 정의 | 별칭 | `noEffect` | 사례 | 저장값 |
| --- | --- | --- | --- | --- |
| [`widgets.DecoratedBox.position`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L14859) | 4 | 1 | [SM1080](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L28489) | `background` |
| [`widgets.EditableText.selectionControls`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L15081) | 0 | 8 | [SM1105](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29012) | `materialTextSelectionControls` |
| [`widgets.Flex.textBaseline`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L15265) | 8 | 1 | [SM1119](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29259) | `alphabetic` |
| [`widgets.Icon.applyTextScaling`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L15367) | 1 | 1 | [SM1124](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29366) | `false` |
| [`widgets.Image.repeat`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L15506) | 3 | 1 | [SM1135](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29582) | `noRepeat` |
| [`widgets.ScrollView.clipBehavior`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native.v1.json#L16294) | 27 | 3 | [SM1212](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31225) | `hardEdge` |

묶음 63종의 입력 218개 중 13종에 속하는 17개가 콘텐츠 인자에 등장한다. 218개 중 `proves`가 이름을 붙인 경로는 없다. 각 입력의 첫 사례에서 객체 안의 실제로 읽는 필드와 [최종 테마](flutter-themes.md)를 따라간다.

| 입력 | 묶음 | 첫 사례 |
| --- | --- | --- |
| `cupertino.CupertinoApp.theme` | `cupertino.CupertinoThemeData` | [CC139](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L694) |
| `cupertino.CupertinoTheme.data` | `cupertino.CupertinoThemeData` | [CC141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L704) |
| `material.BottomNavigationBarTheme.data` | `material.BottomNavigationBarThemeData` | [CC160](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L799) |
| `material.CheckboxTheme.data` | `material.CheckboxThemeData` | [CC89](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L444) |
| `material.InputDecorationTheme.data` | `material.InputDecoration` | [CC102](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L509) |
| `material.ListTileTheme.data` | `material.ListTileThemeData` | [CC97](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L484) |
| `material.MaterialApp.darkTheme` | `material.ThemeData` | [CC153](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L764) |
| `material.MaterialApp.theme` | `material.ThemeData` | [CC137](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L684) |
| `material.ProgressIndicatorTheme.data` | `material.ProgressIndicatorThemeData` | [CC115](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L574) |
| `material.RadioTheme.data` | `material.RadioThemeData` | [CC91](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L454) |
| `material.SliderTheme.data` | `material.SliderThemeData` | [CC107](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L534) |
| `material.SwitchTheme.data` | `material.SwitchThemeData` | [CC94](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L469) |
| `material.TextField.decoration` | `material.InputDecoration` | [CC52](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L259) |
| `material.Theme.data` | `material.ThemeData` | [CC95](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L474) |
| `material.ThemeData.cupertinoOverrideTheme` | `cupertino.NoDefaultCupertinoThemeData` | [CC140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L699) |
| `material.ThemeData.snackBarTheme` | `material.SnackBarThemeData` | [CC117](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L584) |
| `widgets.MediaQuery.data` | `widgets.MediaQueryData` | [CC263](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L1314) |

## 별칭 대조 조건

[별칭 테스트](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/convert-flutter.test.mjs#L42)는 각 `as` 정의 표본을 찾아 `direction = ltr`, 부모가 있으면 부모, 저장된 값과 `with` 입력을 사용한다. 별칭 2,251개 중 2,245개에 정의 표본이 있다. 조합 7,556개 중 [대상과 상태 조건](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/convert-flutter.test.mjs#L58)이 `with`가 있는 별칭 25개의 조합 65개를 제외한다. 남은 대조 후보 7,491개는 별칭 2,220개에 걸친다. 목적지가 있는 2,177개와 쓰기가 없는 43개다. 이 2,220개 중 1,989개는 여덟 파일에 라벨도 정확한 입력 표기도 없다.

선택한 대상, 상태와 스타일을 [검사](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/convert-flutter.test.mjs#L62)한다. `selectedText` 대조에서는 선택 강조 조건을 뺀다. 테스트 기준 `> 1500`은 여러 플랫폼의 합계다. 대조 대상이 없는 별칭 31개 중 여섯 개는 표본이 없고 25개는 조건에 따라 모든 표본이 빠졌다. 이 25개 중 여섯 개는 같은 파일 집합 안에 명시한 입력이 따로 있다.

| 별칭 | `as` | 제외 행 | 입력 |
| --- | --- | --- | --- |
| `cupertino.CupertinoScrollbar.thicknessWhileDragging` | `widgets.RawScrollbar.thickness` | 4 | — |
| `material.CarouselView.itemExtent` | `widgets.ListView.itemExtent` | 2 | [SC154](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L157) |
| `material.MaterialGap.size` | `widgets.ListView.itemExtent` | 2 | — |
| `material.ReorderableListView.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `material.Scrollbar.thickness` | `widgets.RawScrollbar.thickness` | 4 | [SE14](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-edit-scroll.json#L17) |
| `material.ScrollbarThemeData.minThumbLength` | `widgets.RawScrollbar.minThumbLength` | 4 | — |
| `material.ScrollbarThemeData.thickness` | `widgets.RawScrollbar.thickness` | 4 | — |
| `material.StepStyle.gradient` | `painting.BoxDecoration.gradient` | 0 | — |
| `material.TabBarView.viewportFraction` | `widgets.PageController.viewportFraction` | 2 | — |
| `painting.ShapeDecoration.gradient` | `painting.BoxDecoration.gradient` | 0 | — |
| `rendering.RenderSliverFillViewport.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `rendering.RenderSliverFillViewport.viewportFraction` | `widgets.PageController.viewportFraction` | 2 | — |
| `rendering.RenderSliverFixedExtentBoxAdaptor.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `rendering.RenderSliverFixedExtentList.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `rendering.RenderSliverPersistentHeader.maxExtent` | `widgets.ListView.itemExtent` | 2 | [SC89](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L92) |
| `rendering.RenderSliverVariedExtentList.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `rendering.SliverGridDelegateWithMaxCrossAxisExtent.childAspectRatio` | `rendering.SliverGridDelegateWithFixedCrossAxisCount.childAspectRatio` | 1 | — |
| `rendering.SliverGridDelegateWithMaxCrossAxisExtent.mainAxisExtent` | `rendering.SliverGridDelegateWithFixedCrossAxisCount.mainAxisExtent` | 2 | — |
| `widgets.IconThemeData.fill` | `widgets.Icon.fill` | 0 | — |
| `widgets.IconThemeData.grade` | `widgets.Icon.grade` | 0 | — |
| `widgets.IconThemeData.opticalSize` | `widgets.Icon.opticalSize` | 0 | — |
| `widgets.IconThemeData.weight` | `widgets.Icon.weight` | 0 | — |
| `widgets.RawScrollbar.minOverscrollLength` | `widgets.RawScrollbar.minThumbLength` | 4 | — |
| `widgets.ReorderableList.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `widgets.ScrollbarPainter.minLength` | `widgets.RawScrollbar.minThumbLength` | 4 | — |
| `widgets.ScrollbarPainter.minOverscrollLength` | `widgets.RawScrollbar.minThumbLength` | 4 | — |
| `widgets.ScrollbarPainter.thickness` | `widgets.RawScrollbar.thickness` | 4 | [SE15](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-edit-scroll.json#L18) |
| `widgets.SliverFillViewport.viewportFraction` | `widgets.PageController.viewportFraction` | 2 | [SC86](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L89) |
| `widgets.SliverFixedExtentList.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |
| `widgets.SliverPersistentHeaderDelegate.maxExtent` | `widgets.ListView.itemExtent` | 2 | [SC90](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json#L93) |
| `widgets.SliverReorderableList.itemExtent` | `widgets.ListView.itemExtent` | 2 | — |

## 독립적인 제거 대조

[Rust 예제](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/main.rs#L21)는 생성한 사실을 사용한다. 실행 없이 후보 수를 추정할 때 저장한 표본과 현재 생성기의 주 입력 및 반복 횟수가 같다고 가정한다. 생성한 행의 마지막 사실과 [복합 입력](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L29)의 Flutter 14행에 있는 31개 위치를 각각 사용한다. [목적지가 있는 입력](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/inputs.rs#L28)마다 그 표기와 별칭이면 정의 ID의 틀을 모은다. 지정한 위치만 검사 대상 표기로 [교체](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/inputs.rs#L152)한다.

| 구분 | 경로 | 표본 틀 | 복합 틀 | 합계 |
| --- | --- | --- | --- | --- |
| 정의 | 360 | 514 | 24 | 538 |
| 별칭 | 2,208 | 7,513 | 85 | 7,598 |
| 합계 | 2,568 | 8,027 | 109 | 8,136 |
| 그중 `–` | 37 | 49 | 18 | 67 |

이 가정에서 연결 경로 2,568개에 각각 후보가 하나 이상 있다. [사례 단서](flutter-fixtures.md)가 없는 37개는 정의 12개, 표본 없는 별칭 여섯 개, 별칭 조건으로 빠진 19개다. 앞의 18개는 복합 틀이 필요하다. 나머지 19개는 제거 도구에서 표본 틀 49개를 쓸 수 있다. 이 Flutter 목적지 집합에는 묶음, 쓰기 없음, 미변환 경로가 들어 있지 않다.

| 경로 | 틀 출처 | 개수 |
| --- | --- | --- |
| `cupertino.CupertinoScrollbar.thicknessWhileDragging` | [SM1205](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31019) · [SM1206](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31042) · [SM1207](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31065) · [SM1208](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31088) | 4 |
| `material.MaterialGap.size` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `material.ReorderableListView.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `material.ScrollbarThemeData.minThumbLength` | [SM1198](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30817) · [SM1199](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30840) · [SM1200](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30863) · [SM1201](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30886) | 4 |
| `material.ScrollbarThemeData.thickness` | [SM1205](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31019) · [SM1206](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31042) · [SM1207](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31065) · [SM1208](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L31088) | 4 |
| `material.StepStyle.gradient` | [`33`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L33) | 1 |
| `material.TabBarView.viewportFraction` | [SM1179](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30325) · [SM1180](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30347) | 2 |
| `painting.DecorationImage.alignment` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.colorFilter` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.fit` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.image` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.invertColors` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.opacity` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.repeat` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.DecorationImage.scale` | [`34`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L34) | 1 |
| `painting.ShapeDecoration.gradient` | [`33`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L33) | 1 |
| `rendering.RenderSliverFillViewport.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `rendering.RenderSliverFillViewport.viewportFraction` | [SM1179](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30325) · [SM1180](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30347) | 2 |
| `rendering.RenderSliverFixedExtentBoxAdaptor.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `rendering.RenderSliverFixedExtentList.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `rendering.RenderSliverVariedExtentList.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `rendering.SliverGridDelegateWithMaxCrossAxisExtent.childAspectRatio` | [SM1028](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L26924) | 1 |
| `rendering.SliverGridDelegateWithMaxCrossAxisExtent.mainAxisExtent` | [SM1033](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L27193) · [SM1034](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L27216) | 2 |
| `widgets.Icon.fill` | [`37`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L37) | 1 |
| `widgets.Icon.grade` | [`38`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L38) | 1 |
| `widgets.Icon.opticalSize` | [`39`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L39) | 1 |
| `widgets.Icon.weight` | [`40`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L40) | 1 |
| `widgets.IconThemeData.fill` | [`37`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L37) | 1 |
| `widgets.IconThemeData.grade` | [`38`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L38) | 1 |
| `widgets.IconThemeData.opticalSize` | [`39`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L39) | 1 |
| `widgets.IconThemeData.weight` | [`40`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl#L40) | 1 |
| `widgets.RawScrollbar.minOverscrollLength` | [SM1198](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30817) · [SM1199](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30840) · [SM1200](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30863) · [SM1201](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30886) | 4 |
| `widgets.ReorderableList.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `widgets.ScrollbarPainter.minLength` | [SM1198](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30817) · [SM1199](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30840) · [SM1200](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30863) · [SM1201](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30886) | 4 |
| `widgets.ScrollbarPainter.minOverscrollLength` | [SM1198](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30817) · [SM1199](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30840) · [SM1200](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30863) · [SM1201](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L30886) | 4 |
| `widgets.SliverFixedExtentList.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |
| `widgets.SliverReorderableList.itemExtent` | [SM1140](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29662) · [SM1141](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json#L29685) | 2 |

속성, 부분, 상태와 조건별 최종값을 [대조](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/output.rs#L46)한다. 전체 입력 결과에 미해결이 있는 경우, 미등록 속성, 바뀌지 않은 최종값과 알려진 상수 기본값은 [제외](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/output.rs#L63)한다. 일반 입력은 [인정된 변화 한 개](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-native-map/examples/native-input-coverage/main.rs#L75)만으로도 판정을 마칠 수 있다. 속성과 상태별 지원을 판단하려면 각각 대조 기록이 필요하다. 이 집계로 8,474쌍을 검증하거나 [앱 경로](flutter-traces.md)를 실행한 것은 아니다.
