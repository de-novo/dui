[English](../en/android-compose-sdk.md) | [简体中文](../zh-CN/android-compose-sdk.md) | 한국어

# Compose UI · 판본과 소유자 확인

[화면](android-ui.md) · [모델 입력](android-inputs.md) · [컨트롤 바인딩](android-controls.md) · [호스트 한계](android-host.md) · [카탈로그](platform-inventory.md) · [Compose 시나리오](android-compose.md) · [오버로드](android-compose-overloads.md) · [값의 출처](android-compose-values.md)

[`38533d85c18ac2305fbf0c62f16a935dd6992317`](https://github.com/de-novo/dui/commit/38533d85c18ac2305fbf0c62f16a935dd6992317)의 Compose 등록 경로 1,481개 중 안정판 Android 산출물에 후보가 있는 경로는 1,387개, 비교용 시험판에서만 확인한 경로는 80개, 소유자나 멤버를 연결하지 못한 경로는 14개다. 앱의 실제 의존성 그래프부터 본다. 선택 판본에 대응 API가 없어도 모델 목적지는 존재할 수 있다. 이번 분석에서 앱 관측, 변환, 렌더링 검증은 모두 미검증이다.

## 산출물 선택

[`dui.tsv`](../evidence/android/compose/dui.tsv) · [`metadata.tsv`](../evidence/android/compose/metadata.tsv) · [`modules.tsv`](../evidence/android/compose/modules.tsv) · [`sources.tsv`](../evidence/android/compose/sources.tsv)

2026-12-29 · [저장소 고정 목록](https://github.com/de-novo/dui/blob/38533d85c18ac2305fbf0c62f16a935dd6992317/scripts/platforms/reference/pins.json)은 [Compose 1.13.1](https://developer.android.com/jetpack/androidx/releases/compose) Android 라이브러리 14개와 [Material 3 1.5.0](https://developer.android.com/jetpack/androidx/releases/compose-material3)을 다룬다. 모듈, 분류자, 판본, AAR·`classes.jar`·소스 JAR의 SHA-256, 앱의 Kotlin·Compose 컴파일러 판본을 별도로 기록한다. Google Maven 메타데이터 스냅샷 5개에서 안정판과 최신판을 구분한다. 다른 빌드에서는 다시 확인한다.

| `set` | 모듈 | 대조 가능한 범위 |
| --- | --- | --- |
| `stable` | 15 | 고정 Android 산출물을 먼저 확인한다. 소스 보관 목록에는 `androidx/compose` 아래 Kotlin 파일 1,668개가 있다. 다른 패키지의 검사 보조 파일 하나는 제외한다. |
| `alpha01` | 11 | 호스트와 겹치는 [고정 목록](https://github.com/de-novo/dui/blob/38533d85c18ac2305fbf0c62f16a935dd6992317/scripts/platforms/android-host/compose.txt)의 `1.14.0-alpha01` 10개와 별도 비교용 Material 3 `1.6.0-alpha01` 한 개다. 호스트 의존성과 실제 호스트 관측은 근거가 다르다. |
| `alpha02` · `alpha03` | 8 + 8 | `animation`, `foundation`, `foundation-layout`, `ui`, `ui-graphics`, `ui-text`, `ui-unit`, `material3`만 비교한다. 각각 1.14.0과 1.6.0 계열이다. 제외한 모듈에는 결론을 내리지 않는다. |

## 경로 양방향 조회

[`routes.tsv`](../evidence/android/compose/routes.tsv) · [`abi.tsv`](../evidence/android/compose/abi.tsv) · [`controls.tsv`](../evidence/android/compose/controls.tsv)

[등록 경로](../evidence/android/model/compose/paths.tsv)에서 `Compose/`를 떼고 `key`와 맞춘다. `members` ID는 `abi.tsv`로, `sources` ID는 `sources.tsv`로 따라간다. 소스 단서는 파일 ID와 토큰 또는 매개변수의 행 번호를 나타내며 1부터 센다. 사용처, 가져오기, 주석에도 토큰이 나올 수 있다. 주변 선언, 오버로드, 가시성, 수신 객체, 호출자가 선택한 변형을 확인한다. 대시는 누락 또는 해당 없음을 뜻한다.

| `firstSet` | 경로 | 목적지 있음 | 목적지 없음 | 확인할 사례 |
| --- | --- | --- | --- | --- |
| `stable` | 1,387 | 829 | 558 | `PaddingKt.padding` · `ButtonElevation.pressedElevation` |
| `alpha01` | 46 | 18 | 28 | `BackgroundAnnotation.alpha` · `DirectionalLight.color` |
| `alpha02` | 14 | 10 | 4 | `InteractiveScrollbarKt.interactiveScrollbar` |
| `alpha03` | 20 | 5 | 15 | `BackdropBlurKt.backdropBlur` · `Particle.alpha` · `SpotLight.penumbra` |
| – | 14 | 11 | 3 | `FocusRing.width` · `IndicatorOutline` |
| 합계 | 1,481 | 873 | 608 | 경로 362개에는 후보 서명이 여러 개다. |

첫 집합은 이번 대조에서 후보를 처음 찾은 판본이다. API 도입일을 확정하지 않는다. 경로와 멤버의 연결 1,981건은 바이너리 소유자, 메서드 또는 필드, 이름, 서명, JVM 플래그를 보존한다. 바이너리 이름 하나가 여러 스타일 부분 또는 매개변수에 쓰일 수 있다. 설정 메서드와 조회 메서드도 구분한다.

| 안정판 일치 | 수량 | 소스를 확인하는 이유 |
| --- | --- | --- |
| `member` · `mangled` | 300 + 158 | 소유자와 이름을 그대로 확인한다. 정확한 이름과 [변형된 이름](https://kotlinlang.org/docs/inline-classes.html)의 오버로드를 유지한다. 그렇지 않으면 `MenuDefaults.selectableItemColors`에서 합성 메서드만 보인다. |
| `accessor` · `capitalized` | 772 + 97 | `get`, `is`, `set`의 속성 부분을 맞춘다. 대소문자 후보와 값 클래스 접미사를 보존한다. 읽기·쓰기 방향과 단위를 확인한다. |
| `receiver` · `jvm-name` | 6 + 8 | `DpRect`, `TrackedRange`, `AbstractComposeView`의 서명 첫 매개변수를 확인한다. 제네릭 키는 보존한다. 폐기 예정인 박싱 텍스트 속성은 명시한 [`JvmName`](https://kotlinlang.org/docs/java-to-kotlin-interop.html)을 따른다. |
| `factory` | 28 | 높이 후보 20개를 공개 팩토리 인수와, 서랍 색 8개를 `NavigationDrawerItemDefaults.colors`와 대조한다. 등록 이름이 `elevation`으로 끝나도 팩토리 인수는 `defaultElevation`일 수 있다. 실제 상호작용과 계산값을 다시 확인한다. |
| `parameter` | 18 | `nonInteractiveScrollbar` 인수 8개와 `ToggleFloatingActionButtonDefaults` 함수의 양끝값 10개다. 수신 객체, 상태, 진행률을 따른다. 별칭만으로 중간 프레임을 결정할 수 없다. |

`sourceHints`에서 `:`는 일치하는 선언 텍스트, `=`는 이름 있는 매개변수, `@`는 JVM 이름 어노테이션, `~`는 약한 토큰 단서다. 여러 행은 `+`로 연결한다. 예를 들어 `CS0601:54+89+117+144`는 `padding` 오버로드를 좁혀 준다. `CS1667:334+465`에서는 수신 객체도 확인한다. `DpRect.width`는 465행이다. 소스 단서나 서명만으로 호출을 입증할 수 없다.

## 이름을 컨트롤로 해석하기 전

`binding`을 [컨트롤 종류](../evidence/android/model/compose/controls.tsv)에 연결한다. 이름 176개 중 Material 3에만 후보가 있는 항목은 130개, 두 Material 계열에 모두 있는 항목은 43개, Foundation은 2개, 미해결은 1개다. 연결은 380건이며 후보가 여러 개인 이름은 92개다. 패키지, 바이너리 소유자 또는 범위, 수신 객체, 서명을 확인한다. `withComposer`는 Compose 런타임 `Composer` 매개변수가 있는 서명을 센다. 범위 빌더는 이 매개변수 없이도 항목을 선언할 수 있다.

| 사례 | 소스 확인 | 오판 위험 |
| --- | --- | --- |
| `Switch` | `CS0670:93` · `CS0794:92` | 슬롯 내용, 터치 영역, 기본값을 비교하기 전에 가져온 Material 계열과 `thumbContent`를 확인한다. |
| `DropdownMenuItemChecked` · `DropdownMenuItemSelected` | `CS0765` · 463, 548–555, 705, 790–797 | `DropdownMenuItem`의 숨긴 오버로드에 붙은 JVM 이름이다. 소스에서 `CheckableDropdownMenuItem`과 `SelectableDropdownMenuItem`을 찾는다. 체크와 선택 의미, 콜백 형태를 확인한다. |
| `SplitButtonDefaults` | `CS0791` · 437–440, 476–479, 510, 551 | `leadingButtonShapes`와 `trailingButtonShapes`는 호환용으로 숨긴 항목이다. 실제 버튼 높이와 함께 `leadingButtonShapesFor`와 `trailingButtonShapesFor`를 확인한다. 호출자가 미확정이면 원래 입력을 보존한다. |
| `ButtonElevation` · `NavigationDrawerItemColors` | `CS0732` · 1435–1441, 1677–1684 · `CS0770` · 1170–1198, 1218–1227 | 비공개 높이 필드와 선택에 따라 달라지는 함수에는 팩토리, 실제 상호작용 공급자, 관측 상태가 필요하다. 선택한 레이블, 아이콘, 배지, 컨테이너를 따로 보존한다. |

안정판 경로 중 2개는 합성 멤버만, 별도 38개는 폐기 예정 멤버만 연결된다. 컨트롤은 각각 2개와 4개다. `mixed`에서는 서로 다른 플래그의 후보를 확인한다. `LazyLayoutPinnedItemList.size`, `FontListFontFamily.size`, `Matrix.scale-impl`은 바이너리 단서가 있지만 연결한 소스에 동일 토큰이 없다. 위임이나 컴파일러가 변환한 이름을 먼저 확인한다.

## 판본 충돌과 미해결 이름

[`version-checks.tsv`](../evidence/android/compose/version-checks.tsv)

[기존 동작 설명](https://github.com/de-novo/dui/blob/38533d85c18ac2305fbf0c62f16a935dd6992317/rules/input/motion-inputs.v1.json#L48)은 입자, 텍스처 아틀라스 텍스트, 스크롤 필드 플링을 `1.14.0-alpha01`로 묶었다. 검토한 Android 라이브러리에서 앞의 2개는 `alpha02`까지 일치하는 공개 소유자가 없다. `1.14.0-alpha03`에 `foundation.particles` 공개 소유자 13개와 `TextureAtlasTextKt` 1개가 있다. `ScrollFieldDefaults.flingBehavior`는 Material 3 `1.6.0-alpha03`에서 나타난다. 미해결 판정과 판본 차이를 보존한다. 규칙은 변경하지 않았다.

미해결 입력 14개는 모두 `androidx.compose.material3` 아래에 있다. 표에 있는 전체 표기를 유지한다. 별칭으로 해석하기 전에 호출자나 공식 선언을 확인한다.

| 수량 | 키 또는 소유자 | 다음 근거 |
| --- | --- | --- |
| 8 | `DividerColor` · `IndicatorColor` · `IndicatorOutline` · `IndicatorThickness` · `LabelAlignment` · `WavyIndicatorStroke` · `WavyIndicatorWavelength` · `WavyTrackStroke` | 소유자, 슬롯, 단위를 찾는다. 내부 표에 같은 이름의 토큰이 있을 수 있다. |
| 3 | `FocusRing.color` · `inset` · `width` | 초점 노드와 실제 선, 클립, 오프셋을 찾는다. |
| 2 | `SearchBarWidth.Companion.Bounded` · `adaptive` | 실제 너비 제약을 수집한다. 격리된 변환기 픽스처는 라이브러리 가용성을 입증하지 못한다. |
| 1 | `FloatingNavigationBarItemDefaults.colors` | 컨트롤 `FloatingNavigationBarItem`도 미해결이다. 두 공백을 따로 기록한다. 짧은 내비게이션 바의 근거를 대신 쓰지 않는다. |

## 화면 동작에서 시작하는 역대조

[`reverse.tsv`](../evidence/android/compose/reverse.tsv) · [`review.tsv`](../evidence/android/compose/review.tsv) · [`selectors.tsv`](../evidence/android/compose/selectors.tsv) · [`binding-probes.tsv`](../evidence/android/compose/binding-probes.tsv) · [`probes.tsv`](../evidence/android/compose/probes.tsv)

안정판 고정 클래스의 공개 JVM 메서드에서 시작한다. 합성 메서드, `invoke`와 컴파일러 보조 항목은 제외한다. 대문자로 시작하고 `Composer`를 받으며 반환형이 void인 이름 또는 첫 인수가 `Modifier`이고 `Modifier`를 반환하는 메서드를 고른다. 이름 대조 시 값 클래스 접미사를 떼고 전체 서명은 유지한다. 수정자가 뒤에 오는 범위 확장, 상태 팩토리, 내부 메서드, 생성 래퍼는 별도 검토한다. 누락을 찾기 위한 한정 탐색이다.

| 첫 단서 | `composable` | `modifier` | 해석 |
| --- | --- | --- | --- |
| `route` | 355 | 148 | 경로나 바인딩에 연결된 멤버다. 첫 수치 열에서 바인딩만 연결된 항목은 298개, 입력만 연결된 항목은 48개, 양쪽 모두는 9개다. |
| `other-rule` | 38 | 24 | 콘텐츠나 동작 키가 단서다. 규칙 절과 소유자를 확인한다. `BasicText`와 `AnimatedContent`가 해당한다. |
| `pattern` | 84 | 54 | 소유자 전체 이름과 메서드 어간을 선택자 506건에 대조한다. 규칙명과 영부터 세는 인덱스를 따른다. 일치해도 미해결로 분류한 항목일 수 있다. |
| `same-name` | 3 | 54 | 다른 소유자에 같은 이름의 경로가 있다. `weight`는 어느 부모가 범위를 제공하는지 확인한다. 원래 소유자를 유지한다. |
| `open` | 100 | 158 | 실제 입력을 먼저 본다. `Canvas`, `AndroidView`, `clickable`, `semantics` 등이 있다. 258행에 검사 또는 테스트 단서 8개가 포함된다. 내부 이름과 보조 이름도 필터를 통과할 수 있다. |
| 합계 | 580 | 438 | 서로 다른 멤버 서명 1,018개다. 사례를 고를 때 시나리오 열을 사용한다. 그룹은 분석상 배정이다. |

## 독립 확인과 한계

각 안정판 AAR의 해시를 확인한 뒤 `classes.jar`를 읽고 `androidx/compose/` 아래 공개 클래스를 확인한다. JVM [클래스 파일](https://docs.oracle.com/javase/specs/jvms/se21/html/jvms-4.html) 대조에서 클래스 6,859개, 공개 소유자 4,805개를 찾았다. 메서드 35,351개와 필드 3,784개로 바이너리 멤버는 39,135개다. 합성 항목 6,056개와 브리지 메서드 580개가 포함되며 표시는 겹친다. ABI 표에는 선정한 안정판·시험판 기록 2,789건만 열거했다.

소유자 가시성, 타입, 제네릭 경계, 수신 객체, 선택적 사용 요건, 숨긴 멤버를 [저장소 판독기](https://github.com/de-novo/dui/blob/38533d85c18ac2305fbf0c62f16a935dd6992317/scripts/platforms/reference/KotlinInventory.java#L100-L119)와 프로젝트의 공식 Kotlin [메타데이터](https://kotlinlang.org/docs/metadata-jvm.html)로 독립 대조한다. 이번 바이너리 대조는 보관 파일만 검사했다. 컴파일러, 앱, 호스트는 실행하지 않았다. 지원 판정 전 동일한 호출과 입력을 실측 화면, 판본 모델, 양쪽 GPUI 출력, 독립 Android 대조 및 반복 가능한 회귀 사례와 연결한다.
