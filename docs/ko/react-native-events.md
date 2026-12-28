[English](../en/react-native-events.md) | [简体中文](../zh-CN/react-native-events.md) | 한국어

# React Native 복합 속성과 이벤트

[UI 지도](react-native-ui.md) · [바깥 값](react-native-values.md#domains) · [이벤트 시나리오](react-native-event-cases.md)

부모가 지정한 선택 범위는 `end`를 생략할 수 있다. 선택 변경으로 보고하는 범위는 선언에서 양 끝을 요구한다. 편집 이벤트에서는 선택 전체가 빠질 수 있다. 입력 하나에서 `NP0464` → `NE117`, `NP0456` → `NE100` → `NE099`, `NP0446` → `NE095`를 따라간다. 동일 호스트 인스턴스에서 [세 경로](react-native-event-cases.md#edit)를 비교한다.

<a id="join"></a>

## 필드에서 전달 데이터까지

| 표 | 행 | 읽는 법 |
| --- | --- | --- |
| [`index`](../evidence/react-native/0.89.1/parts/index.tsv) | 592 | `id`를 남아 있는 [선언](../evidence/react-native/0.89.1/props/positions.tsv)에 연결한다. 축약한 선언 형태와 바깥 종류, 직접 연결되는 구조를 비교한다. |
| [`calls`](../evidence/react-native/0.89.1/parts/calls.tsv) | 169 | 인자 수, 이름, 반환 형태와 `nativeEvent` 아래 구조를 확인한다. |
| [`routes`](../evidence/react-native/0.89.1/parts/routes.tsv) | 1,530 | 같은 `id`와 경로를 따른다. 펼침, 상속, 선택지에 따라 여러 구조가 한 경로에 놓일 수 있다. |
| [`groups`](../evidence/react-native/0.89.1/parts/groups.tsv) | 283 | 구조마다 고유한 소스 범위를 찾는다. 오프셋은 영부터 UTF-16 단위로 세고 끝은 제외한다. |
| [`fields`](../evidence/react-native/0.89.1/parts/fields.tsv) | 693 | 필드, 메서드, 인덱스 시그니처, 펼침, 기반 구조, 컴포넌트 입력, 열거값, 함수 인자와 결과를 관계별 선언 순서로 읽는다. |
| [`boundaries`](../evidence/react-native/0.89.1/parts/boundaries.tsv) | 550 | 별칭이 반복되면 멈춘다. 외부, 호스트, 앱, 슬롯, 스타일, 색, 애니메이션, 참조, 비동기 또는 열린 경계를 기록한다. |

`($1)`은 첫 인자, `()`는 반환, `[]`는 컬렉션 원소 하나, `<arg>`는 확인한 타입 인자다. `via`는 별칭, `$T`는 선언된 타입 매개변수에서 제공된 타입 인자로 이동한 지점이다. 세로줄은 선택지나 경로 단계를, 앰퍼샌드는 교집합을 나타낸다. 대시는 항목 없음이다. `named`는 선택 키 표기가 없는 필드다. 앞의 `?`는 널 가능 값이다. 묶음과 우선순위는 원본을 보존한다.

<a id="check"></a>

## 개수와 선택 분기 확인

1. [고정 판본](react-native-entry.md#inputs)의 [Flow 소스](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CoreEventTypes.js#L13)를 따른다. 선언 592개 중 204개가 구조에 닿는다. 고유 범위 283개는 중첩 메서드를 포함한 함수 187개, 레코드 88개, 인터페이스 5개, 열거형 2개, 컴포넌트 시그니처 1개다. 배열은 원소를 통해 구조에 닿을 수 있다. 인덱스 조회는 스칼라를 직접 가리킬 수 있다. `NP0021`부터 `NP0024`를 본다.
2. [바깥 조사](react-native-values.md#domains)에서 콜백 163건을 찾았다. [직접 이벤트 처리기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Types/CodegenTypes.js#L23) 3건, [항목 렌더러](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedListProps.js#L52) 2건과 [섹션 렌더러](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/SectionList.js#L64) 1건의 명시된 매개변수를 따라가면 고유 함수 범위 166개에 콜백 위치 169곳이다. 인자가 없는 곳은 17곳, 하나는 143곳, 둘은 9곳이다. 이름이 `on`으로 시작하는 곳은 146곳이다. `onTintColor`와 양 끝 임계값은 값이다.
3. 선언과 경로를 함께 읽는다. 첫 인자에 구조가 있는 콜백은 136곳이다. 그중 114곳은 첫 인자의 `nativeEvent`에도 구조가 있다. [Modal](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Modal/Modal.js#L74)의 `onShow`와 `onRequestClose`는 `DirectEventHandler<null>`을 쓴다. 구조가 있는 `onOrientationChange`와 함수 범위를 공유한다. 전달 데이터 구조가 없다는 사실만으로 이벤트 발생 여부를 정하지 않는다.
4. `NP0589`는 [네이티브 레코드](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualViewNativeComponent.js#L22)의 `mode`를 뺀 뒤 [공개 필드](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L46)를 더한다. 두 열거형은 모두 `0`, `1`, `2`를 쓰지만 의미가 다르다. `NP0229`가 받는 컴포넌트 속성은 [스크롤 속성 목록](react-native-props.md#inputs)을 따른다. `NativeTouchEvent`와 `SectionData`의 별칭 반복은 각각 경로 86곳과 6곳에서 멈춘다. 표는 재귀 구조의 유한한 근거만 보존한다.

표는 명시된 이름, 인자와 소스 범위를 따른다. 타입 검사기, 앱, 네이티브 호스트, 화면 읽기 도구, 렌더러를 실행하지 않았다. 누락 필드, 앱의 항목 스키마, 프라미스를 반환하는 콜백과 참조 식별자는 독립 근거 전까지 미해결로 둔다.
