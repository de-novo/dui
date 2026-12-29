[English](../en/flutter-registry-writes.md) | [简体中文](../zh-CN/flutter-registry-writes.md) | 한국어

# Flutter 정의와 분기별 모델 쓰기

[등록 입력](flutter-registry.md) · [표 사용법](flutter-registry-fields.md) · [읽기와 쓰기](flutter-registry-access.md) · [필드 경로](flutter-registry-storage.md) · [타입 변경](flutter-registry-values.md) · [대조 절차](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`receivers`](../evidence/flutter/3.50.4/registry/receivers.tsv) · [`definitions`](../evidence/flutter/3.50.4/registry/definitions.tsv) · [`writes`](../evidence/flutter/3.50.4/registry/writes.tsv) · [`lookups`](../evidence/flutter/3.50.4/registry/lookups.tsv) · [`readers`](../evidence/flutter/3.50.4/registry/readers.tsv) · [`destinations`](../evidence/flutter/3.50.4/registry/destinations.tsv) · [`gaps`](../evidence/flutter/3.50.4/registry/gaps.tsv)

실제 수신자의 `fr`에서 시작한다. [정의](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native.v1.json) `366`개가 별칭 `2,251`개와 규칙을 공유한다. 연결된 키 `2,568`개와 직접 쓰기가 없는 키 `49`개다. [다른 입력](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native-inputs/flutter.v1.json)에는 묶음 `218`개와 검토된 공백 `905`개가 있다. 묶음 자체의 직접 쓰기는 없고 펼친 뒤 하위 입력이 드러날 수 있다.

## 대상 부분과 상태 보존

알려진 키는 [조회](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/inputs/mod.rs#L224)에서 자체 등록을 고른다. `fromID`를 통해 한 단계의 별칭을 해석한다. 입력 문맥은 유지한다. [펼치기](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/inputs/bundles.rs#L123)는 비어 있지 않은 부분을 `/`로 연결한다. 들어온 `on`에 별칭이나 묶음의 `localOn`, 정의의 `ruleOn`, 들어온 `inner` 순서로 붙인다. 이전 상태에는 등록 상태를 덧붙인다. 표의 `on`과 `state`는 등록으로 추가되는 부분만 나타낸다.

별칭 중 `807`개는 부분, `269`개는 상태, `133`개는 둘 다 추가한다. 별칭과 정의가 모두 부분을 더하는 `5`개를 확인한다. `CupertinoListSection.additionalDividerMargin`과 `dividerMargin`은 `divider/line`, `CupertinoListTile.leadingSize`는 `leading/indicator`, `RawScrollbar.trackRadius`와 `ScrollbarPainter.trackRadius`는 `track/thumb`을 유지한다. 실제 대상은 따로 확인한다.

## 분기를 펼친 뒤 집계하기

| 단계 | 수량 | 검사 |
| --- | --- | --- |
| `rw` | 612 | 단일 `188`개, 배열 위치 `423`개, 목록 `1`개다. 각 위치와 규칙 옵션을 함께 둔다. |
| `ra` | 640 | 고정 위치 `593`개와 나머지 `19`곳의 사례 `47`개다. [선택기](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/resolution/bindings.rs#L11)는 입력 누락을 구분한다. 지정돼 있으면 `fallback`을 본다. |
| `select` · `fixed` | 634 | 선택 객체의 키로 기본 설정을 [갱신한다](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/inputs/declarations/catalog.rs#L36). 건너뛰는 선택 `6`개는 부정 대조로 남긴다. |
| `values` | 485 | 활성 선택지 `207`개에 걸친다. 또 `62`개는 `constant`가 있다. [등록 종류 `57`개](flutter-conversion.md)를 단위, 조건과 함께 본다. |
| 도착 속성 | 694 | 주 속성 `634`개, 방향 반전 `4`개, 추가 언급 `56`개다. [행렬 수집기](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/tools/check/src/matrix/sources.rs#L65)를 따라간다. 중복 제거 후 정의 `360`개와 속성이 만드는 `651`쌍이다. |

`fr2273`은 동반 입력 `fr2272`가 `ra185`와 `ra186`을 결정한다. 가리기를 끄면 쓰기를 건너뛴다. `fr3219`의 동반 입력 `fr3215`는 `ra398`부터 `ra401`까지 선택 `4`건과 `ra402`부터 `ra406`까지 생략 `5`건이 있다. 이 규칙은 누락 시 문자열 키 `null`을 쓴다. 누락, 명시적 null과 미지 이름은 따로 기록한다.

## 양방향 재구성

별칭을 펼치고 수신자와 속성 쌍으로 중복을 뺀다. `8,474`쌍 중 `8,380`쌍은 주 속성만 언급한다. `fr0528`의 `position`, `top`, `transform`처럼 `88`쌍은 `also`에만 있다. `fr3445`의 `right` 등 `4`쌍은 방향 반전에서만 찾는다. 나머지 `2`쌍은 `fr1893`에서 주 속성과 방향 반전에 모두 나오며 `ra158`과 `ra159`가 좌우를 교환한다. 같은 부분에 경쟁 입력을 두고 실제 방향과 최종 선택을 확인한다.

빈 쓰기 목록 `6`개는 `fr3155`, `fr3215`, `fr3256`, `fr3280`, `fr3315`, `fr3548`에 있다. 별칭은 `43`개다. 입력값을 실제 [`noEffect` 목록](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/resolution/bindings.rs#L194)과 맞춘다. 다른 값에는 별도 근거가 필요하다. 별도 규칙 열은 공백 `905`건 중 주변 조건 `216`건과 그리기 `2`건을 가리킨다. 구성요소 입력 `111`개는 `needs`에서 등록 이름을 가리킨다. 주변 객체의 어느 부분이 쓰는지 조사하고 소비 위치, 단위, 최종값을 확인한 뒤 쓰기 출처를 정한다.
