[English](../en/flutter-implementation-types.md) | [简体中文](../zh-CN/flutter-implementation-types.md) | 한국어

# Flutter 매개변수 식별, 기본값과 타입 축소

[본문 찾기](flutter-implementations.md) · [표 읽기](flutter-implementation-fields.md) · [매개변수 변화](flutter-implementation-types.md) · [참조 공백](flutter-implementation-unread.md) · [외부 재정의](flutter-implementation-samples.md) · [입력 효과 대조](flutter-implementation-effects.md) · [수신자 사례](flutter-implementation-cases.md) · [값 전달](flutter-handoffs.md)

[dui `d8a173e0b`](https://github.com/de-novo/dui/tree/d8a173e0b588cc468efc129f0e42ee36da15b3e4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[비교 파일](flutter-implementations.md)의 `fromMember`와 `toMember`로 시작한다. 표시된 함수 타입이 비슷해도 [이름과 위치 매개변수 규칙](https://dart.dev/language/functions)을 따른다. 각 실제 순번은 `parameters`에서 확인한다. 생성된 세터의 `site`는 필드다. 의존성 선언에는 로컬 매개변수 키가 없을 수 있다.

## 이름 또는 위치로 맞추기

| `pairing` | 행 | 근거 |
| --- | --- | --- |
| `aligned` | 9,660 | 위치 인수 `8,090`개와 이름 인수 `1,570`개의 이름과 순번이 같다. |
| `renamed` | 126 | 위치로 맞춘다. `ic01115`의 `Simulation.x`는 `time`, 선택된 메서드는 `timeInSeconds`를 쓴다. |
| `moved` | 68 | 이름으로 맞춘다. `ic00776`에서 `oldLayer`는 `3`에서 `4`로, `backdropId`는 `4`에서 `3`으로 이동한다. |
| `added` | 152 | 모두 선택 사항이다. 대상에서 이름 인수 `119`개와 위치 인수 `33`개를 추가한다. 기본값 적용 전에 대상의 생략 규칙을 확인한다. |
| `noTarget` | 1 | `ic01601`은 추상 소유자 세 개에서 `Diagnosticable.toString`과 `Object.toString`을 비교한다. 해당 `minLevel`은 미해결이다. 이 위치를 잃은 구체 수신자는 없었다. |

## 생략과 널 구분

연결된 `9,854`개 위치의 `nulls`와 `covariant`에는 플래그가 두 개씩 있다. 출발과 대상 순이다. `literalNull`은 Dart 널 타입에서 엄격한 대입 가능 여부를 검사한다. `83`쌍은 대상에서만, `42`쌍은 출발에서만 널을 허용한다. 후자 `42`쌍의 출발 타입은 `Object?` `39`개, `Size?` `2`개, `RenderObject?` `1`개다. 널 허용 매개변수라도 본문에서 널을 거부할 수 있다.

| `omission` | 쌍 | 선택한 선언 확인 |
| --- | --- | --- |
| `fixed` · `relaxed` | 8,715 · 22 | 양쪽 필수 또는 출발만 필수다. 후자의 `5`개에는 명시적 기본값이 생긴다. 호출자의 인터페이스에서 생략이 가능한지 확인한다. |
| `implied` · `sameSource` | 902 · 188 | 양쪽 모두 선택 사항이다. 명시적 기본값이 없거나 표기와 기록한 상수 정보가 같다. |
| `becameExplicit` · `becameImplicit` | 23 · 2 | 선택 위치의 명시적 기본값이 생기거나 사라진다. [범위 제한](flutter-implementation-cases.md)은 `ic07087`, 진단 최저 수준 생략은 `ic01611`과 `ic01612`를 확인한다. |
| `different` · `sameRoot` | 1 · 1 | `ic01609`는 `DiagnosticLevel.info`에서 `DiagnosticLevel.debug`로 바뀐다. `ic00909`는 라이브러리 접두사가 추가되지만 `ClipOp.intersect` 상수는 같다. |

## Dart 분석기로 비교

`via`는 직접 재정의, 상위 타입 수신자, 구체 조회, 타입 전용 조회를 기록한다. 중복될 수 있다. `functionChecks`는 대상 함수 타입이 출발의 하위 타입인지 먼저, 이어 반대 방향을 묻는다. 방향이 있는 `12,171`쌍 중 양쪽 통과 `10,168`개, 첫 번째만 `1,404`개, 두 번째만 `593`개, 둘 다 실패 `6`개다. 이는 [함수 타입 비교](https://dart.dev/language/type-system)다. [공변 재정의](https://dart.dev/language/extend)는 별도 인수 검사가 필요하다.

| 양방향 실패 | 확인할 축소와 확대 |
| --- | --- |
| `ic11086` | `AndroidViewController._sendCreateMessage`에서 필수 `Size?`가 `Size`로, `Future<void>`가 `Future<bool>`로 바뀐다. |
| `ic11433` · `ic11755` | `WindowScope`와 `MediaQuery`에서 `InheritedModel.updateShouldNotifyDependent`는 더 구체적인 모델과 더 넓은 `Set<Object>`를 받는다. |
| `ic04805` | `RenderObject.describeSemanticsClip`은 `RenderObject?`를 `RenderObject`로, `Rect?`를 `Rect`로 좁힌다. |
| `ic12087` · `ic12088` | 슬리버 자식 이동과 제거에서 자식을 `RenderBox`로 좁히고 위치 인수를 `int`에서 `Object`로 넓힌다. |

`positions.original`은 네 판정을 순서대로 담는다. 출발 매개변수에서 대상과 반대 방향으로 하위 타입을 확인한다. 엄격한 대입 검사로 두 방향을 반복한다. 제네릭 `48`쌍의 연결된 매개변수 `127`개는 분석기의 함수 타입 인스턴스화로 양쪽의 메서드 타입 변수를 한 번씩 공유해 비교했다. 두 치환 결과가 일치했다. 처음 비교 불가였던 `38`개 중 `35`개는 양방향, `3`개는 확대였다. `checked`의 합계는 양방향 `9,144`개, 축소 `603`개, 확대 `107`개다. 양방향인 `Future.whenComplete` 두 쌍은 표시 타입도 다르다. 분석기의 식별과 [실제 호출](flutter-handoff-cases.md)을 구분한다.
