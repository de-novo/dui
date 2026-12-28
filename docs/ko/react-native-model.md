[English](../en/react-native-model.md) | [简体中文](../zh-CN/react-native-model.md) | 한국어

# React Native 입력과 공통 모델

[UI 지도](react-native-ui.md) · [스타일 입력](react-native-styles.md) · [변환](react-native-model.md) · [검증 범위](react-native-model-proof.md) · [사례](react-native-model-cases.md)

`ImageStyle.overlayColor`부터 본다. SDK 선언이 있고 [등록 규칙](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22711)의 목적지는 `cornerFillColor`이며 [그리기 코드](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/corner_fill.rs#L40)도 있다. [행렬](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/support-matrix.v1.json#L81472)에서 이 속성의 지원 예제는 없다. 앱에서 뷰어까지 이어지는 관측은 아직 없다. dui `6097c97309634a3e3ff09743d3a845bd0f4aae17`와 [`96`개 목적지](../evidence/react-native/0.89.1/model/destinations.tsv), [`0.89.1` SDK](react-native-entry.md#inputs) 전체에서 이 단계를 구분한다.

<a id="chain"></a>

## 현재 연결이 끊기는 위치

1. [CLI 소스 탐색](react-native-screen.md#probe)이 선언을 골라 보관한다. [네이티브 분기](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui/src/screen_map.rs#L29)는 [JS 경로 탐색](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui/src/native_map.rs#L122)을 호출한다. [빈 셀 목록](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui/src/native_map.rs#L258)에는 마운트된 조작부·적용 스타일·네이티브 측정이 없다. 조사한 워크스페이스의 다른 크레이트 매니페스트에서 `dui-native-map`을 참조하는 Cargo 의존성은 찾지 못했다.
2. [오프라인 빌드 대상](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/package.json#L78)에 별도 [Wasm 도구](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/examples/native-map-tools.rs#L1)가 있다. [Node 입력](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/native-map/inputs.mts#L1)과 [연결부](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/native-map/rust.mts#L50)는 준비한 사실을 Rust에 전달할 수 있다. [RN 영역](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/areas/react_native.rs#L5)은 종횡비와 글꼴 축 판독기를 등록하고 다른 판독기는 공유한다. 앱 추출, 도구 호출, 필드 기록과 오류 보존을 따로 입증해야 한다.
3. [콘텐츠 규칙](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/content.v1.json#L1113)은 자식과 `src`·`uri` 등 이미지 원천을 구분한다. 그곳에서 `alt`·`width`·`height`가 명시적으로 비어 있어도 접근성과 배치 의미는 따로 남는다. [뷰 기본값](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/content/react-native-layout.v1.json#L17)은 해석된 스타일을 순서 없이 받고 모델 기본값 `9`개를 지정한다. 실제 우선순위와 부모 제약을 확인한다. [Yoga 대응 사례](react-native-layout-evidence.md#counts)는 제한된 기하만 대조한다.
4. [공통 배치](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/layout.rs#L95)는 모델과 글꼴 환경을 받고 [공통 그리기](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/shared/paint_tree.rs#L493)는 배치된 기하를 받는다. [데스크톱 카드](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/apps/desktop/src/model_card.rs#L20)와 [Wasm 뷰어](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/src/bin/dui-render-gpui-web.rs#L536)를 동일하게 보관한 모델·자산·환경에서 대조한다. 이 RN 화면의 실행 연결, 누락 사유와 실제 결과는 `unverified`다.

<a id="readers"></a>

## 적용 범위를 보존하며 스타일 읽기

[수신 위치](../evidence/react-native/0.89.1/style/receivers.tsv) → [경로](../evidence/react-native/0.89.1/style/inventory.tsv) → [쓰기](../evidence/react-native/0.89.1/style/writes.tsv) → [판독기](../evidence/react-native/0.89.1/model/readers.tsv) → [목적지 후보](../evidence/react-native/0.89.1/style/links.tsv) 순서로 연결한다. 표 간 합산은 하지 않는다. 직접 경로 `159`개에 `20`종의 쓰기 `240`개가 있고 등록부 전용 경로의 쓰기 `30`개가 포함된다. 방향 반전 후보 `34`개와 별칭 대상 `4`개를 더하면 입력·속성 쌍은 `278`개다. SDK와 겹치는 부분은 `154`개 경로에 `244`쌍이다. `96`개 속성 모두 해당 쌍이 하나 이상이다.

| 판독기 분류 | 보존할 경계 |
| --- | --- |
| `fixed`, `key` | [고정값](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/foundation/convert.rs#L102) 쓰기 `49`개에는 기본값 표시가 있다. [정확한 키](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/foundation/convert.rs#L87)는 단위 없는 문자열·숫자·불리언·널과 특수한 숫자 `0 dp`를 처리할 수 있다. [일치하지 않는 키워드](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/foundation/kinds.rs#L249)에는 사유가 필요하다. |
| `value` | [단위·부호](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/foundation/kinds.rs#L45)와 [허용 목록](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/foundation/kinds.rs#L76)을 확인한다. 영과 생략을 구분한다. 불투명도 `[0,1]`, 음이 아닌 숫자와 단위 없는 정수 순서를 따로 본다. [해석된 RGBA](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/foundation/color.rs#L41)는 `[0,255]` 정수 채널 `4`개가 필요하다. [글꼴 이름](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/foundation/kinds.rs#L188)에는 내용 제한과 UTF-16 `256`단위 제한이 있다. [종횡비와 축](react-native-paint-cases.md)은 따로 검증한다. |
| `compound` | [플렉스 배분](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/shapes.rs#L323)은 입력이 양수이면 기준 크기가 영 dp, 나머지는 `auto`가 된다. 명시 재정의를 남긴다. [변환](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/react_native.rs#L7), [필터와 그림자](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/paint.rs#L165)에는 순서 있는 전체 값, 단위와 실패 위치가 필요하다. |
| `group` | [텍스트 그림자 부분](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/declarations/shadows.rs#L108)과 [뷰 그림자 배경 조건](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/groups.rs#L185)을 구분한다. 해당 판독기는 보이는 뷰 그림자에 불투명한 배경 입력을 요구한다. [글꼴 기능](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/groups/text.rs#L13)과 [배경 레이어](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/crates/dui-native-map/src/inputs/groups/layers.rs#L62)도 같은 그룹의 다른 입력과 함께 확인한다. |

<a id="keys"></a>

## 기록된 예제와 연결되는 키

[키 표](../evidence/react-native/0.89.1/model/keys.tsv)는 리터럴·불리언 [SDK 선택지](../evidence/react-native/0.89.1/style/tokens.tsv)와 `keyword`·`length` 쓰기의 등록 선택지와 생략을 대조한다. `path`·`write`·`key`를 함께 쓴다. `225`행에 `81`개 경로가 있다. 축·모서리별 반복 쓰기와 숫자·문자열 굵기의 같은 표기로 선언 집계와 차이가 난다. 열린 값과 다른 판독기는 [값 목록](react-native-values.md)을 함께 본다.

- 규칙 키 일치는 `189`행이다. 모델 값이 동명 또는 숫자 예제 분류와 연결되는 `188`행 중 주 근거가 Chrome인 경우는 `182`행, 네이티브 호스트는 `6`행이다. 남은 [복합 글자 장식](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L22948)에는 정확히 일치하는 단일 예제 이름이 없다. 분류 일치만으로 개별 숫자·수신 위치·상태·플랫폼을 확인할 수 없다.
- 정확한 키가 없는 행은 `34`개, 생략은 `2`개다. 서로 다른 누락 `27`쌍은 `repeat`, 굵기 `9`개와 `auto`가 있는 치수 경로 `17`개다. 의도적으로 생략하는 `2`개는 구분한다. 반대로 [`flexBasis`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/StyleSheetTypes.js#L592)에는 열린 문자열 선언이 있어 `auto`가 별도 SDK 리터럴 없이 규칙 키에 존재한다. 이때 `sdkTypes`의 대시는 문자열 가능성을 열어 둔다.
