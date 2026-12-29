[English](../en/flutter-paint-controls.md) | [简体中文](../zh-CN/flutter-paint-controls.md) | 한국어

# Flutter 편집·포커스·선택

[분석 결과](flutter-paint-evidence.md) · [값별 점검](flutter-paint-values.md) · [줄과 기준선](flutter-paint-text.md) · [화면 사례](flutter-paint-cases.md) · [표 읽기](flutter-paint-fields.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**원문, 입력란, 선택 양 끝점과 포커스 소유자를 같은 프레임에서 기록한다.** 빈 입력란에서 캐럿 너비가 맞아도 입력 후 위치까지 알 수 없다. 저장된 스타일 비교를 이용하기 전에 [편집 사례](flutter-paint-cases.md)를 확인한다.

## 위치와 방향

[Flutter 위치](https://api.flutter.dev/flutter/dart-ui/TextPosition/offset.html)는 [Dart 문자열](https://api.dart.dev/dart-core/String-class.html)에서 UTF-16 코드 단위를 센다. [`TextPoint`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-core/src/source_model/text_selection.rs#L24)는 특정 텍스트 노드의 문자 경계까지 UTF-8 바이트를 센다. 원문 `A한😀é`의 마지막 두 스칼라는 `U+0065 U+0301`이다. 아래 표는 이 순서를 그대로 쓴다.

| 기준 문자 뒤 | UTF-16 | UTF-8 |
| --- | --- | --- |
| 시작 | 0 | 0 |
| `U+0041` | 1 | 1 |
| `U+D55C` | 2 | 4 |
| `U+1F600` | 4 | 8 |
| `U+0065` | 5 | 9 |
| `U+0301` | 6 | 11 |

UTF-16 위치 3은 서로게이트 쌍을 가른다. 위치 5는 스칼라 경계이지만 결합된 글자 내부다. 유효하지 않은 변환은 거부하고 글자 단위 이동은 SDK로 확인한다. 끝점을 정렬하기 전에 [기준점·이동점](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing.dart#L13), 줄 경계에서의 소속 방향, 조합 범위를 보존한다. 음수 무효 위치, 역방향 선택, 줄바꿈, 가려진 문자열이나 대체 구간은 각각 원문 대응이 필요하다. 글리프 너비로 위치를 추정하지 않는다.

## 분리할 세 가지 판정

| 점검 | SDK | dui |
| --- | --- | --- |
| 포커스·위치 | [캐럿 그리기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L3050)에는 유효하고 접힌 선택이 필요하다. [로컬 경계](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1810), 스크롤 위치, 캐럿 표시 여부, 깜박임 단계, 포커스를 구분한다. | `textarea`나 `text`, `search`, `number` 종류의 `input`에 [포커스 표시](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/caret.rs#L42)가 필요하다. [입력 경로](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/control_text.rs#L428)는 첫 줄에서 시작하고 RTL이면 오른쪽 끝을 쓴다. 임의의 삽입 위치를 읽는 부분은 여기서 확인되지 않는다. |
| 모양 | [`EditableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L904)의 기본 너비는 2.0 dp이고 반경·높이는 널을 허용한다. [그리기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L3033)는 두 축의 반경을 받는다. | [`ra181`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/input/native.v1.json#L13050)은 [`x=y`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-native-map/src/resolution/bindings.rs#L148)일 때 `x`를 dp로 쓴다. [GPUI](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/caret.rs#L172)는 너비 절반까지로 반경을 제한한다. 이 경로의 타원형 반경은 미결로 둔다. |
| 순서 | [`paintCursorAboveText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L909)의 기본값은 `false`다. [iOS의 Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1592)과 [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1613)는 `true`를 전달한다. 플랫폼 위치 보정과 실제 반경도 확인한다. | 레이어가 없으면 [그리기 순서](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/caret.rs#L60)는 모양에 의존한다. 사용자 지정만 제거한 경우와 위젯 문맥까지 제거한 경우를 구분한다. |

## 기존 비교에서 확인한 내용

[`EditableText` 대조군](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/scripts/platforms/flutter-host/test/caret_controls_test.dart#L35)은 너비 240 dp를 쓴다. [`caret`](../evidence/flutter/3.50.4/paint/caret.tsv)는 두 크기·두 밀도에서 원본 비교 232건과 제거 32건을 연결한다. [변환 사례](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/scripts/flutter-caret/editable.mts#L1)는 선택 위치를 측정용으로만 기록한다. 차이는 전체 화면 기준이다.

| 사례 | 접미사 | 화면 | 입력란 경계 일치 | 픽셀 일치 | 차이 감소 |
| --- | --- | --- | --- | --- | --- |
| 빈 입력란 | `default`, `other`, `wide` | 48 | 36 | 36 | 0 |
| CJK | `insert0`, `insert1`, `insert2`, `insert3` | 64 | 48 | 0 | 0 |
| Latin | `latin0`, `latin2`, `latin5` | 48 | 36 | 0 | 0 |
| 순서 | `implicit`, `under`, `over` | 48 | 36 | 0 | 0 |
| 직각 | `square` | 8 | 8 | 8 | 2 |
| 둥근 모서리 | `smaller`, `round` | 16 | 16 | 0 | 4 |
| 제거 | `wide-delete`, `over-delete` | 32 | 24 | 0 | 0 |

15 dp에서는 모델 입력란 60개가 모두 3 dp 아래서 시작한다. 23 dp, 390×844, 1×에서 `水水水`의 위치 0–3에 해당하는 SDK 가로 좌표는 0, 23, 46, 69 dp다. 픽셀 차이는 각각 116, 233, 233, 235개다. 위치가 0이 아닌 화면 80개에서 모두 차이가 있다. 삽입점, 입력란 원점, 글리프가 덮는 영역이 모두 원인 후보이다.

[모서리 기록](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-caret-proof/corners.json)에서 둥근 대조군 16개 모두 차이가 있다. 30 dp 줄의 7×13 dp 막대는 1×에서 9 dp, 2×에서 8.5 dp에서 시작한다. 반경 3 dp의 차이는 20픽셀과 36픽셀이다. [`order`](../evidence/flutter/3.50.4/paint/order.tsv)에 [그리기 순서 비교 32건](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/.github/pr-evidence/flutter-caret-proof/layers.json)을 따로 남겼다. 기본값은 두고 지정값만 제거하면 항상 생략과 차이 수가 같다. 문맥까지 없애면 32건 모두 차이가 늘어난다. 차이 수가 같아도 픽셀 일치 여부는 알 수 없다. 이 두 표는 기록과 대조했다. 해당 원본 화면 전체는 이곳에 없다.

## 선택 영역과 핸들

| 단계 | 경계 |
| --- | --- |
| [`showSelectionHandles`](https://api.flutter.dev/flutter/widgets/EditableText/showSelectionHandles.html) | [기본값은 거짓](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L886)이다. 이 경로의 [오버레이 갱신](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4572)에는 컨트롤이나 문맥 메뉴 빌더도 필요하다. [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1381)은 제스처 플래그, 키보드 원인, 읽기 전용의 접힌 선택, 활성 여부, 텍스트를 본다. 길게 누르기와 필기는 비어 있는지 검사하기 전에 통과할 수 있다. [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1198)는 접힌 선택과 키보드 변경에서 숨긴다. |
| [`ra398–401`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/rules/input/native.v1.json#L15115) | 참일 때 Material 선택자 두 개는 각각 `drops`, Cupertino 선택자 두 개는 각각 `pins`를 쓴다. 데스크톱 네 경우와 널은 건너뛴다. 누락은 널로 선택한다. 거짓은 효과가 없다. 사용자 정의 컨트롤의 지원 공백을 남긴다. |
| [`textSelection`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/text_selection.rs#L99) | [비어 있지 않은 범위](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/text_selection.rs#L263)를 표시 조각에 연결한다. [강조 영역](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/text_selection.rs#L141)에서 처음 왼쪽·마지막 오른쪽 끝점을 정한다. `ra187`은 `max`를 [`auto`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/crates/dui-layout/src/engine/text_selection.rs#L541)로 바꾼다. 양방향 순서, 여러 줄, 잘린 조각을 확인한다. 이 경로로는 접힌 선택의 단일 핸들을 입증할 수 없다. |
| [`selectionHandles`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/selection_handles.rs#L37) | [그리기](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/paint_tree.rs#L165)에는 두 끝점이 필요하다. 각각 소유 상자와 텍스트 부모의 스타일이 있어야 한다. 물방울 너비는 22다. 핀은 원 지름 12, 막대 너비 2, 줄 밖 길이 10.5다. 실제 터치 영역은 따로 검증한다. |
| [`selectionHandleColor`](https://github.com/de-novo/dui/blob/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34/adapters/render-gpui/src/shared/selection_handles.rs#L108) | `ra190`은 RGBA를 쓴다. [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_selection.dart#L83)은 지정이 없으면 색상 구성의 주 색상을 쓴다. [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_selection.dart#L125)는 자체 테마를 읽고 접힌 상태에서 보이지 않는 상자를 둘 수 있다. 공통 그리기는 글자색, 검정 순으로 대체한다. 주 색상을 둘과 다르게 지정한다. |
