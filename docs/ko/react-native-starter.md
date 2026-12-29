[English](../en/react-native-starter.md) | [简体中文](../zh-CN/react-native-starter.md) | 한국어

# React Native iOS·Android 시작 화면

[UI 지도](react-native-ui.md) · [배포본 입력](react-native-companions.md) · [시작 화면](react-native-starter.md) · [팝업 메뉴](react-native-popup.md)

[iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L62) 또는 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L72)에서 `rntester://example/NewAppScreenExample`로 진입한다. [유일한 예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/NewAppScreen/NewAppScreenExample.js#L21)에는 이름이 없다. [모듈 뷰](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L79) 아래에 예제의 바깥 `ScrollView`와 패키지의 [안쪽 스크롤 뷰](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L65)가 있다. 스크롤·잘림·여백의 소유자를 판단하기 전에 둘 다 측정한다.

<a id="inputs"></a>

## 입력·자산·스타일 소유자

| 입력 | 소스에서 확인한 결과와 남은 검사 |
| --- | --- |
| [`templateFileName`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L49) | 기본값은 `App.tsx`다. [안내 영역 상한 `320`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L170) 안에서 인라인 굵기, 문장부호, 이모지 대체와 줄바꿈을 본다. |
| [`safeAreaInsets`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L51) | 네 값 모두 기본 `0`이다. 위·물리 좌우는 [바깥 뷰](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L58)의 안쪽 여백이다. 아래는 스크롤 뷰 스타일에 준다. 부모 여백을 따로 본다. |
| [외관](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/Theme.js#L46) | `dark`만 어두운 팔레트를 고른다. [색상 `6`쌍](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/Theme.js#L16)을 비교한다. [텍스트 스타일](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/Theme.js#L64)은 테마 색 뒤에 와서 덮을 수 있다. |
| [판본](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L123) | [JS 판본](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Core/ReactNativeVersion.js#L28)은 `0.89.1`이다. [엔진 행](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L131)은 `HermesInternal`에 달려 있다. 행이 있어도 판본을 읽지 못할 수 있다. 실제 문구를 기록한다. |

[스타일 위치](../evidence/react-native/0.89.1/companion/styles.tsv)에는 시작 화면의 스타일 묶음 `11`개에 필드 `47`개, 인라인 선택 `10`개와 테마 문구 분기 `2`개가 있다. 나머지 메뉴 컨테이너 필드 `4`개와 개발용 대체 필드 `3`개는 [팝업](react-native-popup.md)이다. `66`개 기록이 선언 경로 `31`개를 쓰며 서로 다른 목적지 후보 `33`개로 이어진다. 팔레트 열의 대시는 팔레트 멤버를 고르지 않는 행이다. 조건식은 입력과 분기로 남긴다.

<a id="rn121"></a>

## RN121 · 너비 경계 확인

[창 너비](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L55) `599`·`600`·`601`을 비교한다. [카드 상한](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L103)은 `600`까지 `360`, 초과하면 `240`이다. [앱 외곽 높이 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L111)와 축을 구분한다. [줄바꿈 컨테이너](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L184)는 간격 `12`와 최대 너비 `800`을 요청한다. 카드 너비 `240`을 전부 쓰면 주변 여백 전 두 장은 `492`, 세 장은 `744`가 필요하다. 실제 안쪽 너비가 각 경계와 그 양쪽 한 단위일 때 열 수, 간격과 순서를 기록한다. 조건부 산술 검사다.

<a id="rn122"></a>

## RN122 · 테마에 따라 이미지 전환

[원본 이미지 두 개](../evidence/react-native/0.89.1/companion/assets.tsv)는 `600 × 600`이다. FFmpeg와 ImageMagick으로 각각 독립 해독한 RGBA 바이트가 일치했다. 두 알파 평면도 완전히 같고 각각 투명 `251579`, 반투명 `11485`, 불투명 `96936`픽셀이다. 색 바이트는 다르다. [선택 자산](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L68)과 [요청 높이 `80`·비율 `1`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L156)부터 배율과 샘플링까지 추적한다. 스크롤 중 테마를 바꾸고 자산과 팔레트가 함께 바뀌는지 본다. 윤곽만 맞으면 이전 색이 남아도 놓친다.

<a id="rn123"></a>

## RN123 · 중첩 스크롤과 큰 글자

수정하지 않은 예제를 먼저 기록한다. 별도 컴포넌트 검사에는 여러 문자가 섞인 긴 파일 이름과 비대칭 여백을 쓴다. 기본·확대 글자에서 바깥 표시 영역, 안쪽 스크롤 범위, 콘텐츠 이동량, 마지막으로 도달 가능한 카드, 줄바꿈과 초점 노출을 본다. RTL로 반복한다. 양쪽 스크롤 뷰에 같은 여백을 임의로 적용하지 않는다. 세로 위치를 대조하기 전에 엔진 행 유무를 기록한다.

<a id="rn124"></a>

## RN124 · 누르기·취소·동작 격리

[순서별 목적지](../evidence/react-native/0.89.1/companion/links.tsv)는 `12`개다. 소스 위치·제목·설명·목적지로 맞춘다. [렌더 반복](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L93)은 위치를 키로 쓴다. 첫 카드와 마지막 카드에서 자식 불투명도 `0.6`, [밑색](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableHighlight.js#L163), 누름 해제와 끌기 취소를 본다. [래퍼](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableHighlight.js#L249)는 접근 가능이 기본이다. 양쪽 OS에서 실제 이름, 역할, 초점 순서와 실행을 확인한다. URL 대상만으로 링크 역할로 읽히는지 알 수 없다.

누름을 마치면 [개발 서버 동작](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L27)으로 `open-url`에 `POST`를 요청한다. 의도한 대상과 차단 또는 사용 불가 결과를 남긴다. 기본 경로는 요청 전송, 서버 실행, 브라우저 열기나 탐색 결과 추정을 하지 않는다. 개발 서비스가 실패해도 분석에서는 마지막으로 확인한 UI를 유지한다.
