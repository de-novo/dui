[English](../en/react-native-styles.md) | [简体中文](../zh-CN/react-native-styles.md) | 한국어

# React Native 스타일 선언과 변환 대응표

[UI 분석](react-native-ui.md) · [화면 속성](react-native-props.md) · [스타일 시나리오](react-native-style-cases.md) · [SDK 출처](react-native-entry.md#inputs) · [스타일 전달](react-native-style-admission.md)

`0.89.1`과 [dui `0d2c221f5`](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/rules/input/native.v1.json) 기준이다. 컴포넌트에 선언한 스타일 레코드에서 시작한다. [받는 레코드](../evidence/react-native/0.89.1/style/receivers.tsv)에서 필드를 찾고 `path`로 [목록](../evidence/react-native/0.89.1/style/inventory.tsv)을 조회한다. [입력값](../evidence/react-native/0.89.1/style/atoms.tsv)을 확인한 뒤 [쓰기 규칙](../evidence/react-native/0.89.1/style/writes.tsv)과 [대상 후보](../evidence/react-native/0.89.1/style/links.tsv)를 따라간다. 실제 입력, 방향, 순서와 미해결 사유를 화면과 함께 남긴다.

<a id="fields"></a>

## 세 가지 집계의 관계

| 레코드 | 조합 뒤 고유 경로 | 상속 포함 이름 수 | 판단 |
| --- | --- | --- | --- |
| [`ViewStyle`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L906) | 129 | 129 | 겹치는 테두리 두께 7개는 뒤의 선언을 유지한다. 양쪽 모두 숫자다. |
| [`TextStyle`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L1058) | 23 | 152 | 129개를 상속한다. 글자 속성이 스타일을 바꾸거나 소비할 수 있다. |
| [`ImageStyle`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L1069) | 5 | 133 | 128개를 상속한다. `overflow`를 `visible` 또는 `hidden`으로 대체한다. [뷰 선언](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L568)에만 추가로 `scroll`이 있다. |

[선언 164곳](../evidence/react-native/0.89.1/style/sites.tsv)에서 중복 두께를 합치면 소유자 경로 157개다. 수신 위치 414개 중 257개는 뷰 경로를 재사용한다. 고유 표기 156개가 [JavaScript 스타일 속성표](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ReactNativeStyleAttributes.js#L83)와 정확히 일치한다. `overflow` 한 표기에 서로 다른 경로가 2개다. [재정의 레코드](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/private/_StyleSheetTypesOverrides.js#L11) 5개는 비어 있다. 판본이 바뀌면 다시 검사한다.

<a id="gaps"></a>

## 한쪽에만 있는 경로

[기존 스냅샷](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/tests/react_native_0_89_1.json)의 157개 경로와 일치한다. [오프라인 검사](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/tests/react_native_sdk.rs#L45)도 이 차이를 구분한다. 등록 입력 163개는 직접 항목 159개와 [별칭 4개](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/rules/input/native-inputs/react-native.v1.json)다. 합집합 166개 중 154개가 양쪽에 있다. 아래 운영체제 열은 [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.ios.js#L193)와 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.android.js#L212) 기본 뷰 설정에서의 줄 번호다. 대시는 해당 위치에 직접 표기가 없다는 뜻이다.

| 경로 | 집합 | iOS | Android | 속성 후보 |
| --- | --- | --- | --- | --- |
| `TextStyle.userSelect` | `sdk-only` | — | — | 0 |
| `ViewStyle.borderBlockEndWidth` | `registry-only` | 271 | — | 4 |
| `ViewStyle.borderBlockStartWidth` | `registry-only` | 267 | — | 4 |
| `ViewStyle.borderBlockWidth` | `registry-only` | 248 | — | 5 |
| `ViewStyle.borderInlineColor` | `registry-only` | — | — | 2 |
| `ViewStyle.borderInlineEndColor` | `registry-only` | — | — | 2 |
| `ViewStyle.borderInlineEndWidth` | `registry-only` | — | — | 5 |
| `ViewStyle.borderInlineStartColor` | `registry-only` | — | — | 2 |
| `ViewStyle.borderInlineStartWidth` | `registry-only` | — | — | 5 |
| `ViewStyle.borderInlineWidth` | `registry-only` | — | — | 5 |
| `ViewStyle.cursor` | `sdk-only` | 211 | — | 0 |
| `ViewStyle.pointerEvents` | `sdk-only` | 240 | 387 | 0 |


[상속 검사](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/crates/dui-native-map/src/inputs/react_native.rs#L22)는 등록부에만 있는 9개 이름을 자식 조회에서 제외한다. 아카이브의 소스 3,815개에서 대소문자 구분 없이 검색하면 블록 두께 3개는 iOS 설정과 [뷰 헤더](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Views/RCTView.h#L105)에만 나온다. 인라인 이름은 찾지 못했다. 범위는 `Libraries`, `src`, `React`, `ReactApple`, `ReactCommon`, `ReactAndroid`이고 확장자는 `js`, `flow`, `ts`, `cpp`, `c`, `h`, `hpp`, `kt`, `java`, `mm`, `m`, `swift`, `kts`, `xml`이다. 생성 코드와 동적 이름은 다를 수 있다. 블록 색은 [선언돼 있으므로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L848) 별도 검증한다.

<a id="values"></a>

## 변환 전 값 경계

[값 요소](../evidence/react-native/0.89.1/style/atoms.tsv)는 바깥 유니온과 매개변수 없는 이름 별칭을 따라가며 레코드, 컬렉션, 튜플, 기본형이나 미해결 참조에서 멈춘다. 157개 중 34개는 바깥쪽 열거가 한정되고 49개는 명시 리터럴과 열린 대안을 함께 가진다. 74개는 형태 확인이 필요하다. 길이에 문자열 대안이 있어도 모든 문자열이 유효한 것은 아니다. 스타일을 적용하기 전에 [타입별 표기](../evidence/react-native/0.89.1/style/tokens.tsv)를 규칙의 `values`와 `skip`에 대조한다.

| 값 범위 | 근거 | 해석 |
| --- | --- | --- |
| `finite` | 165행이다. 표기 일치 142개, 명시적 건너뛰기 2개, 표기 누락 10개, 등록 키 없음 11개다. | 기존 32개 경로와 표기 152개가 일치한다. `cursor`와 `includeFontPadding`을 더하고 숫자 굵기 9개와 문자열을 분리했다. |
| `mixed` | [치수](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L41)의 `auto` 49건 중 32건이 일치한다. | 나머지 17건은 `maxHeight`, `maxWidth`와 안쪽 여백 이름 15개다. 수신 위치별로 0, 백분율, `auto`와 제거를 확인한다. |
| `shape` | 74개 경로 | 내부 필드, 단위와 처리기를 따라간다. 표기 목록이 비어도 수용과 거부를 확정할 수 없다. |

<a id="model"></a>

## 등록 규칙과 후보의 관계

[쓰기 정의 240개](../evidence/react-native/0.89.1/style/writes.tsv)가 변환 종류 20개를 쓴다. [입력과 속성 쌍 278개](../evidence/react-native/0.89.1/style/links.tsv)에는 별칭 대상 4개와 반전 가능한 대상 34개도 포함된다. 등록부에만 있는 입력을 빼면 244쌍이다. [모델 속성 96개](../evidence/react-native/0.89.1/style/properties.tsv) 모두 선언된 경로가 남는다. `hostNames`는 여러 플랫폼을 합친 속성별 참고 정보다. React Native 입력 검증에 쓸 수 없다. [지원표](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/rules/support-matrix.v1.json)와 [저장된 Yoga 결과](https://github.com/de-novo/dui/blob/0d2c221f513986378a7378bc096552c2b4f87983/.github/pr-evidence/react-native-layout/README.md)의 근거가 다르다.

`dui/`는 기록한 dui 커밋, `rn/`는 배포 패키지를 기준으로 한다. 대시는 이 대조에 기록이 없다는 뜻이다. `group`은 `both`, `alias`, `sdk-only`, `registry-only`를 구분한다. 조건부 쓰기마다 단위, 우선순위, 값 매핑, 자동 동작과 기본값 표시를 유지한다. 사전 일치는 표기 확인에 한정된다. 원본 입력 타입과 선택된 변환기를 확인한다. 이 조사에서 제품 테스트, 앱 빌드와 뷰어는 실행하지 않았다.
