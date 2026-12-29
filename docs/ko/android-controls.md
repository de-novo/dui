[English](../en/android-controls.md) | [简体中文](../zh-CN/android-controls.md) | 한국어

# Android 컨트롤 연결

[화면](android-ui.md) · [속성 경로](android-inputs.md) · [계열별 종류](../evidence/android/model/kinds.tsv) · [호스트 한계](android-host.md) · [Material과 AndroidX](android-libraries.md)

[`1c52849964d004075f88f1a973eb6bba32444f2a`](https://github.com/de-novo/dui/commit/1c52849964d004075f88f1a973eb6bba32444f2a)에서 같은 시각적 종류에 여러 이름이 연결될 수 있다. 실제 소스 계열, 원래 이름, 인스턴스와 테마를 보존한다. 조작 후와 재진입 후 활성 상태를 비교한다. 아래 사례는 모두 미검증이다.

## 인스턴스 결정

| 계열 | 등록 | 종류 | 클래스별 인자 | 공통 규칙 | 종류별 외형 규칙 위치 |
| --- | --- | --- | --- | --- | --- |
| `android` | 90 | 52 | 40 | 17 | `android-views` 52 · `android-material` 36 · `material3` 2 |
| `android-material2` | 30 | 27 | 24 | ↑ `android` | `android-material2` 30 |
| `compose` | 176 | 61 | 193 | 14 | `compose` 139 · `material3` 37 |

등록 296행의 선언 종류는 76개다. Views는 52개, Compose는 61개이며 37개가 겹친다. 마지막 열은 시작 종류의 규칙을 해당 외형이나 상속된 외형에서 찾은 등록 수다. 모든 크기, 변형, 슬롯, 스타일 재정의와 상태에 맞는 규칙을 보장하지 않는다. [이름 순서](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/crates/dui-native-map/src/content/names.rs#L63-L109)와 [연결 결정](https://github.com/de-novo/dui/blob/1c52849964d004075f88f1a973eb6bba32444f2a/crates/dui-native-map/src/content/bindings.rs#L92-L137)을 확인한다.

| 기록 | 표 | 보존할 항목 |
| --- | --- | --- |
| `controls.tsv` | [Views](../evidence/android/model/views/controls.tsv) · [Compose](../evidence/android/model/compose/controls.tsv) | 등록 계열, 종류, 선언 `look`, 최초 `recipe`, 변형, 재정의와 누락 인자 규칙을 기록한다. `size`와 초기 `state`를 따로 보존한다. 대시는 값이 없다는 뜻이다. |
| `arguments.tsv` | [Views](../evidence/android/model/views/arguments.tsv) · [Compose](../evidence/android/model/compose/arguments.tsv) | `*`는 공통 규칙이다. 명시적 null, 생략, 기본값 적용, 바인딩, 콜백으로 얻은 입력을 구분한다. 슬롯, 숫자, 범위와 조건부 종류 변경을 확인한다. |
| `dui.tsv` | [Views](../evidence/android/model/views/dui.tsv) · [Compose](../evidence/android/model/compose/dui.tsv) | 나머지 맥락은 고정 파일에서 확인한다. 외형 규칙은 다른 외형을 상속할 수 있다. 짧은 이름은 소유 후보가 여럿일 수 있다. 형식 판정에는 프로젝트의 공식 도구를 쓴다. |

[Material 비교](../evidence/android/model/views/material.tsv)는 Material 2 키 30개 각각에 `com.google.android.material.`을 붙인다. 기본 표에서 같은 종류로 일치하는 이름은 29개다. `switchmaterial.SwitchMaterial`은 이 이름으로 일치하지 않는다. 실제 위젯과 선택된 테마를 확인한 뒤 `materialswitch.MaterialSwitch`와 비교한다. `MaterialCardView`와 `MaterialDivider`의 외형 대체 규칙도 구분한다.

## 화면 결과별 첫 검사

| 결정 | Views / XML | Compose | 관측 전 미확정 |
| --- | --- | --- | --- |
| 상태 | `checked` → `checked`, `enabled=false` → `disabled`. `MaterialButton`의 선택 상태 재정의를 확인한다. | `state`에서 `Off`, `On`, `Indeterminate`를 구분한다. `RadioButton.selected`는 `checked`를 쓴다. | 초기, 누름, 취소, 수락, 비활성, 복원 상태를 비교한다. 실제 콜백 수와 값 변경 수를 따로 센다. |
| 스타일과 배치 | `visibility`는 `visibility`나 `display`를 쓴다. `gone` → `visible` 뒤 `display:none`이 남는지 본다. 가로 스타일은 원형 진행 표시를 막대로 바꿀 수 있다. | `outer-first` 등록 71개다. `padding`과 `background` 순서를 바꾸고 `padding`을 반복한다. 위치, 칠한 면적과 터치 대상을 본다. | 속성 합집합에는 수정자 순서, 부모 제약과 초기화 효과가 빠진다. 경계마다 실제 적용 분기를 추적한다. |
| 값과 기본값 | `RangeSlider.values`는 `start`와 `value`를 전달한다. 두 끝을 `valueFrom`과 `valueTo`에 대조한다. | `RangeSlider.value`와 `valueRange`를 구분한다. `LinearProgressIndicator`에서 `progress`를 생략하면 `indeterminate`를 선택할 수 있다. | 0과 생략, 손잡이 겹침, 역순 입력, 단계와 접근성 값을 본다. 오류와 범위 보정을 구분한다. |
| 텍스트와 동작 | 스위치는 텍스트를 `content`로 쓸 수 있다. 레이블, 힌트와 `contentDescription`을 비교한다. | `Switch.thumbContent`에 아이콘 슬롯이 있다. `Checkbox.onCheckedChange=null`에는 `shown-only` 규칙이 있다. 클릭 가능한 상위 행을 확인한다. | 표시 레이블과 읽어 주는 레이블, 포커스 순서, 가능한 동작, 부모의 처리, 탭 후 값과 재구성을 비교한다. 그려진 스위치만으로 콜백 실행을 확인할 수 없다. |
