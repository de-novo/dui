[English](../en/flutter-forms.md) | [简体中文](../zh-CN/flutter-forms.md) | 한국어

# Flutter 폼 상태와 검증

[편집](flutter-editing.md) · [시나리오](flutter-edit-scenarios.md) · [복원](flutter-restoration.md) · [생성자 인수](flutter-arguments.md)

## 검증 시작 조건

Flutter 3.50.4에서는 [폼에 등록된 집합](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L241)과 개별 [필드 상태](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L640)를 나눈다. 필드는 빌드 중 등록되고 비활성화 생명주기에 등록이 해제된다. 지연 생성 자식을 포함해 매번 구성원과 순회 순서를 남긴다. [상위 폼 빌드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L277)는 그 시점의 집계 상태를 확인한다. [각 필드 빌드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L909)는 필드가 활성화됐을 때 자체 모드를 적용한다.

| `AutovalidateMode` | 폼 빌드 | 활성 필드 빌드 |
| --- | --- | --- |
| `disabled` | 기본값. 자동 검증 없음. | 기본값. 자동 검증 없음. |
| `always` | 등록한 필드를 검증한다. | 빌드 때 검증한다. |
| `onUserInteraction` | 폼 상호작용 표시가 켜진 경우. | 해당 필드의 상호작용 표시가 켜진 경우. |
| `onUserInteractionIfError` | 상호작용 표시가 켜지고 등록 오류가 있는 경우. | 필드의 상호작용 표시가 켜지고 자체 오류가 있는 경우. |
| `onUnfocus` | 빌드 검증 없이 포커스 이탈을 준비한다. | 빌드 검증 없이 포커스 래퍼를 사용한다. |

폼이 `always`이면 [의존성 훅](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L807)에서 프레임 뒤 검사를 예약할 수도 있다. 현재 오류 없는 활성 필드는 `isValid`를 호출한다. 실패하면 이어서 `validate`가 호출될 수 있다. 검증 함수 호출을 각각 센다. [포커스 래핑](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L890)은 필드가 `onUnfocus`이거나, 폼이 이 모드이고 필드가 `always`가 아닐 때 적용한다. 래퍼는 포커스 이탈 시 검사한다. 포커스가 실제 도달 가능한지도 확인한다.

**정적 대조.** 대상과 형제 필드를 고른다. 폼 모드 5개, 필드 모드 5개, 활성 상태 2개, 상호작용과 오류 각각의 위치 3가지(없음, 형제만, 대상을 포함하고 형제는 무관)를 조합한다. 각 표시를 집계한다. 같은 사전 상태에서 450행 중 어느 빌드 조건도 충족하지 않는 것이 225행, 폼만 160행, 필드만 35행, 양쪽 모두 30행이다. 포커스 래핑은 144행이고 그중 대상이 비활성인 경우가 72행이다. 이는 조건식 대조다. 실제 빌드는 다음 검사 전에 표시를 바꿀 수 있고 명시적 검증이 폼만 상호작용 상태로 만들 수도 있다.

## 상태 전이와 독립 검사

| 작업 | 기록할 항목 |
| --- | --- |
| [`didChange`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L751) · [`setValue`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L768) | 전자는 값을 쓰고 상호작용을 표시하고 폼에 알린다. [폼 변경](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L251)은 콜백을 호출한 뒤 상호작용을 재집계하고 세대를 올린다. 보호 세터는 할당만 한다. |
| [`isValid`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L679) · [`validate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L720) | 유효성 읽기는 결과를 저장하지 않고 검증 함수를 호출할 수 있다. 명시적 필드 검증은 오류를 저장한다. `forceErrorText`가 null이 아니면 빈 문자열이어도 검증 함수를 건너뛴다. 강제값 변경은 저장 오류를 즉시 바꿀 수 있다. |
| [`validateGranularly`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L376) | 반환한 무효 필드 집합과 개별 오류를 대조한다. 두 폼 검증 API 모두 폼 상호작용을 표시한다. [이 판본](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L392)에서 포커스 조건은 두 결과를 모두 포함하며 순회에 활성 필터가 없다. 포커스가 있는 필드와 비활성 필드를 넣는다. |
| [`save`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L318) · [`reset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L331) · [`clearError`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L345) | 저장은 선행 검증 없이 필드의 현재 값을 전달한다. 초기화는 각 필드를 위젯 초기값으로 돌리고 오류와 상호작용을 지우며 초기화 훅을 호출한다. 필드별로 변경이 생기고 폼에서도 한 번 더 생길 수 있다. 오류 지우기는 값을 유지하고 상호작용도 지운다. 다음 자동 검증까지 본다. |
| [`SemanticsValidationResult`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L843) · [`sendAnnouncement`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L405) | 필드의 저장 오류와 시맨틱스 결과를 대조한다. 알림을 지원하면 폼은 첫 비어 있지 않은 오류를 뷰와 방향 정보와 함께 요청한다. [iOS의 1초 지연](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L30)과 그동안의 수정을 확인한다. 음성과 중단은 플랫폼 증거가 필요하다. |

## 텍스트 래퍼와 초기화

[Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L194)과 [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L166)는 모두 `controller`와 `initialValue`를 동시에 줄 수 없도록 단언한다. 둘 다 없으면 빈 상태로 시작한다. 둘 다 필드 편집에서 바깥 변경 콜백보다 먼저 `didChange`를 호출한다. 텍스트가 다르면 컨트롤러 리스너도 `didChange`에 들어올 수 있다. 폼 알림, 필드 알림, 외부 리스너를 각각 센다. 외부 컨트롤러 편집과 UI 편집을 따로 확인한다.

- 활성 상태는 [Material의 두 계층](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L214)에 전달된다. Cupertino는 [자식](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L228)에 전달하고 [기본 필드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L527)는 기본 true를 유지한다. 필드 수준 `always`에서 명시적으로 비활성화한 자식을 시험한다. 비활성 외관만으로 검증 여부를 정할 수 없다.
- [Material 오류 빌더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L208)는 데코레이션 오류 문자열과 충돌한다. 적용된 오류 위젯, 텍스트, 차지한 높이와 시맨틱스를 따로 본다. [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L193)는 필드 상태로 오류 텍스트 자식을 만든다.
- [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L381)은 초기화 때 텍스트를 저장한다. [초기화 동작](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L432)은 그 텍스트를 컨트롤러에 쓴 뒤 현재 위젯 초기값을 읽는 [기본 초기화](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L687)를 호출한다. [Cupertino 초기화](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L378)는 양쪽에 현재 위젯 값을 쓴다. [기존 테스트](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/material/text_form_field_test.dart#L1910)에 검사를 더한다. A에서 시작해 B로 편집하고 같은 컨트롤러와 키로 래퍼를 다시 빌드한 뒤 초기화한다. 다음 프레임 전후에 컨트롤러 텍스트, 필드 값, 저장 값, 콜백 인수를 읽는다. 기존 컨트롤러 단언만으로는 A와 B로 갈리는지 미확인이다.
- [외부에서 내부로 바꿨다가 되돌리고](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L394) [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_form_field_row.dart#L340)에서도 반복한다. 전체 편집 값 전달과 [복원된 텍스트](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L495)를 분리한다. [오류와 상호작용](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L777)은 별도로 복원한다. 텍스트, 선택, 조합, 컨트롤러 식별자, 폐기 후 남은 리스너 수를 본다.
