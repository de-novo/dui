[English](../en/mobile-model.md) | [简体中文](../zh-CN/mobile-model.md) | 한국어

# 모바일 UI · 모델 속성 추적

[첫 화면](mobile-comparison.md) · [소스 모델](source-model.md) · [속성별](../evidence/mobile/comparison/properties.tsv) · [출처별](../evidence/mobile/comparison/scopes.tsv)

**화면 차이와 그 값을 결정한 대상을 먼저 찾는다.** 값이 컨트롤 부품, 자식, 조상, 오버레이, 시스템 표면에 속할 수 있다. 공통 속성을 확인하기 전에 적용이 확정된 입력을 그 대상에 연결한다. 상호작용 상태, 접근성 의미와 동작은 별도로 판별한다. 이 검토는 모델이나 판정을 바꾸지 않는다.

## 연결의 의미

`0540e6d5d7933bbe43bdd7ec27831f2c2687265d`에서 프레임워크 6개가 연결된 속성 이름은 총 353개다. 6개 모두에 있는 이름은 45개이고 한 곳에만 있는 이름은 122개다. QuartzCore에서만 추가되는 19개를 합치면 372개다. 한 도구에서만 제공해도 화면 의미에 따라 개념을 보존한다. 이 수로 플랫폼 순위나 지원율을 계산할 수 없다.

| 입력 범위 | 키 | 연결 있음 | 나머지 키 | 연결 쌍 | 속성 | 6개 중 이곳만 |
| --- | --- | --- | --- | --- | --- | --- |
| [`Flutter`](../evidence/flutter/3.50.4/registry/receivers.tsv) | 3,740 | 2,568 | 1,172 | 8,474 | 200 | 38 |
| [`React Native`](../evidence/react-native/0.89.1/style/links.tsv) | 163 | 163 | 0 | 278 | 96 | 3 |
| [`SwiftUI`](../evidence/ios/catalog/paths.tsv) | 901 | 328 | 573 | 730 | 145 | 11 |
| [`UIKit`](../evidence/ios/catalog/paths.tsv) | 1,468 | 549 | 919 | 1,105 | 176 | 23 |
| [`Compose`](../evidence/android/model/compose/paths.tsv) | 1,481 | 873 | 608 | 1,984 | 190 | 28 |
| [`Views/XML`](../evidence/android/model/views/paths.tsv) | 661 | 428 | 233 | 1,385 | 163 | 19 |
| [`QuartzCore`](../evidence/ios/catalog/paths.tsv) | 161 | 88 | 73 | 137 | 88 | — |

전체 입력 경로와 속성 이름이 같은 쌍은 한 번만 센다. 서로 다른 별칭은 구분하고 플랫폼 접두사를 유지한다. `SwiftUI`와 `SwiftUICore`를 합친다. 레이어를 두 UI 프레임워크에 이중 귀속하지 않도록 `QuartzCore`는 따로 둔다. 마지막 열 비교에서는 제외한다. 연결이 없는 입력은 묶음, 스타일 외 사실, 빈 쓰기, 미해결 경로 또는 별도 규칙일 수 있다.

React Native는 등록된 스타일 경로를 센다. [SDK 대조](react-native-styles.md) 결과 공통 표기 154개, SDK에만 3개, 등록표에만 9개다. 따라서 나머지 키가 0개여도 확인할 일이 남는다. [Flutter 수신자 목록](flutter-registry.md)은 선택된 멤버를 센다. [iOS](ios-inputs.md)와 [Android](android-inputs.md)는 한 입력에서 여러 속성이 나올 수 있다. 서로 다른 시작 집합을 유지한다.

## 한 행을 양방향으로 읽기

1. 속성 표에서 `fontSize`를 찾는다. `matrixPointer`로 [`rules/support-matrix.v1.json`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/rules/support-matrix.v1.json)의 `modelProperties` 인덱스 41을 열고 플랫폼별 `sourceInputs`를 읽는다. Flutter 182개, React Native 1개, SwiftUI 3개, UIKit 18개, Compose 3개, Views 3개, QuartzCore 1개의 후보 경로다. 같은 프레임에서 배율 적용 전 입력, 환경, 실제 글꼴, 적용 크기, 구간, 줄바꿈, 기준선, 잘림을 대조한다.

2. [Flutter 연결](../evidence/flutter/3.50.4/registry/destinations.tsv), 별칭을 합치기 전 RN `path`, 네이티브 `properties` 목록으로 역추적한다. 행렬에서 고른 출처 5개와 양방향 차집합을 확인한다. 입력 키 8,575개 중 4,997개에 연결이 있다. 이 판본에서 14,093쌍이 모두 일치한다. 속성 없는 키도 원본 표에 남긴다. `affectsGeometry`와 `inherited`는 모델 특성이며 실제 사용 시 프레임이 바뀌었는지는 별도 확인한다.

<a id="switch"></a>

## 스위치 모양이 맞아도 실패하는 경우

요청, 소유자가 수락한 값, 보이는 부품, 접근 가능한 다음 동작을 구분한다. 탭 전 상태, 첫 피드백, 콜백 횟수, 수락값, 안정된 화면, 읽어 주는 값과 두 번째 시도를 기록한다. 값이 정정되면 손잡이가 처음 위치로 돌아갈 수 있다.

| 출처 | 대조할 내용 | 오판을 막는 조건 |
| --- | --- | --- |
| [Flutter](https://api.flutter.dev/flutter/material/Switch-class.html) | `value`, `onChanged` 사용 가능 여부와 현재 상태에 적용된 손잡이·트랙 색을 확인한다. | 소유자가 수락하지 않는 값 변경을 시도한다. 콜백만으로 다음 프레임을 입증할 수 없다. |
| [React Native](react-native-switch.md#platform) | `controlThumbColor`의 RN 스타일 연결은 0개다. [`thumbColor`와 `trackColor`](https://reactnative.dev/docs/switch)를 [호스트 필드](../evidence/react-native/0.89.1/inputs/declarations.tsv)까지 추적한다. | `RN106`은 변경을 거절한다. iOS 애니메이션, Android 입력 제한, JS 반영을 구별한다. |
| [SwiftUI](ios-swiftui.md#is03) | 같은 식별자의 바인딩을 추적한 뒤 식별자를 바꾼다. `IS04`에서 조상과 자식의 활성화를 대조한다. | 실제 상태와 노출 동작을 확인한다. `Toggle`의 표시 형태가 달라질 수 있다. |
| [UIKit](ios-uikit.md#iu02) | UIKit `controlTrackColor` 경로 2개는 진행 표시기와 슬라이더용이다. [`UISwitch.onTintColor`](https://developer.apple.com/documentation/uikit/uiswitch/ontintcolor)를 따로 확인한다. 정확히 일치하는 스타일 키는 없다. | 이전 [`thumbTintColor`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/.github/pr-evidence/uikit-switch-tint/README.md#L1-L5) 사례에서 모델에는 파란색이 남았지만 기준 손잡이는 흰색이었다. 선택한 SDK에서 실제 부품 채움과 상태를 대조한다. |
| [Compose](https://developer.android.com/reference/kotlin/androidx/compose/material3/SwitchColors) | `SwitchColors`의 활성과 체크 조합 4개를 모두 확인한다. 손잡이, 트랙, 아이콘을 구분한다. | `AC02`와 `AR02C`에서 스위치 밖 레이블을 누른다. 뒤쪽 사례의 행만 변경을 요청한다. |
| [Views/XML](https://developer.android.com/reference/android/widget/Switch) | [속성 목록](../evidence/android/sdk/attributes.tsv)에서 `thumbTint`와 `trackTint`는 서로 다른 속성으로 연결된다. `checked`와 `contentDescription`은 그 경로 밖에서 확인한다. | `AV01`에서 배치 뒤 손잡이를 다시 확인한다. 색조나 다른 라이브러리의 동명 속성만으로 상태와 전달을 입증할 수 없다. |

## 공백을 기록할 위치

값 결정 실패, 공통 개념 부재, 배치 오류, 그리기 누락을 분리한다. 적용값이 확정됐으나 버전 모델로 표현할 수 없는 스타일은 `unmodeledStyle`과 출처를 남긴다. 렌더러가 원시 입력을 적용하지 않는다. 동작, 포커스 이동, 접근성 상태, 창 소유자 누락은 각각 근거가 필요하다. 실제 차이의 위치를 찾은 뒤 공통 개념을 검증한다.

## 판본 대조

[기준 판본 7개](../evidence/mobile/comparison/matrix.tsv)의 `modelProperties` 등 행렬 6개 구역이 같다. 차이는 웹 재생 구역에 한정된다. [기존 표 12개](../evidence/mobile/comparison/ledgers.tsv)의 275행은 서로 다른 파일 222개를 가리킨다. [변경 참조 11개](../evidence/mobile/comparison/changes.tsv)는 행렬, 문서와 설명만 바뀐 규칙 3개를 포함한 파일 7개다. 갱신 뒤 출처를 다시 확인한다. 파일 일치만으로 이관한 판독기의 실행을 입증할 수 없다.
