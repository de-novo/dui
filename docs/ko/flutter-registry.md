[English](../en/flutter-registry.md) | [简体中文](../zh-CN/flutter-registry.md) | 한국어

# Flutter SDK와 DUI 등록표의 양방향 대조

[화면에 적용할 테마와 스타일 입력 추적](flutter-bundles.md) · [시나리오](flutter-bundle-cases.md)

[생성자 대조 후 남은 값 추적](flutter-origins.md)

[표 사용법](flutter-registry-fields.md) · [읽기와 쓰기](flutter-registry-access.md) · [필드 경로](flutter-registry-storage.md) · [타입 변경](flutter-registry-values.md) · [모델 쓰기](flutter-registry-writes.md) · [대조 절차](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**모델에 어떤 값이 들어가는가?** 같은 이름이 생성자 인자, 필드, 계산 결과, 세터를 가리킬 수 있다. 호출 위치의 수신자에서 시작한다. 저장과 읽기를 따로 확인한 다음 변환 규칙과 적용 조건을 따라간다. 이후 실행 결과는 [근거 기록](flutter-evidence.md)에 남긴다.

## 커서 너비 추적

| 단계 | 조회 위치 | 판정 |
| --- | --- | --- |
| `1` | [`constructors-01`](../evidence/flutter/3.50.4/registry/constructors-01.tsv) · [`comparisons`](../evidence/flutter/3.50.4/registry/comparisons.tsv) | `TextField.new` 인자 `sdk26699.38`과 `TextFormField.new` 인자 `sdk26851.44`를 찾는다. 둘 다 `double`과 `dv121`을 선언한다. 생략, 논리 픽셀 `6`과 `10`을 비교한다. |
| `2` | `fs04310` · `fs04330` · [`expressions`](../evidence/flutter/3.50.4/registry/expressions.tsv) | `rx07523`에서 첫 값을 저장한다. [폼 빌더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L279) 안에서 `rx07673`이 둘째 값을 첫 생성자에 넘긴다. `u340:216C19`의 클로저를 보존한다. 두 경로는 `sdk26809`에 이른다. |
| `3` | [`receivers`](../evidence/flutter/3.50.4/registry/receivers.tsv) · [`sides`](../evidence/flutter/3.50.4/registry/sides.tsv) | `fr2267`은 [`TextField.cursorWidth`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L646)를 선택한다. 원래 선언 분류는 `unclassified`였다. 명시적인 등록은 별도 근거다. |
| `4` | [`definitions`](../evidence/flutter/3.50.4/registry/definitions.tsv) · [`writes`](../evidence/flutter/3.50.4/registry/writes.tsv) · [`destinations`](../evidence/flutter/3.50.4/registry/destinations.tsv) | `entries/712`의 `rw181`에는 `ra182` 쓰기가 하나 있다. [`dp`](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/crates/dui-native-map/src/foundation/kinds.rs#L283)에서 `caretWidth`를 따라간다. 대상 필드, 단위, 부분, 상태, 최종 선택값과 출처를 확인한다. |
| `5` | [GPUI](flutter-model.md) · [Host](flutter-host-evidence.md) | 같은 값과 상태로 양쪽을 연결한다. 속성의 기존 기록만으로 어느 생성자가 값을 공급했는지 알 수 없다. [CLI 범위](flutter-migration.md)도 그대로 적용한다. |

## 수량 대조

[고정 등록표](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native-inputs/flutter.v1.json)와 [정의 항목](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/input/native.v1.json)에서 수신자 키 `3,740`개를 얻는다. 모두 모바일 선택 범위의 공개 소유 타입 `797`개에서 해석된다. 선택 멤버 기준으로 키를 한 번씩 센다. 원래 판독기의 분류는 선언에 붙는다. 같은 선언을 쓰는 키가 여럿일 수 있다.

| 경로 | `style` | `unclassified` | `privateOwner` | `container` | 합계 |
| --- | --- | --- | --- | --- | --- |
| `linked` | 1,375 | 1,173 | 20 | 0 | 2,568 |
| `bundle` | 47 | 171 | 0 | 0 | 218 |
| `noWrites` | 30 | 17 | 2 | 0 | 49 |
| `unconverted` | 92 | 779 | 33 | 1 | 905 |
| 합계 | 1,544 | 2,140 | 55 | 1 | 3,740 |

거꾸로 [`style`](../evidence/flutter/3.50.4/registry/style.tsv) 을 본다. [스타일 후보](flutter-style-gaps.md) `1,672`건 중 `1,542`건은 선택 필드, `101`건은 등록 읽기 키와 이름을 공유하는 별도 세터다. [빠진 공개 경로 `23`건](flutter-missing-paths.md)은 개별 검토한다. 공개되지 않은 대체 선언 `6`건은 따로 둔다. 이름만 맞추면 세터를 놓치고 상속으로 재사용되는 선택을 두 번 더 센다.

## 이번 대조로 확인한 범위

[표](flutter-registry-fields.md) `21`개의 `79,803`행을 다시 읽었다. [같은 오버레이](flutter-implementations.md)로 공식 분석기 조회를 반복해 앞선 값 시그니처 `2,617`건과 수신자 인터페이스가 일치함을 확인했다. 두 생성자 조사의 소스 단위 `714`개와 진단 내역이 일치했다. 규칙에서 복원한 수신자와 속성의 서로 다른 쌍 `8,474`개는 [행렬](https://github.com/de-novo/dui/blob/7571ef08d0a305d44562ff317fcf12df502fea2f/rules/support-matrix.v1.json)과 양방향으로 일치한다.

정적 대조 결과다. 제안한 사례마다 분기 도달, 호출, 실행 중 선택 타입, 실제 스타일, 출력과 독립 대조는 `unverified`로 남긴다. 이 조사에서 앱, 빌드, 호스트, 렌더러를 실행하지 않았다. [#1495](https://github.com/de-novo/dui/issues/1495), [#2038](https://github.com/de-novo/dui/issues/2038), [#2048](https://github.com/de-novo/dui/issues/2048)은 별도의 통과 조건으로 유지한다.
