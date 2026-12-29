[English](../en/react-native-android-cases.md) | [简体中文](../zh-CN/react-native-android-cases.md) | 한국어

# Android 갱신과 재사용 시나리오

[UI 지도](react-native-ui.md) · [Android 관리자](react-native-android-writes.md) · [삭제와 재사용](react-native-android-resets.md) · [사례](react-native-android-cases.md)

RN `0.89.1`용 검사 제안이다. [호스트 한계](react-native-host.md)와 [공통 모델 공백](react-native-model.md)부터 본다. 빌드, 플래그, API, 밀도, 글자 배율, 로캘, 테마, 표면, 마운트 객체와 프레임을 기록한다. 공개 입력 → 전달된 차이 → 함수·상태 → 측정 결과·다음 행동을 보존한다. 모델 필드, 공통 기하, GPUI 두 경로의 그리기를 분리한다. 동일 판본에서 독립적으로 얻은 Android 뷰·접근성 트리, 이벤트 기록과 픽셀에 각각 대조한다. 기준이 없으면 해당 비교를 `unverified`로 둔다. 실행 결과는 없다.

<a id="rn147"></a>

## RN147 · 뒷면, 그림자와 쌓임 순서

두 대상을 겹친다. `opacity`는 `0.4`, `backfaceVisibility`는 `hidden`으로 두고 한 축을 `-90`, `0`, `89`, `90`도로 회전한다. [뷰 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/view/ReactViewManager.kt#L453)는 변환 뒤 [조건부 알파](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/view/ReactViewGroup.kt#L1045)를 다시 적용한다. 앞면 알파를 쓰려면 네이티브 X·Y 각도가 모두 `[-90, 90)`에 있어야 한다. 행렬 분해 뒤 실제 각도를 남긴다. 불투명도, 변환을 차례로 지운다. 새 뷰와 비교하고 알파와 별도로 입력 순서를 확인한다.

[높이](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L302)를 영점 양쪽으로 바꾸고 정적 위치와 상대 위치에서 `zIndex`를 바꾼다. [빈 Java 함수](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L320)와 [C++ 순서 결정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/ConcreteViewShadowNode.h#L108)이 공존하며 정적 위치의 순서 번호는 `0`이다. [서랍 재정의](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/drawer/ReactDrawerLayoutManager.kt#L145)도 따로 본다.

<a id="rn148"></a>

## RN148 · 적용되는 변이 달라지는 테두리

`120 × 60` 상자에 전체 반지름, 다른 좌우 모서리, 위쪽 시작과 시작·시작 모서리를 준다. 우선하는 값부터 제거한다. [왼쪽 위](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/style/BorderRadiusStyle.kt#L157)는 LTR에서 시작·시작 → 위쪽 시작 → 왼쪽 위 → 전체 순이다. RTL에서는 시작·끝 → 위쪽 끝 → [교환 시 오른쪽 위, 미교환 시 왼쪽 위](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/style/BorderRadiusStyle.kt#L178) → 전체 순이다. `0`, `50%`, 큰 반지름을 넣는다. 상자 크기를 바꿔 두 축과 잘린 자식을 비교한다.

두께를 양수로 두고 각 변에 다른 색을 준다. 왼쪽만 변경하고 지운 뒤 초기 입력 순서를 뒤집어 텍스트 입력과 세 스크롤 관리자에서 반복한다. [그룹 인수](../evidence/react-native/0.89.1/android/groups.tsv), [그리기 입력](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BackgroundStyleApplicator.kt#L179)과 변의 픽셀을 대조한다. 관측한 변만 모델에 확정값으로 보존한다.

<a id="rn149"></a>

## RN149 · 상태 삭제와 키보드 초점

선택·확장·비활성 상태와 이름 있는 행동이 있는 행에 초점을 둔다. 필드를 거짓으로 바꾸기, 빈 객체, 전체 상태 제거를 비교한다. [null 상태](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L399)는 [비활성 정리](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L455) 뒤 반환한다. 맵에서 선택을 빼면 선택을 해제하며 확장은 별도 키 조건을 쓴다. [null 행동](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L497)은 바로 반환한다. 활성 상태, 태그, 노출 노드, 읽은 문구와 행동 가능 여부를 남긴다. 태그만으로 화면 낭독 결과를 확정할 수 없다.

[초점 허용](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/view/ReactViewManager.kt#L423)을 전환하고 [왼쪽](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/view/ReactViewManager.kt#L261)과 오른쪽을 다른 이웃에 연결한 다음 일반 행으로 재사용한다. [기본 초기화 목록](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/BaseViewManager.java#L155)에는 오른쪽이 있고 왼쪽은 보이지 않는다. 잔류를 보고하기 전에 동일 객체와 새 객체에서 양쪽 이동을 비교한다.

<a id="rn150"></a>

## RN150 · 늦게 도착한 편집과 서체 변경

제어 값과 비어 있지 않은 선택으로 시작한다. 조합 문자를 넣고 지운 다음 최신 갱신 앞에 이전 갱신을 보낸다. [선택](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactEditText.kt#L509)과 [텍스트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactEditText.kt#L780)는 네이티브 이벤트 수를 쓴다. 미만·같음·초과를 확인한다. 양 끝을 지정하면 현재 텍스트 길이로 제한되는지 본다. 마스킹한 입력에서 동일 텍스트로 반복하면 일찍 반환할 수 있다. 합성 내용의 범위와 길이를 기록하고 실제 비밀 값은 남기지 않는다.

[여러 줄과 보안 플래그](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactTextInputManager.kt#L688)를 따로 바꾸고 키보드 타입과 글꼴 축을 함께 바꾼다. [확정 단계](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactTextInputManager.kt#L906)가 대문자화를 조정하고 입력 타입을 반영한 뒤 마지막에 서체를 갱신한다. [입력 타입 변경](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactEditText.kt#L603) 후 선택을 확인한다. `lineHeight`를 `20.75`로 설정하고 지운다. [`AW186`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactTextInputManager.kt#L224)은 `defaultFloat`를 지정하지만 [정수 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/ViewManagersPropertyCache.kt#L139)는 `20`과 `defaultInt`의 `0`을 쓸 수 있다. [선언 상수](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/uimanager/ViewDefaults.kt#L12)도 `0`이다. [텍스트 속성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/textinput/ReactEditText.kt#L392)에는 다시 실수가 들어간다. 배율 변경 후, [배율을 끄거나 제한한 상태](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/TextAttributes.kt#L65)에서 기준선·잘림·커서를 대조한다.

<a id="rn151"></a>

## RN151 · 선택 가능 단락과 미리 배치한 단락

인라인 이미지와 링크가 있는 단락에서 선택 가능 여부를 바꾼다. [`userSelect`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L199)와 `selectable`을 모두 바꾼다. [호스트 선택](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L304)과 [등록 플래그](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L99)를 추적한다. [Kotlin 기본값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/internal/featureflags/ReactNativeFeatureFlagsDefaults.kt#L124)은 준비된 텍스트를 켠다. [해당 함수](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/PreparedLayoutTextViewManager.kt#L128)는 선택이 꺼져 있는지 검사한다. 선택 가능한 단락을 그 함수에 강제로 보내 공개 경로로 간주하지 않는다.

너비·배율·어두운 테마·블록 색을 하나씩 바꾼다. [준비 데이터](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/PreparedLayoutTextViewManager.kt#L75)와 [일반 텍스트 상태](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/text/ReactTextViewManager.kt#L134)를 비교한다. 줄 수, 기준선, 인라인 경계, 링크 대상, 선택 강조와 대조가 필요한 그룹 번호 두 개를 본다. 새 상태에 이전 글리프나 이전 링크 대상이 섞이면 불일치다.

<a id="rn152"></a>

## RN152 · 같은 행을 계속 보이게 유지하기

중첩 목록에서 스크롤해 행에 초점을 두고 앞에 형제를 추가한 다음 글자 배율을 바꾸고 멀리 갔다가 돌아온다. 항목 키, 오프셋, 뷰포트, 잘린 자식과 부착된 자식, 처음 보이는 행과 입력 대상을 남긴다. [가로 선택](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/ScrollView.js#L1788)은 호스트를 바꾼다. [세로 관리자 함수](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/scroll/ReactScrollViewManager.kt#L431)는 비어 있다. [중첩 관리자 스위치](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/internal/featureflags/ReactNativeFeatureFlagsDefaults.kt#L204)는 기본으로 꺼져 있다. [중첩 제스처 참여](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/scroll/ReactScrollViewManager.kt#L203)를 따로 바꾼다.

`snapToInterval`은 `10.25`, 밀도는 `2`로 둔다. [관리자](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/scroll/ReactScrollViewManager.kt#L113)가 소수 부분을 버려 `20`픽셀로 만든다. 실제 정지 위치는 따로 대조한다. [클리핑](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/scroll/ReactScrollViewManager.kt#L150)을 바꾸고 [위치 유지](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/scroll/ReactScrollViewManager.kt#L387)를 제거한다. 분리된 행을 삭제된 경로로 세지 않는다.

<a id="rn153"></a>

## RN153 · 닫기 요청 뒤에도 남는 화면

초점이 있는 컨트롤 위에 모달을 연다. [표시 기본값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L238)은 참이다. Android의 [JS 분기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L275)가 그릴지 정하며 [`setVisible`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/modal/ReactModalHostManager.kt#L68)은 비어 있다. 바탕 표면과 대화상자 창을 모두 남긴다. [투명도](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/modal/ReactModalHostView.kt#L412), [애니메이션 유형](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/modal/ReactModalHostView.kt#L98)을 차례로 바꾼다. [표시·갱신](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/modal/ReactModalHostView.kt#L257) 시 배경 어두워짐, 인셋, 대화상자 식별자와 초점을 비교한다.

[뒤로 가기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/modal/ReactModalHostView.kt#L299)를 보낸다. 첫 처리에서는 `visible`을 참으로 유지한다. 다음에는 거짓으로 바꾸고 다시 연다. 요청 수, 제거, 초점 복귀와 다음 터치 대상을 대조한다. 콜백만으로 닫힘을 확정할 수 없다. 관측하지 못한 창을 별도 공백으로 둔다.
