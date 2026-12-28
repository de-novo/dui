[English](../en/react-native-actions.md) | [简体中文](../zh-CN/react-native-actions.md) | 한국어

# React Native 동작과 화면 변화

[UI 지도](react-native-ui.md) · [입력](react-native-actions.md#fields) · [터치와 창](react-native-gesture.md) · [애니메이션](react-native-motion.md) · [시스템 UI](react-native-system.md)

동작별로 소스 처리기, 입력값, 이벤트 대상, 담당 화면과 기준 시각를 보존한다. 요청한 상태, 반영된 상태와 관측한 프레임을 비교한다. OS 창이 열리면 뒤의 앱을 따로 기록한다. 모든 사례는 [`0.89.1`](react-native-entry.md#inputs) 소스로 만든 제안이다. 입력 전달, 서비스 호출과 애니메이션 실행은 하지 않았다.

<a id="fields"></a>

## 선언과 한계를 찾는 방법

| 색인 | 범위 | 읽는 법 |
| --- | --- | --- |
| [직접 멤버](../evidence/react-native/0.89.1/actions/members.tsv) | [환경 색인](react-native-environment.md)의 루트 `15`개. 상호작용 `10`개, 애니메이션 `61`개, 시스템 `23`개 항목. | 상수를 포함한 구현의 직접 키와 훅별 `call` 하나를 센다. 생성자, 비공개 도우미, 중첩 인스턴스 멤버는 제외한다. `mock`과 OS 대체 경로를 나눈다. |
| [입력·결과 레코드](../evidence/react-native/0.89.1/actions/inputs.tsv) | 이름 있는 Flow 레코드 `36`개와 분기 `37`개. 필수 필드 `80`개, 선택 `121`개와 펼친 레코드 참조 `9`개. | `spread`를 이름으로 따라간 뒤 분기 재정의를 적용한다. 명시한 `null`과 `undefined`는 생략과 구분한다. 불리언과 리터럴 선택은 선언을 설명한다. 콜백, 참조와 모음에는 실제 내용이 더 필요하다. |
| [누름 신호](../evidence/react-native/0.89.1/actions/signals.tsv) | 상태 이름 `8`개와 신호 `7`개의 조합. 변경 `22`개, 유지 `7`개, 무효 `20`개, 오류 예약 행 `7`개. | 보호 조건과 부수 효과를 따로 본다. 상태가 같아도 이벤트가 나갈 수 있다. 표에 있다고 도달 가능한 것은 아니다. |
| [네이티브 애니메이션 키](../evidence/react-native/0.89.1/actions/native.tsv) | 스타일 `79`개, 변환 `13`개, 보간 키 `6`개. | `requires`는 조건부 선언이다. [스타일 경로와 모델 후보](react-native-styles.md)를 구동 방식과 렌더링 동작과 별도로 확인한다. |

[RNTester 구문 위치](react-native-environment.md#examples)에서 멤버 `94`개 중 `64`개에 직접 참조 `484`개가 있다. 멤버 접근은 상수를 읽을 수도 있다. 일치한 태그가 비활성 분기에 있을 수 있다. 직접 일치 없는 `30`개는 다른 근거가 필요하다. 예를 들어 컴포넌트가 [내부에서 `usePressability`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Pressable/Pressable.js#L356)를 쓴다. 합계로 지원이나 일반 앱의 API 사용 빈도를 판정할 수 없다.
