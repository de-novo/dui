[English](../en/react-native-ios-cases.md) | [简体中文](../zh-CN/react-native-ios-cases.md) | 한국어

# iOS Fabric 화면 시나리오

[UI 지도](react-native-ui.md) · [iOS 갱신](react-native-ios-writes.md) · [재사용](react-native-ios-reuse.md) · [사례](react-native-ios-cases.md)

각 사례는 [RN `0.89.1`](react-native-ios-writes.md) 검사 제안이다. 고정한 로컬 데이터로 같은 빌드, 플래그, 장면, 표면, 기기 특성, 로캘, 배율, 글꼴과 시각을 기록한다. 초기 상태에서 입력 하나를 바꾸고 복원한 뒤 [재사용 객체](react-native-ios-reuse.md)에서도 반복한다. 선언값, 호스트 입력, 실제 객체·상태 변화, 모델 변환, 배치, GPUI 각 결과를 따로 남긴다. 독립적으로 얻은 네이티브 계층, 영역, 접근성 요소, 이벤트와 프레임에 대조한다. 처음 어긋난 곳을 기록하고 나중에 수정하면 초기 상태부터 재검사한다. 모든 비교는 `unverified`다.

<a id="rn154"></a>

## RN154 · 이동, 크기 조절, 화면 모양 변경

둥근 카드의 크기를 유지하고 위치만 옮긴 뒤 같은 백분율 이동과 기준점에서 너비를 두 배로 늘린다. [속성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L430)은 기존 기하를 기준으로 변환을 풀 수 있다. [배치](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L708)는 원점만 바뀐 경우를 구별하고 [크기에 따라 다시 계산한다](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L739). 단계별 모서리 곡선, 클리핑 마스크, 콘텐츠 영역과 입력 좌표를 확인한다. 애니메이션이 제어할 때 필터를 적용하고 `opacity`를 `0.5`로 두고 반복한다. [불투명도 조건](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L358)과 [색상 모양 변경](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L204)을 대조한다. 첫 프레임과 안정된 레이어를 남긴다.

<a id="rn155"></a>

## RN155 · 읽어 주는 범위와 초점 순서

조절 가능한 `View`에 대체 문구와 `min=20`, `now=50`, `max=80`을 준다. 문구를 지운다. [값 분기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L571)는 문구가 우선이다. 숫자 경로는 지역화된 백분율 포맷 전에 `50 / (80 - 20)`을 쓴다. 범위 내 상대 위치로 해석하면 `(50 - 20) / (80 - 20)`이다. 실제 노출 문자열, 낭독 결과와 시각 위치를 따로 확인한다. 일부 값도 빼 본다. 범위 폭이 영인 경우는 허용될 때만 경계 검사로 둔다.

위치는 그대로 두고 [ID 순서](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L541)를 바꾼다. 자손 하나를 숨기고 다른 ID를 제거한 뒤 순서를 지운다. 플래그, [해결된 요소](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L1578), 실제 이동과 다음 행동을 비교한다. [역할별 읽기 함수](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/View/RCTViewComponentView.mm#L1681)도 확인한다. 트리 출력만으로 낭독을 검증할 수 없다.

<a id="rn156"></a>

## RN156 · 순서가 바뀌어 도착한 텍스트

합성 텍스트에서 비어 있지 않은 구간을 선택한다. 초점을 두고 글자를 조합한다. 현재 네이티브 카운터보다 작고 같고 큰 값을 재생한다. [초기 상태](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L361)가 카운터를 채운다. 이후 상태와 [명령](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L649)은 일치를 검사한다. 명령이 일치해도 선택에는 [유효한 네이티브 위치](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L666) 두 개가 필요하다. 텍스트 판본, 대기 편집, 커서, 스크롤 위치와 콜백을 [RN150](react-native-android-cases.md#rn150)과 대조한다.

[여러 줄](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputComponentView.mm#L913)을 전환하고 [복사된 상태](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/TextInput/RCTTextInputUtils.mm#L21)를 본 뒤 글자 크기 범주와 키보드 모양을 바꾼다. 보안 입력은 [공개 제약](https://reactnative.dev/docs/textinput) 안에서 별도로 확인한다. ID 일치 여부에 따른 [보조 뷰 연결](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/InputAccessory/RCTInputAccessoryComponentView.mm#L71)을 비교한다. 다시 붙이면 초점이 있는 네이티브 컨트롤과 첫 표시 줄을 확인한다.

<a id="rn157"></a>

## RN157 · 같은 문구에 달라진 단락

문구는 유지한다. 단락을 좁히고 글자를 키운 뒤 인라인 첨부물 하나를 바꾸고 링크를 옮긴다. [상태 비교](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Text/RCTParagraphComponentView.mm#L146)는 마지막에 그린 상태와 첨부 여부를 볼 수 있다. [프레임 확정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Text/RCTParagraphComponentView.mm#L203), 줄 구간, 기준선, 선택 표시, 링크 입력 영역과 [접근성 제공자](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Text/RCTParagraphComponentView.mm#L277)를 비교한다. 선택 가능 여부와 두 행의 순서를 바꾸고 재사용 단락에서 다시 확인한다.

<a id="rn158"></a>

## RN158 · 키보드가 보일 때 회전

스크롤 양식의 마지막 입력에 초점을 둔다. 원본 및 보정 인셋, 콘텐츠 여백, 영역과 오프셋을 남긴다. 배율 `2`에서 안전 영역을 물리 픽셀 하나, 두 개만큼 바꾼다. [안전 영역 뷰](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/SafeAreaView/RCTSafeAreaViewComponentView.mm#L44)는 각 변을 반올림하고 절대 차이를 `1 / scale + 0.01`과 비교한다. 마지막으로 저장한 여백을 기준으로 엄격한 경계를 확인한다. [콘텐츠 보정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTScrollContentViewComponentView.mm#L52)은 별도로 본다.

[키보드 보정](https://reactnative.dev/docs/scrollview)을 켜고 콘텐츠 너비를 프레임보다 좁게, 같게, 넓게 바꾼다. [네이티브 조건](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTScrollViewComponentView.mm#L219)은 콘텐츠가 더 넓으면 건너뛴다. `1 / 60`초 주변의 `0`, `16`, `17` ms에서 [이벤트 간격 제한](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTScrollViewComponentView.mm#L410)을 본다. 네이티브 설정, 콜백 시점과 프레임 이동을 대조한다. 일시 중지 뒤 [위·왼쪽 보정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTScrollViewComponentView.mm#L523)과 그 블록에서 검사하지 않는 아래·오른쪽을 비교한다.

<a id="rn159"></a>

## RN159 · 첫 새로고침과 스위치 초기값

새로고침 중인 목록을 연다. 제목, 오프셋과 색조를 바꾼다. [속성 적용](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTPullToRefreshViewComponentView.mm#L95), [창 내부 배치](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTPullToRefreshViewComponentView.mm#L171), [프로그램이 바꾼 오프셋](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/ScrollView/RCTPullToRefreshViewComponentView.mm#L232)을 비교한다. 새로고침을 끝내고 떼었다가 돌아온다. 배치가 준비되기 전에 표시를 요청했을 수 있다. 콜백 수, 표시기 가시성과 첫 항목 위치를 본다.

첫 행에서 [스위치 재생](react-native-switch.md)을 쓴다. [초기 지정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L76)은 애니메이션 없이 적용하며 이후 변경은 움직일 수 있다. [이벤트 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L106)는 저장 값과 발신기를 본다. [명령](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Switch/RCTSwitchComponentView.mm#L142)은 애니메이션을 요청한다. 부모의 수락, 거절, 비활성 입력과 재사용을 시험한다. 손잡이 위치, 색조, 활성 상태와 콜백을 따로 보존한다.

<a id="rn160"></a>

## RN160 · 흐림 처리 중 이미지 교체

가장자리 색이 다른 로컬 이미지 A와 B를 쓴다. A에 흐림 처리를 요청한다. B를 먼저 전달하고 순서를 바꿔 반복한다. [관측자 교체](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L114), [응답 식별자](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L144), [로드 이벤트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L157), [뒤이은 이미지 반영](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L175)을 분리한다. 수신 시 관측자 검사가 해당 흐림 완료 블록에는 다시 나오지 않는다. A 대기, B 표시, A 완료 순서와 새 할당, 재사용을 각각 확인한다. 각 경계에서 객체와 픽셀을 본다. 늦은 덮어쓰기는 가설이다.

흐림 없이 [반복과 끝 여백](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L166)을 달리해 재시도한다. 이전 관측자, 현재 관측자 순으로 [실패](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L201)를 전달한다. 대체 표시, 비움, 가장자리와 이벤트 순서를 비교한다.

<a id="rn161"></a>

## RN161 · 창에 붙은 시트 닫기

창에 붙기 전에 표시를 켠다. [JS 유지 조건](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L275)과 [네이티브 표시](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Modal/RCTModalHostViewComponentView.mm#L175)를 대조한다. 투명도, 방향과 스와이프 허용을 바꾼다. [닫기 시도](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Modal/RCTModalHostViewComponentView.mm#L337), [대화형 닫기 완료](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Modal/RCTModalHostViewComponentView.mm#L345), 요청 처리와 [닫기 완료 콜백](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Modal/RCTModalHostViewComponentView.mm#L197)을 따로 기록한다. 장면 계층, 배경 어두워짐, 초점과 다시 연 뒤 첫 입력 대상을 확인한다. [RN153](react-native-android-cases.md#rn153)과 비교한다.

<a id="rn162"></a>

## RN162 · 숨긴 행을 조회할 때 바뀌는 상태

`VirtualView`가 실제로 붙는 분기에서 [초기 모드와 렌더 상태](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/VirtualView/RCTVirtualViewComponentView.mm#L61)를 남긴다. 숨김, 사전 렌더, 표시를 거친다. 같은 모드를 반복하고 역순으로 이동한다. 대상과 문턱 영역, [동기·비동기 전달](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/VirtualView/RCTVirtualViewComponentView.mm#L165), 부착된 자식과 첫 표시 프레임을 대조한다. 생략된 전이는 따로 둔다.

새 프로세스에서 시각 상태부터 캡처한다. 별도 실행에서는 표본을 얻기 전에 [접근성 개수와 초점 항목](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/VirtualView/RCTVirtualViewComponentView.mm#L96)을 조회한다. 둘 다 정적 플래그를 쓰는 [숨김 해제 함수](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/VirtualView/RCTVirtualViewComponentView.mm#L214)를 부를 수 있다. 관측으로 생긴 변화가 있으면 기록한다. 두 프레임을 하나의 초기 화면으로 합치지 않는다. 미해결 실험 이름은 구분한다.
