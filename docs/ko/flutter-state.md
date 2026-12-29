[English](../en/flutter-state.md) | [简体中文](../zh-CN/flutter-state.md) | 한국어

# Flutter 상태·테마·텍스트 결정 과정

[선언 스냅샷](flutter-declarations.md)과 [패키지 차이](flutter-packages.md)를 기준으로 한다. 컨트롤러 입력, 제안 이벤트, 재빌드 때 반영된 값, 부분별 결정 스타일과 의미를 나눈다. 스크린샷으로 어느 콜백이 호출됐는지 알 수 없다. 아래는 소스에 근거한 예상이다.

## 상태 결정

[`WidgetState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L168)는 `hovered`, `focused`, `pressed`, `dragged`, `selected`, `scrolledUnder`, `disabled`, `error`를 선언한다. 플래그 8개의 부분집합은 256개다. 전수 대조는 고정 입력으로 주어진 순수 결정 함수를 검사할 때만 쓴다. 이벤트 재현은 실제 상태 출처를 요구한다. 비활성에서는 호버, 포커스, 누름, 끌기를 억제해야 한다. 전환 중 관측되거나 외부에서 주어진 조합은 출처와 함께 남긴다. 위젯이 모든 조합을 만든다고 추정하지 않는다.

직접 `WidgetStateProperty` 인자 205개를 볼 때 속성 생략, null 속성, null 반환, 투명색 같은 구체 값을 구별한다. [`WidgetStateMapper`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_state.dart#L1008)는 맵 순회에서 처음 맞는 항목을 쓴다. 일치 항목이 없고 null 허용이면 null, 허용하지 않으면 `ArgumentError`다. 콜백은 다른 순서를 쓸 수 있다. 반환값을 보존하고 모르면 미해결로 둔다.

| 사례 | 비교 | 판정 |
|---|---|---|
| S01 | `{pressed, selected}` | 일치하는 두 조건의 순서를 바꾼다. `WidgetState.any`도 처음과 끝에 넣는다. 선택된 항목을 남긴다. <a id="case-s01"></a> |
| S02 | `{disabled, selected}` | 선택된 상태에서 모든 활성화 입력을 제거한다. 선택 유지, 의미 동작, 비활성 스타일, 콜백 억제를 확인한다. <a id="case-s02"></a> |
| S03 | `{focused, error}` | 포커스를 유지하며 검증 실패를 만든다. 포커스 해제 전 테두리, 보조 문구, 레이블, 의미 설명을 비교한다. <a id="case-s03"></a> |
| S04 | `{hovered, pressed}` → `{}` | 누른 뒤 밖으로 이동해 취소한다. 동작이 반영되지 않아도 누름 효과는 나타날 수 있다. 호버 없는 터치를 분리한다. <a id="case-s04"></a> |
| S05 | `dragged`, `scrolledUnder` | 손잡이 끌기와 바 아래로 내용 스크롤을 따로 한다. 부모 상태로 추정하기 전에 해당 부분을 관측한다. <a id="case-s05"></a> |

## 활성 조건과 선택

[공통 바인딩](../../rules/controls/bindings.v1.json)에는 null인 `onPressed`와 `onChanged` 규칙이 있다. 소유자별 유효 결과를 확인한다. 인자 누락, 명시적 null, 비활성 래퍼, 해석하지 못한 콜백을 구분한다. 전체 경로에서 확인할 위험을 다음과 같이 정리한다.

| 근거 | 조건과 확인 항목 |
| --- | --- |
| C01 · [ButtonStyleButton](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L242), [CupertinoButton](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/button.dart#L296) | `onPressed` 또는 `onLongPress`가 있으면 활성이다. 길게 누르기만 있는 경우를 포함한 4개 조합을 검사한다. |
| C02 · [IconButton](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icon_button.dart#L814) | 길게 누르기는 `onPressed`가 있을 때만 연결된다. 아이콘이 보여도 의미와 포커스를 확인한다. |
| C07 · [Checkbox](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/checkbox.dart#L615), [ToggleableStateMixin](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/toggleable.dart#L242) | 세 상태 제안은 `false → true → null → false` 순이다. 스타일에서는 true와 null 모두 선택이다. null이면 체크박스 의미는 체크 해제와 혼합 참이다. 거절하면 기존 값이 유지돼야 한다. |
| C08 · [Switch](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1075) | 의미 토글과 손잡이 애니메이션을 따로 읽는다. 드래그 도중 비활성화하고 취소, 콜백 수와 다음 부모 값을 기록한다. |
| C09 · [Radio](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/radio.dart#L475) | 명시한 활성이 우선이다. 없으면 콜백, 그룹 레지스트리, 상속한 타입별 그룹이 항목을 활성화할 수 있다. 그룹 선택, 항목 활성과 명시적 true의 디버그 전제조건을 확인한다. |
| C13 · [TextField](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1182) | `enabled`는 위젯, 장식, true 순이다. 선택, 복사, 편집, 포커스에서 읽기 전용과 비활성을 비교한다. |
| C72 · [RawChip](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/chip.dart#L1016) | 본문 탭에는 `isEnabled`, `tapEnabled`와 누름 또는 선택 콜백이 필요하다. 누름과 선택 콜백은 충돌한다. 삭제는 따로 본다. |

## 부분별 스타일 결정

1. [Material 앱 테마](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app.dart#L995)를 정한다. 시스템 모드는 플랫폼 밝기를 따른다. 고대비 어두운 모드에서는 `highContrastDarkTheme → darkTheme → highContrastTheme → theme → ThemeData()` 순서다. 다른 모드에서는 해당하지 않는 분기를 건너뛴다. 각 테마를 하나씩 제거한다. 어두운 테마가 일반 고대비 테마보다 우선할 수 있다.
2. 같은 상태 집합에서 [버튼 속성](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L382)을 해석한다. 일반 속성은 위젯, 컴포넌트 테마, 기본 스타일에서 처음으로 null이 아닌 결과를 쓴다. 결정 함수가 null을 반환하면 다음 출처로 넘어간다. 투명색은 지정된 결과다. 이 순서를 다른 컨트롤에 일괄 적용하지 않는다.
3. 버튼 아이콘은 위젯 아이콘, 테마 아이콘, 위젯 전경, 테마 전경, 기본 아이콘, 기본 전경 순이다. 테마 아이콘 색과 위젯 전경색을 다르게 지정한다. 레이블과 아이콘을 따로 비교한다.
4. [Cupertino 동적 색](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/colors.dart#L1012)은 밝기, 고대비, 기본·상승 인터페이스 수준을 교차한다. 조합 8개에 서로 다른 값을 지정한 뒤 같은 값으로 반복한다. 값이 같으면 의존성이 사라질 수 있다. 합성 전 결정 성분, 색 공간, 불투명도를 기록한다.
5. [탭 대상 크기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L578)는 시각 밀도, 그린 모양, 여백, 바깥 입력 영역과 의미 경계를 잰다. 여백형은 Material 최소값에 밀도를 반영한다. 축소형은 이 추가 하한을 제거한다. 배치 제약은 남는다. 중앙, 바깥 여백, 경계 바로 밖을 누른다.

## 글자 크기와 방향

[`Text`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/text.dart#L724)는 자체 스타일이 없거나 상속하는 경우 상위 스타일을 병합한다. 병합 뒤 굵은 글자와 간격 재정의를 확인한다. `textScaler`를 우선하고 이전 호출은 선형 `textScaleFactor`를 대신 쓸 수 있다. 둘 다 주면 디버그 검사에 실패한다. 둘 다 생략하면 `MediaQuery`를 쓴다. [시스템 배율](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2527)은 플랫폼에 위임한다. [비선형 글자 크기](https://docs.flutter.dev/release/breaking-changes/deprecate-textscalefactor)를 참고한다.

| 사례 | 고정 조건에서 변경 | 비교 |
|---|---|---|
| S06 | `12 / 16 / 32` × `1.0 / 1.3 / 2.0` | 선형 배율을 대조군으로 둔다. 원래 글자 크기별 유효 크기, 줄바꿈, 기준선, 생략과 카드 높이를 기록한다. <a id="case-s06"></a> |
| S07 | `SystemTextScaler` | 같은 크기 3개에 대해 실제 플랫폼 표본을 보존한다. 배수 하나로 비선형 곡선을 확정할 수 없다. 플랫폼 표본이 없으면 미확인이다. <a id="case-s07"></a> |
| S08 | `ko / ar / en` | 너비를 고정하고 방향, 굵게, 줄 높이, 글자·단어 간격을 독립 변경한다. 양방향 구간, 커서, 대체 글꼴 식별자를 기록한다. <a id="case-s08"></a> |
| S09 | `light → dark → light` | 포커스·조합 중 테마를 변경한다. 초기, 중간, 안정 스타일을 비교한다. 앱에서 초기화하지 않으면 선택, 조합, 스크롤 위치가 유지되는지 확인한다. <a id="case-s09"></a> |
| S10 | `LTR → RTL` | 방향 여백과 절대 여백, 아이콘 반전, 탐색, 입력 위치를 확인한다. 로케일은 따로 바꾼다. 방향만 바꿔도 문구가 번역된다고 가정하지 않는다. <a id="case-s10"></a> |

이 검사를 [전환 사례](flutter-transitions.md)에 적용한다. 입력 출처, 유효값, 우선 적용된 계층, 영향받은 부분, 관측 누락 사유를 기록한다. 기기 음성, 네이티브 키보드, 플랫폼 글자 배율은 별도 기록한다.
