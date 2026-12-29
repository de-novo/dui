[English](../en/android-compose.md) | [简体中文](../zh-CN/android-compose.md) | 한국어

# Compose UI · 첫 스위치부터 화면 재현까지

[진입점](android-ui.md) · [빌드 결과와 호스트](android-host.md) · [SDK 대조](android-compose-sdk.md) · [소스 행](../evidence/android/trials/sources.tsv) · [멤버 분류](../evidence/android/compose/probes.tsv) · [컨트롤 분류](../evidence/android/compose/binding-probes.tsv) · [오버로드](android-compose-overloads.md) · [값의 출처](android-compose-values.md) · [Compose 프레임 근거](android-compose-observations.md)

`AC02`로 시작한다. 하나의 변화를 끝까지 확인한 뒤 확장한다. [`e6388ddaaca178b3c4a2e1e1cb8857c5649a98b4`](https://github.com/de-novo/dui/commit/e6388ddaaca178b3c4a2e1e1cb8857c5649a98b4) 기준 **미검증** 시나리오 명세다. 기본값은 참조한 오버로드, 소유자, 상태, 판본에 한정된다. 실제 결정된 구성을 읽는다. 참조 소스는 입력 조건과 검사 예상값의 근거다. 이번 검토에서는 앱, 컴파일러, 호스트를 실행하지 않았다.

## 진입점과 산출물 고정

[`dui.tsv`](../evidence/android/trials/dui.tsv) · [`manifest.tsv`](../evidence/android/trials/manifest.tsv) · [`bom.tsv`](../evidence/android/trials/bom.tsv) · [`modules.tsv`](../evidence/android/trials/modules.tsv) · [`changes.tsv`](../evidence/android/trials/changes.tsv)

[Gradle 선언](https://github.com/de-novo/dui/blob/e6388ddaaca178b3c4a2e1e1cb8857c5649a98b4/fixtures/android-compose/build.gradle.kts#L12-L35)은 AGP 9.5.2, Compose 컴파일러 플러그인 2.4.21, 컴파일 SDK 37.1, 대상 35, 최소 26, `activity-compose` 1.13.0, [BOM](https://developer.android.com/develop/ui/compose/bom) `2026.11.01`을 쓴다. BOM 항목 251개 중 SDK 인벤토리에서 조사한 Android 모듈 15개를 대조하면 14개는 1.13.0, Material 3는 1.5.0이다. 변형에서 실제 선택한 산출물과 다른 제약이 덮어쓴 값을 확인한다. BOM만으로 라이브러리가 추가되지는 않는다.

15개 모듈을 각각 1.13.1과 1.5.0 기준 집합과 비교했다. 바이너리 클래스, 멤버 종류, 이름, 서명 기준으로 공개 JVM 서명 39,135개가 모두 같다. `androidx/compose` 아래 Kotlin 경로 1,668개 중 1,665개의 바이트가 같다. `AnimateAsState.kt`, `LazyGridCacheWindowStrategy.kt`, `LazyLayoutCacheWindow.kt`는 다르다. 중단된 애니메이션과 높이가 다른 재활용 행을 대조 대상에 둔다. 추가한 Activity와 런타임 보관 파일 3개는 별도 입력이다. 소스 참조 105건은 서로 다른 파일 100개를 가리키며 각 판본을 명시한다.

## 최초 재생

[`switch.tsv`](../evidence/android/trials/switch.tsv)

[`/settings`](https://github.com/de-novo/dui/blob/e6388ddaaca178b3c4a2e1e1cb8857c5649a98b4/fixtures/android-compose/dui.json#L1-L8)의 `sh.dui.fixture/.SettingsActivity`, 빌드 ID, 설치 패키지 판본, 데이터 시드, 실제 창, 캡처 시점을 보존한다. 계획한 너비 720과 1080, 높이 1920만으로 서로 다른 두 표시 영역을 보장할 수 없다. [ADB 렌더러](https://github.com/de-novo/dui/blob/e6388ddaaca178b3c4a2e1e1cb8857c5649a98b4/crates/dui/src/android.rs#L630-L677)는 `resizeDevice=true`일 때만 기기 크기를 바꾼다. 픽스처는 이를 생략했다. 요청 너비, 실제 창 픽셀, 밀도, 시스템 인셋, 이미지 크기를 대조한다. 기본 지연 200 ms만으로 정착 프레임을 입증할 수 없다.

| 사례 | 입력과 예상 변화 | 대조 |
| --- | --- | --- |
| `AC01` | [소스 미리보기](android-ui.md)는 `false / true`에서 시작하며 조건부 상태 행이 있다. | 미리보기 슬롯을 추적한다. 설치한 앱의 초깃값과 텍스트는 다를 수 있다. |
| `AC02` | [앱](https://github.com/de-novo/dui/blob/e6388ddaaca178b3c4a2e1e1cb8857c5649a98b4/fixtures/android-compose/src/main/java/sh/dui/fixture/SettingsActivity.kt#L26-L55)은 안전 영역에 행을 놓는다. 각 행은 너비를 채우고 `16.dp` 여백과 `SpaceBetween`, 세로 가운데 정렬을 적용한다. 독립된 `remember` 슬롯이 두 개 있다. Notifications, Reminders, Notifications, Reminders 순으로 작동한다. 예상은 `00 → 10 → 11 → 01 → 00`이고 1은 켜짐이다. | 레이블, 체크 상태, 손잡이와 트랙, 경계, 이벤트 대상, 다음 동작을 남긴다. 확장된 스위치 입력 영역 밖의 레이블을 누르고 확정 전 제스처를 취소한다. 두 경우 모두 전환이 없어야 한다. 재배치 후 좌표를 다시 측정한다. |
| `AC03` | `1.14.0-alpha01`의 [Layoutlib 대조군](android-host.md)은 `Static` 67 × 20, `Animated` 68 × 20을 기록했다. | 자른 영역과 글꼴을 보존한다. 실제 판본에서 글자 진행 폭과 기준선을 대조한다. 창 전체 근거는 분리한다. |

## 컴포지션, 레이아웃과 텍스트

각 사례는 [SDK 분류](../evidence/android/compose/probes.tsv)를 구체화한다. [소스 색인](../evidence/android/trials/sources.tsv)은 입력별 판본, 경로, 양 끝을 포함한 행 범위, 공식 안내, SHA-256을 제공한다. `id`를 [SDK 색인](../evidence/android/compose/sources.tsv)과 연결한다. `-`이면 [추가 보관 파일](../evidence/android/trials/modules.tsv)을 쓴다. 경계는 명시한 오버로드에만 적용한다. 잘못된 입력 검사는 앱에서 도달 가능한 상태와 분리한다.

| 사례 | 초기 조건과 경계 | 동작과 관측 |
| --- | --- | --- |
| `AC04` | `mutableStateOf`의 기본은 구조적 동등성이다. `remember`는 컴포지션 슬롯과 키에 의존한다. `rememberSaveable`은 레지스트리와 호환되는 저장기로 값을 복원할 수 있다. 컴포지션 중 입력이 바뀌면 초기화된다. 복원 시 이전 입력을 검증하지 않는다. | 같은 값 쓰기, 변경, 재구성, 키 변경, 노드 제거, 소유자 재생성을 구분한다. 효과 취소와 재시작을 검사한다. 다시 그리기, `retain`의 구성 변경 유지, 시스템 복원, 새 실행을 나눈다. `AC02`는 동일한 슬롯의 재구성에서 `10`, 새 컴포지션에서 `00`을 예상한다. |
| `AC05` | `padding`은 생략한 변에 `0.dp`를 쓰고 음수 치수를 거부한다. 시작과 끝은 배치 방향에 따라 결정한다. 순서가 있는 체인, 들어온 제약, 단계마다의 콘텐츠 영역을 남긴다. | `clickable`과 `padding(16.dp)`의 순서를 바꾼다. 안쪽 텍스트와 최소 입력 영역 확장 밖의 여백 가장자리를 누른다. 바깥 클릭 처리기는 여백을 포함한다. 배치, 루트와 창 좌표, 잘림, 실제 수신자를 대조한다. |
| `AC06` | `Constraints`는 축마다 기본 `0..Infinity`다. 유한한 너비에서 `fillMaxWidth`는 `0..1`의 비율을 쓰며 기본은 `1`이다. `weight`는 양수여야 하고 `fill=true`다. `Box`는 `TopStart`와 `propagateMinConstraints=false`에서 시작한다. | 고정 자식 이후 남은 너비를 `1:2`로 나눈다. `fill=false`와 무한 스크롤 제약도 시험한다. 무한한 잔여 공간을 배분하지 않는다. `requiredSize`가 넘쳐 부모에 보고한 슬롯 가운데에 배치되는지, 내재 너비와 첫·마지막 기준선을 대조한다. |
| `AC07` | `LazyColumn`은 인덱스와 오프셋 `0`, 여백 `0.dp`, `reverseLayout=false`로 시작한다. 키가 없으면 위치로 항목을 식별한다. `rememberPagerState`는 페이지 `0`, `-0.5..0.5` 범위의 오프셋 `0`으로 시작한다. | 첫 표시 행에 키를 지정하고 앞에 삽입한 뒤 순서를 바꾸고 다시 스크롤한다. 기준점, 고정 머리글, 병합 칸, 그리드 줄별 최고 높이, 유지된 행 상태를 대조한다. 일부만 드래그할 때 현재·목표·정착 페이지를 따로 기록한다. 구성되지 않은 항목은 후보로 남긴다. |
| `AC08` | `Text`의 기본은 `softWrap=true`, `Clip`, `minLines=1`, `maxLines=Int.MAX_VALUE`이며 자동 크기 조절이 없다. `1 ≤ minLines ≤ maxLines`를 요구한다. 색은 명시값, 스타일, 로컬 콘텐츠 색 순으로 결정한다. | 줄바꿈 경계에서 한국어, 인라인 콘텐츠, 말줄임을 대조한다. `StepBased`는 `12.sp..112.sp`와 `0.25.sp`를 쓴다. `0.0001.sp` 미만 간격은 거부한다. 같은 단위에서 최솟값이 최댓값을 넘으면 최댓값으로 낮춘다. 선택 크기, 글리프 위치와 표시 행을 기록한다. |
| `AC09` | `rememberTextFieldState`는 빈 텍스트로 시작하며 커서는 끝에 있다. 상태 기반 `BasicTextField`는 기본적으로 활성화되고 쓰기가 가능하다. 여러 줄을 `1`에서 `Int.MAX_VALUE`까지 허용하며 변환이 없다. | `X` 끝에 `ABC`를 붙여 넣고 길이를 `3`으로 제한한다. `maxLengthTrim` → `XAB`, `maxLengthReject` → `X`를 대조한다. 둘 다 음수 제한은 거부한다. 한글 조합, 선택, 저장 텍스트와 마스킹한 출력을 분리한다. 읽기 전용, 비활성, 한 줄, 외부 값 교체로 반복한다. |

## 입력, 컨트롤과 창

| 사례 | 초기 조건과 경계 | 동작과 관측 |
| --- | --- | --- |
| `AC10` | `semantics`의 기본은 `mergeDescendants=false`다. 상호작용하는 부모가 자식을 병합할 수 있다. `clearAndSetSemantics`는 병합 결과에서 자식이 제공하는 내용을 대체한다. | 두 트리를 접근성 서비스와 표시 레이블에 대조한다. 역할, 설명, 체크·비활성 상태, 동작을 기록한다. 테스트 태그는 위치 식별자다. Tab으로 이동하고 부모에서 키를 먼저 받아 소비한 뒤 포커스를 풀고 다시 시도한다. 접근성 포커스와 입력 포커스를 구분한다. |
| `AC11` | `clickable`은 기본 활성이다. 역할과 클릭 레이블 기본은 `null`이다. 제스처 감지기만으로는 상위 컨트롤의 의미, 키 처리, 피드백이 모두 제공되지 않는다. | 누름, 스크롤 이동, 취소, 놓기, 길게 누름, 두 번 누름을 처리기 유무에 따라 확인한다. 표시 효과, 소비, 콜백 순서를 기록한다. 남은 물결 효과와 부모·자식 중복 작동을 검사한다. |
| `AC12` | Material 3 `Switch`는 `checked`와 널을 허용하는 `onCheckedChange`를 받는다. 기본은 `enabled=true`이며 손잡이 내용이 없다. 콜백이 있으면 토글과 최소 크기 수정자를 적용한다. 로컬 최솟값은 기본 `48.dp`다. | 비활성, 콜백 없음, 부모 처리, 제안을 무시하는 콜백을 대조한다. 그리기·배치·입력 경계를 별도로 측정한다. 라디오 그룹, 삼상 체크박스, 누른 버튼으로 반복한다. 앱이 상호 배타성을 적용하면 라디오 항목 하나만 선택됐는지 확인한다. |
| `AC13` | `Slider`는 기본 `0..1`, 연속 `steps=0`이다. 음수 단계는 실패한다. 양수이면 양 끝을 포함해 `steps + 2`곳에 멈춘다. 확정형 선형 진행률은 유한값을 `0..1`로 제한한다. | `steps=3`에서 4등분, 양 끝, 드래그 반전, 완료, 키보드 증분을 확인한다. 범위 손잡이를 모은다. 표시값, 트랙, 접근 가능한 범위를 대조한다. 불확정형에는 측정한 비율이 없다. |
| `AC14` | `Scaffold`는 콘텐츠에 여백을 전달한다. `NavigationBarItem`은 선택 상태를 받으며 기본은 `alwaysShowLabel=true`다. `rememberSearchBarState`는 접힌 상태로 시작한다. | 앱 바를 스크롤하고 목적지를 바꾼 뒤 돌아온다. 여백 적용 전후 바 아래 콘텐츠를 대조한다. 레이블 표시 변경, 검색 확장, 입력, 뒤로 가기를 수행한다. 경로, 질의, 목록 기준점, 포커스, 표시 결과를 각각 확인한다. |
| `AC15` | Android `PopupProperties`의 기본은 포커스 가능 여부와 플랫폼 너비가 거짓, 잘림과 바깥·뒤로 닫기가 참이다. 뒤로 처리는 포커스 가능 여부에 달려 있다. `DialogProperties`는 기본으로 플랫폼 너비를 쓴다. 툴팁은 처음 숨겨져 있고 지속되지 않는다. | 가장자리 메뉴를 열어 선택 또는 체크하고 뒤로, 바깥 누름, 닫기 무시를 시도한다. 기준점, 잘림, 창 순서, 포커스 복귀를 확인한다. `showSnackbar`에서 동작 없음 → `Short`와 동작 레이블 있음 → `Indefinite`를 대조한다. 동작, 닫기, 대기 순서를 기록한다. |
| `AC16` | `ModalBottomSheet`의 시작 상태는 `Hidden`이며 제스처가 활성이다. 기본 집합에는 `PartiallyExpanded`와 `Expanded`도 있다. 측정 높이에서 실제 가능한 기준점을 확인한다. `ModalNavigationDrawer`의 기본은 닫힘과 제스처 활성이다. | 표시, 드래그, 반전 후 `confirmValueChange`로 숨김을 거절하고 다시 허용한다. 목표, 오프셋, 가림막, 정착 상태, 닫기 콜백, 제거를 관측한다. 양 방향의 시작 가장자리에서 서랍을 열고 제스처를 꺼서 반복한다. |
| `AC17` | `DatePicker`는 선택 없이 시작하며 기본 연도는 `1900..2100`이다. 선택은 UTC 날짜로 정규화한다. `rememberTimePickerState`의 시·분 기본은 `0`이며 현지 시각 형식을 쓴다. 초깃값이 각각 `0..23`, `0..59` 밖이면 실패한다. | 양 끝과 1년 밖을 설정한다. 단일 날짜 상태는 범위 밖 선택을 지운다. `setSelection`에서 같은 날, 시작만, 유효한 종료가 유효한 시작보다 이른 경우를 대조한다. 마지막은 양쪽을 지운다. 표시 월, 선택 불가 날짜, 시각 다이얼과 텍스트 입력을 각각 확인한다. |

## 환경, 그리기와 움직임

| 사례 | 초기 조건과 경계 | 동작과 관측 |
| --- | --- | --- |
| `AC18` | Material 3 `MaterialTheme`는 현재 값을 상속한다. 제공자가 없으면 `Values`는 `lightColorScheme()`을 쓴다. 설치된 구성, 방향, 밀도, 로케일, 글자 배율, 야간 모드와 동적 팔레트로 리소스를 결정한다. | `AC02`를 밝음과 어두움, 글자 배율 100%와 200%, 이후 RTL로 시험한다. 한 번에 입력 하나만 바꾼다. 실제 색 구성, 스위치 상태, 안전 영역, 복수형과 치수 조회, 대체 글꼴, 줄바꿈을 확인한다. 팔레트가 반드시 바뀌거나 글자 영역이 정확히 두 배가 된다고 가정하지 않는다. |
| `AC19` | `Image`의 기본은 `Center`, `Fit`이며 색 필터가 없다. `Modifier.alpha(1f)`는 체인을 그대로 둔다. 이 판본에서 다른 알파값은 잘림을 적용한 그래픽 레이어를 쓴다. | 직사각형 비트맵, 벡터, 누락 리소스를 쓴다. 자르기, 고유 크기, 착색을 대조한다. 겹친 도형을 경계 밖으로 그려 `1`, `0.5`, `0`을 확인한다. 그리기 순서, `drawContent` 호출, 잘림, 접근성, 입력 결과를 불투명도와 별도로 추적한다. |
| `AC20` | 최상위 `AnimatedVisibility`는 진입 시 페이드와 확장, 퇴장 시 축소와 페이드를 결합한다. `AnimatedContent`의 기본 키는 목표 상태이고 정렬은 `TopStart`다. 행·열 안에서는 사용한 오버로드를 확인한다. | [테스트 시계](https://developer.android.com/develop/ui/compose/animation/testing)로 시작, 중간, 중단 후 반전, 완료를 기록한다. 크기, 위치, 알파와 동시에 보이는 진입·퇴장 콘텐츠를 대조한다. 제거, 움직임 축소와 실제 호스트 프레임은 별도로 확인한다. |
| `AC21` | 앱은 `safeDrawingPadding`을 쓴다. Compose 인셋 여백은 이미 소비된 값을 고려한다. 이 소스 판본에서 Android 연결 속성 `AbstractComposeView.consumeWindowInsets`의 대체값은 `false`다. | 마지막 필드에서 키보드를 열고 닫는다. 움직이는 동안과 정착 후에 부모 소비량, `imePadding`, 시스템 바, 잘린 영역과 콘텐츠 경계를 측정한다. View 부모로 반복해 이중 여백과 포커스 가림을 찾는다. |
| `AC22` | `AndroidView`는 팩토리 생성 후 갱신한다. `onReset=null`이면 재사용하지 않는다. `ComposeView`의 기본 전략은 `DisposeOnDetachedFromWindowOrReleasedFromPool`이다. 외부 표면은 별도 수명을 갖는다. | 편집한 행을 재활용하고 분리, 재연결, 해제한다. 인스턴스, 초기화, 갱신, 포커스와 선택을 기록한다. 표면 생성, 크기 변경, 쌓임 순서, 소멸은 따로 확인한다. 뷰 사각형만으로 표면 픽셀을 채울 수 없다. |
| `AC23` | `rememberScrollState`는 `0`에서 시작하며 측정한 최댓값이 줄면 오프셋을 제한할 수 있다. `PullToRefreshDefaults.PositionalThreshold`는 `80.dp`다. `nonInteractiveScrollbar`는 기본으로 사라지며 `thumbMaxLengthFraction`에 `0..1`을 허용한다. | 부모 선행 스크롤, 자식 소비, 후행 나머지를 추적한다. 맨 위에서 임곗값 직전, 일치, 초과까지 당긴다. 놓을 때 보정 거리가 임곗값을 초과해야 새로고침을 요청하며, 이미 진행 중이면 요청하지 않는다. 앱이 제공하는 `isRefreshing`을 대조한다. 손잡이 이동만으로 드래그 처리기를 입증할 수 없다. |
| `AC24` | 프리뷰 산출물은 분리한다. Material 3 `1.6.0-alpha02`의 손잡이·트랙 콜백, `1.6.0-alpha03`의 스크롤 필드 플링 정책, Compose `1.14.0-alpha03`의 배경, 입자, 텍스처 텍스트 입력을 대조한다. | 각각 [산출물 근거](../evidence/android/compose/version-checks.tsv)와 화면 필요성을 확인한다. 트랙 누름과 손잡이 드래그를 구분한다. 효과는 텍스처, 잘림, 배경과 시간을 고정한다. 바이너리 부재, 미해결 입력, 사용 불가한 기기 효과를 명시한다. |

## 판정 순서

1. 선언 분기, 선택 빌드, 설치 진입점을 재구성하고 [호스트](android-host.md)가 실제로 관측 가능한 내용을 기록한다. 소스 예측과 별도 선택한 기기 근거를 분리한다. 접근성 노드 누락, 시간 초과, 미완 애니메이션은 열린 검사로 둔다.

2. [컨트롤 연결](android-controls.md)과 [속성 경로](android-inputs.md)를 관측한 인스턴스에 연결한다. 상태 소유자, 단위, 수정자 순서, 상속값, 기준선과 동작 대상을 보존한다. 표현할 수 없는 최종 스타일은 `unmodeledStyle`에 기록한다. 누락된 비스타일 사실은 분리한다.

3. 직렬화한 사실, 공통 레이아웃, 데스크톱과 Wasm GPUI 결과를 대조하고 최초 차이 지점을 독립 좌표·의미·이미지 근거로 확인한다. 새 시작과 레이블 저장 변경 후에 다시 검사한다. 그릴 수 없으면 `unrenderable (reason)`, 검사하지 않았으면 `unverified`로 남긴다. 분류나 표본 통과로 전체 멤버를 인증할 수 없다.
