[English](../en/react-native-layout-evidence.md) | [简体中文](../zh-CN/react-native-layout-evidence.md) | 한국어

# React Native 레이아웃 기록으로 확인한 범위

[UI 지도](react-native-ui.md) · [집계](#counts) · [입력과 모델](#model) · [픽셀](#pixels) · [재검산](#repeat) · [다음 비교](react-native-layout-cases.md)

저장된 [Yoga](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/yoga-viewports.json)와 [GPUI](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/gpui.json) 파일의 좌표 2,192개는 모두 논리 단위 `0.001` 이내로 일치한다. 출발점은 값이 결정된 `View` 트리다. 앱 실행, 동적 상태, 네이티브 텍스트, 화면 밀도, 플랫폼 그리기와 두 뷰어의 전체 경로 일치는 `unverified`다.

<a id="counts"></a>

## 양쪽 기록이 있는 범위만 비교

| 논리 뷰포트 | 원본 트리 | 제거본 | Yoga 상자 | GPUI 상자 | 값이 다른 좌표 | 오차 초과 |
| --- | --- | --- | --- | --- | --- | --- |
| 192 × 120 | 20 | 20 | 128 | — | — | — |
| 255 × 173 | 20 | 20 | 128 | — | — | — |
| 390 × 844 | 24 | 44 | 274 | 274 | 66 | 0 |
| 1440 × 920 | 24 | 44 | 274 | 274 | 17 | 0 |

- [트리 대장](../evidence/react-native/0.89.1/layout/trees.tsv). 짝이 있는 트리 136개 중 29개에서 저장된 십진 값이 달랐다. 상자 548개 중 73개, 좌표 83개다. 최대 절댓값 차이는 `grow-1440`의 `2`번 상자 너비에서 `0.0000610351564`다. Yoga는 `934.3333129882812`, GPUI는 `934.3333740234376`이다. 기존 도구는 [부동소수점과 경계 포함 허용 오차](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/crates/dui-layout/examples/react_native_yoga/replay.rs#L8)를 쓴다. 여기서는 저장한 십진 숫자를 직접 비교했다.
- [단일 키 제거 대조](../evidence/react-native/0.89.1/layout/controls.tsv). 두 큰 너비에서 원본 기준으로 키 하나씩 뺀 88건 모두 배치가 바뀌었다. 각각 자기 원본과 비교했을 때 두 기록에서 상자 204개에 걸쳐 같은 좌표 위치 306개가 바뀌었다. 각 대조의 최대 변화 중 가장 작은 값은 `5.5`다. [소형 Yoga 파일](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/yoga.json)에서는 제거 40건으로 상자 69개, 위치 89개가 달라졌다. 대응 GPUI 파일이 없는 칸은 비워 뒀다.
- 상자는 전위 순회 순으로 `0`부터 센다. `2.w`는 세 번째 상자의 너비다. `controls`의 부호 있는 차이는 제거본에서 원본을 뺀 값이다. Yoga에서 절대 변화가 최대인 첫 좌표를 고른 뒤 GPUI 두 값도 그 좌표를 쓴다. `gpuiMaxDelta`는 별도로 구한 GPUI의 최대 절대 변화다. `0.001`을 초과해야 바뀐 위치로 센다.

<a id="model"></a>

## 입력에서 모델까지 추적

[기본 입력](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/cases.json)에는 20개 사례가 있다. [뷰포트 입력](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/viewports.json)은 4개를 추가하고 `zero-shrink`, `negative-flex`, `wrap`, `wrap-center`, `minimum`은 `192 × 120` 컨테이너 안에 둔다. 이 5개는 바깥 뷰가 추가돼 전위 순회 번호가 달라진다. 대조표의 포인터는 감싸기 전 입력을 기준으로 한다. 데스크톱 너비 결과를 볼 때도 이 제약을 유지한다.

[입력표](../evidence/react-native/0.89.1/layout/inputs.tsv)에는 [SDK와 레지스트리](react-native-styles.md#gaps)에 함께 있는 `ViewStyle` 경로 42개가 있다. 뷰포트 사례에서 41개는 적어도 한 번 제거한다. `flex`, `flexBasis`, `flexShrink`는 각각 두 위치에서 제거해 너비당 44건이다. [호스트](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/measure.mm#L47)는 `backgroundColor`를 건너뛴다. 소형 입력은 서로 다른 이름 17개를 제거한다. 경로, 측정 조합과 모델 속성 후보를 구분해 센다.


v1 모델이 남은 것은 [RTL 원본](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390.json), [시작 여백 제거본](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390-without-marginStart.json), [위 여백 제거본](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390-without-marginTop.json)이다. [선언 순서](../evidence/react-native/0.89.1/layout/writes.tsv)에는 노드 21개, 쓰기 403개, 속성 이름 24개가 있다. 쓰기 중 189개는 `View` 기본값, 214개는 입력 경로 19개에서 나온다. 같은 노드에 같은 속성이 다시 나오는 앞쪽 쓰기는 88개다. `lastInNode`는 배열 위치만 나타낸다. 실제 배치에 반영된 값은 좌표로 확인한다. [합성 소스 범위](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/crates/dui-layout/examples/react_native_yoga.rs#L248)가 펼친 입력 46,777바이트 전체라 원본 JSX 위치를 식별할 수 없다.

<a id="pixels"></a>

## RN44 · 여백 하나와 두 가지 독립 검사

[RTL 입력](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/viewports.json#L5)의 첫 청록색 자식은 저장된 원본 모델에서 `marginStart`가 `3 → 16 → 44`, `marginTop`이 `3 → 18 → 32` 순서다. 매번 선언 하나만 뺀다. 대체값과 원본 이미지 대비 변화를 확인한다. 변경 픽셀 수는 이미지 전체의 모든 색을 대상으로 한다.

| 너비 | 저장된 GPUI 이미지 | 자식 x, y, w, h 반올림 | 변경 픽셀 |
| --- | --- | --- | --- |
| 390 | [원본](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390.png) | 48, 80, 234, 247.04 | — |
| 390 | [− `marginStart`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390-without-marginStart.png) | 48, 80, 262, 247.04 | 14,226 |
| 390 | [− `marginTop`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-390-without-marginTop.png) | 48, 66, 234, 247.04 | 21,532 |
| 1440 | [원본](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-1440.png) | 48, 80, 1284, 271.36 | — |
| 1440 | [− `marginStart`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-1440-without-marginStart.png) | 48, 80, 1312, 271.36 | 15,714 |
| 1440 | [− `marginTop`](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/rtl-edges-1440-without-marginTop.png) | 48, 66, 1284, 271.36 | 118,436 |

[픽셀 경계](../evidence/react-native/0.89.1/layout/pixels.tsv)는 PNG 6장 각각의 불투명한 색 7개를 사용한다. 총 4,961,880픽셀이다. 왼쪽과 위쪽은 해당 색이 처음 나타난 위치, 오른쪽과 아래쪽은 마지막 위치 바로 다음 좌표다. 이 배율에서 GPUI 논리 경계와의 최대 절댓값 차이는 `0.4` 미만이었다. 겹침 때문에 색의 실제 범위가 가려질 수 있다. 이 검사는 해당 단색 사각형의 보이는 양 끝에만 적용한다. Yoga는 비교용 픽셀을 제공하지 않는다.


<a id="repeat"></a>

## 앱 실행 없이 저장 파일 재검산

1. [파일 해시 21개](../evidence/react-native/0.89.1/layout/files.tsv)를 [기존 변경](https://github.com/de-novo/dui/commit/5c8189596309da6fb143dc168521ca111d908bd8)과 [검토 기준](https://github.com/de-novo/dui/commit/276b5f5fdc7fc89ec589807db3dc2df2c50610e2)에서 비교한다. 모두 일치했다. [확장 입력](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/resolved-views.json) 해시를 모델 문서 세 건과 맞춘다. 모든 원본과 제거본을 [크기와 래퍼 규칙](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/crates/dui-layout/examples/react_native_yoga.rs#L29) 및 제거된 단일 JSON 포인터에 대조한다.
2. 트리 키와 전위 순회 개수를 맞춘 뒤 절대 x, y, 너비, 높이를 비교한다. [측정 코드](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/measure.mm#L85)는 `YGErrataAll`과 포인트 배율 `0`을 사용한다. [Fabric 기본 설정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/YogaLayoutableShadowNode.cpp#L677), [Yoga 구성](https://www.yogalayout.dev/docs/getting-started/configuring-yoga), [기기 반올림](https://reactnative.dev/docs/pixelratio)은 분리해 본다. 이후 [모드를 재정의](react-native-collection-cases.md#rules)하면 실험 조건이 달라진다.
3. 보관한 이미지를 RGBA로 읽어 색별 개수와 변경 픽셀 수를 두 번 대조한다. 이번에는 ImageMagick과 FFmpeg를 썼다. [기존 보고서](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/.github/pr-evidence/react-native-layout/README.md)에는 순서를 뒤집은 PNG 136장 일치와 로컬 변환기 회귀 실험이 기록돼 있다. 전체 이미지 쌍과 당시 로그는 이 디렉터리에 없다. [워크스페이스 테스트](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/crates/dui-layout/tests/react_native_yoga.rs#L10)는 작은 너비의 RTL 문서 3개만 읽는다. 이번 분석은 파일만 읽었으며 [호스트나 그리기 도구](https://github.com/de-novo/dui/blob/276b5f5fdc7fc89ec589807db3dc2df2c50610e2/scripts/platforms/react-native-host/README.md), 역순 경로, 제품 테스트를 다시 실행하지 않았다.
