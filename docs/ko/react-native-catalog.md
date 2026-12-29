[English](../en/react-native-catalog.md) | [简体中文](../zh-CN/react-native-catalog.md) | 한국어

# React Native의 iOS·Android 예제 화면

[UI 지도](react-native-ui.md) · [예제 목록](react-native-catalog.md) · [경로 검사](react-native-catalog-cases.md) · [시각 검사](react-native-visual-tests.md)

[`SwitchExample/basic`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L3)부터 본다. [모듈 색인](../evidence/react-native/0.89.1/catalog/modules.tsv)에서 OS별 `SwitchExample`을 찾고 [예제 색인](../evidence/react-native/0.89.1/catalog/examples.tsv)에서 `basic`을 고른다. 선언, 렌더 위치와 검사 링크를 연다. 같은 항목이 모듈 목록 안에 있거나 단독으로 선택될 수 있다. 상위 뷰, 주변 조작부와 뒤로 가기 동작이 달라진다.

[고정 판본](react-native-host.md)의 [RNTester 프로젝트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L3)는 [#2241](https://github.com/de-novo/dui/issues/2241)의 구체적인 앱 사례를 제공한다. 소스 기준 목록이다. 앱을 빌드하거나 실행하지 않았다. 실제 접근과 픽셀 비교는 모두 `unverified`다. [#2247](https://github.com/de-novo/dui/issues/2247)의 추후 시연 두 건과도 별개다.

<a id="totals"></a>

## 집계 단위

| 소스 단위 | iOS | Android | 해석 |
| --- | --- | --- | --- |
| [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.ios.js#L15)와 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterList.android.js#L17) 등록 | 85 | 81 | 조건부 포함 컴포넌트, API, 실험 화면. |
| UI 분석 모듈 | 70 | 68 | 컴포넌트 각각 `32`·`29`개와 API `38`·`39`개. |
| 전체 예제 위치 | 658 | 628 | 모든 조건을 포함해 OS·등록·소스 위치별 한 번 집계. |
| UI 예제 위치 | 617 | 589 | 플랫폼 필터로 숨을 수 있는 선언 포함. |
| 목록 안의 예제 | 514 | 486 | [목록에 바로 표시](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L57). |
| 개별 카드 | 49 | 48 | [눌러서 선택](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L45). |
| 유일한 예제 | 20 | 21 | [단일 예제 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L79). |
| 목록에서 숨김 | 11 | 11 | [명시적 숨김](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L69). |
| 다른 플랫폼 | 23 | 23 | [목록 렌더 시 생략](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L39). |
| 이름으로 지정 가능한 경로 | 307 | 325 | 별도 축이다. 숨김과 다른 플랫폼 예제도 포함한다. |
| 시각 검사에서 지정 | 37 | 36 | [캡처 요청](react-native-visual-tests.md)이 같은 대상을 반복할 수 있다. |

모듈 표시 방식 다섯 행이 UI 위치 `1206`개를 나눈다. 서로 다른 선언 행 참조 `707`개와 렌더 행 참조 `684`개를 공유한다. 위치를 센 값이므로 고유 화면 수와 다르다. [루트 바인딩 수](react-native-environment.md#examples)는 도우미도 포함하는 별도 지표다.

<a id="method"></a>

## 집계 범위 재확인

1. 양쪽 목록과 [비어 있는 내부 추가분](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/utils/RNTesterListFbInternal.js#L13)을 따른다. 상대 경로, 플랫폼 접미사, 이름·기본 내보내기, 로컬 배열, 펼치기, 고정 목록 변환과 플랫폼별 추가를 대조한다. 등록 조건과 [예제 플래그](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/types/RNTesterTypes.js#L11)를 유지한다. `tester/`는 판본 `83347d9dad0e9049beaa0ed77826832534af0bc2`의 `packages/rn-tester/`다. 예제 코드를 실행하지 않았다.
2. 표시되는 조작부, 배치, 그리기, 접근성, 입력, 시스템 UI나 화면에 영향을 주는 환경이 주제면 포함한다. [잘못된 스타일 값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/InvalidProps/InvalidPropsExample.js#L26)도 화면 실패 확인에 쓴다. 나머지는 색인·경로·개수만 남긴다. `diagnostic`, `system-api`와 `sandbox`에 등록 `28`개, 위치 `80`개가 있다. 부수적인 버튼만으로 네트워크, 타이머나 개발 도구 예제를 시각 요구사항에 넣지 않는다.
3. 이 판본에서 `os`, `key`, `ordinal`로 연결한다. 판본이 바뀌면 이름과 소스를 다시 본다. `formation`은 배열 진입 방식, `selectedWrapper`는 단독 선택 시 부모다. `inModule`은 검색어가 없는 기준이다. `directTests`와 `captureIds`는 명시 대상을 기록한다. 대시는 해당 축에 값이 없다는 뜻이다. 더 작은 집합으로 좁힐 때 상위 조건도 보존한다.
