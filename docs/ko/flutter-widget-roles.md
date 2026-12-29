[English](../en/flutter-widget-roles.md) | [简体中文](../zh-CN/flutter-widget-roles.md) | 한국어

# Flutter 위젯 입력과 검증 항목 대응표

[생성자별 시나리오와 SDK 직접 호출](flutter-widget-runs.md)

[입력 지도](flutter-widget-roles.md) · [상태와 이벤트](flutter-widget-state.md) · [스타일과 레이아웃](flutter-widget-paint.md) · [콘텐츠와 환경](flutter-widget-context.md) · [소유 타입](flutter-widget-lookup.md)

[dui `4030b7f3f`](https://github.com/de-novo/dui/tree/4030b7f3fc09b2b67aa53529f0a394f6e8d767af) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

이름 있는 변형까지 구분해 생성자부터 찾는다. 인자 하나를 선택하고 `check`의 예를 확인한 뒤 수신 필드를 따라 SDK와 현 모델을 대조한다. [공개 구체 위젯](flutter-widget-counts.md) 모두를 조회할 수 있다. [프레임워크가 만드는 범위](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L1965)는 별도로 찾는다.

<a id="lookup"></a>

## 실제 입력을 한 번에 찾기

[dui `5c0f16d45`](https://github.com/de-novo/dui/tree/5c0f16d450b5668a46a3187ec2321cdb0edb21a3) 기준으로 [`entries`](../evidence/flutter/3.50.4/ui/entries.tsv)에서 정확한 생성자를 찾고 지정 표에서 `owner`와 `name`으로 인수를 찾는다. `input` ID를 유지한다. 아직 인수를 모르면 [앱 순서](flutter-replay-order.md)에서 시작한다. 소스 연결과 비교 제안이며 지원 판정은 없다.

| 파일 | 입력 | 필수 | 기본값 | 열거 | 조건 | 공급 없음 | 연결 | 속성 | 중첩 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [`cupertino`](../evidence/flutter/3.50.4/ui/cupertino.tsv) | 904 | 112 | 283 | 72 | 125 | 268 | 330 | 272 | 13 |
| [`material`](../evidence/flutter/3.50.4/ui/material.tsv) | 3657 | 316 | 607 | 265 | 434 | 1035 | 1808 | 1468 | 262 |
| [`widgets`](../evidence/flutter/3.50.4/ui/widgets.tsv) | 2907 | 463 | 838 | 363 | 386 | 738 | 901 | 643 | 50 |
| [`companions`](../evidence/flutter/3.50.4/ui/companions.tsv) | 58 | 10 | 18 | 7 | 5 | 9 | 27 | 22 | 2 |

생성자 696개의 위치 7,526개를 한 번씩 센다. [프레임워크 범위](flutter-widget-runs.md)는 위치가 0인 별도 항목이다. 추상 대리자를 포함한 보조 타입은 별도 파일에 있다. 필수 위치 901개 중 114개는 null 리터럴을 허용한다. 전체 중 5,065개는 null 리터럴 허용, 2,454개는 거부, 7개는 제네릭 인수 확인이 필요하다. 기본값 1,746개는 상수를 식별했다. 바깥 열거 타입 위치 707개는 소유 타입 109개를 가리킨다. 생성자 조건을 하나 이상 찾은 위치는 950곳이다. 중첩 검사와 암묵적 실행 조건도 확인한다.

| 조회 | 함께 볼 항목 |
| --- | --- |
| [`entries`](../evidence/flutter/3.50.4/ui/entries.tsv) | `case`와 `page`로 [생성자 시나리오](flutter-widget-runs.md)를 찾는다. `file`은 위치 파일, `prior`는 이전 ID다. 먼저 `entry`, `deprecated`, `state`를 본다. 누락 이름은 필수 이름도 포함한다. |
| `input` | `site`는 [소스 단위](../evidence/flutter/3.50.4/sources.tsv)와 함께 쓴다. `table`은 [인수](flutter-input-paths.md), `value`와 `defaultID`는 [기본값](flutter-input-defaults.md), `enum`은 소유 타입별 [항목](../evidence/flutter/3.50.4/variants.tsv), `signature`는 [콜백](flutter-signatures.md), `conditions`는 [조건식](flutter-predicates.md)으로 연결한다. |
| [`checks`](../evidence/flutter/3.50.4/ui/checks.tsv) | `check`는 [대조 방법](flutter-widget-state.md), `axis`와 `also`는 영향 영역, `limit`는 플랫폼이나 생성자 제약이다. `sample`과 `absent`는 대표 위치다. 실제 선택 상태로 대조한다. |
| `supply` | 예제, 테스트, 라이브러리 순으로 첫 그룹을 고른다. `valueSite`는 소스 예 하나다. `times`와 `nulls`는 전체 그룹을 센다. `omitted`는 해당 위치를 생략한 호출 수이며 `omitSite`에 예가 있다. 대시는 여기서 찾지 못한 경우다. [빠진 사례](flutter-widget-runs.md#no-supply)를 본다. |
| `goal` | `use`, `action`, `grade`, `invocation`은 `input`별 [인수 경로](flutter-handoffs.md)를 따른다. 읽기와 호출 후보는 지연되거나 실행되지 않을 수 있다. [사용을 찾지 못한 위치 28개](flutter-implementation-unread.md)는 따로 본다. |
| [`receivers`](../evidence/flutter/3.50.4/ui/receivers.tsv) | `fs`는 [대조 행](flutter-registry-fields.md), `fr`는 수신자에 연결한다. 일치 행을 모두 남긴다. `spelling`만으로 연결하지 않는다. `family`는 [영향](flutter-screen-effects.md)으로 연결한다. `noWrites`는 다른 근거가 필요하다. |
| [`properties`](../evidence/flutter/3.50.4/ui/properties.tsv) | `properties`의 이름은 바로 찾는다. `bundles`는 [멤버 경로](flutter-bundles.md), 루트, 실제 타입, null 가능 여부, 상태와 조건을 본다. `paths`는 후보 경로 수, `leafCount`는 끝의 고유 속성 수다. [다른 출발점](flutter-paint-evidence.md#other-starts)도 확인한다. |

`firstMatch`는 다음 순서로 첫 유형을 고른다. [직접 저장](flutter-registry-storage.md)이 2,806곳, 그 밖의 선택·중첩·계산 저장이 118곳, 그 외 게터 입력만 있는 곳이 142곳이다. 4,460곳은 이 등록표에 필드나 게터가 연결되지 않는다. 연결된 3,066곳에서 저장 3,025쌍, 읽기 450쌍을 유지한다. 이름만 같은 3쌍은 따로 둔다. 계산과 중첩은 다른 타입에 영향을 줄 수 있고 직접 경로도 조건부일 수 있다.

## 영향별 다음 관측 선택

| 축 | 입력 | 공급 없음 | 연결 | 속성 | 중첩 | 영향 | 대조 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 동작 | 1683 | 407 | 107 | 81 | 6 | 31 | [콜백과 수락된 변경](flutter-handoffs.md) |
| 배치 | 1440 | 411 | 1321 | 1061 | 68 | 203 | [부모, 좌표와 잘림](flutter-replay-geometry.md) |
| 스타일 | 1357 | 385 | 1317 | 1108 | 228 | 66 | [선택값과 그려진 픽셀](flutter-paint-evidence.md) |
| 콘텐츠 | 1098 | 92 | 93 | 17 | 2 | 81 | [수, 슬롯과 소스 레코드](flutter-replay-results.md) |
| 구조 | 841 | 503 | 9 | 0 | 0 | 9 | [재정렬과 교체 시 식별자](flutter-identity.md) |
| 상태 | 549 | 85 | 104 | 73 | 0 | 33 | [초기, 변경과 복원](flutter-replay-saves.md) |
| 접근성 | 347 | 116 | 0 | 0 | 0 | 0 | [역할, 읽기 순서와 전달 동작](flutter-semantics.md) |
| 플랫폼 | 211 | 51 | 115 | 65 | 23 | 28 | [실제 선택 조건과 호스트](flutter-mobile-scope.md) |

주축은 한 번 센다. 뒤 네 수는 겹친다. 연결은 직접 속성 후보(`outerTarget`), 묶음 경유(`innerTarget`), 주변 사실·콘텐츠·동작 필요(`effect`)로 이어질 수 있다. 예를 들어 [`Semantics.checked`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7824)는 직접 공급 40회와 생략 802회다. 실제 노출 노드, 체크 값, 가능한 동작을 확인한다. 접근성 주축 347곳은 이 스타일 등록표와 저장 또는 게터로 연결되지 않는다. 접근성 근거는 이 표와 독립적으로 확인한다.

## 호출에서 시험까지

| 파일 | 용도 |
| --- | --- |
| [`widget-forms.tsv`](../evidence/flutter/3.50.4/widget-forms.tsv) | `path`로 호출을 찾고 `id`, 상태 소유자와 조건을 보존한다. `cases`로 기존 [컨트롤 또는 위젯 사례](flutter-widget-lookup.md)를 찾는다. |
| [`widgets`](../evidence/flutter/3.50.4/widget-inputs/widgets.tsv) · [`material`](../evidence/flutter/3.50.4/widget-inputs/material.tsv) · [`cupertino`](../evidence/flutter/3.50.4/widget-inputs/cupertino.tsv) · [`companions`](../evidence/flutter/3.50.4/widget-inputs/companions.tsv) | `input`에서 ID, 점, 1부터 시작하는 인자 순번으로 찾는다. `table`의 [입력 레코드](flutter-input-paths.md)를 이 키로 연결한다. 같은 이름이라도 의미가 달라질 수 있다. |
| [`widget-receivers.tsv`](../evidence/flutter/3.50.4/widget-receivers.tsv) | `fields`를 쉼표로 나눠 각 `id`를 찾는다. 상태나 그리기를 예상하기 전에 [본문 참조](flutter-decisions.md)를 확인한다. 등록 효과는 [필드 검토](flutter-field-review.md)에서 따로 찾는다. |

## 스위치 하나에서 나누는 세 가지 판단

`material.Switch.new`, `sdk26086`을 사용한다. `Switch.adaptive`는 별도 호출로 둔다. 키, 제약, 글 방향과 이벤트 순서를 같게 둔다.

| 위치 | 대조 | 해석 |
| --- | --- | --- |
| `sdk26086.2` | [`choice`](flutter-widget-state.md#check-choice) | [`value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L108)는 필수다. 빌드마다 부모가 준 값을 기록하고 [직전 입력](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L753)과 비교한다. |
| `sdk26086.3` | [`notifyValue`](flutter-widget-state.md#check-notifyvalue) | [`onChanged`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L109)는 필수이고 널을 허용한다. `sdk26146`에 [전달 읽기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L638)가 있다. 해당 분기의 [널 조건](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L786), [드래그 제안값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L886), [접근성 값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1076)을 분리해 검사한다. |
| `sdk26086.13` | [`resolve`](flutter-widget-paint.md#check-resolve) | `thumbColor`는 `linked` 등록이다. 결정된 색과 모델 목적지 `controlThumbColor`를 비교한다. 변환, 그리기, 픽셀은 각각 별도 근거가 필요하다. |

## 범위와 이름 충돌

| 집합 | 타입 | 호출 | 입력 | 필수 | 조건 | 이름 일치 | 필드 경유 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| widgets | 297 | 368 | 2907 | 463 | 386 | 718 | 888 |
| material | 189 | 240 | 3657 | 316 | 434 | 1664 | 1681 |
| cupertino | 58 | 81 | 904 | 112 | 125 | 301 | 329 |
| Σ | 544 | 689 | 7468 | 891 | 945 | 2683 | 2898 |
| companions | 7 | 7 | 58 | 10 | 5 | 27 | 26 |

한 열에서 수신처가 여러 개여도 한 위치는 한 번만 센다. `Σ`에는 위젯 `544`개를 포함한다. 보조 타입 `7`개는 별도 행이다. 추상 `SearchDelegate`에는 구체 하위 클래스가 필요하다. 전체 `7,526`개 위치에서 이름 `1,536`개 중 `80`개에 둘 이상의 대조 항목이 있다. 우선 소유 타입, 호출, 위치로 좁힌다.

| 이름 | 입력 | 같은 이름으로 나타나는 대조 항목 |
| --- | --- | --- |
| `controller` | 70 | [`controller`](flutter-widget-state.md#check-controller) · [`edit`](flutter-widget-state.md#check-edit) · [`motion`](flutter-widget-state.md#check-motion) · [`platform`](flutter-widget-context.md#check-platform) · [`route`](flutter-widget-state.md#check-route) · [`scroll`](flutter-widget-paint.md#check-scroll) · [`selectText`](flutter-widget-state.md#check-selecttext) |
| `data` | 58 | [`content`](flutter-widget-context.md#check-content) · [`environment`](flutter-widget-context.md#check-environment) · [`payload`](flutter-widget-context.md#check-payload) · [`theme`](flutter-widget-paint.md#check-theme) |
| `decoration` | 24 | [`motion`](flutter-widget-state.md#check-motion) · [`paint`](flutter-widget-paint.md#check-paint) · [`resolve`](flutter-widget-paint.md#check-resolve) · [`style`](flutter-widget-paint.md#check-style) |
| `enabled` | 41 | [`access`](flutter-widget-context.md#check-access) · [`effect`](flutter-widget-paint.md#check-effect) · [`enabled`](flutter-widget-state.md#check-enabled) · [`motion`](flutter-widget-state.md#check-motion) · [`route`](flutter-widget-state.md#check-route) |
| `style` | 46 | [`motion`](flutter-widget-state.md#check-motion) · [`paint`](flutter-widget-paint.md#check-paint) · [`style`](flutter-widget-paint.md#check-style) · [`typography`](flutter-widget-paint.md#check-typography) |
| `value` | 34 | [`access`](flutter-widget-context.md#check-access) · [`choice`](flutter-widget-state.md#check-choice) · [`init`](flutter-widget-state.md#check-init) · [`listen`](flutter-widget-state.md#check-listen) · [`payload`](flutter-widget-context.md#check-payload) · [`range`](flutter-widget-state.md#check-range) |

| `axis` | 주 항목 | 추가 | `check` |
| --- | --- | --- | --- |
| `state` | 549 | 1578 | [`init`](flutter-widget-state.md#check-init) · [`state`](flutter-widget-state.md#check-state) · [`choice`](flutter-widget-state.md#check-choice) · [`enabled`](flutter-widget-state.md#check-enabled) · [`range`](flutter-widget-state.md#check-range) · [`date`](flutter-widget-state.md#check-date) · [`mode`](flutter-widget-state.md#check-mode) · [`controller`](flutter-widget-state.md#check-controller) · [`listen`](flutter-widget-state.md#check-listen) · [`validation`](flutter-widget-state.md#check-validation) · [`edit`](flutter-widget-state.md#check-edit) · [`retain`](flutter-widget-state.md#check-retain) · [`visible`](flutter-widget-state.md#check-visible) |
| `style` | 1357 | 625 | [`color`](flutter-widget-paint.md#check-color) · [`paint`](flutter-widget-paint.md#check-paint) · [`outline`](flutter-widget-paint.md#check-outline) · [`theme`](flutter-widget-paint.md#check-theme) · [`typography`](flutter-widget-paint.md#check-typography) · [`resolve`](flutter-widget-paint.md#check-resolve) · [`tone`](flutter-widget-paint.md#check-tone) · [`glyph`](flutter-widget-paint.md#check-glyph) · [`style`](flutter-widget-paint.md#check-style) · [`effect`](flutter-widget-paint.md#check-effect) |
| `layout` | 1440 | 1901 | [`box`](flutter-widget-paint.md#check-box) · [`space`](flutter-widget-paint.md#check-space) · [`place`](flutter-widget-paint.md#check-place) · [`arrange`](flutter-widget-paint.md#check-arrange) · [`layout`](flutter-widget-paint.md#check-layout) · [`scroll`](flutter-widget-paint.md#check-scroll) · [`clip`](flutter-widget-paint.md#check-clip) · [`fit`](flutter-widget-paint.md#check-fit) · [`transform`](flutter-widget-paint.md#check-transform) · [`writing`](flutter-widget-paint.md#check-writing) |
| `access` | 347 | 770 | [`access`](flutter-widget-context.md#check-access) · [`accessEvent`](flutter-widget-context.md#check-accessevent) · [`tip`](flutter-widget-context.md#check-tip) |
| `behavior` | 1683 | 828 | [`touch`](flutter-widget-state.md#check-touch) · [`gesture`](flutter-widget-state.md#check-gesture) · [`pointer`](flutter-widget-state.md#check-pointer) · [`activate`](flutter-widget-state.md#check-activate) · [`event`](flutter-widget-state.md#check-event) · [`focus`](flutter-widget-state.md#check-focus) · [`notification`](flutter-widget-state.md#check-notification) · [`notifyValue`](flutter-widget-state.md#check-notifyvalue) · [`notifyEdit`](flutter-widget-state.md#check-notifyedit) · [`selectText`](flutter-widget-state.md#check-selecttext) · [`undo`](flutter-widget-state.md#check-undo) · [`shortcut`](flutter-widget-state.md#check-shortcut) · [`refresh`](flutter-widget-state.md#check-refresh) · [`confirm`](flutter-widget-state.md#check-confirm) · [`ime`](flutter-widget-state.md#check-ime) · [`physics`](flutter-widget-state.md#check-physics) · [`timing`](flutter-widget-state.md#check-timing) · [`motion`](flutter-widget-state.md#check-motion) · [`barrier`](flutter-widget-state.md#check-barrier) · [`route`](flutter-widget-state.md#check-route) |
| `content` | 1098 | 224 | [`slot`](flutter-widget-context.md#check-slot) · [`items`](flutter-widget-context.md#check-items) · [`part`](flutter-widget-context.md#check-part) · [`builder`](flutter-widget-context.md#check-builder) · [`payload`](flutter-widget-context.md#check-payload) · [`content`](flutter-widget-context.md#check-content) · [`source`](flutter-widget-context.md#check-source) · [`delivery`](flutter-widget-context.md#check-delivery) · [`decode`](flutter-widget-context.md#check-decode) |
| `platform` | 211 | 175 | [`platform`](flutter-widget-context.md#check-platform) · [`locale`](flutter-widget-context.md#check-locale) · [`system`](flutter-widget-context.md#check-system) · [`environment`](flutter-widget-context.md#check-environment) · [`scale`](flutter-widget-context.md#check-scale) · [`privacy`](flutter-widget-context.md#check-privacy) |
| `structure` | 841 | 0 | [`key`](flutter-widget-context.md#check-key) · [`cache`](flutter-widget-context.md#check-cache) · [`diagnostic`](flutter-widget-context.md#check-diagnostic) · [`ignore`](flutter-widget-context.md#check-ignore) |

`axis`는 처음 비교할 관점이다. `also`는 추가 확인을 권하는 관점이라 수가 겹친다. `basis`는 바깥 타입(`type`), 타입별 이름(`name`), 함수 용도(`signature`)와 소유자별 조정(`owner`)을 기록한다. 조사 순서를 정한 것이다. [선언 타입](flutter-input-defaults.md)과 [모델 범위](flutter-model.md)는 독립적으로 확인한다.

## 비교 전 한계 확인

| `entry` / `limit` | 판정 |
| --- | --- |
| `scope` | `sdk45295`에는 공개 생성자가 없다. 영역 안과 밖에서 [`maybeOf`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L3545)를 비교한다. 같은 알림 객체의 값 변경과 [객체 교체](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L3552)를 분리한다. |
| `ignored` | SDK가 효과 없음을 명시한 `7`개 입력이다. [`YearPicker.initialDate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1389)와 [`WidgetsApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1217), [`CupertinoApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/app.dart#L435), [`MaterialApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L774)의 `useInheritedMediaQuery`를 확인한다. 다른 폐기 예정 인자는 효과를 추적할 때까지 유지한다. |
| `ioFactory` / `ioBuild` | [IO 가져오기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L14)에서 `HtmlElementView`는 [`fromTagName`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_html_element_view_io.dart#L21) 또는 [빌드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_html_element_view_io.dart#L32)에서 중단된다. `PlatformSelectableRegionContextMenu`는 `child`를 받지만 [빌드에서 예외](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L62)가 난다. `12`개 위치를 모바일 그리기 성공 근거에서 제외한다. |
| `android` / `ios` / `macos` / `surface` | [Android](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L70), [UIKit](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L313), [AppKit](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L353) 대상을 구분한다. [뷰 요청](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1239)이나 [텍스처 ID](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/texture.dart#L36)만으로 네이티브 표면을 확인할 수 없다. AppKit은 휴대전화 비교에서 제외한다. |

대시는 해당 열에 표기가 없다는 뜻이다. 이 호스트에서 SDK 호출이 실행된다고 추정할 근거가 되지 않는다. [호스트 한계](flutter-host.md)를 참조한다. 이 대조를 위해 앱, 테스트 또는 렌더링 엔진을 실행하지 않았다.

## 연결 재검사

| 열 | 읽는 방법 |
| --- | --- |
| `id`, `classID`, `kind`, `entry` | `697`행은 호출 `696`개와 생성자 없는 범위다. [원본 레코드](flutter-records.md)에서 식별자를 찾는다. `call`은 일반 생성자, `factory`는 팩터리다. `outside`는 보조 타입을 나눈다. `controls`에는 [연결 키](flutter-bindings.md)를 둔다. |
| `create`, `state`, `stateID`, `hooks` | 상태가 있는 위젯 `229`개에 대해 생성 위치, 상태 타입, 기록한 생명 주기 메서드를 본다. 목록에 없는 메서드는 상속 여부를 별도 확인한다. |
| `args`, `required`, `functions`, `registered`, `reached` | 호출별 위치 수다. `functions`는 가장 바깥이 함수 타입인 경우를 센다. `signature`는 [함수 형태](flutter-signatures.md)에 연결된다. `deprecated`는 소유자와 생성자를 구분한다. `oldInputs`와 `flags`는 폐기 예정 위치 `98`개를 표시한다. |
| `type`, `literalNull`, `omission`, `defaultID` | [입력 정의](flutter-input-paths.md)로 생략, 명시적 널과 기본 상수를 구분한다. 전달 후 수신처도 확인한다. |
| `assertions`, `throws`, `conditions` | 호출에 단언 위치 `573`개와 단언 안의 예외 `6`개가 있다. `conditions`에는 위치 `950`개의 [연결](../evidence/flutter/3.50.4/constructor-links.tsv) `1,165`개를 `control@siteID`로 둔다. 두 키를 모두 맞춘다. 연결 없는 예외는 호출 전체에서 찾는다. |
| `reach`, `exact`, `registration`, `receivers` | [필드 분류](flutter-field-uses.md)를 쓴다. 위치 `2,710`개는 등록 이름과 일치한다. 간접 경로를 포함해 `2,924`개가 하나 이상의 등록 필드에 닿는다. 일치한 이름 `133`개는 해당 위치가 도달한 등록 목록에 없다. `activeColor`가 `activeTrackColor`에 닿는 `sdk05347.4`를 본다. |
| `fields`, `inputs`, `source`, `table`, `registrations` | `7,506`개 위치에서 서로 다른 수신 필드 `4,365`개로 이어지는 연결 `7,986`개가 있다. `inputs`는 도달한 입력 위치 수다. `source`는 [파일과 위치](flutter-record-fields.md)다. 수신처의 `table`은 [동작 파일](flutter-operation-fields.md)을 가리키며 `via`와 `consumer`가 예시 참조를 설명한다. |
| `use`, `site`, `action`, `phase`, `allContexts` | [참조와 단계 정의](flutter-operation-fields.md)를 확인한다. 필드 `4,115`개에는 직접 참조, `3`개에는 가능한 상위 경로가 있다. `29`개는 둘 다 없고 `218`개는 원본 레코드 밖이다. 위치 `7,229`개에 경로가 있는 필드가 하나 이상 있다. 진단과 조건부 코드도 포함하므로 실행 횟수를 알 수 없다. |
