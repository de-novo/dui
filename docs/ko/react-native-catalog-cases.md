[English](../en/react-native-catalog-cases.md) | [简体中文](../zh-CN/react-native-catalog-cases.md) | 한국어

# React Native 화면 비교 전 경로 확인

[UI 지도](react-native-ui.md) · [예제 목록](react-native-catalog.md) · [경로 검사](react-native-catalog-cases.md) · [시각 검사](react-native-visual-tests.md)

[검사에서 지정한 대상](../evidence/react-native/0.89.1/catalog/routes.tsv)은 요청 위치별로 해당 OS마다 한 행이다. `resolution`은 고정한 JS 선택 규칙만 설명한다. 링크를 열지 않았다. 사례별 진입 경로, 모듈 키, 예제 이름, 검색어, 목록 위치, 부모 경계, 초점과 복귀 지점을 보존하고 상태가 바뀐 후 다시 확인한다.

<a id="rn86"></a>

## RN86 · 같은 모듈인지 확인

- 모듈을 선택하지 않은 [컴포넌트 탭](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/testerStateUtils.js#L27)에서 시작한다. [목록과 최근 항목](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/testerStateUtils.js#L51)을 고정한다. [색인](../evidence/react-native/0.89.1/catalog/modules.tsv)에서 `67`쌍은 키와 파일이 같다. [iOS 텍스트와 입력](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L128) 및 [Android 항목](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L129)은 같은 키에 다른 파일이다. [레이아웃 이벤트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L54)는 [다른 그룹](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L264)에 들어가기도 한다. 검색이나 최근 사용 목록에 같은 모듈이 다시 나와도 개수가 늘지 않는다.
- [`SectionListIndex`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L109)와 [`SectionListExample`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L109)은 같은 모듈이다. [짧은 이름](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/sectionlist-viewability.yml#L5)을 [접미사 확장](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L202)하면 각 키로 연결될 수 있다. 입력과 실제 선택 키를 남긴다. 반대 플랫폼의 전체 키로 반복한다. 후보가 없으면 미해결로 둔다. 파일을 공유하는 다른 쌍인 [`AnExApp`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L199)과 [Android 키](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L194)도 비교한다.

<a id="rn87"></a>

## RN87 · 직접 URL이 없는 항목

[허용 문법](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L188)은 각 구간에 ASCII 영문자, 숫자, 밑줄과 하이픈을 허용한다. 모듈 후보 하나와 예제 지정 시 [정확한 일치 하나](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L226)가 필요하다. 누락, 초과, 대소문자 변경, 공백과 퍼센트 인코딩을 대조한다. [공백이 있는 예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Animated/CombineExample.js#L20)도 카드에서 선택할 수 있다. 제목 검색은 별도 경로다.

UI 모듈 안에서 `554`개는 이름이 없고 `20`개는 이름이 문법 밖이다. Android에는 [텍스트 입력 키](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L139)와 위 애니메이션 키에도 공백이 있다. 표시 제목으로 URL을 만들지 말고 수동 선택을 점검한다. 경로 우회, 부재나 모호성이 있는 항목은 `unverified`다.

<a id="rn88"></a>

## RN88 · 숨김 행과 플랫폼 제한

[일반 목록](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L66)은 숨긴 예제를 검색 전에 빼고 렌더할 때 플랫폼을 검사한다. [직접 선택](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L276)은 전체 배열에서 이름을 찾는다. [단일 부모](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L82)는 이 목록 검사를 거치지 않는다. 선택된 렌더 함수가 표시를 거부하는지, 네이티브 서비스가 필요한지 본다. 이름 일치만으로 OS에서 표시를 보장할 수 없다.

- 숨긴 위치 `22`개 모두 이름이 있다. [숨긴 섹션 사례](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/SectionList/SectionList-onViewableItemsChanged-horizontal-waitForInteraction.js#L19)와 [기능 검사 요청](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/sectionlist-viewability.yml#L25)을 비교한다. 플랫폼별로 펼치면 기능 검사 링크가 숨긴 위치 `11`개를 지정한다. 상호작용 전후의 표시 행, 스크롤 오프셋, 초점과 콜백 시점을 적는다.
- 다른 플랫폼용 `46`개 중 `16`개는 이름으로 지정할 수 있다. [이미지 예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1970)는 iOS용이다. [시각 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/image.yml#L17)도 그쪽에서만 요청한다. Android에서 구문상 선택 가능해도 Android 캡처가 생기지는 않는다.

<a id="rn89"></a>

## RN89 · 모듈이 있어도 예제는 조건부인 경우

- [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L371)와 [Android 목록](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L399)에서 관찰자 API와 성능 항목 조회의 가용성을 열거 전에 기록한다. UI 안에 조건부 위치가 `32`개 있다. [변경 관찰 예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/MutationObserver/MutationObserverIndex.js#L25)는 바깥 모듈 검사에 더해 두 번째 항목에 교차 관찰자의 정의 여부가 필요하다. 없으면 단일·복수 표시를 다시 판정한다.
- [애니메이션 백엔드 플래그](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/AnimationBackend/AnimationBackendIndex.js#L19)를 한 번에 하나씩 바꾼다. OS별 가능한 예제 `4`개와 빈 배열을 비교한다. 등록 모듈과 설명을 개별 애니메이션의 지원 여부와 구분한다. 성능 예제에서는 보이는 조작부만 다루며 성능을 판정하지 않는다.

<a id="rn90"></a>

## RN90 · 이전 화면으로 복귀

1. [카드](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterNavigationReducer.js#L106)로 개별 예제를 연다. 뒤로 가면 활성 모듈이 남아야 한다. [직접 링크](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterNavigationReducer.js#L131)로 반복하면 [뒤로 가기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterNavigationReducer.js#L113)는 모듈을 비우고 컴포넌트 탭을 고른다. 제목 외에도 초점 복원, 최근 목록과 스크롤 위치 보존을 비교한다.
2. [시작 시점과 실행 중 URL 전달](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L261)을 구분한다. [시각 검사 도우미](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/helpers/open-example.yml#L3)는 앱을 다시 시작하고 같은 링크를 두 번 열도록 요청한다. 마운트 횟수, 상태 초기화·보존, 반복 콜백과 [화면 높이](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L301)를 비교한다. 요청이 두 번 적혀 있어도 실제 이벤트 두 번이나 독립 표본 두 개를 입증하지 않는다.
