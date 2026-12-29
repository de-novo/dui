[English](../en/flutter-input-defaults.md) | [简体中文](../zh-CN/flutter-input-defaults.md) | 한국어

# Flutter 생략, 기본값과 널

[위치 조회](flutter-input-paths.md) · [값 확인](flutter-input-probes.md) · [단언](flutter-checks.md) · [생략한 인수와 수신자 선택](flutter-omitted-inputs.md)

[dui `756beee0e`](https://github.com/de-novo/dui/tree/756beee0ef1d747d103c7885ea95736e0f1b4133) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

먼저 호출자가 줄 수 있는 값을 결정한다. 실제 기본값 출처, 받는 생성자나 재정의, 입력을 읽는 분기와 환경 조회를 차례로 추적한다. 인자 기본값만으로 렌더링 최종값을 확정할 수 없다.

## 호출 경계

| 구분 | 위치 | 생성자 | 널 허용 | 비교할 사항 |
| --- | --- | --- | --- | --- |
| `required` | 10701 | 2479 | 1133 | 생략을 거부한다. 선언 타입이 허용하는 위치에서만 명시적 널을 시험한다. |
| `local` | 3130 | 2647 | 117 | 로컬 상수를 쓴다. 같은 값을 명시한 경우와 다른 유효 값을 비교한다. |
| `super-default` | 499 | 499 | 15 | 상수를 제공하는 상위 선언을 따라가고 호출 시 다른 값을 명시한다. |
| `super-null` | 1560 | 1560 | 1560 | 표현식이 없는 상위 인자를 추적한다. 이후 널 분기를 비교한다. |
| `target-default` | 47 | 47 | 1 | 타입 치환 후 리디렉션 대상과 유효 상수를 확인한다. |
| `target-null` | 95 | 95 | 92 | 생략 시 대상이 널을 받는다. 널을 명시하기 전에 공개 타입을 다시 확인한다. |
| `implicit` | 8035 | 5641 | 8035 | 여기에 제공 표현식이 없는 선택 인자다. 본문에서 널을 어떻게 처리하는지 추적한다. |
| `no-body` | 127 | 0 | 98 | 추상 또는 외부 메서드에 표현식이 없다. 실제 구현을 확인한 후 기본값을 정한다. |

`required`와 `literalNull`은 독립적이다. 엄격한 [Dart 널 검사](https://dart.dev/null-safety/understanding-null-safety) 결과와 해당 선언의 하위 타입 검사 결과가 모든 행에서 일치한다. `yes`인 11,051개에는 필수 입력 1,133개가 포함된다. `no`는 13,069개다. 다음 두 결과도 선언 위치에서 널 리터럴을 거부한다.

- `generic`은 73개다. 실제 타입 인자를 치환하고 다시 검사한다. 널 가능성이 있는 타입 매개변수가 모든 구체화에서 널을 허용한다고 보장할 수 없다.
- `representation`은 [`BaselineOffset.minOf`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L1008)인 `sdk29855.1`이다. [확장 타입](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L985)이 `double?`을 감싼다. 기준선이 없으면 `BaselineOffset.noBaseline`을 넘겨 시험한다. 널 리터럴은 이 시그니처에 맞지 않는다.

## 생략한 입력 추적

`defaultSource`는 표현식 제공 위치다. `defaultID`로 [상수 표](../evidence/flutter/3.50.4/default-values.tsv)를 찾고 `value`에서 요약을 본다. 리디렉션된 입력 206개에는 명명 인자명 또는 위치 순서와 제네릭 치환에 따른 수신자를 `redirect`, `targetType`과 `targetNull`로 적었다. 이 중 64개가 필수다. 입력 3개에서만 호출자와 대상의 널 검사가 다르다.

| 호출과 키 | 판단과 대조 |
| --- | --- |
| [`AlertDialog.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L508) · `sdk11277.23` | `insetPadding`을 생략하거나 `EdgeInsets`를 준다. [대상](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dialog.dart#L983)에서만 `EdgeInsets?`를 받는다. 생략을 명시적 널로 바꾸지 않는다. |
| [`SearchAnchor.bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L210) · `sdk25162.35` · `sdk25162.36` | `searchController`와 `textCapitalization`을 각각 비교한다. 둘 다 [대상](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L1259)에서만 널을 받는다. |
| [`Key.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart#L44) · `sdk06509.1` | `ValueKey<String>`이 대상 입력을 `String`으로 고정한다. 무제약 타입 매개변수로 바꾸면 제약이 사라진다. |
| [`CupertinoDialogRoute.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/route.dart#L1475) · `sdk05116.3` | [상속한](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2597) `barrierDismissible`은 `true`다. 명시적 `false`와 비교한다. 차단막 상호작용은 따로 검증한다. |
| [`TextField.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L291) · `sdk26699.38` | `cursorWidth`는 `dv121`인 로컬 `2.0`을 쓴다. 너비를 바꾸기 전에 배율과 포커스를 고정하고 명시적 `2.0`과 비교한다. |
| [`LongPressGestureRecognizer.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/long_press.dart#L283) · `sdk07381.2` | `postAcceptSlopTolerance`에는 유일한 명시적 널 상수 `dv168`이 있다. 생략 결과와 명시적 널이 같아도 출처 표현식을 유지한다. |
| [`DiagnosticsSerializationDelegate.copyWith`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3649) · `sdk06504.1` | 선택 인자 `subtreeDepth`는 널을 거부한다. 추상 시그니처에 표현식이 없다. [생성자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/diagnostics.dart#L3655)의 값을 빌리지 않는다. |

## 상수 해석

분석기가 서로 다른 제공 위치 3,145개의 상수로 입력 3,676개의 값을 확인했다. 각 타입은 수신 선언에 대입할 수 있었다. 의존 단언과 실행 시 소비 여부는 별도다. 출처와 상수 요약을 묶은 476개 기록은 이 판본에 한정한다.

- `id`, `kind`, `type`과 `typeSource`를 함께 본다. 접두사 `v:`는 표시 데이터다. 대괄호 안에 위치 값과 `key=value` 형태의 명명 값을 차례로 적는다. 문자열은 JSON으로 인용한다. `construction`은 일부 이름 참조의 구성 요약이다. 객체 내부는 생략한다.
- `reference`는 확인된 직접 심벌이다. `origins`에 중첩 참조까지 남긴다. `dv019`와 `dv310`의 색 표시는 같고 첫 기록에만 중첩 상수가 있다. `dv325`와 `dv344`의 비공개 배율 타입은 선언 위치가 다르다.
- 열거형 기본값 706개 모두 `enumTarget`으로 [항목 ID](../evidence/flutter/3.50.4/variants.tsv)를 찾는다. 요약 140개가 항목 139개를 선택한다. [이름 있는 기본값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L1278) 두 개는 일반 경로 탐색의 `parentScope`와 방향 탐색의 `stop`으로 이어진다.
- `uses`는 입력 수, `sourceCount`는 그룹 안의 제공 위치 수, `sample`은 한 제공 위치다. 특정 입력은 자체 출처로 확인한다. 이후 대체값, 테마, 상호작용과 그리기 결과는 독립 관측까지 `unverified`다.
