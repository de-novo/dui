[English](../en/flutter-environment-scenarios.md) | [简体中文](../zh-CN/flutter-environment-scenarios.md) | 한국어

# Flutter 환경 비교 시나리오

[#2038](https://github.com/de-novo/dui/issues/2038)과 [#2048](https://github.com/de-novo/dui/issues/2048)에서 노드, 부분, 소유자와 콘텐츠 ID를 고정한다. 활성 버튼, 선택한 컨트롤, 입력란, 줄바꿈 텍스트와 스크롤 경계가 함께 있는 장면으로 시작한다. 필요한 경우에만 대상 자식을 추가한다. 초기 프레임, 동작 또는 환경 변경, 다음 프레임, 지정 전이 표본, 안정 상태와 복귀를 기록한다. 검토 차원을 제외한 글꼴, 내용, 시계와 논리 뷰 크기를 유지한다.

각 사례는 연결된 소스 검토에 근거한 예측이다. 실행은 모두 미검증이다. [독립 호스트 근거](flutter-host-scenarios.md)와 [변환 및 렌더링](flutter-traces.md)을 대조한다. 유효값과 출처, 기하, 텍스트 행, 관련 색, 초점, 시맨틱 영역과 동작을 기록한다. 근거 누락이나 비결정성은 통과할 수 없다.

## Material과 Cupertino

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| E01 | [`MaterialApp`](flutter-themes.md) · `3 × 2 × 2 × 16` | 서로 다른 테마 표지를 주고 선택 192개를 모두 확인한다. 시스템 모드는 널로 반복한다. 실제 밝기, 선택과 커서를 따로 기록한다. <a id="case-e01"></a> |
| E02 | `system` · `light → dark → light` | 선택과 스크롤 위치를 유지한다. 어두운 변형을 제거하고 고대비를 다시 켠다. 갱신마다 대체 순서와 초점 유지를 대조한다. <a id="case-e02"></a> |
| E03 | `disabled` × `selected` × `dark` | 선택된 컨트롤을 비활성화한 뒤 테마를 바꾼다. 활성 시맨틱, 선택, 부분별 색과 탭 수락 영 건을 대조한다. 복귀 후 다시 활성화한다. <a id="case-e03"></a> |
| E04 | `ThemeData.lerp` · `0, 0.49, 0.5, 0.51, 1` | 곡선 적용 후 진행도를 쓴다. 플랫폼과 체계 밝기의 이산 전환을 색과 밀도 보간과 대조한다. 애니메이션을 꺼서 반복하고 전이 중 표본도 남긴다. <a id="case-e04"></a> |
| E05 | `ThemeData.copyWith` · `brightness` | 밝은 테마를 복사해 어둡게 바꾼 경우와 새 어두운 테마, 밝기를 생략한 어두운 체계를 비교한다. 기존 표면색, 오버레이 플래그, 체계와 실제 틴트를 본다. <a id="case-e05"></a> |
| E06 | [`ColorScheme.fromSeed`](flutter-palette.md) · `9 × 2 × 3` | 시드를 고정해 기본 조합 54개를 사용한다. 주색만 재지정한 뒤 틴트를 바꾼다. 생성값, 직접값과 게터를 비교한다. 테마 팩터리에 시드와 주색을 함께 주면 별도 거부 사례다. <a id="case-e06"></a> |
| E07 | [`grey`](flutter-swatches.md) · `350, 850` | 두 키를 빨강과 비교하고 강조 500과 강조 200을 대조한다. 없는 키는 널로 두고 원래 견본 식별자를 확인한다. <a id="case-e07"></a> |
| E08 | `CupertinoDynamicColor` · `2 × 2 × 2` | 서로 다른 표지 여덟 개, 전부 같은 값, 시스템 배경과 라벨 순으로 쓴다. 선택한 변형과 값이 반복돼도 의존성이 있는지 확인한다. <a id="case-e08"></a> |
| E09 | `MaterialBasedCupertinoThemeData` · `CupertinoBasedMaterialThemeData` | 중첩 순서를 바꾸고 어두운 환경에서 밝기를 생략한다. 상속 범위, 시드, 주색, 대비색과 선택 핸들을 비교한다. <a id="case-e09"></a> |
| E10 | `Switch.adaptive` · `CupertinoSwitch.applyTheme` | Android와 iOS에서 요청값과 색을 고정한다. 적응을 교체하고 테마 적용과 명시한 활성 트랙을 따로 바꾼다. 크기와 그리기를 분리해 기록한다. <a id="case-e10"></a> |

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| E11 | `ThemeExtension` · `Adaptation` | 같은 키의 두 항목을 순서를 바꿔 공급한다. 보간 중 공통, 누락과 신규 키의 조회와 적용을 비교한다. 사용자 정의 결과는 관측까지 미확인이다. <a id="case-e11"></a> |
| E12 | `InheritedTheme.capture` · `useSystemColors` | 지역 테마 아래 오버레이를 고정한다. 조상을 바꾸고 다시 캡처한다. 현재 소비처와 캡처된 소비처를 비교한다. 엔진 기능은 유지하고 시스템 색상 요청을 전환한다. <a id="case-e12"></a> |

## 화면, 여백과 접근성

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| E13 | [`MediaQueryData.fromView`](flutter-environment.md) · `1170 × 2532`, `DPR = 3` | 논리 크기 390 × 844를 예상한다. 780 × 1688과 비율 2로 반복한다. 논리 제약, 이미지 변형과 래스터 결과를 분리한다. <a id="case-e13"></a> |
| E14 | `widthOf` · `heightOf` · `orientationOf` | 너비 400을 유지하고 높이를 401에서 400, 399로 바꾼다. 마지막만 가로다. 동일 자식으로 너비 전용 구독과 전체 구독을 대조한다. <a id="case-e14"></a> |
| E15 | `SafeArea` · `maintainBottomViewPadding` | 하단 안전 영역 24와 키보드 가림 0, 12, 300을 적용한다. 일반 여백은 24, 12, 0이다. 유지 옵션을 켜고 최소 8에서 하단 기여 24와 자손 데이터를 대조한다. <a id="case-e15"></a> |
| E16 | `removePadding` · `removeViewInsets` · `removeViewPadding` | `(P,V,I) = (12,24,12)`로 시작해 개별 적용한다. 결과는 `(0,12,12)`, `(12,12,0)`과 `(0,0,12)`다. 다른 변에서도 반복하고 나머지 변이 그대로인지 확인한다. <a id="case-e16"></a> |
| E17 | `DisplayFeatureSubScreen` · `800 × 600` | 높이 전체에 걸친 경첩을 x 390과 410 사이에 둔다. 후보 두 개의 너비는 390이고 상위 환경 너비는 800이다. 왼쪽, 오른쪽, 부재와 등거리 기준점을 대조한다. 동률은 [첫 후보](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/display_feature_sub_screen.dart#L142)가 우선한다. <a id="case-e17"></a> |
| E18 | `displayFeatures` · `displayCornerRadii` | 너비가 영이고 반쯤 열린 접힘을 평평하게 바꾼다. 목록 식별자, 내용과 자식 제약을 대조한다. 비율 3에 물리 반지름 30이면 논리 반지름 10이다. 반지름 부재와 영도 대조한다. <a id="case-e18"></a> |
| E19 | `gestureSettings` · `systemGestureInsets` | 비율 3에 터치 허용 물리 거리 36을 주고 생략한다. 논리 12, 파생 이동 허용 거리 24, 널과 소비자 대체값을 대조한다. 독립 대상이 없으면 시스템 가장자리 가로채기는 미검증이다. <a id="case-e19"></a> |
| E20 | `disableAnimations` · `reduceMotion` · `accessibleNavigation` | 세 플래그를 각각 그리고 함께 바꾼다. 컨트롤 시간, 임시 콘텐츠 유지, 초점 순회와 소비자의 실제 플래그 조회를 기록한다. <a id="case-e20"></a> |
| E21 | `onOffSwitchLabels` · `supportsAnnounce` · `invertColors` | 스위치 라벨, 시맨틱 값, 알림 요청과 이미지 반전을 따로 비교한다. 확인할 수 없는 네이티브 알림이나 시스템 합성은 미검증이다. <a id="case-e21"></a> |
| E22 | `alwaysUse24HourFormat` · `navigationMode` · `supportsShowingSystemContextMenu` | 로케일과 시간을 고정한다. 시간 표기, 방향 탐색과 메뉴 기능을 하나씩 바꾼다. 실제 포매터, 초점 순서와 대체 메뉴를 비교한다. 플랫폼 표면 공백을 기록한다. <a id="case-e22"></a> |

## 글자 배율, 서체와 변경 전파

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| E23 | [`MediaQueryData`](flutter-scaling.md) · `textScaler` × `textScaleFactor` | 배율 객체와 기존 수치 1을 함께 주고 1.1로 바꾼다. 생성자와 복사 단언을 대조한다. 수치 생략 뒤 유효 객체를 확인한다. <a id="case-e23"></a> |
| E24 | `TextScaler.linear` · `12, 16, 24, 40` | 배율 2에서 조판 전 24, 32, 48, 80을 예상한다. 재배치 후 행 수, 넘침, 기준선, 적중 영역과 시맨틱을 대조한다. 확대 금지 범위에 지역 배율 객체를 넣어 반복한다. <a id="case-e24"></a> |
| E25 | `PlatformDispatcher.scaleFontSize` · `15.25` | 가상 조회에서 크기 15가 26, 16이 27이면 26.25를 예상한다. 한쪽이라도 없고 배율 2면 30.5다. Android 곡선의 실측과 별개인 가상 입력이다. <a id="case-e25"></a> |
| E26 | `clamp` · `size = 20`, `min = 1.1`, `max = 1.5` | 원래 결과 20, 25, 36에 대해 22, 25, 30을 예상한다. 이어 2부터 3까지 겹치지 않는 제한을 적용하면 선형 배율 2다. 경계 역전과 NaN은 단언 사례로 확인한다. <a id="case-e26"></a> |
| E27 | `MediaQuery.updateShouldNotify` · `textScalerOf` | 표시 배율이 같고 크기 결과가 다른 두 객체를 쓴다. 나머지를 모두 고정한 후 밝기도 바꾼다. 동등성, 알림과 자식 재구성을 분리한다. <a id="case-e27"></a> |
| E28 | `boldText` · `inherit = false` · `TextSpan` | 부모 굵기를 명시하고 중첩 스팬에 다른 굵기를 준 뒤 굵은 글씨를 전환한다. 해석 스타일과 글꼴 선택을 비교하고 실제 글자 조각을 확인한다. <a id="case-e28"></a> |
| E29 | `applyTextStyleOverrides` · `StrutStyle` | 높이, 자간과 단어 간격을 따로 바꾼다. 기본 텍스트 스팬, 하위 클래스와 삽입 위젯을 비교한다. 스트럿 유무로 반복하고 재지정값을 명시적으로 지운다. <a id="case-e29"></a> |
| E30 | `paragraphSpacingOverride` · `null → 12 → null` | 기본 텍스트 하위 트리와 앱이 명시적으로 값을 읽는 경우를 대조한다. 첫 경우에는 등록 경로만으로 간격 효과를 추가하지 않는다. 둘째는 소비 근거가 필요하다. <a id="case-e30"></a> |
| E31 | [`Typography`](flutter-palette.md) · `en, ko, zh, th` | 내용과 테마를 고정한 채 지원 로케일을 전환한다. 선택된 문자 기하, 대체 글꼴과 기준선을 대조한다. 내용을 바꾸고 다시 글꼴 누락을 독립 실패로 반복한다. <a id="case-e31"></a> |
| E32 | `reload` · `reset` | 같은 순서를 두 번 수행한다. 초기 데이터로 돌아가 소유자 ID, 노드 순서, 복귀 입력, 컨트롤러 값, 남은 색 또는 배율 캐시와 증거 누락을 확인한다. 미해결 변경에 이전 성공 결과를 물려주지 않는다. <a id="case-e32"></a> |
