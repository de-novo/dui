[English](../en/flutter-operation-cases.md) | [简体中文](../zh-CN/flutter-operation-cases.md) | 한국어

# Flutter 연산 확인 사례

[판정 규칙](flutter-decisions.md) · [열](flutter-operation-fields.md) · [시나리오 색인](flutter-scenario-index.md) · [전체 경로 사례](flutter-traces.md)

[dui `12230dda1`](https://github.com/de-novo/dui/tree/12230dda123f3ebab94d0bd520b225773e4e7368) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

기존 시나리오 안에서 제안하는 확인 항목이다. 링크는 정적 근거만 확인한다. 변경 대상으로 고른 항목 외에는 SDK 판본, 소유자, 생성자, 키, 경로, 제약, 로케일, 픽셀 비율, 글자 크기 조절, 글꼴 바이트와 프레임을 고정한다. 소스 분기, 호스트 관측, 모델 값, 그리기 결과와 독립 비교를 따로 기록한다. 여기서 실행 결과는 모두 `unverified`다.

## 인자에서 소비자까지

| 기록 | 정적 구분 | 비교할 쌍 |
| --- | --- | --- |
| [`sdk11304`](../evidence/flutter/3.50.4/operations/material-03.tsv) | [`AlertDialog.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L512)는 [상위 생성자 인자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L987)로 연결된다. [플랫폼 분기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L1003)에 따라 [일반 다이얼로그 전달](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L952)을 건너뛴다. | 테마 플랫폼을 Android와 iOS로 각각 설정해 제약 생략과 가능한 최대 폭 지정을 비교한다. 배치 비교 전에 실제 자식 클래스를 확인한다. Cupertino 호출은 이 입력을 생략한다. |
| `sdk26737` → `sdk26809` → `sdk39589` | [초기 폭](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L291), [진단](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1055)과 [편집기 인자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1727)는 서로 다른 위치다. | 같은 포커스와 커서 점멸 단계에서 생략, `2.0`과 `3.0`을 비교한다. 지정값을 제거한 뒤 반복한다. 편집기 입력과 커서 부분을 따로 확인한다. |
| `sdk26145` · `sdk26146` | [`Switch.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L637)는 값과 콜백을 넘긴다. 콜백 존재만으로 부모가 보유할 다음 값을 알 수 없다. | 꺼진 상태에서 시작한다. 핸들러 없음, 기록만 하는 핸들러, 소유자를 갱신하는 핸들러로 탭을 반복한다. 전달부터 확인하고 재구성 값, 접근성 상태와 손잡이 위치를 본다. |
| `sdk46390` → `sdk40379` | [`Text.build`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L722)는 [상위 계약 호출](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5907)의 대상 후보다. 이 위치만으로 수신자를 식별할 수 없다. | 짧은 문구를 고정한다. 밝은 테마와 어두운 테마를 비교한 뒤 글자 크기 조절만 바꾼다. 선택 타입, 적용 스타일, 줄바꿈, 기준선과 접근성 라벨을 비교한다. 상속 스타일과 명시 스타일을 모두 확인한다. |

## 경로가 끝나는 지점

| 기록 | 정적 근거 | 독립 확인 |
| --- | --- | --- |
| `sdk33731` · `sdk33732` | [포커스와 편집 가능 여부](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1383)가 `SemanticsConfiguration` 세터를 제어한다. [게터와 동작 등록](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L5895)은 역할이 다르다. | 포커스와 읽기 전용을 교차한다. 포커스가 있고 쓰기 가능한 조합만 이 쓰기를 수행한다. 접근성 트리의 동작 ID를 본 뒤 텍스트 변경을 요청한다. 콜백 전달, 컨트롤러 값과 플랫폼 접근성 결과를 분리한다. |
| `sdk40393` → `sdk40549` | [`State.setState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1223)는 빌드를 요청한다. 프레임 전 무효화만으로 화면 변화를 알 수 없다. | 같은 마운트 소유자에서 문구 유지와 변경을 비교한다. 요청, 재구성, 배치와 그리기를 각각 기록한다. |
| `sdk40777` · `sdk40822` | [`onTapMove`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L385)에는 직접 본문 읽기가 없다. [`onPanUpdate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1207)에는 존재 확인과 [대입](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1216)이 있다. | 같은 포인터 기록으로 콜백을 하나씩 지정한다. 이동, 수락된 인식기, 취소와 전달 메시지를 보존한다. 팬 콜백으로 탭 콜백을 검증할 수 없다. |
| `sdk06089` · `sdk06091` | [일반](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/foundation/bit_field_test.dart#L13)과 [채움](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/foundation/bit_field_test.dart#L44) 호출이 길이를 넘긴다. [모바일 구현](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_bitfield_io.dart#L13)은 이를 단언에서 사용한다. | 선택 대상의 정수 용량 기준으로 단언을 켠 상태에서 경계와 바로 위를 확인한다. 다른 모드와 초기 채움 값은 분리한다. |
| `sdk09598` | [사용 중단 인자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/calendar_date_picker.dart#L1388)에 효과가 없다는 명시적 설명이 있다. 읽기 부재만으로는 같은 결론을 내릴 수 없다. | `selectedDate`를 고정하고 `YearPicker.initialDate`를 변경한 뒤 `selectedDate`를 바꾼다. 전달 날짜의 월을 비교한다. `CalendarDatePicker.initialDate`는 구분한다. |
| `sdk36568` | 모바일 [필수 자식](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L33)을 받는 클래스의 [빌드 메서드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/_platform_selectable_region_context_menu_io.dart#L62)는 예외를 던진다. | 가져오기 선택을 먼저 확인한다. 앱이 이 경로를 택한다면 실패 경계를 유지한다. 성공한 자식으로 대체하거나 인자로 메뉴 표시를 추론하지 않는다. |
