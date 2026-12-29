[English](../en/flutter-bundle-controls.md) | [简体中文](../zh-CN/flutter-bundle-controls.md) | 한국어

# Flutter 그리기 전 값 선택

[결과](flutter-bundles.md) · [화면 사례](flutter-bundle-cases.md) · [추가 UI 입력](flutter-bundle-extra.md) · [표 읽기](flutter-bundle-fields.md)

[dui `cbc1b4b28`](https://github.com/de-novo/dui/tree/cbc1b4b280e4852ecb0be588dfd56065b34fcb37) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

같은 화면에서 [위젯 입력](flutter-widget-runs.md)부터 [출력](flutter-model.md)까지 추적한다. 기준 리비전의 기존 대응과 근거 도구를 설명한다. [제품 연결](flutter-migration.md)은 따로 확인한다. 아래 단계만으로 배포 CLI가 값을 선택하거나 그렸다고 판단할 수 없다.

## 어떤 객체에서 필드를 읽을 수 있는가

[`roots`](../evidence/flutter/3.50.4/bundles/roots.tsv) · [`fields`](../evidence/flutter/3.50.4/bundles/fields.tsv) · [`receivers`](../evidence/flutter/3.50.4/bundles/receivers.tsv) · [`overrides`](../evidence/flutter/3.50.4/bundles/overrides.tsv)

| `action` | 시작점 | 필요한 근거 |
| --- | --- | --- |
| `direct` | 109 | 선언 타입이 같다. 유효한 필드도 전달된 레코드에 없을 수 있다. |
| `present` | 72 | 널이 아닌 값이 필요하다. 병합 전에 생략과 명시적 널을 비교한다. |
| `subtype` | 2 | `MenuBarThemeData`가 `MenuThemeData` 멤버를 제공한다. 실제 메뉴 바 수신자를 보존한다. |
| `guard` | 23 | `18 Decoration`과 `5 SliverGridDelegate` 선언은 `BoxDecoration` 또는 고정 열 수를 전제하기 전에 실제 타입 근거가 필요하다. |
| `cross` | 6 | `InputDecorationThemeData`를 `InputDecoration`으로 볼 때 요청한 `39`개 중 각각 `28`개 일치, `6`개는 대상만 널 허용, `5`개는 없다. 실제 필드에 [기본값을 적용](flutter-bundle-cases.md)한다. |
| `data` | 2 | `fr0251`과 `fr1953`은 테마의 `data`가 필요하다. 원래 객체부터 확인한다. |
| `resolve` | 3 | `fr0092`, `fr1610`, `fr1630`은 상태별 결정이 필요하다. 탐색 계열에서는 결과가 널일 수 있다. |
| `value` | 1 | `fr3156`은 프레임의 `Animation.value`를 읽고 장식 타입을 확인한다. |

바로 대응시키면 멤버 조회 `241`개가 빠진다. 감싼 값을 명시적으로 꺼내면 `207`개로 줄어든다. 실제 수신자 타입 비교 `165`개에서 대상과 같은 타입 `64`개, 더 좁은 타입 `90`개, 무관한 타입 `11`개다. 멤버 검사 `2,332`개는 일치 `2,000`개, 대상만 널 허용 `158`개, 더 좁은 타입 `115`개, 없음 `58`개, 호환되지 않음 `1`개(`fb152`)다. 가능한 대안을 센 값이다. 앱에서 직접 하위 타입을 제공할 수도 있다.

## 컨트롤과 인자 선택

1. [컨트롤 선택](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/adapters/native-map/controls.mjs#L135)에서 [타입 어댑터](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/adapters/native-map/flutter.mts#L99)를 호출한다. 종류, 정확한 수신자, 인자, 아이콘, 라벨, 장식 제거를 확인한다. [슬라이더](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/flutter/control_styles/sliders.rs#L135)는 단일 손잡이와 범위를 구분한다. [쿠퍼티노 버튼](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/flutter/control_styles/cupertino.rs#L14)은 크기와 색 선택이 별도다.
2. [Material 수신자](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/flutter/control_styles.rs#L44)가 버튼·칩·필드별 허용 테마를 제한한다. 가장 가까운 전체 테마를 확인한 뒤 [상태별 선택값](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/flutter/control_styles.rs#L390)을 확인한다. 같은 계층이면 뒤의 후보가 바꿀 수 있다. 칩 라벨 병합, 선택 칩 전용 보조 라벨, 아이콘 색 대체, 타입이 있는 테두리를 따로 추적한다. 비활성 상태에서도 바깥 객체의 오류를 보존한다.
3. [변환 도구](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/scripts/platforms/convert.mjs#L136)에서는 펼치기 전 주변 사실을 확인한다. [입력 처리](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/adapters/native-map/inputs.mts#L123)는 해석, 생성, 펼치기 순서다. [상태 공통값 처리](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/inputs/named.rs#L24)는 `WidgetStatePropertyAll`, `MaterialStatePropertyAll`과 두 `.all` 형식을 인식한다. 멤버가 별도 사실이 되는 시점을 확인한다. 이 연산 자체로 임의의 상태 함수를 실행할 수는 없다.
4. [펼치기](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/inputs/bundles.rs#L115)는 깊이 `0`에서 시작한다. 일치한 묶음이 있고 단위 없는 객체 값이면 깊이가 `8` 이하인 동안 내려간다. 들어온 `on`, 지역 대상, 정의 대상, 첫 `inner`를 순서대로 사용한다. 빈 값을 뺀 부위와 상태를 각각 `/`로 잇는다. 표는 외부 한정자 없이 시작한다. 상위 오류가 자식 오류보다 우선한다.
5. 여기서는 `value: null`로 감싼 멤버를 건너뛴다. 서로 다른 마지막 정의 `118`개 중 `nullResets`나 `groupUnresolved`를 요청하는 것은 없다. 멤버 생략, 가공하지 않은 널, `value`가 없는 객체, 유효한 객체 안의 명시적 널을 비교한다. 앞선 검증 오류를 보존한다. [그룹화](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/resolution/targets.rs#L16)는 부위와 상태의 정확한 일치를 사용한다. 직접 입력은 같은 입력과 대상의 스타일 값만 억제한다. 상위 부위는 슬래시 경계를 확인한다.

## 여러 경로가 만날 때

[`shared`](../evidence/flutter/3.50.4/bundles/shared.tsv) · [`controls`](../evidence/flutter/3.50.4/bundles/controls.tsv) · [`states`](../evidence/flutter/3.50.4/bundles/states.tsv) · [`resolvers`](../evidence/flutter/3.50.4/bundles/resolvers.tsv)

루트·부위·상태를 고정하면 마지막 입력이 반복되는 그룹은 `168`개, 정의가 반복되는 그룹은 `304`개다. 경로별로 가능한 속성을 중복 없이 세면 후보가 `47,760`개다. 이 중 `10,107`개는 루트 `180`개에서 나온 경로 `3,544`개에 걸친 반복 그룹 `4,647`개에 속한다. 실제 값, 순서, 상태, 구성 요소, 계층과 범위를 확인한 뒤 기록이 경합했는지 판단한다.

[상태 속성](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L168)은 실제 집합이 필요하다. `2,575`개 경로는 상태 속성으로 끝나고 `200`개는 중간에서 상태 결정이 필요하다. 묶음 안에 등록된 상태 속성 `78`개의 반환값은 널일 수 있다. 결과와 대체값을 분리한다. 상태 표시가 없는 경로도 누르면 달라질 수 있다.

[부위 조회](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/content/parts/mod.rs#L204)는 등록된 입력을 먼저 확인하고 없으면 부위 이름을 쓴다. 상태별 키가 기본 조회를 대체할 수 있다. 부위와 상태가 같다고 놓고 바깥 경로로 대조하면 후보 경로 `423`개와 규칙 `75`개, 마지막 입력을 별도 전달한 경우 `1,419`개와 규칙 `185`개가 잡힌다. 합집합은 종류 `37`개에서 키 `201`개다. 어떤 경로가 실제로 전달되고 전체 스타일, 부위, 항목, 대상과 상태가 유지되는지 확인한다. 두 실험은 서로 겹친다.

[컨트롤 상태](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-core/src/source_model/control.rs#L85)와 [상태 필터](https://github.com/de-novo/dui/blob/cbc1b4b280e4852ecb0be588dfd56065b34fcb37/crates/dui-native-map/src/content/parts/state.rs#L42)를 기준으로 어휘를 비교한다. 비어 있음 `8,550`개, 일시 상태 없이 인식 `564`개, 일시 상태 포함 `184`개, 다른 단어 포함 `2,320`개다. 마지막 그룹 중 `2,216`개에 `dark`가 있다. 상태를 확인하기 전에 환경부터 고른다. `focusedError`는 필드 복합 조건으로, `scrolledUnder`는 스크롤 뒤에, 크기·넘침 조건은 배치 후에 확인한다. `collapsed`를 `!expanded`로, `dragged`를 `pressed`로 바꿀 때 원래 단어를 남긴다. 필터는 일찍 중지하거나 일시 상태를 기다리거나 부위 판단을 보류할 수 있다.
