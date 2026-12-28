[English](../en/react-native-value-cases.md) | [简体中文](../zh-CN/react-native-value-cases.md) | 한국어

# React Native 생략과 경계 시나리오

[값 색인](react-native-values.md#domains) · [관찰 규칙](react-native-ui.md#layers) · [앞선 시나리오](react-native-prop-cases.md)

아래 예상 분기는 `0.89.1` 소스에서 확인했다. 기기 설정과 데이터를 고정한다. 입력 하나를 바꿔 전후를 기록하고 복원 후 새로 시작한 결과와 비교한다. 실제 콜백, 네이티브 속성, 마운트된 영역, 의미 정보와 픽셀은 iOS와 Android에서 독립적으로 수집한다. 이번 분석에서는 수집하지 않았다.

<a id="modal"></a>

## RN11 · 시트 열기와 닫기

1. `visible` 생략, `undefined`, `null`, `false`를 각각 새로 시작한다. [클래스 기본값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L238)은 `true`다. 최초 렌더링 플래그는 `true`와 엄격한 일치를 검사한다. 클래스 기본값이 적용되는 생략과 `undefined`에서는 호스트 후보가 나온다. 명시한 `null`과 `false`는 검사에서 탈락한다. [네이티브 명세](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/modal/specs/RCTModalHostViewNativeComponent.js#L108)는 `false`를 적었다. 건너뛴 호스트에는 값이 전달되지 않는다.
2. `presentationStyle`을 생략하고 `transparent`를 `false`에서 `true`로 바꾼다. [래퍼](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L292)는 `fullScreen`에서 `overFullScreen`으로 바꾸고 `backdropColor`를 건너뛴다. 아래 화면과 포커스를 별도로 확인한다. 명시한 표시 방식이 맞지 않는 경우와 밀어서 닫기에서 `onRequestClose`를 빠뜨린 경우는 [개발 진단](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L195)으로 남긴다.
3. 부모가 `true`를 유지하는 경우와 `false`를 반영하는 경우에 각각 닫기를 요청한다. iOS [표시 조건](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L275)은 [닫기 처리](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L315)로 해제될 때까지 `isRendered`도 읽는다. 이 지점에서 Android는 속성만 읽는다. 요청, 부모 갱신, 호스트 제거, 실제로 보이지 않는 시점과 포커스 복귀를 비교한다. 도중에 다시 여는 경우도 따로 둔다.

<a id="press"></a>

## RN12 · 길게 누르고 이동한 뒤 놓기

[Pressable](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L289)은 `unstable_pressDelay`를 `delayPressIn`으로 넘긴다. 활성 대상에 콜백 두 개를 연결하고 움직이지 않은 채 시작한다. 응답 권한을 받은 순간부터 센다. 유한 입력에서 [타이머](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L462)는 음수가 아닌 활성 지연에 [정규화](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L928)한 길게 누르기 지연을 더한다. 후자의 최솟값은 `10` ms다. 길게 누르기 지연 생략 시 `500` ms에서 활성 지연을 빼고 최솟값을 적용한다.

| 활성 지연 (ms) | `delayLongPress` (ms) | 권한 획득부터 예약 시각 (ms) |
| --- | --- | --- |
| 0 | — | 500 |
| 100 | — | 500 |
| 100 | 500 | 600 |
| 100 | 0 | 110 |
| 600 | — | 610 |

각 타이머 직전과 직후 한 틱, 동시일 때 이벤트 두 순서를 확인한다. [이동 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L502)는 거리가 한계를 초과해야 한다. [초기 한계](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L266)에서 누름 영역 안의 `10`과 `11`을 비교한다. 영역 밖에서 반복한다. 처리기가 있는 길게 누르기로 인식되면 [놓을 때 활성화](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L755)가 억제될 수 있다. [누름 해제 지연](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Pressability/Pressability.js#L783)은 기본 최소 누름 시간 `130` ms도 고려한다. 누른 스타일, 콜백 순서와 해제를 각각 확인한다. 예약 시각만으로 발송을 확정할 수 없다.

<a id="list"></a>

## RN13 · 행 삽입 후 끝으로 이동

- [FlatList 주석](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L125)과 [SectionList 주석](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/SectionList.js#L89)은 키와 인덱스를 설명한다. [공통 추출기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizeUtils.js#L246)는 객체의 널 계열이 아닌 `key`, 다음으로 `id`, 마지막으로 문자열 인덱스를 택한다. ID만 있는 행, 둘 다 없는 행, 둘 다 있는 행을 비교한다. 맨 앞에 항목을 하나 넣는다. 추출 결과, 마운트된 행 식별자, 선택과 지역 편집을 따로 적는다. [여러 열을 담은 행](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L556)은 셀 키를 이어 붙인다. 묶음이 바뀌면 행 키가 달라질 수 있다.
- 보이는 길이를 `400`으로 고정한다. `onEndReachedThreshold` 생략 시 [도우미](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedListProps.js#L325)는 `2`를 공급한다. 가상화를 끄면 [미리 렌더링](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedList.js#L815) 기준은 거리 `800` 미만이다. [우선순위 계산](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedList.js#L114)은 곱의 절반인 `400`과 다른 조건을 사용한다. 이 둘로 콜백 발송을 판정하지 않는다.
- [콜백](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedList.js#L1816)은 유효한 측정값, 대기 중인 스크롤 갱신 없음, 처리기, 창 안의 마지막 셀을 먼저 확보한다. 매번 초기화해 확인하면 생략 시 거리 `2`까지 통과하고 `3`은 탈락한다. `2`를 명시하면 `800`까지 통과하고 `801`은 탈락한다. 콘텐츠 길이, [영 근처 보정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedList.js#L1838), 반복 방문 시 억제, 벗어난 뒤 초기화를 기록한다. 첫 셀과 `onStartReachedThreshold`로 시작점에서도 반복한다.

<a id="sticky"></a>

## RN14 · 헤더 고정과 당겨서 새로고침

1. [FlatList 플래그](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/FlatList.js#L162)를 근거에 남긴다. 클리핑 생략 시 도우미가 Android에서 `true`를 낸다. iOS는 플래그가 기본값을 정한다. 명시적인 `false`와 `true`도 시험한다. 비어 있지 않은 `stickyHeaderIndices`를 추가한다. 목록이 `true`를 요청해도 [Android 콘텐츠 컨테이너](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1867)가 받는 클리핑 값은 `false`다. 고정 헤더가 있는 [바깥 스크롤 뷰](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1937)의 `scrollEventThrottle`은 `1`이다. 마운트된 행, 네이티브에 붙은 행, 보이는 행과 가려진 행을 따로 센다.
2. [새로고침 컨트롤](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1973)을 넣는다. iOS에서는 스크롤 뷰 안에 있다. Android에서는 스크롤 뷰를 감싸고 바깥 레이아웃 스타일을 받는다. `NP0343`과 달리 이 Android 내부 분기에서 `nestedScrollEnabled`의 기본값은 `true`다. 명시한 `false`는 유지된다. 드래그 수신 대상, 표시기 소유자, 자식 오프셋과 제어 상태의 종료를 적는다.

<a id="keyboard"></a>

## RN15 · 입력과 제출

- `NP0429`에서 생략과 `none`을 비교한다. [Android 래퍼](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L609)는 생략 시 `sentences`를 선택해 [호스트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L657)에 넘긴다. [네이티브 표기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/AndroidTextInputNativeComponent.js#L274)는 `none`이다. 키보드 언어와 종류를 고정한다. 대문자 변환 요청만으로 실제 입력 결과를 확정하지 않는다.
- `readOnly=false`와 `editable=false`의 [우선순위](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L923)를 확인한다. 전자가 편집 가능을 선택한다. `inputMode=none`은 [기본 키보드 종류](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L698)를 선택하고 포커스 시 소프트 키보드를 띄우지 않도록 요청한다. `enterKeyHint`와 `returnKeyType`을 바꿔 본다. 포커스, 선택, 소프트 키보드와 입력 내용을 각각 수집한다. Android는 널 계열이 아닌 `value`와 양수의 자식 수를 함께 받으면 거부한다.
- [제출](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L447)은 생략, `newline`, `submit`, `blurAndSubmit`으로 나눈다. 앞의 두 경우는 한 줄에서 `blurAndSubmit`, 여러 줄에서 `newline`이 된다. 나머지 둘은 그대로 전달된다. 부모가 편집을 거부하거나 수락한 뒤 값의 줄바꿈, 제출 횟수, 포커스 해제와 현재 포커스를 비교한다.

<a id="spin"></a>

## RN16 · 진행 표시기 중지와 재시작

`color`를 생략하면 [바인딩](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/ActivityIndicator.js#L113)은 iOS에서 [`#999999`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/ActivityIndicator.js#L28), Android에서 `null`을 선택한다. 명시한 `null`은 iOS 바인딩 기본값을 건너뛴다. 밝은 화면과 어두운 화면에서 실제 색을 확인한다. 한 변이 [`20`과 `36`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/ActivityIndicator.js#L181)인 `small`과 `large`를 비교하고 Android에서 숫자 크기 `24`를 넣는다. 영과 음수는 경계 사례로 둔다. [바깥 뷰](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/ActivityIndicator.js#L156)는 스타일이 따로 있다. `animating`과 iOS `hidesWhenStopped`를 바꾼다. 중지와 재시작 뒤 바깥 영역, 내부 그리기, 움직임과 접근성을 비교한다.
