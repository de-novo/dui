[English](../en/react-native-environment.md) | [简体中文](../zh-CN/react-native-environment.md) | 한국어

# React Native 컴포넌트 외 UI 입력

[UI 지도](react-native-ui.md) · [색과 앱 상태](react-native-appearance.md) · [창과 글자 크기](react-native-metrics.md) · [접근성](react-native-accessibility.md) · [예제](#examples)

`0.89.1`의 [진입 이름 `100`개](../evidence/react-native/0.89.1/entry/roots.tsv) 중 [`32`개에는 컴포넌트 사례](react-native-views.md#cases)가 있다. [나머지 `68`개](../evidence/react-native/0.89.1/environment/roots.tsv)마다 하나의 검토 범위, 확인 가능한 플랫폼별 첫 모듈과 직접 연결된 예제를 기록했다. 중복 집계를 피하기 위한 분류다. 하나의 소스 의존성이 여러 화면에 영향을 줄 수 있다.

| 범위 | 이름 수 | 화면별로 보존할 것 |
| --- | --- | --- |
| `environment` | 14 | 현재와 변경 후의 테마, 창, 배율, 방향, 앱 상태, 시스템 가장자리와 접근성 설정을 보존한다. 훅 구독과 일회성 읽기를 구분한다. |
| `motion` | 6 | 시계, 구동 방식, 진행도, 보간, 중단과 마지막으로 반영한 배치. |
| `interaction` | 4 | 키보드 기하, 응답자 소유권, 누름 상태와 뒤로 요청을 처리한 대상. |
| `system` | 5 | 알림창, 시트, 토스트, 권한과 공유 요청. 앱의 가시적 변화와 독립 확인한 OS 표면을 나눈다. |
| `source` | 11 | [진입점, 표면, 네이티브 등록, 명령](react-native-views.md)과 진입 경로. 선택한 상태에 도달하는 의존성만 따라간다. |
| `reuse` | 9 | [스타일·색 처리](react-native-processing.md), [텍스트](react-native-view-cases.md), [이미지와 가상화 사례](react-native-collection-cases.md)를 재사용한다. 보이는 노드를 추가하지 않는다. |
| `excluded` | 17 | 개발 도구, 이벤트 전달, 데이터 서비스와 비시각 효과. 앱이 표시하거나 반응하는 입력값만 보존한다. 서비스 호출과 개발용 오버레이는 제외한다. |
| `compatibility` | 2 | [`Touchable`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L430)은 호환용 값이다. [`InteractionManager`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L442)는 개발 모드에서 접근을 거부한다. 현재 컴포넌트 수에 더하지 않는다. |

<a id="examples"></a>

## 공식 모바일 예제의 직접 연결

[RNTester](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L1)의 [`83347d9dad0e9049beaa0ed77826832534af0bc2`](https://github.com/react/react-native/tree/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester)에서 `packages/rn-tester/js/` 아래 `__tests__`를 뺀 `.js` 파일 `273`개를 확인했다. 그중 `237`개가 `examples/`에 있다. [연결 색인](../evidence/react-native/0.89.1/environment/uses.tsv)의 `tester/`는 `packages/rn-tester/`다. 예제를 실행하지 않았다. 파일이 있어도 선택한 앱 경로에 들어가는지 따로 확인해야 한다.

- 파일 `218`개에 `react-native` 루트와 파일의 고유 쌍 `938`개가 있다. 이름 있는 값 가져오기 `831`개, `require` 구조 분해 `96`개, 로컬 별칭에서 구조 분해 `11`개다. 타입 전용 가져오기는 제외했다. 컴포넌트 이름 `24`개에 쌍 `564`개, 다른 이름 `39`개에 쌍 `374`개다.
- `sites`에는 로컬 이름의 어휘 일치 `4308`개와 줄 번호가 있다. 멤버 태그를 포함한 시작 태그, 계산하지 않은 직접 멤버 접근과 직접 호출·생성을 센다. 연결 `8`개에는 일치가 없다. 예를 들어 [`RootTagContext`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/TurboModule/SampleTurboModuleExample.js#L20)는 값으로 전달된다. 추가 별칭, 범위, 래퍼, 내부 가져오기와 계산 속성은 별도로 확인해야 한다.
- [내부 검사 참조](react-native-host-cases.md#inputs)는 분리한다. 이 수치는 조사할 위치를 제공한다. 기기 지원률이나 [#2247](https://github.com/de-novo/dui/issues/2247)의 향후 독립 시연 두 건으로 세지 않는다.
