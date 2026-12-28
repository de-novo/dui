[English](../en/react-native-model-proof.md) | [简体中文](../zh-CN/react-native-model-proof.md) | 한국어

# React Native 관련 공통 예제의 검증 범위

[UI 지도](react-native-ui.md) · [스타일 입력](react-native-styles.md) · [변환](react-native-model.md) · [검증 범위](react-native-model-proof.md) · [사례](react-native-model-cases.md)

[변환 기준 판본](react-native-model.md)의 공통 [모델 스키마](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/schemas/source-model.v1.schema.json)와 [지원 행렬](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/support-matrix.v1.json)은 속성 이름 `553`개가 일치한다. RN 입력이 명시된 속성은 `96`개다. 이 중 기하에 영향을 주는 속성은 `61`개, 상속되는 속성은 `16`개, 둘 다 해당하는 속성은 `13`개다. 기하 표시는 공통 배치의 의존성을 뜻한다. 특정 RN 상자를 입증하지 않는다.

<a id="primary"></a>

## 모델 예제당 한 번 집계

[GPUI 예제](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L10)를 `style.`과 `=` 사이 속성으로 묶고 [목적지](../evidence/react-native/0.89.1/model/destinations.tsv)별로 [주 근거](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/matrix/evidence.rs#L38)를 대조한다. 이 속성에 속하는 `1971`개 예제를 모두 집계하며 RN 입력에 없는 모델 값도 포함한다. **이 합계로 앱 지원률을 계산할 수 없다.**

| 주 분류 | 수 | 해석 |
| --- | --- | --- |
| `chrome` | 1804 | 모델 픽스처에 대응하는 일치 기록이 있다. |
| `nativeHost` | 14 | 측정 픽스처 `11`개와 분리된 조작부 `3`개다. 호스트 맥락을 본다. |
| `unresolved` | 96 | 속성마다 미해결 값 하나씩이며 대체 표시 수에 포함된다. |
| `concretePlaceholder` | 5 | [백분율 테두리 두께](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L14773) 전체와 각 변이다. RN 공백으로 보기 전에 SDK 타입을 확인한다. |
| `noOfficialProof` | 52 | `elevation` 29, `blendMode` 14, `cornerFillColor` 5, `elevationLight` 2, `contentTintColor` 2. |

저장된 표의 지원 예제는 `1818`개, 나머지는 `153`개다. 속성 `96`개 중 `95`개에 지원 예제가 하나 이상 있다. `cornerFillColor`에는 공식 근거가 없는 `5`개와 미해결 항목이 있다. [근거가 없는 혼합 이름 `14`개](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/render/gpui.json#L34701)는 [대응 혼합값 `17`개](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/rules/input/native.v1.json#L24860)에 없다. 단위와 조건부 쓰기에도 같은 도달 가능성 검사를 적용한다.

<a id="hosts"></a>

## 주 집계에 중복을 더하지 않고 호스트 비교

[호스트 표](../evidence/react-native/0.89.1/model/hosts.tsv)는 전체 셀 이름 `29`개, 변형 `13`개, 호스트 이름 `11`개에 해당하는 비교 `70`건을 남긴다. 원본은 직접 `41`건, 동등 `17`건, 보이는 효과 없음 `12`건이다. 호스트·셀 `15`쌍의 [필수 계열](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/column/mod.rs#L53)에는 일치 `60`건이 있다. 계열이 없으면 배율 근거가 없다. 계열 확인 후 [높은 판정](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/matrix/evidence.rs#L91)을 [플랫폼·전체 셀](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/matrix/evidence.rs#L222)별로 선택한다.

| 행렬 분류 | 직접 | 동등 | 불일치 | 보이는 효과 없음 |
| --- | --- | --- | --- | --- |
| Android | 3 | 4 | 0 | 0 |
| iOS | 1 | 2 | 0 | 1 |
| Flutter | 13 | 0 | 0 | 0 |
| macOS | 16 | 3 | 0 | 0 |

플랫폼·셀 판정 `43`개는 다른 호스트 입력을 설명한다. [Android](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/fixtures/platform-verdicts.json#L4)에는 layoutlib가 포함된다. [iOS 분류](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/matrix/evidence.rs#L144)는 착색 사례에서 [시뮬레이터](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/fixtures/platform-verdicts.json#L194)와 [Mac Catalyst](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/fixtures/platform-verdicts.json#L283)를 묶는다. 두 경로 모두 RN 앱 관측이 아니다. 직접 비교는 값을 제거했을 때 보이는 변화가 필요하다. 동등은 그림이 같은 다른 예제의 근거를 사용한다. 실제 호스트·값·비교 분류를 유지한다.

<a id="recheck"></a>

## 출처 재검산

[픽스처 해시](../evidence/react-native/0.89.1/model/fixtures.tsv)는 Git 객체와 대조한 파일 `1557`개, `44061510`바이트를 포함한다. 각 참조를 `#`에서 나누고 묶음별로 파일 경로를 한 번만 센다. 중복 없는 저장소 경로를 사전순 정렬한다. 각 경로, 탭, 원본 바이트의 소문자 SHA-256, LF를 연결해 UTF-8로 해시한다. 조각 식별자는 중첩 셀 키와 대조한다.

개별 픽스처 `1522`개와 묶음 `31`개의 항목 `282`개는 `dui-render-web-fixture` `0.2.0` 모델이다. 해당 [그림 키](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/column/mod.rs#L296)는 모두 [보관된 일치 기록](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/adapters/render-gpui/fixtures/picture-verdicts.json#L2)이 있다. 별도의 네이티브 결과가 먼저 쓰일 수도 있다. 그림 파일만 보면 [앞선 조건](https://github.com/de-novo/dui/blob/6097c97309634a3e3ff09743d3a845bd0f4aae17/tools/check/src/column/mod.rs#L275)을 놓친다. 이번 조사는 UI나 판정을 생성하는 도구를 실행하지 않고 데이터와 소스를 대조했다.
