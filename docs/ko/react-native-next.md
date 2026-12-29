[English](../en/react-native-next.md) | [简体中文](../zh-CN/react-native-next.md) | 한국어

# React Native 첫 화면과 결정할 사항

[UI 지도](react-native-ui.md) · [시나리오 170개](react-native-scenarios.md) · [빌드 입력](react-native-screen.md#pins) · [비교](#compare) · [누락](#gaps) · [결정 사항](#decisions)

**먼저 dui가 같은 화면을 정확히 식별하는지 확인한다.** [#2241](https://github.com/de-novo/dui/issues/2241)의 후보는 [RNTester 스위치](react-native-switch.md#ownership)다. 현행 탐색 규칙으로 소스 287개를 대조했을 때 일치는 없었다. 이번 분석에서 앱·호스트·뷰어를 실행하지 않았다. 실제 앱과 네이티브 프레임, 뷰어까지의 전체 경로는 `unverified`다.


<a id="first"></a>

## 한 행과 이웃 행부터 확인하기

[dui `3044c08e5b4fdb53ceb48845a03d260016adb473`](https://github.com/de-novo/dui/tree/3044c08e5b4fdb53ceb48845a03d260016adb473)와 [RN `0.89.1`의 `83347d9dad0e9049beaa0ed77826832534af0bc2`](https://github.com/react/react-native/tree/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester)를 기준으로 삼는다. dui 파일 6개를 포함한 [소스 해시 49개](../evidence/react-native/0.89.1/screen/inputs.tsv)는 모두 일치했다. [스택 등록](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/stacks.toml#L154)은 `experimental`이고 기준은 `0.79.0`이다. iOS [잠금 파일과 패키지](react-native-screen.md#pins)는 각각 `0.89.0`과 `0.89.1`로 다르다. 대조에 앞서 실제 빌드의 의존성, OS, 변형, 선택된 자산과 소스 맵을 남긴다.

향후 [CLI 탐색](react-native-screen.md#probe)은 고정한 루트에서 `dui map packages/rn-tester`로 시작한다. [탐색 필터](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/adapters/native-map/discover-js.mjs#L1371)가 [예제 237개, JS 폴더 내 다른 파일 36개, 나머지 14개](../evidence/react-native/0.89.1/screen/discovery.tsv)와 모두 불일치했다. 해당 분기가 [선언 없이 끝나면](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/adapters/native-map/discover-js.mjs#L1955) 그 지점에서 멈춘다. 딥 링크로 비교할 장면을 정할 수 있다. 녹화 연결에 필요한 [화면 ID](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/crates/dui/src/native_capture.rs#L136)는 별도로 확보해야 한다.

대상은 `rntester://example/SwitchExample/basic`이다. `on-off-initial-off`를 A, `on-off-initial-on`을 B로 둔다. 같은 인스턴스 두 개를 유지한다. [사례 정의](react-native-screen-cases.md#series)는 예상 결과다.

| 단계 | A, B 예상 라벨 | 먼저 대조할 항목 |
| --- | --- | --- |
| 최초 진입 | `Off, On` | A는 `purple`을 요청한다. B의 실제 트랙, 손잡이, 양쪽 라벨 영역을 기록한다. |
| [A 누르기](react-native-screen-cases.md#rn105) | `On, On` | A는 `yellow`를 요청한다. 새 라벨, 손잡이 끝점, 확정값과 유지된 B를 확인한다. |
| B 누르기 | `On, Off` | B만 바뀌는지 확인한다. 이벤트 순서, 포커스, 동작 가능 여부, 플랫폼별 색을 남긴다. |
| [테마](react-native-screen-cases.md#rn110)와 [글자 확대](react-native-screen-cases.md#rn111) | `On, Off` | 따로 바꿔 상속한 색, 줄 끝, 잘림, 다음 터치 대상을 확인하고 환경을 복원한다. |
| A, B 순으로 누르기 | `Off, Off` → `Off, On` | 마지막 화면을 새로 연 화면과 비교한다. 유지된 포커스는 별도로 본다. |


<a id="compare"></a>

## 재사용할 수 있는 근거

| 단계 | Flutter [#2038](https://github.com/de-novo/dui/issues/2038) | React Native iOS | React Native Android |
| --- | --- | --- | --- |
| [빌드](flutter-builds.md) | Dart, 엔진, 모드, 글꼴, 자산을 고정한다. | [Xcode](react-native-builds.md#ios) 대상, 확정한 의존성, 번들, 맵, 리소스, 앱. | [Gradle](react-native-builds.md#android) 변형, Metro 번들, Hermes 모드, 맵, 리소스, 설치 패키지. |
| [시뮬레이터 없는 후보](https://github.com/de-novo/dui/issues/1495) | [위젯 테스트](flutter-host.md)는 선택한 테스트 코드를 진행한다. 테스트 바인딩과 앱의 출처를 구분한다. | [Fantom](react-native-host.md#fantom)으로 일부 Fabric 테스트를 확인할 수 있다. UIKit 그리기와 시스템 키보드는 미검증이다. | [Yoga](react-native-layout-evidence.md#counts)는 두 OS에서 해석된 상자를 비교할 수 있다. Android 테마 여백, 글리프, 네이티브 입력은 별도 근거가 필요하다. |
| 첫 동작 | [Compass](flutter-next.md#first-screen)에서 인원을 바꾸고 카드로 이동한다. | 누르기 전후 [`value`, 색조와 재사용](react-native-ios-cases.md#rn159)을 확인한다. | 같은 조작부의 [`on`, `enabled`, 활성 트랙](react-native-input-cases.md#rn145)을 확인한다. |
| 독립 기준 | [트리·의미·그리기](flutter-observations.md)를 같은 상태의 앱과 대조한다. | 네이티브 프레임, 라벨 치수, 포커스 순서, 색, 수락한 동작을 남긴다. | 네이티브 프레임, 밀도, 테마, 텍스트 측정, 터치 대상, 수락한 동작을 남긴다. |

Fantom과 Yoga의 역할은 RN 양쪽에서 구분한다. 고정 시계, 난수 시드, 통제된 입력, 실시간 네트워크 차단, 메모리 상한, 전체 프로세스 시간 제한으로 [격리 조건](react-native-host.md#limits)을 확인한다. 개발자의 실제 빌드가 실행됐다는 근거는 따로 필요하다. [정적 탐색](react-native-host.md#dui) 결과는 출처를 표시한다. 기본 경로에서 브라우저·에뮬레이터·시뮬레이터를 실행하지 않는다. 시작 실패, 멈춤, 시간 초과, 서비스 누락, 오래된 결과는 마지막으로 확인한 단계와 사유를 보존한다.


<a id="gaps"></a>

## 처음 빠진 근거 찾기

단계별로 수치를 읽는다. 선언·배치·활성 등록·묶음 키·저장 예제를 합하면 같은 기능을 거듭 세게 된다. [#2033](https://github.com/de-novo/dui/issues/2033)에 따라 SDK 목록과 변환기를 독립적으로 본다.

| 시작점 | 기록한 범위 | 아직 놓칠 수 있는 것 |
| --- | --- | --- |
| [공개 입력](react-native-props.md) | 기본 26개, 미리보기 6개, 컴포넌트와 필드 조합 3275개. [선언 592개와 값 대안 2308개](react-native-values.md#domains). | 같은 이름의 앞선 선언이 가려질 수 있다. 조건부 필수값, 생략, 명시적 null, 빈 콘텐츠와 값의 경계를 구분한다. |
| [스타일](react-native-styles.md#gaps) | SDK 경로 157개, 등록 입력 163개, 공통 경로 154개, SDK에만 3개, 등록에만 9개. | `pointerEvents`, `userSelect`, `cursor`의 [전달 경로](react-native-style-admission.md)를 따라간다. 제거와 새 마운트를 대조한다. 추가 테두리는 중첩 스타일 표에서 제외한다. |
| [호스트](react-native-host-inputs.md#lookup) | 등록 28개, 선언 397개, 호스트와 필드 위치 3004개. [Fabric](react-native-fabric-props.md)의 소유 클래스와 키 조합 505개. | 래퍼가 입력을 직접 쓰거나 이름을 바꾸거나 새로 만든다. 선택한 OS, 노드, 이전 값, 초기화, 이벤트를 구분한다. |
| [네이티브 쓰기](react-native-android-writes.md)와 [읽기](react-native-ios-writes.md) | Android 소유 클래스와 키 436행, iOS 클래스와 멤버 171쌍. | [테두리 변](react-native-android-cases.md#rn148)이 같은 곳에 적용될 수 있다. [이미지 흐림](react-native-ios-cases.md#rn160)은 재사용 뒤에 끝날 수 있다. 현재 프레임의 소유자를 확인한다. |
| [공식 예제](react-native-catalog.md#totals) | 등록 166개 중 UI 138개, 예제 위치 1206개. | 경로, 설정, 실제 선택을 확인한다. [캡처 요청](react-native-visual-tests.md)이 누르는 순간을 놓칠 수 있다. |


[이름](../evidence/react-native/0.89.1/fabric/names.tsv)이 맞지 않으면 전달 경로에 따라 다음 확인을 고른다. 철자 638개 중 425개에 원시 키가 있다. 나머지 213개는 다음 순서로 분류한다.

1. **호스트 선언이 있는 80개** 중 51개가 이벤트다. [리스너 등록](react-native-view-config.md#cross)을 확인한다. `id`와 접근성 입력은 [뷰 정규화](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/View.js#L66)에서 `nativeID`와 합쳐진 상태까지 추적한다.
2. **공개 선언만 확인된 101개**는 JS 소유자, 자식, 목록의 표시 구간이나 콜백부터 확인한다. [입력란](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L581)은 `experimental_acceptDragAndDropTypes`를 `acceptDragAndDropTypes`로 전달한다. [스크롤](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1935)은 `experimental_endDraggingSensitivityMultiplier`의 접두어를 뺀다.
3. **남은 32개**는 스타일 전처리, 묶음 멤버, 네이티브 설정 함수를 확인한다. 반대 방향에서는 원시 키 36개에 같은 철자의 공개·호스트·SDK 스타일 입력이 없다. 이 중 27개가 `border`로 시작한다. 기능 누락을 판단하기 전에 [실제 적용 지점](react-native-fabric-defaults.md)을 확인한다.

<a id="model"></a>

## 변환과 그리기를 독립적으로 확인하기

[모델 예제](react-native-model-proof.md)는 [`6097c9730`](https://github.com/de-novo/dui/tree/6097c97309634a3e3ff09743d3a845bd0f4aae17) 기준이다. 인계 기준에서도 [속성 96개](../evidence/react-native/0.89.1/model/destinations.tsv)가 가리키는 예제 셀 1971개는 같다. 저장된 지원 표기는 1818개다. 나머지 153개는 미해결 값 96개, 구체값 대체 표시 5개, 공식 근거 없음 52개다. 이것만으로 RN 화면 지원을 판정할 수 없다. [둥근 이미지 외곽 채움](react-native-model-cases.md#rn115)은 입력·결정된 그리기 값·픽셀을 독립적으로 확인한다.

이후 스키마에 [자리표시자 조건](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/schemas/source-model.v1.schema.json#L6329), [채우기용 인라인 이미지 데이터](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/schemas/source-model.v1.schema.json#L10078), [방문 기록 단계](https://github.com/de-novo/dui/blob/3044c08e5b4fdb53ceb48845a03d260016adb473/schemas/source-model.v1.schema.json#L444)가 추가됐다. 재사용에 앞서 RN 입력, 리소스 바이트, 경로 소유자, 소비 지점을 다시 확인한다. 관측 누락은 `unverified`, 표현할 수 없는 확정 스타일은 `unmodeledStyle`, 그리기 한계는 사유와 함께 `unrenderable`로 남긴다.


[저장 트리 216개](../evidence/react-native/0.89.1/layout/trees.tsv) 중 136개에 Yoga와 GPUI의 대응 기록이 있다. 상자 548개의 좌표 2192개 중 83개가 달랐다. 최대 절댓값 차이 `0.0000610351564`는 이 검사의 허용 오차 `0.001` 이내다. 나머지 트리 80개에는 Yoga 근거만 있다. [GPUI 두 진입점](https://github.com/de-novo/dui/issues/2039)을 390 × 844와 1440 × 920에서 확인하고 텍스트·잘림·자산·포커스·픽셀을 따로 대조한다. 자르기 전에 OS별 기준 화면과 뷰어 원본 두 장을 남긴다.

<a id="decisions"></a>

## 구현 전에 결정할 사항

| 질문 | 권고 | 판단을 바꿀 근거 |
| --- | --- | --- |
| 탐색 결과가 비어도 RNTester를 유지할까? | 상태 대조 대상으로 유지한다. 소스와 마운트된 경로, 인스턴스를 연결할 일반적인 근거부터 확보한다. | 실제 CLI가 처음부터 다시 실행했을 때와 저장 뒤에 같은 인스턴스를 식별한다. 제목·URL·외부 스크린샷만으로는 부족하다. |
| 어떤 호스트로 정적 미리보기를 대체할까? | 고정한 빌드를 공식 호스트에서 제한 조건 아래 검증하기 전까지 미리보기 표시를 유지한다. | 초기 프레임, 동작, 후속 상태가 반복 가능하고 독립 기준과 일치한다. [서비스 누락과 오래된 결과](react-native-screen-cases.md#rn113)도 실패 대조군으로 확인한다. |
| 모델에서 무엇을 먼저 바꿀까? | [RN120](react-native-model-cases.md#rn120)으로 처음 보이는 차이를 추적한다. 상태·의미·단위·자산 식별자·경계·출처를 구분한다. | 관측한 입력으로 변환·공통 배치·그리기 중 손실 단계를 확인한다. 표현력 부족을 확인한 개념만 공통 모델에 추가한다. |

[시각 지원 순서](roadmap.md#visual-priority)는 Web v0.0.1 → Flutter v0.0.2 → React Native v0.0.3 → iOS v0.0.4 → Android v0.0.5다. RN 차례에는 첫 동작을 먼저 통합하고 재검증한 뒤 범위를 넓힌다. 같은 리비전에서 이전 플랫폼 검사도 다시 한다. [Flutter 전체 판정](https://github.com/de-novo/dui/issues/2048)과 [배포 승인](roadmap.md#release-gate)은 별도다. 배포는 보류 중이다. 플랫폼별 시각 지원을 마친 뒤 [프레임워크마다 서로 다른 대중적 오픈소스 두 건](https://github.com/de-novo/dui/issues/2247)으로 시연하며 지원 판정에 포함하지 않는다.
