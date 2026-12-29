[English](../en/flutter-widget-contrasts.md) | [简体中文](../zh-CN/flutter-widget-contrasts.md) | 한국어

# Flutter 직접 호출 예제에 없는 위젯 인수 조합

[시나리오](flutter-widget-runs.md) · [전체 위치](../evidence/flutter/3.50.4/contrasts/axes.tsv) · [비교값](../evidence/flutter/3.50.4/contrasts/pairs.tsv) · [입력 검사](flutter-widget-roles.md)

`TextFormField.maxLines`부터 살펴보자. 표본에서 147회 생략하고 2회 `null`을 전달했다. 줄 수를 명시한 사례는 없다. 높이나 스크롤을 판단하기 전에 두 번째 줄을 비교한다.

[dui `f45cfbbd0`](https://github.com/de-novo/dui/tree/f45cfbbd0b40964e1c117914a456e1a94e89741a) · Flutter `3.50.4` · Dart `3.14.4` · analyzer `14.8.0` · [#2033](https://github.com/de-novo/dui/issues/2033)

## 빠진 조합 읽기

`input`은 [정식 인수](flutter-input-paths.md), `case`는 [항목](../evidence/flutter/3.50.4/ui/entries.tsv), 위치는 [원본 파일](../evidence/flutter/3.50.4/sources.tsv)에 연결한다. 이름 있는 생성자를 정확히 구분한다. 위젯과 관련 타입의 공개 생성자 696개에 인수 위치가 7,526개 있다. 프레임워크 범위 `WC45295`에는 공개 호출이 없다. 테스트·예제·SDK의 직접 호출식만 센다. 표현식의 실행 결과는 null일 수도 있다.

| `missing` | 위치 | 빠진 비교 |
| --- | --- | --- |
| `V` | 2,052 | 리터럴 null 이외의 표현식이 없다. 모든 호출에서 생략한 위치 1,990개, 직접 호출이 없는 생성자 10개의 위치 60개, null만 전달한 위치 2개다. |
| `O` | 189 | 생략한 예제가 없는 선택 인수다. 매번 지정된 149개와 호출이 없는 생성자의 40개다. 필수 인수는 생략하지 않는다. |
| `N` | 4,979 | null 리터럴을 받을 수 있는 5,065개 중 86개에 해당 예제가 있다. 표본이 없는 필수 위치 45개를 포함해 null을 따로 비교한다. 이후 단언에서 거부될 수 있다. |
| `T` | 7 | 라디오의 필수 값에 실제 제네릭 타입을 대입한다. 해당 타입과 상위 그룹에서 null 허용 여부를 검사한다. |
| `-` | 1,954 | 적용 가능한 인수 형태가 모두 등장한다. 평가 결과, 도달 여부, 화면 결과는 미검증이다. |

문자는 겹칠 수 있다. 생성자 691개의 위치 5,572개에 비교가 필요하다. `V`나 `O`가 있는 2,201개는 생성자 557개와 검사 66개에 걸친다. 그 밖에 `N`만 필요한 3,364개와 `T`가 필요한 7개가 있다. 비교값 파일은 2,201개 각각에 두 입력을 제안한다. 대조군은 `givenAt`, `omittedAt`, 기존 [호출 기록](flutter-widget-runs.md)을 유지한다. `given`에 `nulls`가 포함된다.

## null만 전달한 두 위치 비교

**`lineLimit` · [`sdk26851.27`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L139-L207)** — 너비, 포커스, 글꼴을 고정한다. `expands`와 `obscureText`는 false, `minLines`는 null로 두고 짧은 세 줄을 입력한다. 생략(1), 명시한 1, 2, `null`을 비교한다. 편집마다 표시 줄, 커서, 스크롤 위치와 필드 경계를 기록한다. 글자 크기를 두 배로 바꿔 반복한다. `expands`가 true이면 두 줄 한도가 모두 null이어야 한다. 가림을 켜면 최대 줄 수는 1이어야 한다. 0과 최소가 최대보다 큰 경우는 단언 검사로만 둔다.

**`collapse` · [`sdk39258.10`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L576-L604)** — 생략 8회, 명시한 null 3회다. 키가 있는 세 행 중 가운데 행을 확인 후 지운다. null이면 크기 조절 컨트롤러를 건너뛰고 이동 후 삭제 콜백을 호출한다. 생략(300 ms), 명시한 300 ms와 100 ms를 비교한다. 이동 종료, 크기 변경 중간, 완료 시점에 행 크기, 다음 행 위치와 콜백 순서를 기록한다. 콜백에서 항목을 제거한다. 삭제를 거부하면 이 경로로 들어가지 않아야 한다.

## 직접 호출이 없는 생성자 10개 준비

필수 위치 20개를 먼저 채운다. 나머지 40개 중 선택 위치를 한 번에 하나씩 고른다. 컨트롤러와 키에는 각각 유효한 소유자를 둔다.

| 사례 | 초기 상태 → 변경 → 확인 |
| --- | --- |
| [`WC02406`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/adaptive_text_selection_toolbar.dart#L147-L161) · [`WC08281`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/adaptive_text_selection_toolbar.dart#L157-L173) | [선택 가능한 내용](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L302-L342)에서 선택을 접은 뒤 범위를 선택한다. 복사에는 범위, 전체 선택에는 내용이 필요하다. Material은 `onShare` 인수가 필수지만 null도 받는다. Android에서 범위를 선택하고 콜백이 있으면 전체 선택 앞에 공유가 추가된다. iOS에서는 숨긴다. Cupertino는 내부에서 null을 전달한다. 기준 위치와 실제 버튼 동작을 확인한다. |
| [`WC42736`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/overlay.dart#L1897-L1907) | 중첩 오버레이 안에 포털을 표시한다. 이 생성자는 루트를 가리킨다. 안쪽 오버레이를 옮긴 뒤 포털을 숨긴다. 가장 가까운 오버레이를 대조군으로 잘림, 쌓임 순서와 다음 터치를 비교한다. |
| [`WC45704`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L501-L522) | 최대 폭 100, 간격 8, 종횡비 1로 둔다. 너비 216과 217에서 열 수는 2와 3, 타일 너비는 104와 67이다. 첫 줄바꿈과 다음 터치를 비교한다. 배치 후 타일을 각각 100으로 제한하지 않는다. |
| [`WC45924`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_prototype_extent_list.dart#L143-L160) | 자식을 고정하고 기준 항목 높이를 24에서 48로 바꾼다. 표시된 각 행과 스크롤 범위를 비교한다. 텍스트 기준 항목을 확대해 반복한다. |
| [`WC45663` · `WC45672`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L625-L670) | 동일한 항목 3개에 24와 48을 번갈아 적용한다. 오프셋 23, 24, 25에서 빌더와 목록을 비교한다. 키를 유지해 순서를 바꾸고 빌더의 인덱스 콜백은 따로 기록한다. |
| [`WC38428`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4515-L4538) | 표시된 자식 동작을 유지한다. 속성의 레이블을 바꾼 뒤 자식 제외와 동작 차단을 따로 적용한다. 의미 노드, 동작 전달과 그대로인 화면을 분리해 확인한다. |
| [`WC41560`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L588-L598) | 포커스가 있는 자식의 표시를 전환한다. [유지 분기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/indexed_stack.dart#L709-L717)는 공간을 보존하고 의미와 상호작용을 켜 둔다. 그리기, 터치 반응과 포커스를 독립적으로 확인한다. 일반 대체 슬리버와 비교한다. |
| [`WC25094`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search.dart#L154-L162) | 같은 검색어와 제안을 쓰는 구체적인 검색 대리자를 사용한다. 필드 스타일과 장식 테마를 따로 변경한다. 둘을 함께 지정하면 단언을 위반한다. 검색 동작, 힌트, 제안 선택과 OS 키보드 출력을 분리해 확인한다. |

## 기본값과 비교값 구분

`sampleA`와 `sampleB`는 비교 설계값이다. 각각 유효한 상위 트리를 구성한다. `declaration`과 [생략 동작](flutter-omitted-inputs.md)은 따로 본다. 180쌍은 주변 값을 채우기 전에 `conditions`를 확인한다. 정식 인수와 수신 필드 양쪽의 [분기](../evidence/flutter/3.50.4/branches/inputs.tsv)를 확인한다. 이름 일치만으로 경로가 입증되지 않는다.

| 입력 | 대조 방법 |
| --- | --- |
| `enum` · `binary` | 열거형 입력 213개는 정확한 소유자 51개의 모든 공개 [선택지](../evidence/flutter/3.50.4/variants.tsv)와 사용 중단 정보를 따른다. 제안한 두 값은 시작점이다. 가능하면 활성·비활성 상태에서 불리언을 반복한다. |
| `measure` · `extent` · `range` | 기하에는 논리 픽셀, 시간·배율에는 해당 단위를 쓴다. [슬라이더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L253-L262) 값은 0.5, 최댓값은 1로 두고 보조 트랙도 같은 범위에 둔다. [휠](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/list_wheel_scroll_view.dart#L603-L611) 원근감에서 하한 0은 무효, 0.01은 유효로 비교한다. [확대](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/interactive_viewer.dart#L134-L142) 최솟값은 유한한 양수, 최댓값은 최솟값 이상, 마찰은 양수로 둔다. |
| `pair` · `count` · `date` | 인접 한도, 자식 수와 의미 항목 수를 유효하게 맞춘다. 연도 검사는 2024년을 중심으로 시간대를 고정한다. 무효 조합은 화면 비교에서 분리한다. |
| `identity` · `owner` · `callback` | 다시 빌드할 때 재사용과 교체를 비교한다. 같은 전역 키를 동시에 두 곳에 두지 않는다. 선언한 콜백 반환 타입에 맞춰 호출 수와 다음 활성 동작을 비교한다. 제어에만 영향을 주면 픽셀 변화가 없어도 된다. |
| `state` · `paint` · `text` · `slot` | 테마와 글자 크기를 먼저 고정한다. 지역 입력, 밝은 테마에서 어두운 테마, 글자 크기 순으로 하나씩 바꾼다. 비교 대상 외에는 방향, 지역 자원과 플랫폼을 유지한다. 입력 전, 상호작용 중, 안정 후, 초기화 후를 확인한다. |

무시되는 값, 진단, 데스크톱과 사용할 수 없는 호스트 경로는 표에 유지한다. `protocol`과 `scenario`는 해당 언어 폴더 기준이다. 향후 공식 호스트 관측을 독립적인 플랫폼 기준과 비교한 뒤 모델 변환, 배치와 각 렌더러를 따로 확인한다. 이번에 호스트를 실행하지 않았다. 지원 판정은 그대로다.
