[English](../en/flutter-declarations.md) | [简体中文](../zh-CN/flutter-declarations.md) | 한국어

# Flutter 선언과 실제 소유자

905개 경로를 [사례 근거](flutter-fixtures.md)로 따라간다. [라벨이나 입력이 있는 474개](flutter-fixture-cases.md)와 [SDK 추가 검토가 필요한 431개](flutter-fixture-followup.md)로 나뉜다.

[색인 대조](flutter-index.md)에서 API 페이지, 상속 읽기, 쓰기와 생성된 이름을 추적한다.

[값 검토](flutter-values.md)에서 다른 생성자로 연결되는 팩터리와 본문 없는 선언을 구분한다. 기타 선택 인자 8,304개 중 142개는 대상 생성자를 따라가며 127개는 구현을 확인해야 한다.

[e5bb9ca82](https://github.com/de-novo/dui/tree/e5bb9ca8248160234433312a6c603f4bb4cad820)에서 [매트릭스](../../rules/support-matrix.v1.json)의 Flutter 경로 3,740개 모두 소스 위치를 찾았다. 수신 타입 797개의 서로 다른 대상 3,678개로 이어진다. 경로는 쓰기 전용 멤버, 상속된 읽기 멤버 또는 정적 멤버를 가리킬 수 있다. 앱이 쓴 수신 타입과 실제로 읽는 멤버를 함께 보존한다.

## 대조 재현

[감사 스냅샷](flutter-audit.md), Flutter 3.50.4, Dart 3.14.4, analyzer 14.8.0을 사용한다. [워크스페이스 의존성](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock)과 배포본의 `sky_engine` 매핑으로 프레임워크 695개 파일과 `dart:ui` 19개 파일을 해석한다. 애너테이션을 포함한 선언 시작 위치와 파일로 연결한다. 공개 진입 라이브러리의 `exportNamespace`와 수신 타입의 `interfaceMembers`를 읽는다. 암시적 접근자는 필드까지 따라간다. 쓰기, 읽기, 명시적 생성자를 구별한다.

| 검사 | 결과 | 해석 |
|---|---|---|
| 소스 연결 | 35,266 + 12,398 = 47,664 | 선언과 인자 레코드. 연결 실패 없음. |
| 라이브러리 13개 + `dart:ui` | 6,572 → 2,974 | 내보내기 항목 → 고유 대상. 범위 안 2,945개, 의존성과 SDK 라이브러리 29개. |
| 내보낸 이름 또는 소유자 | 46,852 / 47,664 | 해당 이름 공간 밖에 812개가 있다. 타입 레코드 2,359개 중 91개, 생성자 2,132개 중 62개가 여기에 속한다. |
| 접근 제한 | 696 | 내보낸 선언 중 보호 표시만 595개, 테스트용 표시만 72개, 둘 다 29개다. 호출 라이브러리를 확인한다. |
| 쓰기 인자 | 571 | 멤버 쓰기 인자의 타입은 쓰기 레코드에 있다. 호출 인자 23,623개와 별개다. 554개는 소유자가 공개됐다. |

프레임워크 695개 파일은 [고정 리비전](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/pubspec.yaml)과 바이트 단위로 같았다. 오류 0개, 경고 247개였다. 배포본이 `dart:nativewrappers`를 `_empty.dart`로 연결해 `dart:ui`에 오류 237개가 남았다. 같은 Dart SDK의 `nativewrappers.dart`를 메모리에서만 연결한 별도 비교에서는 오류 0개였다. 내보내기, 멤버, 인자 레코드는 바이트 단위로 같았지만 상위 타입 목록 29개와 상위 생성자 대상 36개가 달라졌다. 원래 진단을 보존한다. 네이티브 연결과 기기 동작은 미확인이다.

## 읽기와 쓰기 경로

인스턴스 읽기를 먼저 찾고 없으면 쓰기, 그다음 정적 선언을 찾는다. 인스턴스 읽기 3,731개 중 308개는 공개 쓰기도 있다. 대입을 추적할 때 둘 다 보존한다.

| 접근 | 경로 | 근거 |
|---|---|---|
| 자체 읽기 | 3,645 | 필드 2,998개 + 읽기 접근자 647개 |
| 상속된 읽기 | 85 | 필드 35개 + 읽기 접근자 50개 |
| 확장 타입 | 1 | `rendering.BaselineOffset.offset` |
| 쓰기 전용 | 1 | `rendering.RenderTransform.transform` |
| 정적 | 8 | 필드 6개 + 읽기 접근자 2개 |

기존 간접 이름 80개는 상속된 읽기 79개와 확장 타입 표현 1개다. 자체 쓰기가 있는 이름 6개도 실제 읽기는 상속된다. [원호 트윈 3개](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/arc.dart)의 `begin`과 `end`는 `Tween`까지 추적한다. `painting.NetworkImage.scale`은 공개 인터페이스와 내부 구현 2개가 경로를 공유한다. 공개 비교에는 인터페이스만 넣는다.

## 호출자가 전달하는 값

Dart [3.12 이상](https://dart.dev/language/constructors)에서는 비공개 필드를 초기화하는 이름 있는 인자가 공개 이름으로 노출된다. 밑줄 표기 570개 중 539개가 호출 시 바뀌고 31개는 위치 인자다. 생성자 안에서 이름 또는 위치 순번으로 비교한다. 기존 경로 감사와의 대조에만 둘 다 분석기 이름을 쓴다. 일반 식별자의 밑줄을 일괄 삭제하지 않는다.

| 경로 결과 | 원문 표기 | 분석기 이름 | 같은 필드 확인 |
|---|---|---|---|
| 목적지 | 3,016 | 3,122 | 2,721 |
| `unconverted` | 886 | 1,052 | 701 |
| `bundles` | 308 | 311 | 212 |
| `noWrites` | 58 | 67 | 55 |
| 수신 경로 없음 | 8,700 | 8,416 | 6,013 |

마지막 열은 공개 소유자의 수신 멤버가 `this` 또는 `super` 연결 끝의 필드와 같은 경우다. 비공개 저장 필드와 공개 계산 접근자는 다를 수 있다. [`ColorScheme.primaryContainer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/color_scheme.dart)의 공개 이름에서 비공개 저장소와 접근자의 대체값까지 따라간다. 이름이 맞는 4,552개 중 내부 `NetworkImage` 인자 2개를 포함한 863개는 이 동일성 근거가 없다.

| 라이브러리 | 인자 | 목적지 | `unconverted` | `bundles` + `noWrites` | 경로 없음 | 경로 없음 중 비공개 소유자 |
| --- | --- | --- | --- | --- | --- | --- |
| animation | 92 | 0 | 5 | 0 | 87 | 0 |
| cupertino | 1014 | 273 | 60 | 17 | 664 | 0 |
| dart:ui | 393 | 2 | 93 | 0 | 298 | 0 |
| foundation | 239 | 0 | 7 | 0 | 232 | 6 |
| gestures | 485 | 0 | 12 | 0 | 473 | 0 |
| material | 5205 | 1997 | 482 | 282 | 2444 | 0 |
| painting | 416 | 70 | 118 | 5 | 223 | 8 |
| physics | 46 | 0 | 0 | 0 | 46 | 0 |
| rendering | 683 | 171 | 81 | 12 | 419 | 0 |
| scheduler | 3 | 0 | 0 | 0 | 3 | 0 |
| semantics | 145 | 0 | 0 | 0 | 145 | 0 |
| services | 258 | 11 | 17 | 0 | 230 | 0 |
| widget_previews | 14 | 0 | 0 | 0 | 14 | 0 |
| widgets | 3975 | 598 | 177 | 62 | 3138 | 192 |
| Σ | 12968 | 3122 | 1052 | 378 | 8416 | 206 |

8,416개 인자를 수신 경로로 묶으면 7,066개다. 필드 직접 초기화 4,389개, 상위 전달 2,436개, 기타 인자 1,591개다. 타입별로는 함수 1,128개, 열거형 547개, 기타 6,741개다. 시각 값을 추정하기 전에 생성 함수와 동작 콜백을 분리한다.

상위 전달 2,436개 중 283개가 등록된 필드에서 끝난다. 선언 소유자 기준 목적지 126개, 사유 126개, 묶음 15개, `noWrites` 16개다. 이 중 282개에서 수신 타입도 같은 필드를 읽는다. `DiagnosticableTreeNode.style`의 재정의는 별도 확인한다. 나머지 8,133개는 두 검사에서 등록 경로 미확인으로 둔다. 초기화 식, 팩터리, 콜백, 간접 읽기는 각각 근거가 더 필요하다.

## 인자 생략

먼저 `isRequired`를 본다. 선택 인자는 자체 기본식을 우선하고 없으면 `superConstructorParameter`를 따라 처음 지정된 기본식을 찾는다. null, 식 부재, 생성 후 유효값을 구분한다.

| 분류 | 호출 인자 | 생성자 인자 | 수신 경로 없는 생성자 인자 |
|---|---|---|---|
| 필수 | 10,130 | 2,479 | 1,981 |
| 자체 기본식 | 3,130 | 2,647 | 1,609 |
| 상속된 기본식 | 499 | 499 | 490 |
| 상위 전달, 암시적 null | 1,560 | 1,560 | 1,530 |
| 기타 선택 인자, 자체 기본식 없음 | 8,304 | 5,783 | 2,806 |

자체 기본식 3,130개와 상속 기본식 499개 모두 분석기가 상수 객체를 반환했다. 명시적 null은 `LongPressGestureRecognizer.postAcceptSlopTolerance` 1개다. 자체 기본식 중 95개는 상위 전달 인자에 있다. [`ListView.reverse`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart)는 false를 상속한다. `TextField.decoration`의 기본값은 객체다. 상수 타입이나 원문 표기만으로 테마 적용 결과는 알 수 없다.

## 사유가 있는 905개 경로의 후속 판단

[등록부](../../rules/input/native-inputs/flutter.v1.json)를 `separateRules` 및 [주변 조건 사례](../../fixtures/native-surroundings/flutter.json) 316개의 `proves` 이름과 정확히 대조했다. 두 근거 열은 겹친다. 등록과 사례 참조만 센다.

| 사유 | 경로 | `separateRules` | `proves` | 다음 근거 |
| --- | --- | --- | --- | --- |
| `surroundings` | 291 | 216 | 291 | 화면 여백과 하위 문맥으로 `SafeArea.top`을 해석한다. |
| `not-visual` | 275 | 0 | 0 | `Text.data`는 내용, `RenderBox.size`는 관측한 배치로 보존한다. |
| `element` | 131 | 0 | 0 | `Switch.materialTapTargetSize`를 바꿔 입력과 그리기 영역을 따로 잰다. |
| `component` | 120 | 0 | 0 | `Gradient.colors`를 정지점, 방향, 상위 그리기 정보와 묶는다. |
| `context` | 87 | 2 | 7 | `ShaderMask.shaderCallback`에는 실제 경계와 반환된 셰이더가 필요하다. |
| `resource` | 1 | 0 | 0 | `RenderImage.image`의 식별자, 디코딩, 프레임, 실패를 나눠 기록한다. |

별도 규칙 218개는 서로 다른 설정 63개를 사용한다. 모두 일치한 사례 이름 298개에 포함된다. 별도 규칙 밖 687개 중 80개도 해당 사례에 나오며 607개는 나오지 않는다. 별도 규칙 218개와 묶음 218개는 겹치지 않는다. 다른 내용, 그리기, 컨트롤 경로는 사례별로 확인한다. 여기서는 사례를 실행하지 않았다.

## 시나리오에 적용

- [C08](flutter-scenarios.md) · [`Switch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart)는 `value`와 null을 허용하는 `onChanged`를 모두 요구한다. 둘 다 스타일 경로가 없다. 콜백이 null이면 비활성화된다. 콜백 호출은 제안이므로 부모의 반영을 확인한다.
- C13 · [`TextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart)에는 `cursorWidth` 직접 연결이 있다. 컨트롤러에서 선택·조합 범위를 추적하고 `enabled`를 별도로 해석한 뒤 포커스된 편집 가능 커서를 비교한다.
- C20 · [`LinearProgressIndicator`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/progress_indicator.dart)는 `valueColor`를 상속한다. `trackGap`은 요소 사유에 속한다. `value`와 `semanticsValue`는 수신 경로가 없다. 시간을 고정해 null과 0을 따로 비교한다.

`completeStyleCount`는 null로 둔다. 이번 감사로 소스 식별자와 기본식을 확인했다. 값 변환, 가시 결과, 전환 검증에는 독립된 근거가 각각 필요하다.
