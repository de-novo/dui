[English](../en/flutter-records.md) | [简体中文](../zh-CN/flutter-records.md) | 한국어

# Flutter SDK 선언별 조회

[판정 규칙](flutter-decisions.md) · [연산 열](flutter-operation-fields.md) · [적용 사례](flutter-operation-cases.md)

[범위](flutter-audit.md) · [검토 규칙](flutter-roles.md) · [참조 규칙](flutter-consumers.md) · [열 설명](flutter-record-fields.md)

[dui `4c1b3ecc1`](https://github.com/de-novo/dui/tree/4c1b3ecc1c96b51a2786585e7e941bec8e514c62) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

라이브러리, 표기와 종류로 선언을 찾는다. 소스 식별자 47,664개에 고유 이름은 37,785개다. 이 중 이름 7,857개가 여러 번 나온다. 이름만으로 합치면 식별자 9,879개가 사라진다. [소스 파일표](../evidence/flutter/3.50.4/sources.tsv)에서 파일 키를 찾는다.

`sdk00001`은 이 판본의 원본 판독 결과 `1`행이다. 판본을 바꿔 대조할 때는 [판독 결과 해시](flutter-audit.md), 파일과 위치를 보존한다. 각 표는 헤더 한 줄과 탭으로 구분한 텍스트다. 분석 결과와 근거 위치를 담고 SDK 코드는 저장소 밖에 둔다.

## 한 입력 따라가기

1. [스위치 표](../evidence/flutter/3.50.4/declarations/material-12.tsv)에서 `material.Switch.value`를 찾는다. 두 인자 `sdk26088`과 `sdk26117`은 서로 다른 생성자에 속하며 둘 다 `sdk26145`로 이어진다. [필드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L204)와 [소비자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L637)를 확인한다. 전환을 확인할 때 선택한 생성자와 소유자의 상태 갱신을 유지한다.
2. [`material.TextField.cursorWidth`](../evidence/flutter/3.50.4/declarations/material-13.tsv)는 `sdk26737`부터 `sdk26809`까지 따라간다. 뒤의 필드는 기존 `unclassified` 분류와 함께 등록된 수신자, 본문 참조 두 곳과 [테스트 읽기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_field_test.dart#L1037)가 있다. [첫 사용](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1055)은 진단 출력이고 [두 번째](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1727)에서만 편집기로 전달한다. [값과 쓰기](flutter-traces.md)는 따로 확인한다.
3. [`RenderBox.size` 게터와 세터](../evidence/flutter/3.50.4/declarations/rendering-01.tsv) `sdk29872`와 `sdk29873`을 구분한다. 게터의 본문 읽기는 582회, 세터의 쓰기는 94회다. 같은 레이아웃 과정의 쓰기와 이후 읽기를 연결한다. [`sdk40777`](../evidence/flutter/3.50.4/declarations/widgets-03.tsv)에는 `GestureDetector.onTapMove`의 본문 사용이 없다. 콜백을 예상하기 전에 [인식기 연결](flutter-detectors.md)을 확인한다.

## 원본 ID 또는 라이브러리로 찾기

`Open`은 원래 `unclassified` 사유만 센다. `Mobile`은 도달한 [소스 파일](flutter-mobile-scope.md), `Export`는 [내보내기 분석](flutter-roles.md)에서 찾은 선언이나 소유자를 뜻한다. 어떤 수도 지원율을 나타내지 않는다.

| 파일 | 시작 | 끝 | 행 | Open | Mobile | Export |
| --- | --- | --- | --- | --- | --- | --- |
| [`dart-ui-01`](../evidence/flutter/3.50.4/declarations/dart-ui-01.tsv) · [연산](../evidence/flutter/3.50.4/operations/dart-ui-01.tsv) | sdk00001 | sdk01550 | 1550 | 872 | 1550 | 1550 |
| [`dart-ui-02`](../evidence/flutter/3.50.4/declarations/dart-ui-02.tsv) · [연산](../evidence/flutter/3.50.4/operations/dart-ui-02.tsv) | sdk01551 | sdk01910 | 360 | 239 | 360 | 360 |
| [`animation`](../evidence/flutter/3.50.4/declarations/animation.tsv) · [연산](../evidence/flutter/3.50.4/operations/animation.tsv) | sdk01911 | sdk02355 | 445 | 240 | 445 | 445 |
| [`cupertino-01`](../evidence/flutter/3.50.4/declarations/cupertino-01.tsv) · [연산](../evidence/flutter/3.50.4/operations/cupertino-01.tsv) | sdk02356 | sdk03905 | 1550 | 294 | 1550 | 1550 |
| [`cupertino-02`](../evidence/flutter/3.50.4/declarations/cupertino-02.tsv) · [연산](../evidence/flutter/3.50.4/operations/cupertino-02.tsv) | sdk03906 | sdk05455 | 1550 | 507 | 1550 | 1550 |
| [`cupertino-03`](../evidence/flutter/3.50.4/declarations/cupertino-03.tsv) · [연산](../evidence/flutter/3.50.4/operations/cupertino-03.tsv) | sdk05456 | sdk05893 | 438 | 230 | 438 | 438 |
| [`dart_plugin_registrant`](../evidence/flutter/3.50.4/declarations/dart_plugin_registrant.tsv) · [연산](../evidence/flutter/3.50.4/operations/dart_plugin_registrant.tsv) | sdk05894 | sdk05894 | 1 | 0 | 0 | 0 |
| [`foundation`](../evidence/flutter/3.50.4/declarations/foundation.tsv) · [연산](../evidence/flutter/3.50.4/operations/foundation.tsv) | sdk05895 | sdk06747 | 853 | 536 | 834 | 819 |
| [`gestures`](../evidence/flutter/3.50.4/declarations/gestures.tsv) · [연산](../evidence/flutter/3.50.4/operations/gestures.tsv) | sdk06748 | sdk08054 | 1307 | 883 | 1307 | 1307 |
| [`material-01`](../evidence/flutter/3.50.4/declarations/material-01.tsv) · [연산](../evidence/flutter/3.50.4/operations/material-01.tsv) | sdk08055 | sdk09604 | 1550 | 637 | 1550 | 1550 |
| [`material-02`](../evidence/flutter/3.50.4/declarations/material-02.tsv) · [연산](../evidence/flutter/3.50.4/operations/material-02.tsv) | sdk09605 | sdk11154 | 1550 | 585 | 1550 | 1550 |
| [`material-03`](../evidence/flutter/3.50.4/declarations/material-03.tsv) · [연산](../evidence/flutter/3.50.4/operations/material-03.tsv) | sdk11155 | sdk12704 | 1550 | 661 | 1550 | 1550 |
| [`material-04`](../evidence/flutter/3.50.4/declarations/material-04.tsv) · [연산](../evidence/flutter/3.50.4/operations/material-04.tsv) | sdk12705 | sdk14254 | 1550 | 53 | 1550 | 1550 |
| [`material-05`](../evidence/flutter/3.50.4/declarations/material-05.tsv) · [연산](../evidence/flutter/3.50.4/operations/material-05.tsv) | sdk14255 | sdk15804 | 1550 | 0 | 1550 | 1550 |
| [`material-06`](../evidence/flutter/3.50.4/declarations/material-06.tsv) · [연산](../evidence/flutter/3.50.4/operations/material-06.tsv) | sdk15805 | sdk17354 | 1550 | 0 | 1550 | 1550 |
| [`material-07`](../evidence/flutter/3.50.4/declarations/material-07.tsv) · [연산](../evidence/flutter/3.50.4/operations/material-07.tsv) | sdk17355 | sdk18904 | 1550 | 0 | 1550 | 1550 |
| [`material-08`](../evidence/flutter/3.50.4/declarations/material-08.tsv) · [연산](../evidence/flutter/3.50.4/operations/material-08.tsv) | sdk18905 | sdk20454 | 1550 | 0 | 1550 | 1550 |
| [`material-09`](../evidence/flutter/3.50.4/declarations/material-09.tsv) · [연산](../evidence/flutter/3.50.4/operations/material-09.tsv) | sdk20455 | sdk22004 | 1550 | 202 | 1550 | 1550 |
| [`material-10`](../evidence/flutter/3.50.4/declarations/material-10.tsv) · [연산](../evidence/flutter/3.50.4/operations/material-10.tsv) | sdk22005 | sdk23554 | 1550 | 856 | 1550 | 1550 |
| [`material-11`](../evidence/flutter/3.50.4/declarations/material-11.tsv) · [연산](../evidence/flutter/3.50.4/operations/material-11.tsv) | sdk23555 | sdk25104 | 1550 | 658 | 1550 | 1550 |
| [`material-12`](../evidence/flutter/3.50.4/declarations/material-12.tsv) · [연산](../evidence/flutter/3.50.4/operations/material-12.tsv) | sdk25105 | sdk26654 | 1550 | 595 | 1550 | 1550 |
| [`material-13`](../evidence/flutter/3.50.4/declarations/material-13.tsv) · [연산](../evidence/flutter/3.50.4/operations/material-13.tsv) | sdk26655 | sdk27832 | 1178 | 602 | 1178 | 1178 |
| [`painting-01`](../evidence/flutter/3.50.4/declarations/painting-01.tsv) · [연산](../evidence/flutter/3.50.4/operations/painting-01.tsv) | sdk27833 | sdk29382 | 1550 | 984 | 1516 | 1492 |
| [`painting-02`](../evidence/flutter/3.50.4/declarations/painting-02.tsv) · [연산](../evidence/flutter/3.50.4/operations/painting-02.tsv) | sdk29383 | sdk29584 | 202 | 128 | 202 | 202 |
| [`physics`](../evidence/flutter/3.50.4/declarations/physics.tsv) · [연산](../evidence/flutter/3.50.4/operations/physics.tsv) | sdk29585 | sdk29698 | 114 | 74 | 114 | 114 |
| [`rendering-01`](../evidence/flutter/3.50.4/declarations/rendering-01.tsv) · [연산](../evidence/flutter/3.50.4/operations/rendering-01.tsv) | sdk29699 | sdk31248 | 1550 | 1240 | 1550 | 1550 |
| [`rendering-02`](../evidence/flutter/3.50.4/declarations/rendering-02.tsv) · [연산](../evidence/flutter/3.50.4/operations/rendering-02.tsv) | sdk31249 | sdk32798 | 1550 | 1072 | 1550 | 1550 |
| [`rendering-03`](../evidence/flutter/3.50.4/declarations/rendering-03.tsv) · [연산](../evidence/flutter/3.50.4/operations/rendering-03.tsv) | sdk32799 | sdk33133 | 335 | 242 | 335 | 335 |
| [`scheduler`](../evidence/flutter/3.50.4/declarations/scheduler.tsv) · [연산](../evidence/flutter/3.50.4/operations/scheduler.tsv) | sdk33134 | sdk33238 | 105 | 76 | 105 | 105 |
| [`semantics`](../evidence/flutter/3.50.4/declarations/semantics.tsv) · [연산](../evidence/flutter/3.50.4/operations/semantics.tsv) | sdk33239 | sdk33935 | 697 | 499 | 697 | 697 |
| [`services-01`](../evidence/flutter/3.50.4/declarations/services-01.tsv) · [연산](../evidence/flutter/3.50.4/operations/services-01.tsv) | sdk33936 | sdk35485 | 1550 | 414 | 1547 | 1547 |
| [`services-02`](../evidence/flutter/3.50.4/declarations/services-02.tsv) · [연산](../evidence/flutter/3.50.4/operations/services-02.tsv) | sdk35486 | sdk36369 | 884 | 448 | 884 | 884 |
| [`web`](../evidence/flutter/3.50.4/declarations/web.tsv) · [연산](../evidence/flutter/3.50.4/operations/web.tsv) | sdk36370 | sdk36449 | 80 | 56 | 0 | 0 |
| [`widget_previews`](../evidence/flutter/3.50.4/declarations/widget_previews.tsv) · [연산](../evidence/flutter/3.50.4/operations/widget_previews.tsv) | sdk36450 | sdk36508 | 59 | 38 | 59 | 59 |
| [`widgets-01`](../evidence/flutter/3.50.4/declarations/widgets-01.tsv) · [연산](../evidence/flutter/3.50.4/operations/widgets-01.tsv) | sdk36509 | sdk38058 | 1550 | 900 | 1486 | 915 |
| [`widgets-02`](../evidence/flutter/3.50.4/declarations/widgets-02.tsv) · [연산](../evidence/flutter/3.50.4/operations/widgets-02.tsv) | sdk38059 | sdk39608 | 1550 | 916 | 1550 | 1549 |
| [`widgets-03`](../evidence/flutter/3.50.4/declarations/widgets-03.tsv) · [연산](../evidence/flutter/3.50.4/operations/widgets-03.tsv) | sdk39609 | sdk41158 | 1550 | 937 | 1550 | 1550 |
| [`widgets-04`](../evidence/flutter/3.50.4/declarations/widgets-04.tsv) · [연산](../evidence/flutter/3.50.4/operations/widgets-04.tsv) | sdk41159 | sdk42708 | 1550 | 933 | 1550 | 1550 |
| [`widgets-05`](../evidence/flutter/3.50.4/declarations/widgets-05.tsv) · [연산](../evidence/flutter/3.50.4/operations/widgets-05.tsv) | sdk42709 | sdk44258 | 1550 | 942 | 1550 | 1550 |
| [`widgets-06`](../evidence/flutter/3.50.4/declarations/widgets-06.tsv) · [연산](../evidence/flutter/3.50.4/operations/widgets-06.tsv) | sdk44259 | sdk45808 | 1550 | 1050 | 1550 | 1550 |
| [`widgets-07`](../evidence/flutter/3.50.4/declarations/widgets-07.tsv) · [연산](../evidence/flutter/3.50.4/operations/widgets-07.tsv) | sdk45809 | sdk47358 | 1550 | 920 | 1550 | 1550 |
| [`widgets-08`](../evidence/flutter/3.50.4/declarations/widgets-08.tsv) · [연산](../evidence/flutter/3.50.4/operations/widgets-08.tsv) | sdk47359 | sdk47664 | 306 | 179 | 306 | 306 |
| 합계 | sdk00001 | sdk47664 | 47664 | 20698 | 47463 | 46852 |
