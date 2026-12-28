[English](../en/flutter-themes.md) | [简体中文](../zh-CN/flutter-themes.md) | 한국어

# Flutter 테마 결정 과정

[모바일 플랫폼 선택과 테마 재정의](flutter-mobile-scope.md) · [적응형 컨트롤](flutter-adaptive.md)

[입력 색인](flutter-theme-index.md) · [색상 역할과 서체](flutter-palette.md) · [색상 이름](flutter-swatches.md) · [화면 환경](flutter-environment.md) · [대조 사례](flutter-environment-scenarios.md)

[고정 내장 SDK](flutter-declarations.md)를 사용하고 [별도 패키지 판본](flutter-packages.md)을 구분한다. 원래 호출부와 해당 요소에서 가장 가까운 상속 데이터로부터 각 결정을 추적한다. 테마 하나로 배치, 그리기, 동작과 접근성이 함께 바뀔 수 있다. [컨트롤 검토](flutter-state.md)의 부분별 상태 결정을 보존한다.

## Material 앱의 선택

[`MaterialApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L998)은 널 모드를 `system`으로 처리한다. 모드와 플랫폼 밝기, 이어 고대비를 평가하고 순서상 처음 제공된 테마를 선택한다. 누락된 어두운 테마나 고대비 테마를 합성하지 않는다. 실제 테마 밝기로 시스템 표시 영역 요청을 기록한다. 요청만으로 시스템 화면을 검증할 수 없다.

| 모드 | 플랫폼 | 고대비 | 순서 |
| --- | --- | --- | --- |
| `light` | `light` | `false` | `theme` → `ThemeData()` |
| `light` | `light` | `true` | `highContrastTheme` → `theme` → `ThemeData()` |
| `light` | `dark` | `false` | `theme` → `ThemeData()` |
| `light` | `dark` | `true` | `highContrastTheme` → `theme` → `ThemeData()` |
| `dark` | `light` | `false` | `darkTheme` → `theme` → `ThemeData()` |
| `dark` | `light` | `true` | `highContrastDarkTheme` → `darkTheme` → `highContrastTheme` → `theme` → `ThemeData()` |
| `dark` | `dark` | `false` | `darkTheme` → `theme` → `ThemeData()` |
| `dark` | `dark` | `true` | `highContrastDarkTheme` → `darkTheme` → `highContrastTheme` → `theme` → `ThemeData()` |
| `system` | `light` | `false` | `theme` → `ThemeData()` |
| `system` | `light` | `true` | `highContrastTheme` → `theme` → `ThemeData()` |
| `system` | `dark` | `false` | `darkTheme` → `theme` → `ThemeData()` |
| `system` | `dark` | `true` | `highContrastDarkTheme` → `darkTheme` → `highContrastTheme` → `theme` → `ThemeData()` |

행 12개와 네 선택 테마의 존재 조합 16개가 있다. 전체 정적 결정표의 선택 192건은 다음과 같다. 각 분기 수에는 사용하지 않는 테마를 제공한 경우도 포함한다. 명시적 널 모드는 별도 동등성 사례로 확인한다.

| `highContrastDarkTheme` | `darkTheme` | `highContrastTheme` | `theme` | `ThemeData()` |
| --- | --- | --- | --- | --- |
| 24 | 36 | 30 | 51 | 51 |

[선택과 커서](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L1020) 기본값은 선택한 주색의 불투명도 0.40과 주색 자체다. 텍스트 선택 테마가 재지정할 수 있다. [중첩 선택 범위](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme.dart#L144)와 실제 입력 위젯을 비교한다. 앱 빌더는 테마 아래의 맥락을 받는다.

## Material 팩터리와 오버레이

[`ThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L265)는 선택 입력 90개를 받는다. 미확인 호출 표현식은 널과 분리하고 직접 기본값과 팩터리 안 대입을 구별한다. 다음은 원본 구역별 구분이다.

| 구역 | 입력 | 이름 |
| --- | --- | --- |
| 일반 | 13 | `adaptations`, `applyElevationOverlayColor`, `cupertinoOverrideTheme`, `extensions`, `inputDecorationTheme`, `materialTapTargetSize`, `pageTransitionsTheme`, `platform`, `scrollbarTheme`, `splashFactory`, `useMaterial3`, `useSystemColors`, `visualDensity` |
| 색 | 20 | `colorScheme`, `brightness`, `colorSchemeSeed`, `canvasColor`, `cardColor`, `disabledColor`, `dividerColor`, `focusColor`, `highlightColor`, `hintColor`, `hoverColor`, `primaryColor`, `primaryColorDark`, `primaryColorLight`, `primarySwatch`, `scaffoldBackgroundColor`, `secondaryHeaderColor`, `shadowColor`, `splashColor`, `unselectedWidgetColor` |
| 텍스트와 아이콘 | 8 | `fontFamily`, `fontFamilyFallback`, `package`, `iconTheme`, `primaryIconTheme`, `primaryTextTheme`, `textTheme`, `typography` |
| 구성 요소 테마 | 46 | `actionIconTheme`, `appBarTheme`, `badgeTheme`, `bannerTheme`, `bottomAppBarTheme`, `bottomNavigationBarTheme`, `bottomSheetTheme`, `buttonTheme`, `cardTheme`, `carouselViewTheme`, `checkboxTheme`, `chipTheme`, `dataTableTheme`, `datePickerTheme`, `dialogTheme`, `dividerTheme`, `drawerTheme`, `dropdownMenuTheme`, `elevatedButtonTheme`, `expansionTileTheme`, `filledButtonTheme`, `floatingActionButtonTheme`, `iconButtonTheme`, `listTileTheme`, `menuBarTheme`, `menuButtonTheme`, `menuTheme`, `navigationBarTheme`, `navigationDrawerTheme`, `navigationRailTheme`, `outlinedButtonTheme`, `popupMenuTheme`, `progressIndicatorTheme`, `radioTheme`, `searchBarTheme`, `searchViewTheme`, `segmentedButtonTheme`, `sliderTheme`, `snackBarTheme`, `switchTheme`, `tabBarTheme`, `textButtonTheme`, `textSelectionTheme`, `timePickerTheme`, `toggleButtonsTheme`, `tooltipTheme` |
| 사용 중단 입력 | 3 | `buttonBarTheme`, `dialogBackgroundColor`, `indicatorColor` |

| 출처 | 결정 및 한계 |
| --- | --- |
| [`platform`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L398) · [`visualDensity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3252) | 명시하지 않으면 기본 대상 플랫폼이다. Android, iOS, Fuchsia는 여백 있는 적중 영역과 표준 밀도, Linux, macOS, Windows는 내용 크기에 맞춘 적중 영역과 조밀한 밀도다. 각 컨트롤의 재지정을 확인한다. |
| [`VisualDensity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3188) · [`effectiveConstraints`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3330) | 축마다 −4부터 4까지다. 표준, 여유, 조밀은 각 축 0, −1, −2다. [논리 픽셀 4를 곱한](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3307) 기본 보정량을 해당 최소치에 더해 영부터 최대치까지로 제한한다. 컨트롤의 보정은 다를 수 있다. |
| [`useMaterial3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L413) · `splashFactory` | 기본 참이다. 팩터리 미제공 시 Material 3은 네이티브 Android에서 반짝임, 다른 대상에서 물결이며 꺼지면 튀는 효과다. 잉크 팩터리 선택은 셰이더 지원을 보장하지 않는다. |
| [`brightness`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L423) · `colorSchemeSeed` | 명시 밝기, 체계의 밝기, 밝음 순이다. 활성 단언은 충돌을 거부한다. 널이 아닌 시드는 명시한 체계, 주 견본, 주색 각각과 양립하지 않는다. Material 3이 꺼져도 시드는 생성 분기에 들어간다. |
| [`primaryColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L447) · [`fromSwatch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L476) | 시드 또는 Material 3 분기에서 기존 주색은 어두울 때 표면색, 밝을 때 주색이다. 캔버스, 스캐폴드와 카드는 미지정 시 표면색이다. 최종 견본 대체 전 나머지 기존 기본값을 추적한다. 세 색 출처를 모두 보존한다. |
| [`applyElevationOverlayColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L458) · [`Material`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/material.dart#L512) · [`applyOverlay`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/elevation_overlay.dart#L99) | 이 기본값은 체계 분기에서 직접 입력한 밝기를 검사한다. 어두움을 명시한 경우와 어두운 체계만 준 경우를 대조한다. 여기서 Material 3 그리기는 표면 틴트를 사용한다. 이전 오버레이는 양의 고도, 활성 플래그, 어두운 테마와 알파를 무시한 표면색 일치가 필요하다. |
| [`useSystemColors`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L687) · [`platformProvidesSystemColors`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1740) | 기본 거짓이다. 요청하더라도 고정 네이티브 엔진은 기능값이 거짓이므로 [재지정](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1829)에서 기존 테마를 반환한다. 환경 기능을 의도와 구분한다. |

## 상속, 지역 변경과 적응

| 단계 | 변환 시 보존할 사항 |
| --- | --- |
| [`Theme.of`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme.dart#L122) · [`InheritedTheme.capture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/inherited_theme.dart#L87) | 가장 가까운 Material 범위, 없으면 Cupertino에서 파생한 테마, 그것도 없으면 대체 테마를 읽고 현지화한다. 경로가 테마를 캡처하면 해당 구간에서 런타임 타입별 가장 가까운 상속 테마, 도착 경계와 캡처 시점을 보존한다. 이후 갱신은 따로 확인한다. |
| [`raw`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L700) · [`copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1484) | 채워진 테마, 팩터리 호출과 복사를 구분한다. 복사에는 `useSystemColors`, `colorSchemeSeed`, `primarySwatch`, `fontFamily`, `fontFamilyFallback`과 `package`가 없다. [밝기 변경](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1641)은 색상 체계를 복사한다. 기본값 재계산을 가정하기 전에 이미 결정된 필드를 개별 비교한다. |
| [`extensions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1819) · [`adaptationMap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L897) | 선언된 타입 키로 대응하고 순회 순서를 남긴다. 같은 키를 쓰는 두 항목과 반대 순서를 시험한다. 사용자 정의 동작은 독립 관측까지 미해결이다. [확장 조회](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L993)와 [적응 조회](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L895)를 비교한다. |
| [`Switch.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L593) · [`SwitchThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L930) | 크기와 구성 경로를 따로 관측한다. 각각에서 사용자 적응이 동작할 수 있다. [기본 적응](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1897)은 iOS와 macOS에서 빈 스위치 테마를 돌려주고 다른 곳에서 전달한 테마를 유지한다. 일반 Material 생성자로 반복한다. |
| [`AnimatedTheme`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L1056) · [`ThemeData.lerp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1938) | 애니메이션 스타일로 기간과 곡선을 재지정하거나 비활성화한다. 일반 기본값은 [200 ms](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme.dart#L20)와 [선형](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L249)이다. 곡선 적용 후 진행도 0.5 직전, 해당 시점과 직후를 대조한다. 플랫폼, 적중 영역, 잉크와 Material 세대는 이산 전환한다. 밀도와 [체계 색](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart#L1281)은 보간하며 밝기는 전환한다. |
| [`ThemeExtension.lerp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L1794) | 시작 키마다 종료 쪽 짝 또는 널로 시작 확장을 호출한다. 종료 쪽에만 있는 키는 직접 추가한다. 공통 키, 제거와 도입을 시험한다. 앱 정의 보간은 내장 색상 보간과 분리한다. |

## Cupertino와 혼합 범위

[`CupertinoApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart#L654)은 자체 테마 또는 기본 테마를 해석한다. 시스템 표시 영역의 밝기는 유효 테마 밝기와 플랫폼 대체값을 따른다. 앱은 기본 인터페이스 수준을 도입한다. 선택은 주색 불투명도 0.2, 커서는 주색 자체다. [`CupertinoTheme.of`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L69)는 최근접 데이터를 현재 맥락에서 해석한다. [밝기 조회](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L90)는 테마가 밝기를 지정하지 않으면 화면 환경 밝기를 참조할 수 있다.

[기본값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L22)은 [테마 입력](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L181) 8개에 대응한다. [`noDefault`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L275)는 명시한 값을 보존한다. 조상을 바꾸기 전 미지정 입력과 기존 유효 기본값을 직접 입력한 경우를 대조한다.

| 입력 | 초기 출처 |
| --- | --- |
| `brightness` | `null` |
| `primaryColor` | `CupertinoColors.systemBlue` |
| `primaryContrastingColor` | `CupertinoColors.white` |
| `textTheme` | `CupertinoColors.label, CupertinoColors.inactiveGray, primaryColor` |
| `barBackgroundColor` | `F0F9F9F9 / F01D1D1D` |
| `scaffoldBackgroundColor` | `CupertinoColors.systemBackground` |
| `selectionHandleColor` | `CupertinoColors.systemBlue` |
| `applyThemeToAll` | `false` |

- [Material 래핑](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme.dart#L156)은 기존 상속 Cupertino 데이터를 우선한다. 없으면 명시적 재지정부터 반영해 [Cupertino 데이터로 파생](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L2970)한다. 밝기, 체계의 주색과 그 전경, 스캐폴드 배경과 선택 핸들을 따로 추적한다. 상속 [아이콘 테마](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L124)는 별도 범위다.
- [Cupertino에서 Material로](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L3072) 변환할 때 Cupertino 주색을 시드로 삼아 주색과 대비색을 체계에 제공한다. 이 경로에서 밝기가 없으면 밝음으로 대체한다. 테마 밝기를 명시하지 않은 어두운 환경으로 확인한다.
- [`CupertinoSwitch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/switch.dart#L680)는 명시한 활성 트랙을 우선한다. 그 외에는 위젯 플래그, 이어 테마 플래그가 주색 사용을 제어한다. 대체값은 시스템 녹색이다. 선택한 [동적 색](flutter-swatches.md)을 소비하는 맥락에서 해석한다.

[dui 변환](flutter-model.md)은 유효값 변환 전에 선택 환경, 소유자, 역할, 지역 재지정, 상태와 애니메이션 표본을 보존한다. 정적 게터는 프레임 캡처 근거가 아니다. 미확인 확장을 팔레트에 고정하거나 미지원 효과에 임의 틴트를 쓰지 않는다.
