[English](../en/flutter-implementations.md) | [简体中文](../zh-CN/flutter-implementations.md) | 한국어

# Flutter 수신자별 구현 찾기

[본문 찾기](flutter-implementations.md) · [표 읽기](flutter-implementation-fields.md) · [매개변수 변화](flutter-implementation-types.md) · [참조 공백](flutter-implementation-unread.md) · [외부 재정의](flutter-implementation-samples.md) · [입력 효과 대조](flutter-implementation-effects.md) · [수신자 사례](flutter-implementation-cases.md) · [값 전달](flutter-handoffs.md)

[dui `d8a173e0b`](https://github.com/de-novo/dui/tree/d8a173e0b588cc468efc129f0e42ee36da15b3e4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**매개변수 규칙을 적용하기 전에 수신자를 확인한다.** 같은 `handleEvent` 인터페이스는 일반적인 적중 검사 항목을 받는다. 박스와 슬리버에서 선택되는 메서드가 요구하는 항목 타입은 다르다. 정적으로 확인한 후보 경로다. 관측한 이벤트에는 실제 수신자와 적중 결과도 필요하다.

| 수신자 | 조회 | 인터페이스 | 선택된 선언 | 매개변수 2 |
| --- | --- | --- | --- | --- |
| `RenderFlex` [`sdk30254`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L365) | `lookups-07` | `im03749` [`sdk30908`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3975) | `im03748` [`sdk29892`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L3138) | `ic04731` · `BoxHitTestEntry` |
| `RenderSliverList` [`sdk32418`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_list.dart#L15) | `lookups-10` | `im03749` [`sdk30908`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3975) | `im05148` [`sdk32228`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1886) | `ic04733` · `SliverHitTestEntry` |

선택된 `im`을 `members`에서 찾는다. `positions`의 `ic` 행에서 두 번째 매개변수를 본다. 두 행 모두 `narrower`이고 공변성을 표시한다. [수신자 사례](flutter-implementation-cases.md)로 이벤트 전달을 검증한다. [값 경로](flutter-handoffs.md)가 없는 입력은 `unread`에서 시작해 다른 수신자나 저장 필드 참조부터 따라간다.

## 공용 근거

| 집합 | 행 | 파일 | 용도 |
| --- | --- | --- | --- |
| `unread` | 2,176 | [`unread.tsv`](../evidence/flutter/3.50.4/implementations/unread.tsv) | 사용 경로가 없는 입력별 판정. |
| `alternatives` | 22,262 | [`01`](../evidence/flutter/3.50.4/implementations/alternatives-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/alternatives-02.tsv) · [`03`](../evidence/flutter/3.50.4/implementations/alternatives-03.tsv) | 기존 일치 입력을 포함한 다른 구현의 공개 매개변수 대응. |
| `storage` | 401 | [`storage.tsv`](../evidence/flutter/3.50.4/implementations/storage.tsv) | 생성자 위치 `30`개의 필드 후보와 상위 사용처 전체. |
| `samples` | 4,449 | [`samples.tsv`](../evidence/flutter/3.50.4/implementations/samples.tsv) | 예제와 테스트의 구체 메서드 매개변수. |
| `owners` | 3,918 | [`owners.tsv`](../evidence/flutter/3.50.4/implementations/owners.tsv) | 비공개 타입을 포함한 SDK 인터페이스 소유자. |
| `lookups` | 138,948 | [`01`](../evidence/flutter/3.50.4/implementations/lookups-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/lookups-02.tsv) · [`03`](../evidence/flutter/3.50.4/implementations/lookups-03.tsv) · [`04`](../evidence/flutter/3.50.4/implementations/lookups-04.tsv) · [`05`](../evidence/flutter/3.50.4/implementations/lookups-05.tsv) · [`06`](../evidence/flutter/3.50.4/implementations/lookups-06.tsv) · [`07`](../evidence/flutter/3.50.4/implementations/lookups-07.tsv) · [`08`](../evidence/flutter/3.50.4/implementations/lookups-08.tsv) · [`09`](../evidence/flutter/3.50.4/implementations/lookups-09.tsv) · [`10`](../evidence/flutter/3.50.4/implementations/lookups-10.tsv) · [`11`](../evidence/flutter/3.50.4/implementations/lookups-11.tsv) · [`12`](../evidence/flutter/3.50.4/implementations/lookups-12.tsv) · [`13`](../evidence/flutter/3.50.4/implementations/lookups-13.tsv) · [`14`](../evidence/flutter/3.50.4/implementations/lookups-14.tsv) · [`15`](../evidence/flutter/3.50.4/implementations/lookups-15.tsv) · [`16`](../evidence/flutter/3.50.4/implementations/lookups-16.tsv) | 인터페이스, 상속한 구현 후보와 분석기 조회. |
| `members` | 38,904 | [`01`](../evidence/flutter/3.50.4/implementations/members-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/members-02.tsv) · [`03`](../evidence/flutter/3.50.4/implementations/members-03.tsv) · [`04`](../evidence/flutter/3.50.4/implementations/members-04.tsv) · [`05`](../evidence/flutter/3.50.4/implementations/members-05.tsv) | 선언, 접근 방향과 타입 치환 후 함수 타입. |
| `parameters` | 22,351 | [`01`](../evidence/flutter/3.50.4/implementations/parameters-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/parameters-02.tsv) · [`03`](../evidence/flutter/3.50.4/implementations/parameters-03.tsv) | 해당 멤버의 매개변수 위치와 생성된 세터. |
| `overrides` | 10,142 | [`01`](../evidence/flutter/3.50.4/implementations/overrides-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/overrides-02.tsv) | 중복을 유지한 직접 재정의 근거. |
| `routes` | 101,578 | [`01`](../evidence/flutter/3.50.4/implementations/routes-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/routes-02.tsv) · [`03`](../evidence/flutter/3.50.4/implementations/routes-03.tsv) · [`04`](../evidence/flutter/3.50.4/implementations/routes-04.tsv) · [`05`](../evidence/flutter/3.50.4/implementations/routes-05.tsv) · [`06`](../evidence/flutter/3.50.4/implementations/routes-06.tsv) · [`07`](../evidence/flutter/3.50.4/implementations/routes-07.tsv) · [`08`](../evidence/flutter/3.50.4/implementations/routes-08.tsv) · [`09`](../evidence/flutter/3.50.4/implementations/routes-09.tsv) · [`10`](../evidence/flutter/3.50.4/implementations/routes-10.tsv) · [`11`](../evidence/flutter/3.50.4/implementations/routes-11.tsv) · [`12`](../evidence/flutter/3.50.4/implementations/routes-12.tsv) | 구체 수신자에서 확인한 상위 선언. |
| `comparisons` | 12,171 | [`01`](../evidence/flutter/3.50.4/implementations/comparisons-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/comparisons-02.tsv) | 방향이 있는 함수 타입 비교. |
| `positions` | 10,007 | [`01`](../evidence/flutter/3.50.4/implementations/positions-01.tsv) · [`02`](../evidence/flutter/3.50.4/implementations/positions-02.tsv) | 연결, 추가 및 미일치 매개변수. |
| `more-targets` | 48 | [`more-targets.tsv`](../evidence/flutter/3.50.4/implementations/more-targets.tsv) | 추가 외부 식별자. |
| `more-sources` | 9 | [`more-sources.tsv`](../evidence/flutter/3.50.4/implementations/more-sources.tsv) | 추가 Dart 소스. |

## 후보를 제시할 수 있는 조회

소유자 `3,918`개 중 비추상 클래스는 `3,107`개, 열거형은 `303`개다. 추상 클래스 `377`개, 믹스인 `105`개, 확장 타입 `26`개는 타입 컨텍스트로 보존한다. 그 `18,514`개 행의 상태는 `typeOnly`다. 구체 타입 `3,410`개에는 비공개 소유자까지 포함해 인스턴스 조회 `120,434`개가 있다. 아래 두 열은 멤버 공개 범위를 기준으로 나눈다.

| `status` | 공개 | 비공개 | 해석 |
| --- | --- | --- | --- |
| `local` | 22,614 | 8,945 | 동일한 멤버 기록과 소유자. |
| `inherited` | 63,623 | 24,690 | 다른 소유자에서 온 동일한 멤버 기록. |
| `other` | 204 | 0 | 조회 결과가 다른 선언이다. 매개변수와 본문 변화를 확인한다. |
| `abstract` | 19 | 0 | 분석기가 추상 대상을 반환한다. [누락 메서드 처리](flutter-implementation-cases.md)를 확인한다. |
| `noLookup` | 0 | 339 | 비공개 이름만 있다. `303`개는 열거형 이름 필드, `36`개는 다른 소유자다. 미해결로 유지한다. |
| 합계 | 86,460 | 33,974 | [내보내기 여부](flutter-access-paths.md)는 별도 확인한다. |

조회 차이 `204`개는 소유자 `181`개에 걸쳐 메서드 `189`개, 게터 `11`개, 세터 `4`개다. 모두 상속된 구현을 고른다. `157`개는 `handleEvent`로, 박스 경로 `119`개와 슬리버 경로 `38`개다. 조회 식별자를 센 수치다. 실행된 경로, 스타일 변환이나 그리기 성공은 확인하지 않았다.
