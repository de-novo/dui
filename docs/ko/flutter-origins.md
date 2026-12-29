[English](../en/flutter-origins.md) | [简体中文](../zh-CN/flutter-origins.md) | 한국어

# Flutter 생성자 대조 후 남은 값의 출처

[표 읽기](flutter-origin-fields.md) · [시스템과 엔진](flutter-origin-system.md) · [객체 값](flutter-origin-objects.md) · [기하와 배치](flutter-origin-geometry.md) · [시간에 따른 변화](flutter-origin-session.md) · [같은 이름](flutter-origin-spelling.md)

[dui `448fb8562`](https://github.com/de-novo/dui/tree/448fb856256a5aec3d160c156a64726b565a467c) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**값은 어디서 오는가?** [등록표](flutter-registry.md)의 생성자 미연결 키 `216`개 중 `29`개는 구체 타입을 통해 공개 입력과 연결된다. 나머지 `187`개는 아래의 초기화, 부모 대입, 게터, 환경 또는 엔진 경계를 확인한다. 따로 조사한 이름만 일치했던 `49`쌍 중 `33`쌍에서 입력과 읽기가 같은 필드 선언에 도달한다. 같은 선언이라도 객체가 다르거나 계산에 쓰인 값일 수 있다.

## 조사 경로 선택

| 문서 | 키 | 사례 | 우선 관측 |
| --- | --- | --- | --- |
| [시스템과 엔진](flutter-origin-system.md) | 62 | `FO01–12` | 뷰 식별자, 디스패처 갱신, 이미지·문단 식별자, 네이티브 접근 |
| [객체 값](flutter-origin-objects.md) | 67 | `FO13–27` | 팩터리, 타입 인자, 테마와 재정의, 단언 모드 |
| [기하와 배치](flutter-origin-geometry.md) | 59 | `FO28–46` | 제약, 부모 데이터, 배치 및 그리기 단계 |
| [시간에 따른 변화](flutter-origin-session.md) | 28 | `FO47–57` | 컨트롤러 연결, 애니메이션 시점, 경로와 객체 수명 |
| [같은 이름](flutter-origin-spelling.md) | 39 | `FO58–74` | 인자, 세터와 수신자, 조건부 읽기와 변환 |

[`keys`](../evidence/flutter/3.50.4/origins/keys.tsv) 에서 `fr` 행을 찾고 `scenario`로 검사 항목을 찾는다. 범위는 양 끝을 포함한다. 검사 `74`개는 [위젯 사례](flutter-widget-runs.md)와 [시나리오 목록](flutter-scenario-index.md)의 기존 수를 유지하며 보완한다. [표 읽기](flutter-origin-fields.md)에 연결 방법과 한계를 적었다.

## 기존 변환 판정 유지

| 기존 연결 | `linked` | `bundle` | `unconverted` | 키 | 구체 수신자로 찾은 후보 필드가 있는 키 |
| --- | --- | --- | --- | --- | --- |
| `none` | 81 | 1 | 134 | 216 | 26 + 1 + 2 = 29 |
| `name` | 22 | 3 | 14 | 39 | 2 + 0 + 3 = 5 |

[입력 정의](https://github.com/de-novo/dui/blob/448fb856256a5aec3d160c156a64726b565a467c/rules/input/native-inputs/flutter.v1.json), [쓰기](https://github.com/de-novo/dui/blob/448fb856256a5aec3d160c156a64726b565a467c/rules/input/native.v1.json), [행렬](https://github.com/de-novo/dui/blob/448fb856256a5aec3d160c156a64726b565a467c/rules/support-matrix.v1.json)을 다시 대조했다. 첫 묶음에서 가능한 속성 `78`개에 걸친 수신자·속성 쌍은 `183`개다. 두 번째는 속성 `19`개, 쌍 `28`개다. 키별 위치와 부분·상태 조건은 유지한다. 대체 목적지가 포함되므로 최종 선택값을 예측할 수 없다.

| 분류 | `not-visual` | `surroundings` | `context` | `element` | `component` | [누락 기록](../evidence/flutter/3.50.4/registry/gaps.tsv) |
| --- | --- | --- | --- | --- | --- | --- |
| `none` | 70 | 42 | 10 | 9 | 3 | 134 |
| `name` | 3 | 3 | 3 | 0 | 5 | 14 |

첫 묶음의 미변환 키 두 개에 필드 연결을 추가했다. `fr0796`은 칩의 밀도, `fr3544`는 스크롤 방향을 전달한다. 요소나 방향 문맥을 유지한다. `fr0787`은 `icon`의 널 허용 `IconThemeData` 묶음이다. 사용할 수 있는 값을 해석한 다음 구성 요소를 검토한다. 값이 없으면 비워 둔다.

## 선택 관련 색 두 개 추적

| `fs` | `fr` | [대입](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L377) | [`steps`](../evidence/flutter/3.50.4/origins/steps.tsv) | [`uses`](../evidence/flutter/3.50.4/origins/uses.tsv) |
| --- | --- | --- | --- | --- |
| `fs05321` | `fr2770` | `selectionColor → _selectionPainter` | `hv076473, hv077256` | `hr140285, hr141791` |
| `fs05396` | `fr2769` | `promptRectColor → _autocorrectHighlightPainter` | `hv076477, hv077256` | `hr140365, hr141791` |

같은 필드 선언 `u421:2851C10`이 두 번 나온다. 페인터별로 연결한다. 세터나 게터가 같아도 두 색을 같다고 볼 수 없다. [`FO69`](flutter-origin-spelling.md)에서 두 색을 교환하고 [`FO25`](flutter-origin-objects.md)에서 선택 영역의 기하를 확인한다.

정적 선언과 소스 연산을 조사했다. 앱, 호스트, 렌더러와 기기를 실행하지 않았다. 이후 [근거 기록](flutter-evidence.md)에서 독립 관측값, 모델 변환, 렌더링 결과와 검증 판정을 구분한다. 새 관측은 모두 미검증이다.
