[English](../en/flutter-fixtures.md) | [简体中文](../zh-CN/flutter-fixtures.md) | 한국어

# Flutter 입력별 검증 자료

[화면 영향에 따라 대조 선택](flutter-screen-effects.md) · [규칙과 주변 정보](flutter-screen-fields.md)

[간접 일치](flutter-fixture-joins.md) · [쓰기와 별칭](flutter-fixture-style.md) · [경로 474개](flutter-fixture-cases.md) · [추가 확인 431개](flutter-fixture-followup.md)

[dui `407ff46a8`](https://github.com/de-novo/dui/tree/407ff46a829cc8149581c5be4fab4f71f5559528) · [Flutter `3.50.4`](flutter-audit.md)

**표에서 검토할 예제를 찾는다.** [직접 변환되지 않는 경로 905개](flutter-declarations.md)를 스타일·콘텐츠·주변 조건 사례와 대조했다. `proves`에 이름이 있는 경로는 461개, 구조화한 입력으로만 나타난 경로는 13개, 다른 출발점이 필요한 경로는 431개다. 저장한 예제를 조사했다. 변환기, 앱과 테스트는 실행하지 않았다.

## 기록된 범위

[스타일](https://github.com/de-novo/dui/tree/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles), [콘텐츠](https://github.com/de-novo/dui/tree/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content)와 [주변 조건](https://github.com/de-novo/dui/tree/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings) 바로 아래 JSON 파일 83개를 확인한다. Flutter 플랫폼 또는 입력 접두사가 있는 파일 여덟 개를 선택한다. 파일 코드 뒤 번호는 첫 행을 하나로 센 위치다. `SM`은 플랫폼을 섞은 원본 행 번호 `782–1301`을 쓴다. 이 위치는 새 [시나리오 ID](flutter-scenario-index.md)에 포함하지 않는다.

| ID | 파일 | 사례 | 지정 위치 | 라벨 | 고유 | `unconverted` |
| --- | --- | --- | --- | --- | --- | --- |
| SC | [`native-surroundings/flutter.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter.json) | 316 | 352 | 352 | 344 | 298 |
| SE | [`native-surroundings/flutter-edit-scroll.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-edit-scroll.json) | 15 | 18 | 18 | 18 | 0 |
| SF | [`native-surroundings/flutter-font-settings.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-font-settings.json) | 166 | 166 | 166 | 166 | 0 |
| SP | [`native-surroundings/flutter-text-paint.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-surroundings/flutter-text-paint.json) | 3 | 3 | 3 | 3 | 0 |
| CC | [`native-content/flutter.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json) | 274 | 515 | 520 | 476 | 163 |
| CW | [`native-content/flutter-words.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter-words.json) | 43 | 120 | 120 | 120 | 0 |
| ST | [`native-styles/flutter.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/flutter.json) | 15 | 0 | 0 | 0 | 0 |
| SM | [`native-styles/samples.json`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-styles/samples.json) | 520 | 0 | 0 | 0 | 0 |
| — | 합계 | 1,352 | 1,174 | 1,179 | 1,126 | 461 |

저장한 JSON에서 `1,174`개 위치가 모두 해석된다. 주변 조건은 사례, 콘텐츠는 `widget`에서 시작한다. `/`로 나누고 사례 안의 배열 인덱스는 영부터 센다. 빈 경로는 위젯 전체를 고른다. [CC6](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L29)과 [CC61](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/fixtures/native-content/flutter.json#L304)의 두 위치는 빈 라벨 목록을 갖는다. 다섯 위치에 각각 이름 둘, 한 위치에 이름 셋이 있다. 위치별 라벨을 센 다음 전체 표기로 중복을 제거한다. 라벨이 있는 여섯 파일의 이름 집합은 서로 겹치지 않는다.

## 근거별 구분

| 기호 | 이 판본에서의 의미 |
| --- | --- |
| M | 한 사례에 지정한 라벨과 입력 표기가 모두 있다. 정확한 인자, 인스턴스와 출력을 확인한다. |
| D | 둘 다 있지만 서로 다른 사례에만 있다. 하나의 관측으로 합치지 않는다. |
| P | 정확한 입력 검색에서는 라벨만 있다. 중첩 값, 소유자, 다른 생성자나 파생 효과를 확인한다. |
| I | 입력만 있다. 전용 단언이 없어도 의존성으로 참여할 수 있다. |
| A | 둘 다 없지만 현재 조건에서 [별칭 대조](flutter-fixture-style.md)에 넣을 수 있는 표본이 있다. |
| – | 위 단서가 없다. 다른 테스트 코드, 생성 조합, SDK 호출과 원본 근거를 확인한다. |

## 스타일 등록 경로 대조

| 집합 | M | D | P | I | A | – | 합계 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `linked` | 238 | 0 | 0 | 346 | 1,947 | 37 | 2,568 |
| `bundles` | 0 | 0 | 0 | 17 | 0 | 201 | 218 |
| `noWrites` | 3 | 0 | 0 | 4 | 42 | 0 | 49 |
| `unconverted` | 393 | 3 | 65 | 13 | 0 | 431 | 905 |
| 전체 | 634 | 3 | 65 | 380 | 1,989 | 669 | 3,740 |

직접 변환되지 않는 표기 `905`개를 [사유](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native-inputs/flutter.v1.json#L6233)별로 나누면 다음과 같다. `218`개 [별도 규칙 경로](flutter-migration.md)는 이 안에 있다. 앞의 [묶음 경로](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/rules/input/native-inputs/flutter.v1.json#L5521) `218`개는 별개다.

| 집합 | M | D | P | I | A | – | 합계 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `surroundings` | 259 | 0 | 32 | 0 | 0 | 0 | 291 |
| `element` | 102 | 3 | 26 | 0 | 0 | 0 | 131 |
| `context` | 29 | 0 | 7 | 0 | 0 | 51 | 87 |
| `component` | 1 | 0 | 0 | 1 | 0 | 118 | 120 |
| `not-visual` | 1 | 0 | 0 | 12 | 0 | 262 | 275 |
| `resource` | 1 | 0 | 0 | 0 | 0 | 0 | 1 |

## 입력 검색 재현

1. [표기 3,740개 집합](flutter-model.md)을 만든다. 스타일 ID의 앞쪽 `Flutter/`를 제거한 뒤 정확한 문자열을 비교한다. 이름은 `proves`의 문자열 또는 배열 원소를 취한다. 타입 라벨과 그 밖의 이름도 보존한다. 이름 1,126개 중 702개가 등록 집합 안, 424개가 밖이다.
2. 스타일 사실과 표본의 `input`, 표본 `with`의 이름을 취한다. 주변 조건은 `facts`와 `around` 튜플의 첫 원소를 쓴다. 그 튜플 값, 스타일 값과 콘텐츠 `widget` 안에서 객체와 배열을 재귀적으로 따라간다. 명시한 `api` 문자열을 취하고, 문자열 `type` 뒤에 점을 찍어 해당 `arguments` 객체의 직접 키를 잇는다. 이름 있는 생성자 표기를 유지한다.
3. 이 입력 검색에서 `proves`, 예상 출력, 우연히 같은 문자열, 타입 없는 키와 생성기가 보탠 입력을 제외한다. 먼저 사례와 경로 쌍의 중복을 제거하고 같은 사례의 라벨을 연결한다. 입력 표기 1,739개 중 1,017개가 등록 집합 안, 722개가 밖이다. 바깥 이름도 화면에 영향을 줄 수 있다.
4. 남은 이름에서 [별칭 조건](flutter-fixture-style.md)을 확인한다. 나머지는 [다음 소스 검토](flutter-fixture-followup.md)에 남긴다. 테스트 코드에 직접 적은 입력, 모션 추적, 컨트롤 측정과 [호스트 아카이브](flutter-host-evidence.md)는 별도 근거로 다룬다.

## 검증 도구가 판단하는 범위

| 출처 | 대조 | 한계 |
| --- | --- | --- |
| [`CC` · `CW`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/input-proofs.test.mjs#L11) | 변환한 콘텐츠와 `gives`를 비교한다. [변환기](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/input-proofs.mjs#L22)는 스타일 콜백에서 빈 결과를 준다. [위치 테스트](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/input-proofs.test.mjs#L37)는 위치 존재와 비어 있지 않은 마지막 이름을 확인한다. | [위젯 전체](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/input-proofs.mjs#L65)는 컨트롤에서 표현할 자리나 자식 콘텐츠를 확인한다. [필드 대조](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/input-proofs.mjs#L79)에는 필드를 바꾸거나 없앤 뒤 표현 가능한 차이도 필요하다. 미해결 결과부터 확인한다. |
| [`SC` · `SE` · `SF` · `SP`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/surroundings.test.mjs#L10) | 스타일, 부분, 상태 또는 그리기 명령을 [다시 계산](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/surroundings-proofs.mjs#L37)하고 `gives`와 대조한다. 지정 위치를 [제거](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/surroundings-proofs.mjs#L66)한 뒤 차이가 필요하다. | 주변 의존성도 하나씩 제거한다. 빠지면 미해결 결과가 있어야 한다. 명령 변화만으로 픽셀을 검증할 수 없다. |
| [`ST`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/convert.test.mjs#L499) · [`SM`](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/scripts/platforms/native-samples.mjs#L348) | 순서가 있는 속성·값과 미해결 수를 대조하거나 표본의 부분을 선택한다. [Rust 테스트](https://github.com/de-novo/dui/blob/407ff46a829cc8149581c5be4fab4f71f5559528/crates/dui-core/tests/native_style_fixtures.rs#L55)는 저장한 모델 값을 검사한다. | 소스 최종값, 단위, 상태, 출력과 실제 CLI 연결을 독립적으로 검증한다. 재현 전에 [생략된 보조 입력](flutter-fixture-style.md)을 본다. |
