[English](../en/android-libraries.md) | [简体中文](../zh-CN/android-libraries.md) | 한국어

# Android Views · Material과 AndroidX 컨트롤

[진입점](android-ui.md) · [프레임워크 XML](android-sdk.md) · [플랫폼 시나리오](android-views.md) · [바인딩](android-controls.md) · [빌드와 캡처](android-host.md) · [사례 근거](../evidence/android/libraries/sources.tsv) · [Material 호스트 인벤토리](android-view-host.md) · [라이브러리 호출](android-library-ui-calls.md) · [스타일과 색상](android-library-resources.md) · [그림과 전환](android-library-artwork.md)

구체 클래스, XML 네임스페이스, 스타일 소유자와 상태를 함께 보존한다. 스위치는 부모 클래스와 모델 종류가 같아도 시각 입력이 다르다. 프레임워크 위젯 `AV01`에서 시작한 뒤 라이브러리 테마마다 `AL02`를 대조한다. 아래 앱 결과는 모두 **미검증**이다.

## 대조 범위

[`dui.tsv`](../evidence/android/libraries/dui.tsv) · [`modules.tsv`](../evidence/android/libraries/modules.tsv) · [`scope.tsv`](../evidence/android/libraries/scope.tsv)

2026-12-29 · [`d36f7504becfc083c7f9d056ebc2516970fb5dfa`](https://github.com/de-novo/dui/commit/d36f7504becfc083c7f9d056ebc2516970fb5dfa). Android 37.2 리비전 2와 [호스트 목록](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/material.txt)을 읽었다. 화면 표본은 46개 항목 중 17개다. `BottomSheetDialog`에서 `ComponentDialog`를 거쳐 프레임워크 다이얼로그까지 추적하기 위해 Activity도 포함했다. AAR 해시 17개가 모두 일치했다. 모듈마다 고정판을 수집 시점 Google Maven 메타데이터의 숫자 세 구간으로 된 최고 정식판과 대조했다. 14개가 다르며 Material 1.14.0, CardView 1.0.0, CustomView 1.2.0은 같다.

서로 다른 [AAR](https://developer.android.com/studio/projects/android-library)과 소스 보관 파일 31쌍으로 `pin`과 `compare` 집합을 조사했다. 공통 파일은 `same`이다. 이 집합으로 Gradle 의존성 그래프가 결정되지는 않는다. 실제 앱 변형, 병합 매니페스트, 리소스 표, 런타임 클래스와 클래스 로더를 확인한다. 해시는 Google Maven에서 받은 바이트를 식별한다. [호스트 다운로더](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/libraries.mjs#L17-L31)는 자체 규칙으로 저장소를 고른다. 호스트 다운로드, 빌드, 재생은 시험하지 않았다.

## 클래스와 중복 바인딩

[`bindings.tsv`](../evidence/android/libraries/bindings.tsv) · [`views.tsv`](../evidence/android/libraries/views.tsv) · [`open-bases.tsv`](../evidence/android/libraries/open-bases.tsv)

선언된 계열 접두사만 확장한다. 바인딩 120개는 바이너리 클래스 90개로 연결된다. `TextView`와 `android.widget.TextView`가 하나를 공유한다. `android`의 Material 항목 38개와 `android-material2`의 30개는 클래스 29개를 공유해 서로 다른 Material 소유자는 39개다. 두 외형 레코드를 보존한다. `MaterialCardView`와 `MaterialDivider`는 조회 결과 `material3` 레시피를 쓴다. 이것으로 Compose 실행을 입증할 수 없다.

| 집합 | 대조 결과 | 검사 항목 |
| --- | --- | --- |
| 90 | `View` 파생은 69개로 프레임워크 38개, 라이브러리 31개다. 나머지 21개에는 환경설정 항목, 프래그먼트, 그리기 객체, 다이얼로그, 빌더, 레이아웃 관리자가 있다. | 결과 픽셀의 실제 소유자를 쓴다. `BadgeDrawable`에는 호스트가 필요하다. `TabItem`은 View 선언으로 보이는 탭은 부모가 만든다. 지원 중단과 추상 플래그를 보존한다. |
| `pin` | 라이브러리 공개 클래스 파일 역조사에서 View 하위형 150개와 레이아웃 매개변수형 18개를 찾았다. 뷰는 직접 31개, 조상만 30개, 계층 내 바인딩 없음 83개, 추상 6개다. | 조상이 일치해도 `SwitchCompat`과 `MaterialTextView`의 추가 입력을 확인한다. 레이아웃 매개변수는 자식과 이를 해석하는 부모를 함께 기록한다. JVM 공개 플래그에 내부 도우미가 포함될 수 있다. |
| `compare` | 이름 168개가 유지된다. 추가된 `androidx.activity.EdgeToEdge$enableEdgeToEdge$1$2`는 컴파일러가 만든 View 후보다. 고정판 10건과 비교판 18건은 상속 추적이 입력 밖에서 끝난다. | 바인딩된 클래스는 모두 부모를 추적했다. 미확인 부모는 실제 배치, 그리기, 움직임, 동작에 필요할 때만 살핀다. 이름 일치로 동작 동일성을 단정하지 않는다. |

## 리소스 소유자와 기본값

[`attributes.tsv`](../evidence/android/libraries/attributes.tsv) · [`groups.tsv`](../evidence/android/libraries/groups.tsv) · [`slots.tsv`](../evidence/android/libraries/slots.tsv) · [`options.tsv`](../evidence/android/libraries/options.tsv) · [`public-only.tsv`](../evidence/android/libraries/public-only.tsv) · [`widgets.tsv`](../evidence/android/libraries/widgets.tsv)

AAR마다 `R.txt`, 존재하는 경우 `public.txt`, `res/values/values.xml`을 대조한다. 스타일 속성 배열은 모듈, 판본, 그룹, 네임스페이스, 이름으로 연결한다. 소스 행과 0부터 시작하는 배열 인덱스를 보존한다. `android:`는 프레임워크 속성을 가리킨다. `app:` 같은 라이브러리 접두사의 URI를 실제 병합 리소스와 대조하고 빌드된 앱 리소스 표에서 확인한다.

| 인벤토리 | 호스트 고정판 | 비교판 | 해석 |
| --- | --- | --- | --- |
| `R.attr` | 1,566 | 1,474 | 모듈과 이름별로 한 번 센다. 고정판은 해당 모듈 기본 XML 선언 1,472개와 로컬 선언 없는 항목 94개다. 비교판의 로컬 항목은 1,474개다. |
| 이름 | 1,451 | 1,453 | 모듈 간 중복을 제거했다. 이름 19개가 여러 모듈에 있다. 고정판에서 245개는 Android 공개 필드와 이름이 같고 이 중 161개는 동명의 [입력 경로](android-inputs.md)가 있다. 이름만으로 경로를 옮기지 않는다. |
| 그룹 | 205 | 171 | 로컬 XML 그룹은 각각 169개와 171개다. `SearchView`는 Material과 AppCompat, `Carousel`은 Material과 ConstraintLayout에서 쓰므로 선언 라이브러리를 확인한다. |
| 배열 항목 | 2,325 | 2,087 | 로컬 항목 2,082개가 유지된다. 고정판 AAR 7개에 로컬 XML 대응 없는 추가 항목 243개가 있다. 비교판은 Core에 로컬 항목 5개가 추가된다. 중복 항목 감소만으로 UI 삭제를 판단하지 않는다. |

로컬 항목 2,082개 중 1,673개는 라이브러리 이름을 참조한다. 프레임워크 항목 409개는 Android 37.2 ID와 일치하는 이름 165개를 쓴다. 이름 124개는 경로가 등록돼 있다. 경로가 조건이나 사유로 끝날 수도 있다. `checked`와 `text`는 인자와 콘텐츠까지 살펴야 한다. 선택지 표는 열거형 472개와 플래그 129개를 보존한다. 반복 선언은 그룹을 유지하고 허용한 플래그만 조합한다.

Material에는 속성 심벌 864개, 그룹 78개, 항목 770개가 있다. 공개 속성 이름 761개 중 760개가 심벌에 있다. 남은 `scaleLabelWithFontSize`는 `public.txt` 1256행에만 있고 이 AAR의 `R.txt`와 XML, 대응하는 Java·Kotlin 소스에 없다. 동작은 미해결로 둔다. 공개 파일 비어 있음, 파일 부재, 목록 누락을 나누며 공개 여부와 기본값을 추정하지 않는다.

Material 기본 리소스에서 `Widget.*` 스타일 427개는 `Material3` 224개, `MaterialComponents` 127개, `Material3Expressive` 59개, `Design` 11개, `Material` 6개다. 이름 23개에 대한 추가 선언 24개는 가로, 야간, 최소 너비, API 한정자에 있다. 점으로 유추하는 부모, 명시적으로 비운 부모, 이름을 지정한 부모를 구분한다. [구성 선택](https://developer.android.com/guide/topics/resources/providing-resources), [스타일 우선순위](https://developer.android.com/develop/ui/views/theming/themes), 테마 오버레이, 상태 목록, 후속 설정을 검사한다. 표는 직접 항목 이름을 담고 결정값은 선택한 빌드에서 확인한다.

## 첫 라이브러리 대조

`AL01` · 실제 테마 문맥에서 짧은 `Button` 태그를 전개한다. AppCompat 팩토리가 Material 인플레이터로 전달할 수 있고 이 인플레이터는 `TextView`, `CheckBox`, `RadioButton`, `AutoCompleteTextView`도 구체화한다. 전체 이름을 쓴 프레임워크 태그 및 라이브러리 태그와 대조한다. 생성된 클래스, 스타일 리소스, 오버레이 순서, 로컬 테마 재정의, 명시한 착색, 최종 설정을 남긴다. 야간, RTL, 큰 글자로 반복한다.

`AL02` · [현재](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/material-src/dui/host/MaterialInputs.java#L129-L145)와 [이전](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/material-src/dui/host/OlderCases.java#L38-L48) 호스트 입력을 같은 초기 미체크·활성 상태에서 대조한다. 한 번 작동하고 체크 상태에서 비활성화한 뒤 다시 작동을 시도하고 활성화한다. 단계마다 레이블, 콜백 횟수, 체크 상태, 포커스, 트랙, 손잡이, 장식, 물결 효과, 입력 영역을 보존한다. 착색 상속, 명시, 제거를 따로 재검사한다.

두 라이브러리 스위치는 모두 `SwitchCompat`을 상속한다. `MaterialSwitch` 그룹에는 손잡이 아이콘과 트랙 장식 입력 7개가 추가된다. `Widget.Material3.CompoundButton.MaterialSwitch`가 착색 목록을 제공한다. `SwitchMaterial`은 `useMaterialThemeColors`의 대체값으로 거짓을 읽고 `Widget.MaterialComponents.CompoundButton.Switch`는 이를 참으로 설정한다. 연결 시 누락된 손잡이와 트랙 착색을 각각 채운다. 두 그룹으로 `android.widget.Switch`를 식별할 수 없다.

## 편집과 컨트롤 상태

[판본별 소스 참조 66건](../evidence/android/libraries/sources.tsv)은 경로 65개와 Material 바인딩 소유자 39개를 모두 포함한다. 명시된 소스 JAR에서 양 끝을 포함한 행 범위를 읽는다. 참조 열은 관련 공개 API 또는 안내로 연결된다. XML 우선순위가 생성자 대체값을 바꿀 수 있다. 사례마다 초기 소유자, 입력 수신자, 제안 상태, 수락 상태, 표시 결과를 남긴다.

| 사례 | 조건과 경계 | 대조 항목 |
| --- | --- | --- |
| `AL03` · `TextInputLayout` | 배경 모드는 `0` 없음, `1` 채움, `2` 윤곽이다. 카운터 최댓값이 `0` 이하면 제한을 해제한다. 카운터만으로 텍스트를 자르지 않는다. 비어 있지 않은 오류는 오류 표시를 켤 수 있다. | 입력 필터 없이 카운터 3에 문자 4개를 입력한다. 자식 값, 떠 있는 힌트, 초과, 도움말 → 오류 → 도움말, 끝 아이콘, 접근성 오류와 IME 힌트를 확인한다. 도움말만 지운 뒤 높이를 다시 잰다. |
| `AL04` · `MaterialButton` | 대체값은 `checkable=false`와 `toggleCheckedStateOnClick=true`다. 활성 버튼이 체크 가능하면 클릭으로 전환할 수 있다. 그룹 기본은 복수 선택과 빈 집합을 허용한다. | 단일·필수 선택을 켜고 A 다음 B를 선택한 후 B를 눌러 해제를 시도한다. 체크 ID와 그룹 형태를 기록한다. 직접 설정, 비활성 누름과 분할 버튼의 주·보조 동작을 대조한다. 잘못된 자식 검사는 분리한다. |
| `AL05` · `MaterialCheckBox` | `0` 미체크, `1` 체크, `2` 불확정이다. `isChecked()`는 `1`만 인식한다. 오류 플래그는 별도다. 칩 그룹의 기본은 선택이 필수가 아닌 복수 선택이다. | `2`로 설정하고 전환해 `1`을 예상한다. 상태 리스너, 불리언 리스너와 음성 상태를 분리해 추적한다. 라디오 착색 갱신과 선택을 구분하고 칩 본체 작동과 닫기 동작·포커스 대상을 구분한다. |
| `AL06` · `Slider` | 기본은 `valueFrom=0`, `valueTo=1`, 연속 `stepSize=0`이다. 시작보다 끝이 커야 하고 값은 범위 안이어야 한다. 양수 단계는 거리다. 범위와 값이 눈금에 맞아야 한다. | `0..100`에서 간격 `20`을 `AC13`과 대조한다. 위치는 6개를 예상한다. 단계 `30`, 눈금 밖 값, 음수 설정을 시도한다. 나중 검증과 즉시 실패를 구분한다. `RangeSlider`는 최소 거리를 픽셀과 값 단위로 나눈다. |
| `AL07` · `BaseProgressIndicator` | 불확정 표시 중 `setProgress`는 조기에 반환한다. 진행 그리기 객체가 있으면 `setProgressCompat`가 요청값을 보관하고 모드를 바꿀 수 있다. | 표시, 숨김, 분리 상태의 호출, 중단된 전환과 최종 비율을 대조한다. 고리 지름과 트랙 두께를 확인한다. 목표 없는 로딩 애니메이션에는 가져올 확정 비율이 없다. |

## 탐색, 컨테이너와 오버레이

| 사례 | 조건과 경계 | 대조 항목 |
| --- | --- | --- |
| `AL08` · `BottomNavigationView` | Material 1.14.0에서 최대 6개다. 7번째 추가는 메뉴 한도를 넘는다. 레일은 이 총량 제한이 없고 접힌 상태 기준이 따로 7개다. 음수 배지 번호는 0이 된다. | 선택, 거부, 리스너가 있는 재선택, 배지 숨김과 번호 지우기를 수행한다. 목적지, 선택 ID, 표시기, 텍스트, 배지 기준점과 접근성 설명을 대조한다. 기술 한도와 실제로 들어가는 개수를 나눈다. |
| `AL09` · `TabLayout` | 탭 모드 대체값은 `MODE_FIXED`다. `TabLayoutMediator`는 연결 전에 페이저 어댑터가 필요하다. 중복 연결은 실패한다. `ViewPager2`의 어댑터가 비어 있지 않으면 요청 페이지를 가능한 인덱스로 제한한다. | 쓸어 넘기고 선택한 탭을 누른 뒤 데이터 수를 바꾼다. 레이블, 표시기, 선택 페이지와 정착 콘텐츠를 대조한다. 어댑터 교체 전에 분리한다. 큰 글자와 스크롤 탭으로 반복한다. |
| `AL10` · `RecyclerView` | 다시 연결되기 전에 `NO_POSITION=-1`이 가능하다. `PREVENT_WHEN_EMPTY`는 데이터가 생기면 복원을 허용한다. 캐러셀 정렬은 `ALIGNMENT_START`에서 시작한다. | 체크 항목 앞에 삽입하고 목록 카드 동작을 드러낸 뒤 화면 밖으로 스크롤해 홀더를 재사용한다. 항목 키, 어댑터 위치, 선택·스와이프 상태, 포커스, 잘림, 복원 기준점을 대조한다. 연결된 행만 관측하고 화면 밖 후보는 분리한다. |
| `AL11` · `ConstraintLayout` | `MATCH_CONSTRAINT=0`이며 가로·세로 편향의 초깃값은 `0.5`다. 제약이 있는 `0dp` 너비는 기준점, 크기 모드와 한도에 따라 달라진다. `MotionLayout`의 진행 범위는 `0..1`이다. 범위 경고만으로 위치가 제한됐다고 볼 수 없다. | 양쪽 기준점과 한쪽 누락, RTL과 LTR, 큰 글자와 숨겨진 형제 조건을 대조한다. 결정된 변, 기준선, 체인, 비율과 부모 크기를 남긴다. 연결 후 움직임의 양 끝, 중간과 역방향을 기록한다. |
| `AL12` · `BottomSheetBehavior` | 접힘에서 시작하고 콘텐츠에 맞추며 기본으로 숨길 수 없다. 반쯤 펼침 비율은 기본 `0.5`이며 `0`보다 크고 `1`보다 작아야 한다. 자동 노출 높이 표시는 별도다. 그 외 음수 높이는 `0`이 된다. | CoordinatorLayout의 소비와 정착을 추적한다. 외부에서 드래그 중·정착 중 상태를 설정하면 거부된다. 숨김 요청은 무시될 수 있다. 다이얼로그의 취소 가능 여부가 숨김 가능 여부를 바꿀 수 있다. 별도 서랍은 시작·끝 잠금, 방향 변경, 선택, 뒤로를 대조한다. |
| `AL13` · `Snackbar` | 지속 시간 토큰은 `-2` 무기한, `-1` 짧음, `0` 길음이다. 접근성과 동작이 제한 시간을 바꿀 수 있다. 날짜 선택과 표시 월은 다르다. 시각 빌더 입력은 시 `0..23`, 분 `0..59`다. | 동작, 스와이프, 시간 초과를 명시적 닫기와 대조한다. 다이얼로그는 생성된 창, 확인 동작, 취소, 포커스 복귀를 확인한다. 텍스트와 달력 모드에서 날짜를 입력한다. 확인 전후 선택 시각을 검사한다. 잘못된 값은 유효한 앱 경로 밖에 둔다. |

## 표면, 환경과 판본 변화

| 사례 | 조건과 경계 | 대조 항목 |
| --- | --- | --- |
| `AL14` · `MaterialToolbar` | 제목 가운데 정렬이 바뀌면 재배치를 요청한다. 고정 막대에는 위·아래 인셋 여백을 명시할 수 있다. 떠 있는 막대는 배경 착색을 재정의할 수 있다. | 앱 바를 펼치고 접고 끝 동작을 추가한 뒤 긴 제목을 가운데 정렬한다. 플로팅 동작 버튼의 정렬 변경, 숨김, 복원, 축소, 확장을 수행한다. 텍스트 경계, 버튼 홈, 메뉴 이동, 시스템 바와 입력 영역을 대조한다. |
| `AL15` · `MaterialCardView` | CardView 대체값은 `cardUseCompatPadding=false`와 `cardPreventCornerOverlap=true`다. 카드 전환은 체크 가능 여부와 활성 상태를 모두 확인한다. | 모서리 반지름, 높이, 콘텐츠 여백을 하나씩 바꾼다. 그림자 범위, 콘텐츠 경계, 체크 아이콘, 테두리와 물결을 대조한다. 양 방향에서 구분선의 시작·끝을 결정하고 두께를 픽셀로 측정한다. |
| `AL16` · `SearchView` | 먼저 전체 이름으로 소유자를 결정한다. Material의 `setupWithSearchBar`가 막대와 오버레이를 연결한다. 열리는 중이거나 열린 상태에서 다시 표시하면 조기에 반환할 수 있다. | 두 번 열기, 입력, 지우기, 닫기 중단, 뒤로를 수행한다. 힌트, 질의 소유자, 전환 단계, 오버레이, IME, 결과 행과 복귀 포커스를 남긴다. AppCompat에서 같은 동작을 하되 소유자 트리를 따로 확인한다. |
| `AL17` · `FontFamily` | Core 1.16.0 → 1.20.0에서 `fontProviderSystemCerts`와 `isScrollToTopEnabled`가 추가된다. `fontProviderSystemFontFamily` 인덱스가 7에서 8로 이동한다. 비교판 `NestedScrollView`는 새 플래그의 대체값으로 참을 읽는다. | 포함된 글꼴 또는 기록한 결과를 쓴다. 제공자 없음, 대체 글꼴, 100%와 200% 배율을 시험한다. 선택한 글꼴 계열, 기준선, 말줄임을 검사한다. 가능한 스크롤 동작을 따로 대조한다. 사용할 수 없는 입력은 미해결로 둔다. |

## 근거와 구현 순서

1. 선택한 빌드에서 `AL01`과 `AL02`를 확인한다. [호스트](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/libraries.mjs#L34-L97)가 리소스 번호를 배정하고 스타일 속성 표를 재구성한다. [Build 연결](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/material-src/android/os/Build.java#L3-L15)을 제공하며 선택기의 [스타일 조회](https://github.com/de-novo/dui/blob/d36f7504becfc083c7f9d056ebc2516970fb5dfa/scripts/platforms/android-host/material-src/com/google/android/material/resources/MaterialAttributes.java#L9-L29)도 조정한다. 모든 호스트 관측에 이 차이를 기록한다. 실제 전개, 터치, 접근성 서비스, IME와 창 동작은 별도 선택한 독립 기기에서 대조한다. 기본 경로에서 기기를 시작하지 않는다.

2. 수락된 값을 [모델 입력](android-inputs.md)과 대조한다. 누락된 상태, 소유자, 콜백 대상, 범위 또는 배치 제약을 명시한다. 대응 개념이 없는 최종 스타일은 `unmodeledStyle`에 둔다. 관측 화면에 필요한 최초 공백부터 해결한다. 변환, 공통 레이아웃과 두 GPUI 진입점의 근거를 분리한다.

3. 전후 이미지, 좌표, 접근성 출력과 이벤트 순서를 보존한다. 같은 전환을 새로 시작해 재생한 뒤 리소스 변경 저장 후 반복한다. 근거 부족은 `unverified`, 그리기 실패는 `unrenderable (reason)`으로 남긴다. 일치 항목, 별칭, 호스트 예제를 지원 판정으로 올리지 않는다.
