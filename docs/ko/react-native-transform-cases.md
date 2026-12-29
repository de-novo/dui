[English](../en/react-native-transform-cases.md) | [简体中文](../zh-CN/react-native-transform-cases.md) | 한국어

# React Native 변환 시나리오

[연산 조회](../evidence/react-native/0.89.1/processing/operations.tsv) · [처리 경로](react-native-processing.md#routes) · [근거](react-native-ui.md#layers)

`0.89.1`을 기준으로 한다. [객체 선언](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/private/_TransformStyle.js#L49)과 [개발 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransform.js#L159)의 연산 이름은 모두 14개다. 처리된 네이티브 배열은 `scaleZ`도, 네이티브 문자열 변환은 `translate3d`도 인식한다. 이 16개 이름으로 조회한다. `stringCase`는 이름을 지정한 JS 파싱 분기다. 다른 키는 [공통 분기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransform.js#L154)로 들어갈 수 있다. 대시만으로 거부를 판정하지 않는다.

<a id="order"></a>

## RN23 · 연산 두 개의 순서 뒤집기

가운데를 원점으로 하고 조상 변환이 없는 `200 × 80` 상자에서 중심 오른쪽 `4`에 표식을 둔다. 오른쪽으로 `10%` 이동하고 `2`배 확대한다. [이동량](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/graphics/Transform.cpp#L179)은 상자 너비로 푼다. [행렬 누적](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/BaseViewProps.cpp#L558)과 [곱셈](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/graphics/Transform.cpp#L359)에 따라 가장 오른쪽 연산이 점에 먼저 적용된다. [dui 목록 판독기](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/transforms.rs#L251)는 한 번 뒤집는다. 저장 순서와 점에 적용할 순서를 따로 보관한다.

| 선언 순서 | 너비 | 중심 기준 표식 변위 |
| --- | --- | --- |
| `translateX` → `scale` | 200 | `4 × 2 + 20 = 28` |
| `scale` → `translateX` | 200 | `(4 + 20) × 2 = 48` |
| `translateX` → `scale` | 100 | `4 × 2 + 10 = 18` |
| `scale` → `translateX` | 100 | `(4 + 10) × 2 = 28` |

계산한 대조값이다. 원래 영역, 투영한 꼭짓점, 그린 표식, 잘림과 터치 대상을 각각 비교한다. 음수 이동, 영 배율, 소수 영역과 빠진 애니메이션 표본으로 반복한다. 시각을 모르는 애니메이션은 미해결로 둔다.

<a id="matrix"></a>

## RN24 · 행렬 형태 바꾸기

`12`와 `8` 이동을 동등한 형식으로 비교한다. 단위행렬에서 이동값을 바꾸고 변환 판독기와 독립적으로 한 점을 확인한다. [공개 안내](https://reactnative.dev/docs/transforms)는 열 우선 16개 값을 설명한다. 다른 형식은 소스 경로별로 둔다.

| 입력 | SDK 소스 경로 | dui 판독 경계 |
| --- | --- | --- |
| 6 | [네이티브 문자열](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/conversions.cpp#L614)은 CSS 행렬을 펼친다. [개발 배열 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransform.js#L206)는 이 개수를 거부한다. | [공통 판독기](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/transforms.rs#L18)는 이 크기의 숫자 목록을 받는다. 원문은 별개다. |
| 9 | [처리된 배열](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/conversions.cpp#L370)은 단독 행렬을 16개로 펼친다. 인덱스 `6`과 `7`은 `12`와 `13`으로 간다. | 변환 누락으로 원천을 보존한다. 마지막 행을 버리면 정보가 사라진다. |
| 16 | 단독 처리 배열은 모든 항목을 복사한다. 배율 연산을 옆에 추가해 복수 연산 거부를 확인한다. | `matrix3d` 전체 값과 동차 성분, 투영을 별도 확인한다. |

<a id="axes"></a>

## RN25 · 단위, 원점과 거부 조건 함께 보기

- [이동](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransform.js#L73). 문자열 안 길이 하나, 숫자 또는 백분율 두 개, 세 번째 길이 `5px`를 비교한다. JS 문자열 경로는 두 번째 축을 영으로 채우거나 `translate3d`를 세 값으로 정리할 수 있다. 개발 검사는 2개와 3개를 허용한다. [처리된 네이티브 이동](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/conversions.cpp#L526)은 정확히 2개를 요구한다. [네이티브 문자열 변환](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/conversions.cpp#L262)은 깊이 경로가 따로 있다. [dui 입력 준비](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/react_native/transforms.rs#L33)는 원시 `translate`에 두 값을 요구하고 숫자를 `dp`로 옮긴다. 변환 문자열 전체를 토큰화하지 않는다.
- [원점](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransformOrigin.js#L26). 문자열 경로에서 `top right`와 `100% 0% 0px`를 비교한다. 배열은 두 값, 세 값을 갖춘 경우, 깊이에 백분율을 넣은 경우를 시험한다. [네이티브 배열 판독](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/conversions.cpp#L688)과 [dui 원점 준비](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/react_native/transforms.rs#L122)는 원시 세 값에서 깊이가 숫자여야 한다. [기본 중심](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/react_native/transforms.rs#L99), 명시한 모서리와 투영 회전 시 영이 아닌 깊이를 확인한다.
- [각도와 원근](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/StyleSheet/processTransform.js#L235). `90deg`와 `1.57079632679rad`, 단위 없는 각도, 원근 `-1`, `0`, `1`을 비교한다. JS 개발 원근 검사는 영을 거부한다. [dui 판독기](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/transforms.rs#L77)는 양수 거리를 요구한다. 숫자 검사만으로 투영 결과를 추론하지 않는다.
- [전체 목록](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/react_native/transforms.rs#L63). 비어 있음, 64개와 65개, 한 연산의 키 두 개와 마지막 멤버 오류를 시험한다. 입력, 사유, 출처와 앞의 유효 항목을 근거로 보존한다. 변환 실패를 짧아진 목록으로 대신할 수 없다. 기존 [실패 테스트](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/tests/react_native_transforms.rs#L99)는 일부 형태에서 이 기대를 기록한다. SDK, 변환기와 뷰어는 실행하지 않았다.
