[English](../en/android-library-artwork.md) | [简体中文](../zh-CN/android-library-artwork.md) | 한국어

# Android Views · 리소스 이름에서 화면 변화까지

[라이브러리 스타일](android-library-resources.md) · [라이브러리 호출](android-library-ui-calls.md) · [호스트](android-view-host.md) · [모델](mobile-model.md)

**`files.tsv` 518행부터 본다.** Material 스위치 손잡이에 상태 항목이 4개 있다. 누름, 선택, 아이콘 조건, 기본 순이다. 선택과 아이콘 있음은 같은 그림을 가리키지만 ID가 다르다. 둘 다 유지한다. 실제 시작·종료 ID로 방향이 있는 전환 8개 중 하나를 찾는다. 해당 쌍이 없으면 별도로 기록한다.

[`files.tsv`](../evidence/android/library-artwork/files.tsv) · [`nodes.tsv`](../evidence/android/library-artwork/nodes.tsv) · [`inputs.tsv`](../evidence/android/library-artwork/inputs.tsv) · [`transitions.tsv`](../evidence/android/library-artwork/transitions.tsv) · [`targets.tsv`](../evidence/android/library-artwork/targets.tsv) · [`timing.tsv`](../evidence/android/library-artwork/timing.tsv)

520, 521, 526행을 따라간다. 선택에서 누름으로 가는 경로는 100 ms를 요청한다. 선택 해제는 100 ms와 150 ms 구간이고 두 번째는 100 ms에 시작한다. 반대 방향은 구간 순서가 바뀐다. 이 모양 변화와 [손잡이 위치](android-library-ui-calls.md), [색상](android-library-resources.md)을 따로 대조한다. 끝점이나 전체 시간이 같아도 중간 프레임은 확인해야 한다.

LA01에서 아이콘을 유지하고 손잡이가 정지한 상태에서 선택 여부만 바꾼다. `checked`와 `with_icon` 사이에는 양방향 모두 직접 전환이 없다. `pressed`를 거치면 두 구간 모두 전환 항목이 있다. 컨트롤이 실제로 어떤 상태를 전달하는지 확인한다. 아이콘을 뺀 뒤 선택 해제 시 100 ms 전후, 다시 선택할 때 150 ms 전후를 비교한다. [지속 시간 값](../evidence/android/library-resources/scalars.tsv) 2138–2140행은 2106–2107행으로 연결된다. [상태 일치](https://developer.android.com/guide/topics/resources/drawable-resource#StateList)만으로 [전환](https://developer.android.com/reference/android/graphics/drawable/AnimatedStateListDrawable)이 실행됐다고 판정할 수 없다.

## 출처 찾기

[dui `01a11cbda0c954397307d436b92cb865f4c87254`](https://github.com/de-novo/dui/commit/01a11cbda0c954397307d436b92cb865f4c87254) · [AAR](../evidence/android/libraries/modules.tsv) · [Styles](../evidence/android/library-resources/refs.tsv) · [`dui.tsv`](../evidence/android/library-artwork/dui.tsv) · [`roots.tsv`](../evidence/android/library-artwork/roots.tsv) · [`refs.tsv`](../evidence/android/library-artwork/refs.tsv) · [`sources.tsv`](../evidence/android/library-artwork/sources.tsv) · [`values.tsv`](../evidence/android/library-artwork/values.tsv) · [`ids.tsv`](../evidence/android/library-artwork/ids.tsv) · [`strings.tsv`](../evidence/android/library-artwork/strings.tsv) · [`layouts.tsv`](../evidence/android/library-artwork/layouts.tsv)

`roots.tsv`는 라이브러리 기호에서 멈춘 이름 200개를 추적한다. 파일 리소스 173개, 문자열 키 26개와 인라인 ID 1개다. `priorRow`는 [스타일 참조](../evidence/android/library-resources/refs.tsv)에서 찾는다. 판본별로 이름 173개에서 시작해 XML 값이 가리키는 로컬 파일을 따라간다. 조건별 파일을 모두 보존한다. 단계마다 이름 58개, 15개, 7개가 추가된다. 다른 이름 213개도 생성자, 코드, 다른 라이브러리나 앱이 요청할 수 있다.

| 판본별 | `pin` | `compare` | 해석 |
| --- | --- | --- | --- |
| 이름 | 466 | 466 | 드로어블 246개, 레이아웃 113개, `anim` 44개, `animator` 40개, `interpolator` 18개, `xml` 5개다. 별도 색상 목록은 [스타일 분석](android-library-resources.md)에 있다. |
| 파일 | 614 | 613 | XML 참조 경로에 381개가 있다. 모듈, 조건별 경로와 해시를 비교한다. 파일 604개는 바이트가 같다. 고정판 10개와 비교판 9개는 따로 기록한다. |
| XML | 448 / 1663 | 447 / 1662 | 파일과 요소 위치 수다. 행과 부모를 보존한다. 판본별 입력 속성은 5338개다. 도구용 속성 96 / 93개를 제외했다. |
| PNG | 166 | 166 | NinePatch 110개와 일반 이미지 56개다. 치수는 파일의 픽셀 값이다. 밀도, 늘어나는 영역, 여백, 좌우 반전을 따로 확인한다. |
| 레이아웃 연결 | 46 | 46 | 포함 40개와 지연 생성 참조 6개다. 레이아웃 12개의 루트가 `merge`다. 실제 부모와 지연 생성 시점을 확인한다. |
| 동작 | 28 / 50 | 28 / 50 | 애니메이션 선택자 9개 중 8개가 전환 28개와 양 끝 상태를 선언한다. 파일 442는 전환 항목 없이 체크 표시 또는 투명색을 선택한다. 애니메이션 벡터 파일 24개의 대상 50개에 이름 후보가 하나씩 있다. 그룹을 포함한 시간 정보 391개를 보존한다. |

TSV 머리글이 1행이다. `files.tsv`는 모듈 표를, `nodes.tsv`는 파일과 부모 행을, `inputs.tsv`는 노드 행을 쓴다. `refs.tsv`는 로컬 파일, 인라인 ID 출처, 값 행, [속성](../evidence/android/libraries/attributes.tsv), 이전 [단일 값](../evidence/android/library-resources/scalars.tsv), [스타일](../evidence/android/library-resources/styles.tsv), [선택자](../evidence/android/library-resources/selectors.tsv) 또는 프레임워크 ID를 가리킨다. `-`는 없거나 해당하지 않는 경우다. 텍스트 리터럴과 경로 모양은 공백을 정리한 값의 해시를 쓴다. 원본 바이트를 찾을 수 있게 묶음 해시를 유지한다.

## 참조가 바꾸는 화면 요소

문자열 키 70개의 선언 위치는 판본별로 2706곳이다. 접근성 전용 18개, 텍스트 8개, 공용 3개, 힌트 4개, 글꼴 4개, 기하 15개, 벡터 이름 6개, 속도 곡선 값 10개, 동작 이름 2개를 구분한다. 모두 기본 항목이 있다. 긴 번역을 확인할 때는 텍스트나 힌트 역할에서 시작해 실제 언어, 줄바꿈과 접근성 이름을 기록한다.

| 사례 | `files.tsv` | 경계와 독립 확인 |
| --- | --- | --- |
| LA01 | 518–527 | 누름, 해제, 코드로 전환, 아이콘 제거를 비교한다. 매번 ID, 벡터 대상, 시간 오프셋, 배율, 색과 완료 또는 중단을 기록한다. 동작 줄이기는 별도로 확인한다. |
| LA02 | 267 | 검색 드롭다운은 XML 37행에서 `@+id/edit_query`를 선언한다. 48행에는 `@id/android:icon2`가 있다. 정규화한 서로 다른 XML 참조 788개 중 이 표기만 직접 일치하지 않는다. 연결한 리소스 표와 `@android:id/icon2`([`0x01020008`](https://developer.android.com/reference/android/R.id#icon2))를 대조한 뒤 ID를 정한다. 편집 동작과 두 번째 아이콘을 나눠 본다. |
| LA03 | 544, 585, 586 | 시계 화면을 회전한다. 병합 레이아웃은 서로 다른 오전·오후 전환 컨트롤을 포함한다. 텍스트 입력으로 바꿔 지연 생성된 뷰를 확인하고 실제 생성 후에만 경계와 초점 소유자를 갱신한다. 글꼴을 키워 반복한다. |
| LA04 | 60, 87 | mdpi에서 스피너 NinePatch 두 파일을 본다. 모두 파일 크기가 20 × 26픽셀이다. 방향을 뒤집고 선택한 파일과 내용 여백을 기록한다. 밀도는 별도로 바꾼다. 치수가 같아도 픽셀과 늘어나는 영역은 따로 확인한다. |
| LA05 | 320–322 | 고정판 프래그먼트 보간기에는 기본 선언과 API 21 경로 판본이 있다. 비교판은 기본 경로를 쓴다. 앱의 실제 의존성과 최소 API를 확인한 뒤 중간 시점과 완료를 비교한다. |

[Drawable resources](https://developer.android.com/guide/topics/resources/drawable-resource) · [Animations](https://developer.android.com/develop/ui/views/animations/drawable-animation) · [Timing](https://developer.android.com/guide/topics/resources/animation-resource) · [Layout reuse](https://developer.android.com/develop/ui/views/layout/improving-layouts/reusing-layouts) · [Localization](https://developer.android.com/guide/topics/resources/localization)

정적 연결과 향후 비교 절차다. 픽셀 판정을 위해 이미지를 디코딩하지 않았다. 활성 트리, 적용된 리소스, 모델 변환, 배치, 그리기, 독립 기준과 회귀를 따로 검증한다. 해석하지 못한 대상이나 그릴 수 없는 항목은 그대로 남긴다.
