[English](../en/react-native-host-inputs.md) | [简体中文](../zh-CN/react-native-host-inputs.md) | 한국어

# React Native 호스트로 넘어가는 필드

[UI 지도](react-native-ui.md) · [호스트 입력](react-native-host-inputs.md) · [뷰 설정](react-native-view-config.md) · [화면 검사](react-native-input-cases.md)

`TextInput`부터 본다. [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/AndroidTextInputNativeComponent.js#L618)는 `mostRecentEventCount`를 명시하고 [래퍼](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L287)가 값을 공급한다. iOS [한 줄](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/RCTSingelineTextInputNativeComponent.js#L33)과 [여러 줄](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/RCTMultilineTextInputNativeComponent.js#L37) 등록은 열린 객체를 받는다. 타입의 키만 세면 [공통 설정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/RCTTextInputViewConfig.js#L21)을 놓친다. 이름, 선택, 실제 전달을 따로 추적한다.

[RN `0.89.1`](react-native-entry.md) `83347d9dad0e9049beaa0ed77826832534af0bc2`와 [비교 시점의 dui](https://github.com/de-novo/dui/tree/6df38f515b863cd27072c9e4193dffb2657abe2c/docs)가 기준이다. 구문·소스 근거다. 타입 검사기, 생성기, 대상 앱, 렌더 호스트를 실행하지 않았다. [앱 전용 호스트](react-native-app-views.md)는 따로 다룬다.

<a id="lookup"></a>

## 조회 순서와 집계 기준

| 표 | 행 | 해석 |
| --- | --- | --- |
| [호스트](../evidence/react-native/0.89.1/inputs/hosts.tsv) | 28 | 레지스트리 조회 `10`개, 글자 클래스 등록 `3`개, Codegen 호출 `15`개. [분기 이름](../evidence/react-native/0.89.1/native/branches.tsv)으로 OS를 고른다. |
| [선언](../evidence/react-native/0.89.1/inputs/declarations.tsv) | 397 | 파일 `23`개에서 필드명 `323`개. 선언 단위로 `NH`를 연결한다. `382`개가 하나 이상의 호스트에 남는다. |
| [배치](../evidence/react-native/0.89.1/inputs/placements.tsv) | 3004 | 호스트와 최종 필드명 쌍. 소유 경로, OS별 동명 공개 입력, 속성과 리스너 출처를 추적한다. |
| [변경](../evidence/react-native/0.89.1/inputs/changes.tsv) | 167 | 교체 `158`건, 제외 `9`건. 이전·교체·최종 ID를 따로 따라간다. |

호출의 제네릭 인수를 사용하고 글자는 [선언한 호스트 타입](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L81)을 본다. 가져온 별칭, 읽기 전용 래퍼, 순서대로 펼친 필드와 명시적 제외를 따라간다. 등록 `26`개는 필드를 열거한다. 열린 입력은 미상이다. 패키지 `types_generated`의 같은 경로에 호스트 타입 표기가 대응하는 것은 파일 `4`개의 등록 `6`개다. 대응 열은 표기 위치만 식별한다.
[공개 선언](../evidence/react-native/0.89.1/props/owners.tsv)과 파일·행·필드가 같은 항목은 `195`개다. `167`개는 이름만 같고 `35`개는 동명 공개 필드가 없다. 이 페이지에서 두 번 나오는 `167`은 서로 다른 집계다. 필드 옆의 공개 항목은 [분기](react-native-views.md)에서 이름이 같다는 뜻이다. `children`, `style`, 이벤트, 참조와 접근성 별칭은 서로 다른 경로를 탈 수 있다. 대시는 해당 축에 일치가 없다는 뜻이다.

<a id="values"></a>

## 존재 여부·값 범위·기본값

- 선언 `8`개에는 선택 표기가 없다. `mode`, `mostRecentEventCount`, `drawerBackgroundColor`, `indeterminate`, 양쪽 `refreshing`과 양쪽 `renderState`를 본다. [진행 표시기 래퍼](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroid.android.js#L51)는 `indeterminate` 생략 시 `true`를 공급한다. [서랍](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/drawerlayoutandroid/specs/AndroidDrawerLayoutNativeComponent.js#L53)은 별칭에서 널을 허용하는 색상을 명시한다. 존재 여부와 널 허용은 별개다.
- [값 범위 기준](react-native-values.md)으로 교체 전 유한 `132`개, 혼합 `2`개, 기타 형태 `262`개, 빈 타입 `1`개다. 구문 기준이다. 수치 한계, 강제 변환, 환경 기본값, 실제 거절 여부는 해당 단계의 근거가 있을 때만 적는다. 키 부재, 명시한 `undefined`, `null`, 영, 빈 문자열, 이전 값 해제를 구분한다.
- [기본값 `38`건](../evidence/react-native/0.89.1/values/native.tsv)을 원본 위치와 필드로 연결한다. [`WithDefault`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CodegenTypes.js#L42)는 첫 인수에 널 허용을 적용하고 둘째 인수를 후보로 보존한다. [`supportedOrientations`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/modal/specs/RCTModalHostViewNativeComponent.js#L121)는 배열 원소 선택지 `5`개를 갖는다. `portrait` 표기만으로 실제 배열이나 방향을 확정할 수 없다.

[설정과 이벤트](react-native-view-config.md)를 확인한 뒤 [모델 대응](react-native-model.md)을 배정한다. 이름이 없으면 추적 과제로 둔다. 지원 판정에는 독립 결과가 필요하다.
