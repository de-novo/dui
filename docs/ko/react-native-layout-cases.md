[English](../en/react-native-layout-cases.md) | [简体中文](../zh-CN/react-native-layout-cases.md) | 한국어

# 다음에 검증할 React Native 배치 조합 네 가지

[저장된 비교](react-native-layout-evidence.md#counts) · [비율](#ratio) · [기준 블록](#absolute) · [역방향](#reverse) · [최소 크기](#minimum)

[인벤토리](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/docs/en/platform-inventory.md#L186)에 미확인으로 남은 네 가지 조합이다. `390 × 844`에서 이름이 같은 보관 사례의 실측값을 대조군으로 둔다. `1440 × 920`에서도 반복한다. 새 조합은 모두 `unverified`다. 단계마다 결정된 입력, 실제 호스트 설정, 전위 순회 절대 좌표, 변환한 속성, 공통 배치와 두 뷰어 결과를 구분해 남긴다. 한 번 변경할 때마다 처음 사례로 복원한다.

<a id="ratio"></a>

## RN45 · 비율이 있는 항목 늘리기

[`ratio-390`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json#L58)은 `alignItems=flex-start`, 양쪽 안쪽 여백 `6`, 너비 `60%`, `aspectRatio=2.5`를 쓴다. 가용 너비는 `378`이다. 저장된 자식은 약 `226.8 × 90.72`다. 대조군은 비율을 뺀다. 늘리기 효과를 따로 봐야 한다.

`flex-start`와 `stretch` 각각에서 너비를 지정하거나 생략해 네 조합을 비교한다. 높이는 지정하지 않는다. [Yoga의 교차축 크기와 비율 분기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/algorithm/CalculateLayout.cpp#L396)를 확인하고 `maxHeight=80`도 시도한다. 첫 자식 높이와 다음 형제의 y를 함께 본다. 너비를 이미 지정하면 늘리기 규칙의 누락을 발견하지 못할 수 있다.

<a id="absolute"></a>

## RN46 · 안쪽 여백이 있는 블록의 퍼센트

[`insets-390`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json#L48)에서 RTL 절대 위치 자식은 `390 − 19.25 − 24`로 `x=346.75`에 놓인다. 제거 대상은 `start`다. [`anchored`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/viewports.json#L68)의 절대 위치 자식도 크기가 포인트 단위다. 그 사례의 퍼센트는 형제에게 적용된다.

같은 실측 너비에서 [조건별 예측 `80`과 `100`](react-native-collection-cases.md#rules)을 사용한다. 퍼센트 대상을 형제에서 절대 위치 자식으로 옮기고 안쪽 여백, 테두리, [기준 블록](https://www.yogalayout.dev/docs/advanced/containing-block)을 따로 바꾼다. 결정된 크기와 위치를 모두 남긴다. 변환 시 모드와 퍼센트 기준을 유지한다. 포인트 값만 남기면 크기 변경에 대한 반응을 잃는다.


<a id="reverse"></a>

## RN47 · 역방향 축에서 자식 하나 이동

[`relative-390`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json#L53)에서 두 번째 자식은 `top=-5.5`일 때 `y=22.5`, 제거 후 `y=28`이다. [`reverse-390`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json#L78)은 `justifyContent`를 빼서 `row-reverse`를 검사한다. 그 상대 이동은 적용하지 않는다.

키와 형제를 유지한다. 열을 `column-reverse`로 바꾸고 그 역방향 기준선에서 부호 있는 이동량을 잰다. 이어서 `row-reverse`에서 두 쓰기 방향마다 `start`와 `end`를 따로 적용한다. 영, 음의 소수, 생략을 포함한다. [결정된 변](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/node/Node.cpp#L299), 순서, 형제 위치, 그리기와 터치 대상을 비교한다. 노드 자체의 상대 이동과 흐름 순서 변화를 분리해서 확인한다.

<a id="minimum"></a>

## RN48 · 어떤 항목이 먼저 줄어들기를 멈추는가

[`minimum` 사례](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json#L101)는 큰 뷰포트에서도 행 너비가 `192`다. 고정 형제 하나가 `125`를 쓴다. `flexShrink=1`이면 첫 자식 너비는 `67`이고 그 아래 자식은 `155`를 유지한다. 축소 입력을 빼면 첫 자식 너비가 `170`으로 돌아간다. [저장된 좌표](react-native-layout-evidence.md#counts)와 실제 넘침을 대조한다.

축소되는 자식의 `minWidth`를 `66`, `67`, `68`로 둔다. 처음 제한에 걸리는 크기와 남는 넘침을 본다. 두 자식 모두에 양의 축소 계수를 주고 한쪽만 제한한다. 기록된 호환 모드와 별도로 식별한 엄격 모드에서 [최소 크기 규칙](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/algorithm/CalculateLayout.cpp#L997)과 [첫 분배 단계](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/algorithm/CalculateLayout.cpp#L1332)를 비교한다. 호스트가 실제 글꼴 측정값을 제공할 때만 내재 크기가 있는 텍스트로 반복한다. 잘림, 넘침과 줄 수를 독립적으로 기록한다.

불일치가 생기면 [근거 단계](react-native-ui.md#layers)에서 처음 달라진 지점을 찾는다. 원본 값 결정, [기존 도구가 주는 단위와 방향](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/crates/dui-layout/examples/react_native_yoga.rs#L146), 모델 쓰기, 배치, 반올림, 그리기 순으로 본다. 저장된 비교의 성공만으로 현재 변환기나 네이티브 플랫폼을 인증할 수 없다.
