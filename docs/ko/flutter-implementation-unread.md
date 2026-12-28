[English](../en/flutter-implementation-unread.md) | [简体中文](../zh-CN/flutter-implementation-unread.md) | 한국어

# Flutter 최초 참조 경로가 비어 있는 입력

[본문 찾기](flutter-implementations.md) · [표 읽기](flutter-implementation-fields.md) · [매개변수 변화](flutter-implementation-types.md) · [참조 공백](flutter-implementation-unread.md) · [외부 재정의](flutter-implementation-samples.md) · [입력 효과 대조](flutter-implementation-effects.md) · [수신자 사례](flutter-implementation-cases.md) · [값 전달](flutter-handoffs.md)

[dui `d8a173e0b`](https://github.com/de-novo/dui/tree/d8a173e0b588cc468efc129f0e42ee36da15b3e4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`unread.tsv`](../evidence/flutter/3.50.4/implementations/unread.tsv)의 `2,176`개 행은 [첫 전달 검색](flutter-handoff-limits.md)에서 `usePath`가 비어 있었다. 선언은 `1,357`개지만 표시된 소유자 경로는 `1,351`개다. 원래 `input` 키를 유지한다. `shape` 및 본문 구간 `start`부터 `end`까지를 매개변수 위치인 `site`와 따로 본다. 직접 읽지 않는 선언도 호출자의 계약을 정할 수 있다.

## 위치마다 대표 판정 하나

| `status` | 수 | 다음에 확인할 근거 |
| --- | --- | --- |
| `body` | 1,076 | 다른 구현이 단언과 이름 기반 보조 코드 밖에서 대응 입력을 읽는다. 추상 세터 두 개도 포함한다. 수신자를 확인한다. |
| `copy` · `compare` · `debug` | 29 · 1 · 6 | 최선의 다른 경로가 [이름 기반 보조 코드](flutter-handoff-fields.md)다. 호출자와 결과가 제어하는 대상을 확인한다. |
| `assert` · `noRead` · `native` | 6 · 52 · 39 | 우선 일치가 단언 내부, 직접 읽기 없음 또는 네이티브 선언이다. 빌드 모드 한계를 정하기 전 다른 후보도 확인한다. |
| `upstream` · `upstreamEmpty` | 666 · 29 | 다른 구현을 찾지 못했으나 해당 인수가 상위 계약에도 있다. 뒤쪽은 빈 본문이다. `aligned`로 상위 순번을 따라간다. |
| `ownBody` · `empty` | 44 · 10 | 상위 위치나 다른 수신자 구현이 일치하지 않는다. [기본 본문별 사례](flutter-implementation-effects.md)를 검토한다. |
| `static` · `function` | 22 · 5 | 선택한 정적 또는 최상위 본문을 본다. 클래스 재정의로 대체 대상을 고를 수 없다. |
| `sampleOnly` | 19 | 대응 위치를 갖춘 [외부 예제 및 테스트 구현](flutter-implementation-samples.md)만 확인했다. |
| `baseField` · `storage` | 30 · 93 | 생성자가 필드에 저장한다. 첫 집합에는 상위 멤버 참조가 있다. 뒤쪽은 호출자와 외부 소비자를 확인한다. |
| `ignored` · `stub` | 1 · 1 | [`YearPicker.initialDate`와 입출력 컨텍스트 메뉴 자식](flutter-handoff-limits.md)은 한계가 다르다. |
| `excluded` | 47 | 모바일 단위 밖이다. 메서드 `34`개, 세터 `8`개, 생성자 `4`개, 함수 `1`개의 입력이다. |

## 하위 구현과 상위 계약의 근거

`alternatives`는 다른 선언이 선택된 수신자와 매개변수 쌍의 수다. `representative`와 `ordinal`을 [대체 경로 파일](flutter-implementations.md)에 맞춘다. `target`은 받는 매개변수, `refs`는 해당 위치의 직접 해석 참조 수다. `reader`, `site`, `role`, `exit`, `deferred`는 중첩 함수 경계 여부를 포함한 대표 참조 정보다. 대상 위치가 없으면 의존성 기록을 확인한다.

입력 `24,194`개 중 `9,175`개는 색인에 있는 인스턴스 메서드 또는 세터에 해당한다. `1,850`개에 대체 경로 `22,262`개가 있다. 그중 기존 참조 공백 `1,209`개에 경로 `12,453`개가 있다. 일반 본문, 필드 저장, 복사, 비교, 진단, 단언, 제외 단위, 미참조 대상, 네이티브, 의존성, 추상 진입점 순으로 찾는다. 이 순위는 점검할 소스를 찾는 데 쓰며 실제 수신자는 예측하지 않는다.

`783`개 위치에서 `overrides`는 상위 연결을 가리킨다. `aligned`에서 상위 위치까지 맞는 것은 `770`개다. 점 뒤 번호가 상위 순번이다. 예를 들어 틈이 있는 슬라이더의 추가 `additionalActiveTrackHeight`는 메서드 재정의가 있어도 상위 메서드의 대응 위치는 없다.

## 저장 필드를 게터로 추적

생성자 위치 `129`개 중 `124`개가 필드 `108`개에 연결된다. [`storage.tsv`](../evidence/flutter/3.50.4/implementations/storage.tsv)에는 위치 `30`개의 필드 `25`개에서 수신자와 입력 조합 `127`개를 기록했다. `fields`는 조합 수다. 참조마다 행이 반복되며 상위 게터에 해당 참조가 없으면 `noRead` 한 행을 둔다. `use` 전에 `relation`을 확인한다.

| `relation` | 조합 | 판정 |
| --- | --- | --- |
| `self` | 30 | 같은 수신자 타입이다. `29`개는 참조가 있고 `1`개는 없다. 실제 객체를 확인한다. |
| `derived` | 93 | 생성자 소유자는 이 수신자의 상위 타입이다. 실제로 이 인스턴스가 선택됐다는 근거가 필요하다. |
| `other` | 4 | 수신자 근거에서 제외한다. `LayoutBuilder`와 `SliverLayoutBuilder`가 저장 필드를 공유한다. 일부 대화상자 경로도 그렇다. |

제외 후 입력 위치 `25`개에는 일반 본문 참조가 있다. 나머지 `5`개는 진단이나 단언 근거만 있다. 콜백 연결 전에 [제약 타입을 비교한다](flutter-implementation-cases.md).
