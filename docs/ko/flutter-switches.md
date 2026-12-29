[English](../en/flutter-switches.md) | [简体中文](../zh-CN/flutter-switches.md) | 한국어

# Flutter 값별 패턴 선택

[분기 탐색](flutter-branches.md) · [표 읽기](flutter-branch-fields.md) · [값별 경로](flutter-switches.md) · [유한 도메인 사례](flutter-branch-finite.md) · [그 밖의 패턴](flutter-branch-open.md) · [재현 절차](flutter-branch-runs.md) · [검사](flutter-guards.md)

[dui `096a34a4b`](https://github.com/de-novo/dui/tree/096a34a4b8012a86056bde36c13030c4a744c2d3) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`selectors.tsv`](../evidence/flutter/3.50.4/branches/selectors.tsv) · [`arms.tsv`](../evidence/flutter/3.50.4/branches/arms.tsv) · [`choices.tsv`](../evidence/flutter/3.50.4/branches/choices.tsv) · [`variants.tsv`](../evidence/flutter/3.50.4/branches/variants.tsv) · [`relations.tsv`](../evidence/flutter/3.50.4/branches/relations.tsv)

스위치 대상 `1,253`개 중 `1,089`개는 선언 타입으로 검사할 유한 집합을 정할 수 있다. 가상 입력 `4,083`개를 열거했다. `3,970`개는 처음 일치한 패턴이 직접 목적지를 정하고 `76`개는 앞선 패턴이 모두 실패해 기본 분기로 간다. `37`개는 추가 조건이 결과를 바꿀 수 있다. [유한 도메인 사례](flutter-branch-finite.md)에 조건을 바꾸는 방법을 적었다. 타입에 속해도 해당 위치에서는 도달할 수 없는 값이 있다.

| `family` | `switch` | `switchValue` | 분기 | 유한 위치 | `direct` | `default` | `guard` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `public` | 488 | 469 | 3,320 | 957 | 3,476 | 29 | 22 |
| `other` | 48 | 39 | 300 | 87 | 288 | 24 | 7 |
| `external` | 2 | 1 | 11 | 3 | 11 | 0 | 0 |
| `bool` | 6 | 11 | 41 | 17 | 35 | 2 | 4 |
| `record` | 5 | 43 | 201 | 25 | 160 | 21 | 4 |
| `source` | 53 | 88 | 561 | 0 | — | — | — |
| 합계 | 602 | 651 | 4,434 | 1,089 | 3,970 | 76 | 37 |

`public`은 기존 [열거값 목록](flutter-input-defaults.md)의 타입 중 스위치가 쓰는 `142`개, `other`는 추가 열거형 중 쓰이는 `52`개, `external`은 의존 타입 세 개다. 추가 `variants.tsv`는 첫 목록 밖의 SDK 열거형 `79`개 전체의 상수 `351`개와 의존 상수 `11`개를 보존한다. 기존 상수 `911`개를 합쳐 `1,273`개다. 내부 소유자의 공개 이름이 외부로 노출된다는 보장은 없다.

[외부 출처](../evidence/flutter/3.50.4/external-sources.tsv)의 `d01`은 Dart, `d12`는 `listen`이다. `web`은 로컬 SDK의 `sky_engine/lib/ui_web/ui_web/browser_detection.dart`만 가리킨다. 모바일에서는 [`cb05927`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/_platform_web.dart#L51)과 [`cb26609`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_web.dart#L169)를 제외한다. 선택 `9`개와 분기 `9`개에 해당한다. 별도 패키지는 [패키지 비교](flutter-packages.md)를 따른다.

## 경로 읽기

| 키 | 규칙 |
| --- | --- |
| `selectors.tsv` · `subject` · `target` · `nullable` | `subject`로 표현식에 연결한다. 열거형은 식별자로 찾고 위치 기반 [레코드](https://dart.dev/language/records)의 각 성분을 보존하며 널 허용 위치에 `null`을 추가한다. `values`가 영이면 여기서는 열거하지 않았다. |
| `arms.tsv` · `selector` · `ordinal` · `pattern` | 소스 순서대로 본다. `any`는 논리합, `record`는 모든 위치의 일치, `some`은 널이 아닌 값이 필요하다. `v`는 원시 값이다. `literal`, `binding` 등 위치가 붙은 항목은 소스를 확인한다. 내부 검사는 `forms`와 `bindings`를 참조한다. |
| `guard` · `labels` · `empty` · `fallback` | 스위치 추가 조건 `55`개와 패턴 `if` 추가 조건 `5`개는 `cp`를 가리킨다. 명시적 문장 라벨 네 개는 별도 이동을 확인한다. `fallback`은 기본 라벨 `38`개와 조건 및 타입이 없는 와일드카드 `85`개다. |
| `destination` · `first` · `second` | 빈 라벨 `920`개 중 `871`개는 다음 본문을 공유하고 `49`개는 `end`로 간다. 목적지의 첫 위치를 사용한다. 본문에서 다른 곳으로 이동하거나 일찍 끝날 수 있다. |
| `choices.tsv` · `slot` · `identity` · `value` | 한 행은 타입이 있는 값 하나 또는 순서가 있는 튜플이다. `slot`은 해당 선택식 안에서만 쓴다. 열거형 선언 순서는 해당 열거값 파일의 `ordinal`을 본다. |
| `resolution` · `candidates` | `arm:mode:destination`을 순서대로 본다. 조건이 거짓이면 다음 후보로 간다. 빈 라벨이 일치하면 다음 라벨을 검사하지 않고 본문을 공유한다. `pass`는 조건문 다음으로 진행한다. |

패턴 조건문 `48`개는 문장 `38`개와 컬렉션 요소 `10`개다. [`cb03454`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/menu_anchor.dart#L636)와 [`cb03455`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/menu_anchor.dart#L660)에 각각 [애니메이션 상태](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation.dart#L22) `4`개씩 `8`행을 추가한다. 역방향 진행 또는 닫힘 상태에서 닫기 요청은 조기 반환한다. 완료 또는 정방향 진행 상태에서 열기 요청도 조기 반환한다. 나머지 조건문 `46`개와 레코드 `23`개를 포함한 열린 스위치 대상 `164`개는 [소스 점검](flutter-branch-open.md)으로 남긴다.

## 독립 대조

동일한 [분석 구성](flutter-decisions.md)으로 단위 `714`개의 식별자를 확인했다. 패턴 순회에서 오류 `0`건, 경고 `247`건, 정보 `877`건이 나왔다. 표를 다시 읽어 모든 유한 도메인을 복원하고 각 [패턴](https://dart.dev/language/pattern-types)을 맞춰 후보 목록 `4,091`개와 추가 조건 참조를 점검했다. 같은 소스 자료의 전사와 연결을 확인했으며 실제 실행을 독립 검증하지는 못한다.

[플랫폼 분석](flutter-platform-choices.md)은 `156`곳의 분기 `834`개를 따로 기록했다. 널 허용 사례 하나를 포함해 `937`개 값의 소스 목적지가 두 조사에서 모두 일치했다. Android와 iOS는 `107`곳에서 갈라지고 `49`곳에서 본문을 공유한다. 두 집단 모두 호스트 대조가 필요하다.
