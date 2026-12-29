[English](../en/flutter-bundle-cases.md) | [简体中文](../zh-CN/flutter-bundle-cases.md) | 한국어

# Flutter 테마와 스타일 시나리오

[결과](flutter-bundles.md) · [선택 규칙](flutter-bundle-controls.md) · [추가 UI 입력](flutter-bundle-extra.md) · [표 읽기](flutter-bundle-fields.md)

[dui `cbc1b4b28`](https://github.com/de-novo/dui/tree/cbc1b4b280e4852ecb0be588dfd56065b34fcb37) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

변경 전후에 같은 화면과 인스턴스를 사용한다. 해당 사례가 바꾸는 항목을 제외하고 플랫폼, 뷰포트, 로케일, 자산, 입력, 시간, 동작 설정을 고정한다. 첫 프레임, 변화 중, 안정된 시점에 선택된 입력과 결정된 값, 제약, 그리기, 접근성 정보를 기록한다. 모델에서 채택한 값, 누락 사유, 렌더러를 따로 비교한다. **비교 제안**이며 실행은 모두 `unverified`다.

## FB01 · 대비와 밝기

제공한 [테마](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L995)마다 표면색과 글자색을 달리한다. 다른 하위 트리에는 지역 테마를 덮어 비교한다. 플랫폼 밝기와 고대비를 따로 바꾼다. `ThemeMode.light`와 `ThemeMode.dark`에서는 플랫폼이 바뀌어도 강제한 밝기를 유지한다. 이 빌더에서는 `system`, 모드 생략, 명시적 `null` 모두 플랫폼 밝기를 사용한다. 테마별로 유효한 객체와 생략을 바꿔 본다. 생략은 명시적 `null`로도 반복한다.

| 유효 밝기 | 고대비 | 처음 널이 아닌 입력, 없으면 `ThemeData()` |
| --- | --- | --- |
| `light` | 0 | `fr1478 theme` |
| `light` | 1 | `fr1476 highContrastTheme` → `fr1478` |
| `dark` | 0 | `fr1474 darkTheme` → `fr1478` |
| `dark` | 1 | `fr1475 highContrastDarkTheme` → `fr1474` → `fr1476` → `fr1478` |

[`contrast`](../evidence/flutter/3.50.4/bundles/contrast.tsv)의 존재 패턴 `16`개와 위 `4`행을 조합해 `64`개 선택을 얻는다. 어두운 고대비 환경에서 `fr1475`, `fr1474` 순으로 제거한다. 기대 경로는 `ftm64 → ftm60 → ftm44`다. 어두운 테마가 있으면 밝은 고대비 후보보다 우선한다. [루트 표](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/content.v1.json#L151)와 [선택](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/resolution/theme.rs#L17)은 `theme`과 `darkTheme`을 구분한다. `18`개는 이 둘 외의 고대비 입력이 필요하다. `17`개는 기본값 생성을 비교해야 하며 `29`개는 강제 모드에서 같은 이름의 입력을 선택한다.

시스템 모드에서 [어댑터](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/adapters/native-map/theme-arguments.mjs#L44)는 두 번째 색상 구성을 유지할 수 있고 다른 사실도 대조한다. 읽지 못한 항목을 확인한다. 고대비 입력마다 일반 대응 입력과 부위·상태·기록 후보가 같은 경로가 `1,108`개다. 비교할 때 루트 ID와 환경을 보존한다.

## 입력창·앱 바·아이콘

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| FB02 | [`InputDecoration.applyDefaults`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L4033) · `fp07451`. 테마에서 채우기를 켜고 필드에서는 생략한 뒤 `false`로 바꾼다. 힌트 방향은 지역 설정 유무를 비교한다. | 명시한 설정이 남는다. [`decoration`](../evidence/flutter/3.50.4/bundles/decoration.tsv)에서 `hintFadeDuration` 등 공통 게터 `35`개가 기본값에 쓰인다. 장식 전용 이름 `23`개에 `hintTextDirection`이 포함된다. [Material 3 기본 테두리 분기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L2265)에서 채워진 경우 `activeIndicatorBorder`를 고려한다. 다른 분기에서는 `defaults.outlineBorder`를 읽는다. 테마에만 있는 이 `2`개 키는 따로 확인한다. |
| FB03 | [`TextField`](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/flutter/control_styles.rs#L390). 장식 생략과 널을 비교한다. 유효한 외곽선을 두고 라벨·포커스·오류·활성 여부를 독립적으로 바꾼다. | [선택](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L2357) 시 활성·포커스·오류가 함께 있으면 `focusedErrorBorder`, 비활성 오류면 `errorBorder`를 쓴다. 생략 시 후속 선택을 확인한다. 여기서 장식 값 자체가 널이면 장식이 제거된다. [라벨이 있는 외곽선](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/flutter/control_styles/borders.rs#L39)은 실측한 틈 너비가 필요하다. 진행률과 글자 크기도 확인한다. |
| FB04 | [`AppBar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar.dart#L957) · `fp00186`와 `fp00905`. `appBarTheme.iconTheme.color`와 `primaryIconTheme.color`를 다르게 한다. 액션 재정의를 넣고 위젯 아이콘 테마도 지정한다. | 두 경로 모두 `AppBar/icon`과 `color`를 가리킨다. 전체 아이콘 테마는 위젯, 앱 바 테마, 기본값 순으로 확인한다. 액션은 위젯과 테마의 액션 재정의부터 확인한다. 자손 재정의와 실제 아이콘 색도 따로 추적한다. |
| FB05 | [`Icon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L267) · `fp00185`. 크기 `24`에 테마 확대를 켜고 위젯은 생략, `false`, `true`로 바꾼다. 선형 배율 `1`과 `1.5`에 이어 비선형 확대를 사용한다. | 확대가 적용될 때만 `1.5`에서 `36`이다. 글리프 크기와 가용 영역을 비교한다. `fr3295`의 `125`개 경로는 `noWrites`다. [결합 규칙](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/adapters/native-map/paired-facts.mjs#L16)은 확대할 때 유한한 배율이 필요하다. 재확대나 비선형 결과 추정은 거부한다. |

## 상태별 값과 실제 타입

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| FB06 | [`ElevatedButton.icon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L395) · `fp07332`. 테마 아이콘 색과 위젯 전경색을 지정한다. 누를 때만 지역 아이콘 색을 반환한다. 놓기, 취소, 비활성화를 따로 시도한다. Material 3 [`IconButton`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icon_button.dart#L742)에서도 반복한다. | 일반 버튼은 두 아이콘 색을 모두 확인한 뒤 전경색으로 넘어간다. 아이콘 버튼에서는 아이콘 색 속성 자체를 뺀 경우도 비교한다. 조정된 전경색을 올려 쓰는 조건은 속성 자체의 존재 여부다. 결정 함수가 있으면서 널을 반환하는 경우는 별개다. 콜백과 다음 프레임을 확인한다. |
| FB07 | [`NavigationBar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_bar.dart#L440) · `fp08152`와 [`NavigationDrawer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/navigation_drawer.dart#L276) · `fp08179`. 같은 목적지를 선택·비활성화·복구한다. 비활성 아이콘에는 널을 반환한다. | 선택, 빈 집합, 비활성 상태 집합을 확인한다. 바는 셋 모두 준비한다. 드로어는 활성 여부로 먼저 집합을 고른다. 실제 사용한 기본값과 표시 분기를 확인한다. 호출만으로 그린 아이콘을 특정할 수 없다. |
| FB08 | [`CupertinoMenuItem`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/menu_anchor.dart#L2391) · `fp00059`. 누르고 다른 항목을 거쳐 바깥에서 놓는다. 취소와 밝기 변경도 시험한다. | `dragged`와 `pressed`를 구분하고 순서, [장식 결과](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/menu_anchor.dart#L2537), 동적 색, 콜백과 닫힘을 기록한다. 공통 컨트롤의 별칭이 메뉴 색 차이를 가릴 수 있다. |
| FB09 | [`SliverGridDelegateWithMaxCrossAxisExtent`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L502) · `fp11449`. 최대 폭 `100`과 열 간격 `10`으로 설정한다. 가용 폭 `0`, `219`, `220`, `221`에서 고정 `2`열과 비교한다. | 유한한 세로 그리드 제약에서 고정 판본의 계산식에 따른 열 수는 `1, 2, 2, 3`이다. `220`일 때 계산한 타일 폭은 `105`다. `fb157`에는 `crossAxisCount`가 없다. 실제 경계, 순서와 첫 가시 자식을 확인한다. |
| FB10 | [`DecoratedBoxTransition`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L931) · `fp11522`. 시작·중간·끝을 기록한다. 둥근 직사각형과 원, [`ShapeDecoration`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/shape_decoration.dart#L172)을 비교한다. | `value`를 읽고 타입을 확인한다. `fr2530`은 `BoxShape`을 기대하지만 `fb152`의 값은 `ShapeBorder`다. 다른 루트의 `fp00017`과 `fp00034`는 모두 네 모서리를 대상으로 한다. 디버그 검사 시 [원과 반경 동시 지정](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_decoration.dart#L133)은 거부한다. 잘라내기는 별도로 검증한다. |

[인스턴스와 프레임 보존](flutter-evidence.md) · [호스트 대조](flutter-host-scenarios.md) · [위젯 사례](flutter-widget-runs.md)
