[English](../en/flutter-branches.md) | [简体中文](../zh-CN/flutter-branches.md) | 한국어

# Flutter 소스 분기와 입력

[호출 사이의 입력 전달](flutter-handoffs.md)과 [이전 수신자 대조](flutter-handoff-cases.md)를 확인한다.

[분기 탐색](flutter-branches.md) · [표 읽기](flutter-branch-fields.md) · [값별 경로](flutter-switches.md) · [유한 도메인 사례](flutter-branch-finite.md) · [그 밖의 패턴](flutter-branch-open.md) · [재현 절차](flutter-branch-runs.md) · [검사](flutter-guards.md)

[dui `096a34a4b`](https://github.com/de-novo/dui/tree/096a34a4b8012a86056bde36c13030c4a744c2d3) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**상태에 이름을 붙이기 전에 값의 경로를 확인한다.** [`ListTile`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L975)에 정렬을 지정하면 테마 기본값을 읽는 두 단계를 건너뛸 수 있다. `titleHeight`를 고정해도 높이에 따라 규칙이 달라진다. 어떤 규칙을 선택했는지만으로 실제 그린 위치를 알 수 없다.

1. [입력표](../evidence/flutter/3.50.4/branches/inputs.tsv)에서 `sdk22468.36`처럼 [매개변수 키](flutter-input-paths.md) 전체를 찾는다. `titleAlignment`의 직접 참조는 없다. 연결된 필드 `sdk22541`은 [`cb17160`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L975) 및 [`cb17161`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L975)에서 나타난다.
2. `orNull` 두 구간을 안에서 밖으로 읽는다. 위젯과 타일 테마에 값이 모두 없을 때만 [`cb17162`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L977)에서 `useMaterial3`로 선택한다. 정렬 결과를 [`cb17071`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L137)까지 추적한다. `titleHeight`에 대한 [`cb17074`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L153)의 조건은 `72.0` 초과다.
3. 세 입력 후보를 하나씩 바꾼다. [`cb17080`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/list_tile.dart#L430)의 `isThreeLine` 및 `subtitle` 검사는 별도 전제 조건이다. [재현](flutter-branch-runs.md)할 때 배치 후 실제 높이와 자식 위치를 기록한다.

## 자료 찾기

| 표 | 행 | 파일 | 용도 |
| --- | --- | --- | --- |
| `controls` | 56,240 | [`01`](../evidence/flutter/3.50.4/branches/controls-01.tsv) · [`02`](../evidence/flutter/3.50.4/branches/controls-02.tsv) · [`03`](../evidence/flutter/3.50.4/branches/controls-03.tsv) · [`04`](../evidence/flutter/3.50.4/branches/controls-04.tsv) · [`05`](../evidence/flutter/3.50.4/branches/controls-05.tsv) · [`06`](../evidence/flutter/3.50.4/branches/controls-06.tsv) | 선언이나 위치로 `cb`를 찾는다. |
| `expressions` | 45,231 | [`01`](../evidence/flutter/3.50.4/branches/expressions-01.tsv) · [`02`](../evidence/flutter/3.50.4/branches/expressions-02.tsv) · [`03`](../evidence/flutter/3.50.4/branches/expressions-03.tsv) · [`04`](../evidence/flutter/3.50.4/branches/expressions-04.tsv) · [`05`](../evidence/flutter/3.50.4/branches/expressions-05.tsv) | [검사표](flutter-guard-fields.md) 외에 추가된 `cp` 구간. |
| `atoms` | 44,953 | [`01`](../evidence/flutter/3.50.4/branches/atoms-01.tsv) · [`02`](../evidence/flutter/3.50.4/branches/atoms-02.tsv) · [`03`](../evidence/flutter/3.50.4/branches/atoms-03.tsv) · [`04`](../evidence/flutter/3.50.4/branches/atoms-04.tsv) · [`05`](../evidence/flutter/3.50.4/branches/atoms-05.tsv) | 추가 `ca` 피연산자와 비교. |
| `inputs` | 24,194 | [`inputs.tsv`](../evidence/flutter/3.50.4/branches/inputs.tsv) | 직접 일치와 [필드](flutter-widget-roles.md)를 거치는 후보. |
| `numbers` | 1,713 | [`numbers.tsv`](../evidence/flutter/3.50.4/branches/numbers.tsv) | 추가 수치 대조군. |
| `selectors` | 1,301 | [`selectors.tsv`](../evidence/flutter/3.50.4/branches/selectors.tsv) | 모든 `switch` 및 패턴 `if`의 대상. |
| `arms` | 4,482 | [`arms.tsv`](../evidence/flutter/3.50.4/branches/arms.tsv) | 패턴, 추가 조건과 본문 순서. |
| `choices` | 4,091 | [`choices.tsv`](../evidence/flutter/3.50.4/branches/choices.tsv) | 유한 도메인의 [경로 후보](flutter-switches.md). |
| `variants` | 362 | [`variants.tsv`](../evidence/flutter/3.50.4/branches/variants.tsv) | [기존 표](flutter-input-defaults.md) 밖의 상수. |
| `relations` | 27 | [`relations.tsv`](../evidence/flutter/3.50.4/branches/relations.tsv) | 소스 순서의 관계 패턴. |

## 집계 범위의 변화

기존 `21,755`건은 바깥 선언, 위치, 종류, 대상 표현식과 중복 횟수까지 일치한다. 일반 `if` 문 `12,573`건, 조건식 `3,326`건과 `??` 연산 `5,856`건이다. 확장한 표에는 `34,485`건을 추가했다. 피연산자, 각 분기, 중첩 조건과 지역 호출을 별도로 센다. 이 수를 곱해 화면 수, 상태 전이나 지원 범위를 계산하지 않는다.

고정한 단위 `714`개 중 `618`개에 걸쳐 선언 `12,075`개를 기록했다. 이 중 `5,813`개에 공개 소스 ID가 있다. [모바일 파일 필터](flutter-mobile-scope.md)에는 `610`개 단위의 `56,110`건이 남는다. 기존 집계와 겹치는 `21,710`건을 포함한다. 필터 밖 `130`건은 수량 대조용이다. 파일 포함 여부로 실행 운영체제를 확정할 수 없다.

고정된 소스를 [Dart 분기](https://dart.dev/language/branches)와 [연산 순서](https://dart.dev/language/operators)에 따라 읽는다. [표 설명](flutter-branch-fields.md)에 인식한 구문과 제외 범위를 명시했다. 정적 조사이며 빌드, 앱 코드, 대상 테스트를 실행하지 않았다. 구체적인 결과는 모두 `unverified`다.
