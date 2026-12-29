[English](../en/android-library-ui-calls.md) | [简体中文](../zh-CN/android-library-ui-calls.md) | 한국어

# Android Views · 라이브러리 컨트롤과 호출

[라이브러리 입력](android-libraries.md) · [호스트 전제](android-view-host.md) · [프레임워크 호출](android-view-calls.md) · [XML](android-attribute-owners.md) · [스타일과 색상](android-library-resources.md)

**먼저 `LC13`을 본다.** `members.tsv` 4014행에 `setOffscreenPageLimit(int)`가 한 번 나온다. `choices.tsv` 344–345행과 353–354행을 대조한다. `ViewPager2` 두 판본 모두 `-1`(기본 유지 정책) 또는 1 이상의 정수를 받는다. 0은 거부한다. 두 주석의 교집합을 취하면 유효한 입력이 전부 사라진다. 특수값과 범위, 예외, 현재 페이지를 구분한다.

[dui `1284a0496caa86f3ac42f4bd7da8131f8a6e590c`](https://github.com/de-novo/dui/commit/1284a0496caa86f3ac42f4bd7da8131f8a6e590c) · [AAR + sources](../evidence/android/libraries/modules.tsv) · [Android 37.2](../evidence/android/entry/archives.tsv) · [`dui.tsv`](../evidence/android/library-calls/dui.tsv)

[`cases.tsv`](../evidence/android/library-calls/cases.tsv) · [`members.tsv`](../evidence/android/library-calls/members.tsv) · [`choices.tsv`](../evidence/android/library-calls/choices.tsv) · [`symbols.tsv`](../evidence/android/library-calls/symbols.tsv)

## 이 화면에 영향을 주는 호출

각 행은 비교 계획이다. `cases.tsv`에 소스 구간 45곳의 모듈, 버전, 파일, 양 끝을 포함한 행 번호와 파일 해시가 있다. 같은 저장 상태에서 한 입력을 바꿔 거부 여부를 기록한다. 레이아웃이나 지정한 전환 뒤에 다음 동작을 비교한다. 관측 결과는 전부 미검증이다.

| 사례 | 수신 객체 | 입력과 경계, 관측할 내용 |
| --- | --- | --- |
| LC01 | [`SwitchCompat`](https://developer.android.com/reference/androidx/appcompat/widget/SwitchCompat) · [`MaterialSwitch`](https://developer.android.com/reference/com/google/android/material/materialswitch/MaterialSwitch) | 연결 전과 창 토큰을 받은 배치 후에 켠다. 손잡이 즉시 이동과 250 ms 애니메이션 요청을 구분하고 선택 상태와 설명을 다시 읽는다. 라벨 표시, 최소 너비, 트랙 분할, 아이콘과 트랙 장식을 각각 바꾼다. |
| LC02 | [`ChipGroup`](https://developer.android.com/reference/com/google/android/material/chip/ChipGroup) · `MaterialButtonGroup` | 값을 찾지 못하면 한 줄, 단일 선택, 필수 선택이 각각 거짓이다. `setSingleSelection(boolean)`과 `BoolRes` ID를 대조하고 마지막 칩의 선택 해제를 시도한다. 버튼 간격을 px 단위로 바꿔 다음 배치를 비교한다. |
| LC03 | `MaterialAutoCompleteTextView` | 같은 어댑터를 유지한다. 일반 드롭다운과 터치 탐색 또는 라이브러리의 스위치 접근 확인으로 선택된 모달 팝업을 대조한다. 팝업 소유자, 초점, 선택 항목을 기록한다. |
| LC04 | [`Barrier`](https://developer.android.com/reference/androidx/constraintlayout/widget/Barrier) | RTL에서 `START`가 왼쪽에서 오른쪽으로 바뀐다. 기준 뷰를 `GONE`으로 숨긴 뒤 포함 여부와 두 밀도에서 `setDpMargin`과 px를 비교한다. 속성을 읽을 때의 대체값은 `LEFT`, 참, 0이다. 요청 방향과 해석한 방향을 보존한다. |
| LC05 | `ShapeableImageView` | 이미지 내용 여백을 바꾼 다음 뷰의 상대 여백을 바꾼다. 방향을 뒤집어 이미지 영역, 외곽, 마스크와 획을 대조한다. 내용 여백을 절대값으로 설정하면 상대값이 초기화된다. |
| LC06 | [`RecyclerView.Adapter`](https://developer.android.com/reference/androidx/recyclerview/widget/RecyclerView.Adapter) | 관찰자를 등록하기 전에 `setHasStableIds`를 호출한다. 등록한 뒤 다시 호출하면 `IllegalStateException`이 예상된다. 복원 정책만 바꾼 뒤 재정렬해 행 식별자, 선택, 스크롤 기준점을 기록한다. |
| LC07 | `ListItemLayout` | 노출할 뷰 또는 방향을 고른다. 애니메이션 유무에 따라 `STATE_CLOSED`, `STATE_OPEN`, `STATE_SWIPE_PRIMARY_ACTION`을 비교한다. 잘못된 상태, 자식 쌍 누락, 해당 방향의 대상 누락을 따로 시도한다. 거부 여부를 먼저 기록한 뒤 위치 차이를 해석한다. |
| LC08 | `BottomSheetDragHandleView` | 시트 동작 객체가 연결되지 않으면 보조 호출은 거짓을 반환한다. 연결한 후 내용 맞춤과 반쯤 펼침 생략 조건을 바꿔 요청 상태, 정지 위치와 다음 접근성 동작을 확인한다. |
| LC09 | `ExploreByTouchHelper` | 가상 자식에 텍스트나 설명을 주고 부모 또는 화면 기준 경계를 준다. 각 쌍을 빼거나 접근성 초점 설정 또는 해제 동작을 직접 추가한다. 실패 여부와 그려진 자식, 키보드 초점을 구별한다. |
| LC10 | `DrawerLayout` · `ActionBarOverlayLayout` | 1.1.1에서 1.2.0으로 바뀌며 제한된 `setChildInsets`의 첫 인자가 `Object`에서 `WindowInsetsCompat`로 바뀐다. 상단 여백, 상태 표시줄 배경과 내용 경계를 비교한다. AppCompat의 `fitSystemWindows` 재정의와 `onApplyWindowInsets`를 구분한다. |
| LC11 | [`CoordinatorLayout.Behavior`](https://developer.android.com/reference/androidx/coordinatorlayout/widget/CoordinatorLayout.Behavior) | 1.4.0에서 `onRequestChildRectangleOnScreen`에 요청 출처가 추가됐다. 기본 오버로드는 이전 형태로 위임한다. 같은 사각형과 즉시 처리 설정으로 재정의한 메서드를 비교한다. 요청을 처리한 콜백과 자식 이동 여부를 기록한다. |
| LC12 | `TextAppearanceSpanCompat` | AppCompat 1.8.0에 스팬이 추가됐다. 글꼴 누락과 로드 후의 측정 및 그리기를 비교한다. API 29 이상에서 플랫폼 스팬에 서체가 있으면 호환 서체로 교체하지 않는다. 그리기 차이로 판단하기 전에 줄바꿈을 다시 확인한다. |
| LC13 | [`ViewPager2`](https://developer.android.com/reference/androidx/viewpager2/widget/ViewPager2) | 1.0.0과 1.1.0에서 `-1`로 시작해 1을 설정하고 0과 `-2`를 시도한 뒤 `-1`로 되돌린다. 정지한 다음 연결된 화면 밖 자식과 보이는 페이지를 구별한다. 어댑터와 배치 정책을 기록한다. |
| LC14 | [`Snackbar`](https://developer.android.com/reference/com/google/android/material/snackbar/Snackbar) | 무기한 `-2`, 짧게 `-1`, 길게 0, 양수 시간을 나눈다. API 29부터 유한 요청의 권장 시간을 기록한다. 이전 버전에서는 동작과 터치 탐색이 함께 있으면 무기한이 될 수 있다. 닫힘, 초점, 다음 동작을 확인한다. |

## 선언을 찾는 방법

[`families.tsv`](../evidence/android/library-calls/families.tsv) · [`classes.tsv`](../evidence/android/library-calls/classes.tsv) · [`members.tsv`](../evidence/android/library-calls/members.tsv) · [JVM](https://docs.oracle.com/javase/specs/jvms/se21/html/jvms-4.html#jvms-4.7.20) · [AppCompat](https://developer.android.com/jetpack/androidx/releases/appcompat) · [JSpecify](https://jspecify.dev/docs/user-guide/)

두 기존 판본 묶음에서 [라이브러리 모듈](../evidence/android/libraries/modules.tsv) 17개씩을 확인한다. 모듈·버전 조합 31개에서 공개 클래스 플래그가 있고 상위 클래스 경로가 지정한 루트에 닿는 바이너리를 고른다. 직접 선언한 공개·보호 필드와 생성자, 메서드를 보존한다. 상속 호출은 선언한 클래스에서 찾는다. 루트 34개는 선택한 컨트롤과 화면 관련 동작을 포괄한다. 별도 인터페이스 계약과 주변 도우미, 앱 클래스는 프로젝트 근거가 더 필요하다.

| 집계 | `pin` | `compare` | 의미 |
| --- | --- | --- | --- |
| 소유자 | 296 | 299 | 모듈, 버전, 바이너리 조합 450개. 양쪽에 보호된 중첩 타입이 5개씩 있다. 비교판에는 지역 클래스도 2개 있다. |
| `bound` / `via` | 39 / 31 | 39 / 31 | 뷰 이름 31개와 다른 8개가 [바인딩](../evidence/android/libraries/bindings.tsv)과 일치한다. `via`는 조상만 찾는다. 226 / 229개는 둘 다 없다. |
| 멤버 | 7959 | 8013 | 합성 항목을 제외하면 공개 선언 6838 / 6889개와 보호 선언 569 / 570개가 남는다. |
| `setter` / `listener` | 2102 / 243 | 2115 / 247 | 이름은 탐색 단서다. 서명과 호출 지점으로 실제 컨트롤과 영향을 확인한다. |
| [`RestrictTo`](https://developer.android.com/reference/androidx/annotation/RestrictTo) | 1160 | 1159 | 패키지, 클래스, 멤버의 주석으로 사용 범위를 검토한다. 중첩 접근과 소스 가시성은 별도로 확인한다. |
| [`RequiresApi`](https://developer.android.com/reference/androidx/annotation/RequiresApi) | 146 | 143 | 클래스 또는 멤버 표시다. 실제 대상과 실행 조건을 확인한다. 집계는 겹칠 수 있다. |

바이너리 이름, 멤버 이름, 종류와 JVM 서명 전체를 쓴다. 키 8015개 중 7957개가 공통이다. 고정판에만 2개, 비교판에만 56개가 있다. 직접 선언이 없어도 상속될 수 있다. `pinClass`와 `compareClass`는 머리글을 1행으로 센 파일 행 번호다. `-`는 정보가 없거나 적용되지 않는 경우다. `arity`는 서명의 인자 수다. `Integer`는 정수 상수가 있으면 부호 있는 값을 담는다. `Role`은 합성 멤버, 필드, 생성자를 구분한 뒤 이름을 이용한다.

공통 키 중 7150개는 기록한 멤버 정보가 같다. 711개는 최상위 JSpecify 타입 위치와 선언 슬롯을 맞추면 표시가 같다(`mark-site`). 나머지 차이 96개 중 95개는 주석이고 1개는 `ComponentDialog.onBackPressed` 사용 중단이다. 중첩 타입 위치는 보존한다. `0=`처럼 0부터 시작하는 접두사는 매개변수를 뜻한다. AndroidX, JetBrains, JSpecify 표시와 위치를 함께 비교한다. 표시가 없으면 널 허용 여부를 확정할 수 없다. 실제 동작이 같은지는 별도로 검증한다.

## 값의 출처 추적

[`choices.tsv`](../evidence/android/library-calls/choices.tsv) · [`symbols.tsv`](../evidence/android/library-calls/symbols.tsv) · [`IntDef`](https://developer.android.com/reference/androidx/annotation/IntDef) · [`IntRange`](https://developer.android.com/reference/androidx/annotation/IntRange)

`annotations.zip`에서 클래스 행, XML 파일, 1부터 센 항목 번호와 슬롯을 따라간다. 주석 354개 중 344개는 서명으로 연결되고 10개는 제네릭 `Signature`도 필요하다. 공개 224개, 보호 4개, 패키지 내부 25개, 비공개 101개다. 앞 두 그룹에만 `memberRow`가 있다. `IntDef` 주석 341개 중 58개는 플래그 집합이다. 나머지 범위 주석 13개는 특수값과 검사 조건을 함께 본다.

참조 1190곳이 정규 이름이 있는 기호 262개, 판본별 필드 323개, 서로 다른 정숫값 24개로 연결된다. 전체 기호와 소유자를 보존한다. 같은 수가 방향, 모드, 시간 또는 상태를 뜻할 수 있다. 플래그 조합은 컨트롤 조건을 따른다. 정수 주석만으로 거부, 범위 보정이나 새 프레임을 예측할 수 없다.

실행할 수 있을 때 원본 앱을 별도 수집한 기준과 비교한다. 실제 버전, 테마, 글자 배율, 방향, 입력 순서, 보이는 경계와 다음 동작을 저장한다. 환경을 하나씩 바꿀 때마다 `LC01`과 `LC03`을 반복한다. [모델](mobile-model.md), 배치와 뷰어별 결과를 따로 확인한다. 호스트, 해석된 값 또는 비교 근거가 없으면 해당 단계는 미검증이다.
