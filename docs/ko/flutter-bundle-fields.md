[English](../en/flutter-bundle-fields.md) | [简体中文](../zh-CN/flutter-bundle-fields.md) | 한국어

# Flutter 테마 근거표 읽기

[결과](flutter-bundles.md) · [화면 사례](flutter-bundle-cases.md) · [선택 규칙](flutter-bundle-controls.md) · [추가 UI 입력](flutter-bundle-extra.md)

[dui `cbc1b4b28`](https://github.com/de-novo/dui/tree/cbc1b4b280e4852ecb0be588dfd56065b34fcb37) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[등록표](flutter-registry-fields.md)의 `fr`, [기록](flutter-record-fields.md)의 `sdk`와 소스 위치, [구현 관계](flutter-implementation-fields.md)의 `im`, [입력 경로](flutter-handoff-fields.md)를 사용한다. 지역 ID는 이 탭 구분 표 `17`개(`27,434`행)에 한한다. 앞자리 0을 보존한다. 대시는 항목 없음이다. 경로, 타입, 소스, JSON을 제외한 목록은 쉼표로 구분한다.

| 자료 | 행 | 키와 해석 |
| --- | --- | --- |
| [`roots`](../evidence/flutter/3.50.4/bundles/roots.tsv) | 218 | `fr`. 원본·대상 타입, 중간 연산, 널 가능성, 부모와 수신자 후보. `paths`는 중첩 사용도 포함한다. `roots`, 범위와 출력 수는 이 시작점만 센다. |
| [`paths-01`](../evidence/flutter/3.50.4/bundles/paths-01.tsv) · [`paths-02`](../evidence/flutter/3.50.4/bundles/paths-02.tsv) | 7,000 + 4,618 | `fp`. `trail`과 `edges`를 순서대로 읽는다. `steps`는 접근법, `nullable`은 선언한 널 허용 입력이다. `relation`은 단계 누락, 대상 널 허용 순으로 표시한다. `route`와 `destinations`는 마지막 입력 기준이다. |
| [`fields`](../evidence/flutter/3.50.4/bundles/fields.tsv) | 3,145 | `fe`. 부모와 멤버. 중간 연산 전후의 `raw`와 `value` 게터를 등록 멤버와 대조한다. |
| [`owners`](../evidence/flutter/3.50.4/bundles/owners.tsv) · [`getters`](../evidence/flutter/3.50.4/bundles/getters.tsv) | 164 + 2,271 | `id`, `pg`. 시작점이나 구체 비교에 쓰인 타입과 관련 읽기만 포함한다. `fr`은 이름 일치, `reached`는 선언 공유다. `extra`는 별도 UI 확인을 가리킨다. |
| [`receivers`](../evidence/flutter/3.50.4/bundles/receivers.tsv) · [`overrides`](../evidence/flutter/3.50.4/bundles/overrides.tsv) | 165 + 2,332 | `fb`는 결과 타입·기대 소유자·구체 후보별 구분이다. `fr`로 필드를 연결한다. 같은 타입이 여러 비교에 참여할 수 있다. |
| [`resolvers`](../evidence/flutter/3.50.4/bundles/resolvers.tsv) | 78 | `fr`. 선언된 `resolve` 시그니처, 반환 타입, 등장 수와 직계 부모 수. |
| [`shared`](../evidence/flutter/3.50.4/bundles/shared.tsv) | 5,119 | 루트, 부위, 상태, 키가 같은 반복 그룹이다. `paths`는 모든 경로, `leaves`는 서로 다른 마지막 입력이다. 경로는 여러 속성에 등장할 수 있다. |
| [`states`](../evidence/flutter/3.50.4/bundles/states.tsv) · [`controls`](../evidence/flutter/3.50.4/bundles/controls.tsv) | 38 + 201 | 원래 상태와 정규화한 단어, 예시다. `qr`은 두 가정 중 하나에서 조회된 실제 [규칙 항목](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/control-parts.v1.json)을 연결한다. `holderLinks`와 `leafLinks`는 행별 경로 수다. |

| 자료 | 행 | 추가 UI 확인 |
| --- | --- | --- |
| [`extra`](../evidence/flutter/3.50.4/bundles/extra.tsv) · [`inputs`](../evidence/flutter/3.50.4/bundles/inputs.tsv) | 109 + 1,009 | `fm`. 추가 멤버 또는 생성자 입력 이름과 `FA` 사례다. 인자가 있는 생성자 `74`개에 걸쳐 `input`으로 연결한다. 이름, 저장 필드, 게터와 사용 근거를 구분한다. |
| [`secondary`](../evidence/flutter/3.50.4/bundles/secondary.tsv) | 843 | `fr` 또는 `fm`. 0부터 시작하는 [콘텐츠](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/content.v1.json), [동작](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/motion-inputs.v1.json), [문맥](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/native-surroundings.v1.json) 위치다. 앞의 두 표는 전체 경로 패턴, 문맥은 정확한 이름으로 비교한다. `first`와 `also`는 표 안의 순서다. |
| [`decoration`](../evidence/flutter/3.50.4/bundles/decoration.tsv) | 60 | 필드와 테마 데이터의 UI 게터 합집합이다. `read`는 `applyDefaults` 안의 테마 읽기만 가리킨다. |
| [`contrast`](../evidence/flutter/3.50.4/bundles/contrast.tsv) | 64 | `ftm`. 존재 비트, 환경, 순서가 있는 후보들이다. `selected`는 SDK 분기다. `forced`, `system`, `other`는 대응 도구의 강제 루트, 시스템 기본과 추가 색상 구성이다. `new`와 `usual`은 별도 기본값 근거가 필요하다. |

## 다시 확인하기

1. [Flutter 입력](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/rules/input/native-inputs/flutter.v1.json)의 각 `of`를 같은 한정 소유자의 등록 멤버에 연결한다. 순환을 검사하며 마지막 입력까지 내려간다. 마지막 입력부터 연결을 거꾸로 따라가도 `11,618`개 경로와 경로 안의 순서가 모두 같아야 한다. 집계와 개별 경로 수를 구분한다.
2. [고정 분석기 환경](flutter-registry-access.md)을 사용한다. 실제·연산 후·대상 게터와 연산 후 타입의 색인된 모바일 구체 하위 타입을 확인한다. 왼쪽이 원본이다. 비트열은 일치, 양방향 하위 타입, 양방향 엄격 대입, 널 제거 후 양방향 하위 타입, 왼쪽과 오른쪽의 널 허용 순이다. 각 쌍은 왼쪽에서 오른쪽 방향이 먼저다. 조회 누락에는 비트가 없다.
3. 선언·구현 ID, 생성자 저장, 규칙 패턴, 상태 어휘와 부위 키를 대조한다. 반복 그룹과 밝기 사례를 다시 계산한다. [같은 판본](flutter-registry.md)의 등록 접근 시그니처 `4,051`개가 모두 일치했다. 향후 관측에서 프로젝트별 재정의를 재확인한다.
