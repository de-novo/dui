[English](../en/react-native-values.md) | [简体中文](../zh-CN/react-native-values.md) | 한국어

# React Native 속성 허용값과 기본값

[UI 지도](react-native-ui.md) · [선언과 분기](react-native-props.md#inputs) · [생략 시나리오](react-native-value-cases.md)

모달의 첫 표시 여부를 판단하려면 `Modal` → `visible` → `NP0163`을 찾는다. 선언은 불리언과 명시적인 부재 값을 허용한다. 클래스는 `true`를 공급한다. 별도의 네이티브 선언에는 `false`가 있다. 초기 상태를 선택하기 전에 호스트에 실제 도달하는 값을 추적한다. [RN11](react-native-value-cases.md#modal)은 닫기까지 다룬다.

<a id="domains"></a>

## 문맥을 유지하며 값 읽기

`0.89.1`의 [고정 입력](react-native-entry.md#inputs)을 사용한다. [위치](../evidence/react-native/0.89.1/props/positions.tsv)와 [편집](../evidence/react-native/0.89.1/props/edits.tsv)에서 남은 선언을 찾는다. 선언 592개에는 선택한 공개 분기에서 모두 대체된 4개도 포함된다. 같은 분기 안에서만 값을 비교한다.

| 근거 | 행 | 확인할 내용 |
| --- | --- | --- |
| [`records`](../evidence/react-native/0.89.1/values/records.tsv) | 592 | 단순 별칭을 따라가면 바깥에 어떤 선택지가 남는가? |
| [`options`](../evidence/react-native/0.89.1/values/options.tsv) | 2,308 | 각 선택지의 종류, 값, 별칭 경로와 출처는 무엇인가? |
| [`hints`](../evidence/react-native/0.89.1/values/hints.tsv) | 592 | 바로 앞 주석이 기본값, 문맥, 플랫폼, 폐기 예정을 표시하는가? |
| [`sites`](../evidence/react-native/0.89.1/values/sites.tsv) | 75 | 대입이나 단락 평가가 값 또는 용도를 바꿀 수 있는 곳은 어디인가? |
| [`native`](../evidence/react-native/0.89.1/values/native.tsv) | 38 | 다음 경계에서 네이티브 명세가 선언한 값은 무엇인가? |

1. [`owners`](../evidence/react-native/0.89.1/props/owners.tsv)의 Flow 구문에서 읽기 전용·정확한 객체 래퍼, 널 가능 표기와 합집합을 펼친다. 타입 인자를 주지 않은 로컬·가져온 별칭은 최대 12단계까지 따라가고 재방문 시 멈춘다. 인자가 있는 참조와 인덱스 조회는 더 펼치지 않는다. 선언과 별칭 종착점을 따로 추적한다. 이 결과는 구문 근거다. 타입 사실은 프로젝트의 공식 도구로만 확인한다.
2. `options`의 `branch`는 한 선언 안의 바깥 선택지 번호다. 불리언 하나에서 펼친 두 값은 번호가 같다. 세로줄은 단계나 여러 값을 구분한다. `choices`는 불리언을 펼친 값까지 포함해 명시적인 스칼라 선택지를 센다. 문자열과 `tabIndex`의 `0`, `-1` 같은 숫자를 구분한다. 대시는 항목 없음이다.
3. 널과 미정의를 빼면 `finite`는 선언 188개와 선택지 731개다. `mixed`는 선언 4개에 명시된 선택지 53개를 더한다. `accessibilityRole`은 문자열, `size`와 `decelerationRate`는 숫자, `dataDetectorTypes`는 컬렉션 경로도 있다. `shape`는 콜백 출현 163건 등을 담은 선언 399개다. `empty`는 `Image.children`이다. 선택 키는 생략할 수 있다.
4. [직접 표기](react-native-props.md#inputs)와 별칭 전개는 확인 대상이 다르다. 별칭까지 따르면 `null`은 536회로 513개 선언에, `undefined`는 512회로 511개 선언에 나타난다. 허용되는 곳마다 키의 유무, 두 명시 값, `false`, 영, 빈 문자열을 각각 시험한다. 임의의 수를 유한 목록으로 만들거나 누락 값을 영으로 바꾸지 않는다.

<a id="defaults"></a>

## 네 종류의 근거 대조

**주석.** 공백만 사이에 둔 직전 주석을 사용한다. 주석 452개 중 96개에 `@default`가 있고, 그 외 59개에는 대소문자 구분 없이 `default` 또는 `defaults`라는 단어가 있다. 일치한 155개 중 121개가 직접 후보를 적었다. 나머지는 조건, 상속, 플랫폼, 도출, 렌더러 슬롯, 연관 속성, 문맥 또는 선택지 이름이다. 표기가 없는 선언 437개의 대체값은 열린 상태다. 플랫폼 단서 141개에는 인라인 한정자도 들어간다. `NP0348`과 `NP0349`의 `horizontal`은 iOS의 방향 조건이다.

**JavaScript.** [컴포넌트](../evidence/react-native/0.89.1/entry/modules.tsv) 32개의 서로 다른 첫 파일 35개와 목록 패키지의 `VirtualizedList`, `VirtualizedSectionList`, `VirtualizedListProps`, 누르기 도우미 `Pressability`를 확인한다. 단순 바인딩, 클래스 기본값, 왼쪽 식별자 또는 마지막 비계산 멤버가 유효 필드명과 같은 논리식을 남긴다. `selectedBy`는 모듈 선택, `nameMatches`는 같은 진입점의 선언 후보를 표시한다. 75곳은 바인딩 15곳, 클래스 기본값 2곳, 널 계열 검사 48곳, 거짓으로 평가되는 값 검사 10곳이다. 바인딩 기본값은 `undefined`일 때 적용된다. 널 계열 검사는 `null`도 포함한다. 거짓으로 평가되는 값 검사는 영이나 빈 문자열을 대체할 수 있다.

**용도.** 일치한 이름을 채택하기 전에 감싸는 분기를 따라간다. 해석한 이미지 너비, `refreshing` 진단, 관성 이동 리스너 조합은 용도가 다르다. 계산 키, 이름을 바꾼 지역 변수, 조건문, 네이티브 설정자는 조사식 밖에서 다른 값을 공급할 수 있다. [시나리오](react-native-value-cases.md)에서 이 경로를 따로 추적한다.

**네이티브 명세.** 고정 라이브러리 파일에서 Flow 객체 필드의 직접 `WithDefault` 표기를 확인한다. 레지스트리를 거치는 `AndroidTextInput` 5건을 포함해 컴포넌트 11개에 필드 38개다. `array-element`는 배열에 지정된 스칼라 타입 인자다. 빈 문자열은 `(empty)`다. 래퍼가 다른 값을 공급해도 명세를 보존한다. 설치, 생성 코드, 네이티브 관리자, 마운트 시 기본값, 그리기와 이벤트는 `unverified`다.
