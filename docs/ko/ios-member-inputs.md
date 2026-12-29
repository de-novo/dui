[English](../en/ios-member-inputs.md) | [简体中文](../zh-CN/ios-member-inputs.md) | 한국어

# iOS · 프로젝트 인수와 DUI 규칙 대조

[iOS 화면](ios-ui.md) · [소유 타입 검토](ios-owner-evidence.md) · [멤버 근거](ios-screen-members.md) · [시나리오 29개](ios-member-scenarios.md) · [호스트](ios-host.md)

**이름이 맞아도 화면의 선택지가 빠질 수 있다.** `IC008`의 선언 기본값은 투명도 조절을 허용한다. 클래스 처리 계획은 해당 키를 소비하고 동작을 등록하지 않는다. 선택한 색과 함께 가능한 조작을 대조한다. 아래는 [고정한 판본](../evidence/ios/members/dui.tsv)의 정적 입력을 검토한 결과다. 실행 효과는 미검증이다.

## 입력 하나 추적하기

[`swiftui.tsv`](../evidence/ios/members/swiftui.tsv) · [`swiftui-forms.tsv`](../evidence/ios/members/swiftui-forms.tsv) · [`swiftui-arguments.tsv`](../evidence/ios/members/swiftui-arguments.tsv) · [`controls.tsv`](../evidence/ios/members/controls.tsv) · [`control-forms.tsv`](../evidence/ios/members/control-forms.tsv)

1. [`ColorPicker`](https://developer.apple.com/documentation/swiftui/colorpicker/init%28_:selection:supportsopacity:%29)에서 `IMS0424`를 연다. SwiftUI 주제 425행은 선언 425행과 인수 258–260행으로 연결된다. 3번째 인수가 `supportsOpacity`이며 토큰은 19번이다. 표시된 기본값은 `true`다. 선택된 오버로드에서 제목과 바인딩의 정확한 타입을 기록한다.

2. [단서](../evidence/ios/control-inputs/leads.tsv) 120행에서 [키](../evidence/ios/control-inputs/keys.tsv) 280행으로 간다. 규칙 [`content.v1.json#L592`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/rules/input/content.v1.json#L592)에서 이 키는 `null`이다. 처리 계획 [`arguments.rs#L74`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/crates/dui-native-map/src/content/arguments.rs#L74-L94)은 제공된 이름을 나머지 목록에서 제거한다. 널 규칙은 클래스 동작을 등록하지 않는다. 규칙에 적힌 널과 인수 생략, 거짓 전달, 입력 데이터의 명시적 널을 구분한다.

3. 키 279행의 `selection`은 별도로 확인한다. 규칙은 색을 `accentColor`로 보낸다. 이 사실만으로 화면의 알파 조절부나 취소 후 바인딩 상태를 알 수 없다. [IM07](ios-member-scenarios.md#im07)로 다음 조작을 추적한다.

| 관련 사례 | 확인한 근거 | 처음 미확인인 단계 |
| --- | --- | --- |
| [`IC006` · `IMS0232`](ios-member-scenarios.md#im18) · [`content.v1.json#L616`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/rules/input/content.v1.json#L616) | 생성자의 155–156행에는 `request`와 `scale`이 있다. 클래스 규칙에는 `url`이 있고 `scale`을 1로 제한한다. 이전 키 표에서 이 컨트롤의 `request` 행은 없다. | 해석한 요청과 배율 2를 따로 추적한다. 이미지 차이를 그리기 문제로 판단하기 전에 값 대조 [`mod.rs#L233`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/crates/dui-native-map/src/content/widgets/values/mod.rs#L233-L239)와 실패 신호 [`mod.rs#L190`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/crates/dui-native-map/src/content/widgets/values/mod.rs#L190-L203)를 확인한다. |
| [`IC013` · `IMS0602`](ios-member-scenarios.md#im24) · [`content.v1.json#L594`](https://github.com/de-novo/dui/blob/c584e2e65c8828d0fdf323bfd58c409648545622/rules/input/content.v1.json#L594) | 인수 453행에 컬렉션 기본값이 있다. 선언은 날짜와 시간 요소를 제공한다. 키 434행은 인수를 `mode`로 바꾼다. | 정규화한 키, 선택 날짜와 적용 달력을 추적한다. 지역을 바꾼 뒤 어떤 필드를 편집할 수 있는지 대조한다. |
| [`IC028` · `IMS1570`](ios-member-scenarios.md#im08) | 키 938행은 `selection`을 이후 단계에 남긴다. 그룹 선언만 보면 iOS의 두 선택 방식을 놓친다. | 재사용한 행을 대조하기 전에 선택적 바인딩, 선택된 식별자와 편집 상태를 확인한다. 선택 이벤트를 관측하지 못했으면 경로 공백을 남긴다. |
| [`IC061` · `IMU1581`](ios-member-scenarios.md#im27) | UIKit 구성 속성은 단서 1,246행과 키 2,163행에 있다. 별도 생성자에서 동작의 이미지를 복사할 수도 있다. | 상태 갱신 후 실제 이미지 자리, 표시기 위치와 활성 동작을 확인한다. 로딩 표시기만으로 버튼이 비활성이라고 판단할 수 없다. |

## 양방향 대조

[`controls.tsv`](../evidence/ios/members/controls.tsv) · [`control-forms.tsv`](../evidence/ios/members/control-forms.tsv) · [`initializers.tsv`](../evidence/ios/members/initializers.tsv) · [`initializer-keys.tsv`](../evidence/ios/members/initializer-keys.tsv)

[이전 단서 1,584개](../evidence/ios/control-inputs/leads.tsv) 중 669개가 이번 개별 주제 302개와 연결된다. 컨트롤은 70개, 컨트롤과 인수의 조합은 256개다. 나머지 915개는 다른 경로에 있다. 생성자 레이블 554개, 직접 멤버 96개, 상속 이름 12개, 구성 이름 7개를 구분한다. 같은 조합에 가능한 선언이 여러 개일 수 있다.

단서 663개는 기본 선언과 메타데이터에 모두 iOS가 있다. 나머지 6개는 연결된 선언에서 iOS를 찾았고 모두 `IC028`에 해당한다. 일치한 연결 1,023개 중 309개는 그룹 대표 선언과 같다. 프로젝트가 오버로드를 고르기 전까지 이름 일치는 잠정적이다. 확정된 값과 변환 성공은 각각 확인해야 한다.

| 조회 | 해석 |
| --- | --- |
| `controls.tsv` | `leadRow`, `trialRow`, `keyRow`를 이전 [컨트롤 표](ios-control-inputs.md)에서 읽는다. Swift 레이블이나 식별자는 대소문자까지 맞춘다. `table`, `formRow`, `argumentRow`로 선언과 인수에 접근한다. 기존 `read` 분류는 정적 규칙 단계를 뜻한다. |
| `control-forms.tsv` | `firstLinked`부터 `linked`개 행을 읽는다. 표 이름 `target`은 [연결 선언](../evidence/ios/members/target-forms.tsv)과 [연결 인수](../evidence/ios/members/target-arguments.tsv)를 가리킨다. `same-group`은 일치하는 대표 선언이다. 출처는 보존하고 UI 사례를 추가하지 않는다. 두 플랫폼 필드 모두 iOS를 포함할 때만 연결된 iOS 기록으로 센다. |
| `initializers.tsv` | 반대로 [컨트롤 경로](../evidence/ios/control-inputs/controls.tsv)와 정확히 일치하는 부모 바로 아래의 Swift `init(` 경로에서 시작한다. 연결된 선언과 인수가 없는 생성자도 포함한다. 기본 집합에 있는 경로는 그대로 둔다. 이 대조에서는 상속 메서드, 팩터리, 수정자와 Objective-C 선택자를 제외한다. |
| `initializer-keys.tsv` | `firstMatch`부터 인수 개수만큼 읽는다. 각 레이블을 이전 [키 표](../evidence/ios/control-inputs/keys.tsv)와 맞춘다. `unlisted`는 표에서 정확한 쌍을 찾지 못했다는 뜻이다. 모델의 입력 누락을 판단하기 전에 호출 위치, 인수 순서의 의미, 정규화와 최종 컨트롤 종류를 확인한다. |

컨트롤 69개에 기본 선언 266개와 추가 선언 364개가 있으며 추가 선언 중 109개는 대표 선언과 같다. 선언 630개 중 10개에는 인수가 없다. 인수 위치 2,014개 중 1,592개가 기존 키와 일치한다. 그중 18개는 다른 선언에서는 같은 쌍을 찾았지만 기존 단서에 이 경로가 없었다. 남은 위치 422개는 컨트롤 39개와 레이블 45개에 걸친 [미등재 조합 76개](../evidence/ios/members/unlisted.tsv)다. 422개에는 대표 선언과 일치하는 위치 73개가 포함되므로 중복 집계는 조합 표로 피한다.

## 미등재 이름의 확인 순서

[76개 조합](../evidence/ios/members/unlisted.tsv)의 `matchRows`로 `initializer-keys.tsv`의 해당 행을 연다. 76개 모두 양쪽에 iOS가 표시된 선언이 하나 이상 있다. 아래 분류는 각 조합에서 먼저 확인할 내용을 제안한다. 연결한 사례는 시험 방법의 예시다. 실제 대상은 선택한 컨트롤에서 확인한다.

| 점검 | 조합 | 진행 기준 |
| --- | --- | --- |
| `entry` | 29 | `coder`, `nibName`, `bundle`은 다른 내용을 선택하거나 실제 창을 막을 때만 생성 경로를 추적한다. |
| `handoff` | 18 | 문서와 붙여넣기는 제공 유형, 시스템 선택지, 취소와 복귀를 대조한다. 외부 데이터는 기록하지 않는다. |
| `collection` | 8 | 삽입 후 항목 식별자, 자식, 행 내용과 재사용을 대조한다. 순서 변경과 선택 변경을 구분한다. |
| `appearance` · `edit` | 5 · 5 | 너비를 고정하고 형식이나 텍스트 배치를 바꾼다. 편집은 확정 전후의 선택, 증감 콜백과 발화 값을 대조한다. |
| `navigation` · `content` | 4 · 3 | 열고 돌아온 뒤 실제 대상과 레이어 순서를 비교한다. `IC020`의 `_`는 `title` 또는 `actions`일 수 있다. 내부 이름을 확인한다. |
| `resource` · `command` | 2 · 2 | 이미지 요청과 트랜잭션을 따로 해석한다. 메뉴 기본 동작과 위임 호출은 실제 조작 경로에서만 추적한다. |

## 인수의 소속 구분

[`uikit-forms.tsv`](../evidence/ios/members/uikit-forms.tsv) · [`uikit-arguments.tsv`](../evidence/ios/members/uikit-arguments.tsv) · [`quartzcore-arguments.tsv`](../evidence/ios/members/quartzcore-arguments.tsv)

**Swift에서 레이블이 없는 인수는 오버로드를 확인한다.** `IC038`과 `IMS1907`에서 제목 리소스를 받는 대표 선언은 16.0을 표시한다. 연결된 [`StringProtocol`](https://developer.apple.com/documentation/swiftui/progressview/init%28_:%29-3q5nf), [`LocalizedStringKey`](https://developer.apple.com/documentation/swiftui/progressview/init%28_:%29-6k5se), [`Progress`](https://developer.apple.com/documentation/swiftui/progressview/init%28_:%29-l5vj) 선언은 14.0을 표시한다. 레이블은 모두 `_`다. 같은 표시 제목에서 지역만 바꾸고 이어 진행값을 바꾼다. 텍스트 해석, 진행 비율과 읽어 주는 값을 구분한다.

**콜백 내부 입력과 메서드 인수를 분리한다.** UIKit 선언 3,805행에서 [`colorWithDynamicProvider:`](https://developer.apple.com/documentation/uikit/uicolor/colorwithdynamicprovider:)는 12번 토큰의 `dynamicProvider`를 받는다. 제공자는 10번 토큰의 `traitCollection`을 받는다. 인수 2,683–2,684행은 토큰 순서다. 내부 값이 최종 색을 바꿀 수 있다. 특성을 확정한 뒤 같은 제공자를 밝은 모드와 어두운 모드에서 대조한다.

기본 표에는 Swift 레이블 7,912개, 내부 이름만 있는 Swift 첨자 위치 53개와 Objective-C 매개변수 위치 4,020개가 있다. `scope`에서 선택자 인수 3,739개, 함수 인수 132개, 중첩 매개변수 149개를 구분한다. 선택자는 타입 괄호가 닫힌 뒤의 외부 매개변수에 연결한다. `ordinal`은 중첩 위치를 포함한 기록 순번이다. 메서드의 실제 인수 개수는 프로젝트 도구로 확인한다.

## 생략, 부재와 값 구분

| 선언 근거 | 기본 위치 수 | 대조 방법 |
| --- | --- | --- |
| `none` | 11,050 | 해당 위치에 표시된 대입이 없다. 기본값을 판단하려면 속성, 호출부와 환경을 확인한다. |
| `nil` | 299 | 생략과 명시적 부재를 비교한 뒤 [범례 간격](ios-member-scenarios.md#im29) 0처럼 구체적인 값과 대조한다. |
| `name` · `number` · `bool` | 238 · 136 · 124 | 표기와 단위를 보존한다. 명시한 기본값, 인접한 허용값과 원상 복귀를 대조한다. 기본값만으로 전체 범위를 정하지 않는다. |
| `empty-array` · `empty-string` · `empty-map` | 35 · 11 · 6 | 빈 내용, 입력 누락, 내용이 있는 값을 대조한다. 결과 동작과 접근성 이름을 남긴다. |
| `range` | 5 | [게이지](https://developer.apple.com/documentation/swiftui/gauge/init%28value:in:label:%29)에 `0...1`이 표시된다. 양 끝, 0.5와 직접 지정한 범위를 대조한다. 범위 밖의 값을 시험할 때 요청한 경계를 보존한다. |
| `call` · `block` · `collection` | 43 · 31 · 7 | 복합식은 원 토큰을 확인한다. 표에는 형태만 남긴다. 콜백과 계산값은 실제 프로젝트에서 확인한다. |

명시적 대입은 합계 935개다. 매개변수 표식 사이에 표시된 대입을 센 값이다. 설명에만 있는 속성 기본값, 단위와 조건은 [본문 단서](ios-screen-members.md)를 참조한다.
