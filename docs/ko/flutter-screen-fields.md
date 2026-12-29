[English](../en/flutter-screen-fields.md) | [简体中文](../zh-CN/flutter-screen-fields.md) | 한국어

# Flutter 화면 근거표

[화면 영향](flutter-screen-effects.md)

[dui `aad4cc321`](https://github.com/de-novo/dui/tree/aad4cc3211f290ab6b9c96462420248d631773ea) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

표 10개의 데이터는 6,459행이다. 탭으로 분리하며 대시는 값 없음이다. 배열 위치는 0부터, 사례 ID와 `fc` 규칙 번호는 1부터 센다. 뒤의 값이 채택될 수 있으면 원래 순서를 보존한다. 링크는 [검토 판본](https://github.com/de-novo/dui/tree/aad4cc3211f290ab6b9c96462420248d631773ea)을 기준으로 한다.

## 전체 경로와 위치로 연결

| 파일 | 행 | 의미 |
| --- | --- | --- |
| [`inputs`](../evidence/flutter/3.50.4/effects/inputs.tsv) | 905 | 항목마다 [등록표](flutter-registry-fields.md) `fr` 키가 하나다. `reason`과 `group`은 기존 판정이다. `route`와 `op`는 별도 경로, `role`은 종전 SDK 분류, `inspect`와 `when`은 새 대조 선택이다. |
| [`families`](../evidence/flutter/3.50.4/effects/families.tsv) | 139 | `family`를 해당 언어의 `page`와 앵커에 연결한다. `keys`는 검토한 이름의 ID다. `FX` 끝 열은 `assessed`가 0이어도 모든 등록 입력과 일치 사례를 센다. |
| [`operations`](../evidence/flutter/3.50.4/effects/operations.tsv) | 74 | `fx`마다 연산 하나다. 진입점, 계산 위치, 사례 수를 담는다. `possible`은 사례 전체 속성명이다. 복합 사례는 관련 연산마다 나타난다. |
| [`bindings`](../evidence/flutter/3.50.4/effects/bindings.tsv) | 427 | [Flutter 규칙](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/rules/input/native-surroundings.v1.json)의 `rule`과 `slot` 위치다. `options`는 남은 필드를 보존한다. `tags`는 입력 전체의 일치 라벨이고 `facts`에는 라벨 없는 제공도 있다. |
| [`cases`](../evidence/flutter/3.50.4/effects/cases.tsv) | 500 | [사례 ID](flutter-fixtures.md) `SC`, `SE`, `SF`, `SP`다. `source`는 원래 사례를 가리킨다. `expected`는 저장된 `gives` 목록을 설명한다. |
| [`facts`](../evidence/flutter/3.50.4/effects/facts.tsv) | 902 | `F`는 주 입력 623개, `A`는 주변 정보 279개다. `on`, `unit`, `direction`을 보존한다. `around`의 이름 일치로 연산이 시작되지는 않는다. |
| [`readers`](../evidence/flutter/3.50.4/effects/readers.tsv) | 593 | 중복을 뺀 사실 경로다. 부위 접미사까지 포함한 `input`으로 연결한다. `site`는 [소스 단위](flutter-record-fields.md)를 쓴다. `observe`는 생성자 인수에 대응하는 공개 조회다. |
| [`choices`](../evidence/flutter/3.50.4/effects/choices.tsv) | 381 | 주 입력 값 내부의 `api` 출현이다. `fact`와 `location`으로 연결한다. `eligible`은 기록된 이름으로 규칙 선택이 가능하다는 뜻이다. 중첩 코드와 콜백 결과는 조건부다. |
| [`targets`](../evidence/flutter/3.50.4/effects/targets.tsv) | 1,359 | `case`, `group`, `role`, `index`로 연결한다. [속성](flutter-paint-evidence.md) 91개의 스타일 출현 1,346건과 그리기 명령 13개를 나눈다. `directProperty`는 이름 포함 여부만 확인한다. |
| [`labels`](../evidence/flutter/3.50.4/effects/labels.tsv) | 1,179 | 각 위치의 `proves` 라벨이다. 주변 539개와 내용 640개다. `parent`는 받는 경로나 둘러싼 값이다. `location`은 주변의 경우 사례에서, 내용은 위젯에서 시작한다. |

## 계산 위치

| `decision` | 연산 | 규칙 | 입력 | 검토 대상 | 경로 |
| --- | --- | --- | --- | --- | --- |
| `direct` | 40 | 249 | 265 | 69 | [어댑터](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/flutter.mts#L5)에서 Rust [Flutter 분기](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/crates/dui-native-map/src/flutter/mod.rs#L268)로 간다. |
| `delegated` | 25 | 84 | 105 | 99 | 처리기가 입력을 준비하고 [뷰포트](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/crates/dui-native-map/src/placement/viewport/mod.rs#L124), [방향](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/crates/dui-native-map/src/resolution/controls/direction.rs#L70), [파임](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/crates/dui-native-map/src/drawing/notch.rs#L147) 등 다른 Rust 계산을 쓴다. |
| `adapter` | 9 | 55 | 57 | 48 | 바로 적용하는 선택이나 계산은 [짝 입력](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/paired-facts.mjs#L7)이나 [반환값](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/callback-results.mjs#L15)에 있다. 공통 보조 처리와 이후 변환은 별도다. |

규칙 388개의 입력 이름은 서로 겹치지 않는다. 전체 427개는 연결 205개, 검토 대상 216개, `noWrites` 3개(아이콘·테마 배율, 선택 컨트롤), 등록표 밖 3개(캐러셀 초기·선두 항목, 아래로 스크롤된 상태)다. 주 입력 출현 461건 중 입력 전체에 일치하는 라벨은 436개다. 규칙은 다른 속성을 만들거나 바꾸거나 억제할 수 있다. CLI 도달 범위는 [도구 경계](flutter-migration.md)를 본다.

[변환 경계](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/scripts/platforms/convert.mjs#L162)에서 [값 선택](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/chosen-values.mjs#L54)과 [연산 순서](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/surroundings.mjs#L101)를 나눈다. 원래 위치를 남긴다. 앞 규칙이 뒤 입력을 소비하거나 바꿀 수 있다. [주변 읽기](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/surroundings.mjs#L88)는 플랫폼, 부위, 마지막 일치와 [물리 단위 변환](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/adapters/native-map/surroundings.mjs#L73)을 차례로 본다. `SC099-A0`은 이름이 `FX61`과 같지만 사례가 쓰는 것은 `FX41`이다.

## 모든 예시의 분류

- 주 경로 연산이 하나인 사례는 418개다. 연산이 겹치는 8개는 잘림과 콜백 5개, 휠 조합 3개다. 예상 출력이 빈 잘림 14건은 의도한 제거부터 확인한다.
- 직접 연산 없이 이름으로 값을 선택할 후보가 있는 49개는 시스템 19개, 색 단계 14개, 표시 환경 9개, 테마 6개, 진행도 1개다. 중첩 API 이름 381건 중 332건에는 이 규칙이 없다. 이름만으로 선택을 입증할 수 없다.
- 양쪽 일치가 없는 21개는 연결된 주 스타일 키가 있다. 4개는 `size`로 [그리기 경로](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/scripts/platforms/surroundings-proofs.mjs#L37)를 쓴다. 마스크와 캔버스 구분은 `SC234–237`을 본다.
- 경로 593개 중 등록 키 549개와 SDK 대상이 있는 등록 밖 연결 3개가 있다. 직접 SDK 읽기나 호출 32개, `RenderBox.size`에 부위를 붙인 경로 4개다. [상속한 밝기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/theme.dart#L455)와 [공개 인수](../evidence/flutter/3.50.4/inputs/cupertino-02.tsv) `sdk04414.2`를 별도로 본다. [비공개 저장값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/interface_level.dart#L44)은 [`of`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/interface_level.dart#L51)로 공개 조회할 수 있다. 나머지 3개는 제공한 글꼴군, 밑줄 지표, Android 중립색이다.

## 연결이 보여 주는 범위

| `match` | 입력 | 해석 |
| --- | --- | --- |
| `M` | 393 | 같은 사례에 정확한 라벨과 입력 이름이 있다. 226개는 입력 전체, 132개는 인수, 33개는 중첩 값, 2개는 접근자다. |
| `D` | 3 | `CC137` 색 구성 라벨은 다른 사례에 일치 입력이 있다. `parent`의 생성자 이름을 보존한다. |
| `P` | 65 | 라벨만 있다. [사례 연결](flutter-fixture-joins.md)에서 중첩 값, 별칭, 수신 타입을 본다. |
| `I` | 13 | 입력만 있다. 화면 변화의 원인을 판단하기 전 단독 대조가 필요하다. |
| `none` | 431 | 이 사례에서 양쪽 모두 없다. 화면에 필요하면 [`families`](../evidence/flutter/3.50.4/effects/families.tsv)의 SDK 대조를 쓴다. |

`hits`는 [사례 파일 8개](flutter-fixtures.md)의 구조화된 입력 출현 수다. `content`는 내용 규칙에서 타입과 멤버가 일치하는 16개의 출처다. `ownerChoice`는 소유 타입에 걸린 후보 규칙이다. 이들로 최종 값을 확정할 수 없다. 905개 중 SDK ID는 872개, 내부 소스 위치는 33개다. [`facts`](../evidence/flutter/3.50.4/effects/facts.tsv)에 등록 키가 없어도 [`readers`](../evidence/flutter/3.50.4/effects/readers.tsv)에서 SDK 근거가 있을 수 있다.

향후 재현할 때 [주변 검사](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/scripts/platforms/surroundings-proofs.mjs#L66)는 완전한 결과, 라벨 위치를 정확히 지운 뒤의 차이, 주변 항목을 하나씩 지울 때의 미해결을 요구한다. [내용 검사](https://github.com/de-novo/dui/blob/aad4cc3211f290ab6b9c96462420248d631773ea/scripts/platforms/input-proofs.mjs#L79)는 전체 위젯과 대체 규칙이 별도다. 여기서는 소스 연결, 필드 일치, 저장된 예상값만 확인했다. 실행, 앱 접근성, 픽셀 일치는 `unverified`다.
