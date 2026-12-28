[English](../en/flutter-widget-runs.md) | [简体中文](../zh-CN/flutter-widget-runs.md) | 한국어

# Flutter 생성자별 위젯 시나리오

[원래 사례](flutter-scenario-index.md) · [위치와 대조](flutter-widget-roles.md) · [소유자](flutter-widget-lookup.md) · [근거](flutter-evidence.md)

[dui `f1aecd399`](https://github.com/de-novo/dui/tree/f1aecd399f296d194e25daf5c8d3be574d48ecd4) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

`WC`와 [원본 ID](flutter-records.md)의 다섯 자리 숫자로 이 부록의 항목을 지정한다. 공개 생성자별로 실제 입력 위치를 확인한다. `WC45295`는 [프레임워크가 만든 범위](flutter-widget-widgets-q-s-runs.md#wc45295)의 클래스 ID다. `TEU` 표에서는 뺀다. 같은 클래스의 여러 생성자는 질문을 공유하며 각각 독립적으로 시험한다. 원래 `849`개 사례와 별도로 관리한다.

## 대조 합계와 남은 직접 근거

`551`개 타입은 구체 위젯 `544`개와 보조 타입 `7`개다. `697`개 항목은 위젯 생성자 `689`개, 보조 생성자 `7`개와 공개 생성자가 없는 범위 하나다. 생성자 `696`개 중 `651`개는 테스트나 예제 소스에, `35`개는 라이브러리에만 직접 호출이 있다. `10`개는 세 출처 모두에 없다. 시나리오는 제안이며 이번 분석에서 위젯, 테스트 또는 앱을 실행하지 않았다.

직접 표현식 `74072`개는 테스트 `62782`개, 예제 `8033`개, SDK `3257`개다. 인수 전달 `127784`건 중 명시적 널은 `542`건이다. 입력 위치 `7526`개 중 테스트 또는 예제가 직접 전달한 위치는 `4808`개, 라이브러리만 전달한 위치는 `668`개다. 나머지 `2050`개는 필수 `20`개와 선택 `2030`개다. 필수 공백 `20`개가 모두 아래 생성자에 속한다. 각 생성자에서 유효한 호출부터 맞추고 생략 여부를 따로 시험한다.

| 사례 | 직접 표현식 없음 | 필수 | 전체 입력 |
| --- | --- | --- | --- |
| [`WC02406`](flutter-widget-cupertino-runs.md#wc02406) | `cupertino.CupertinoAdaptiveTextSelectionToolbar.selectable` | `onCopy,onSelectAll,selectionGeometry,anchors` | 5 |
| [`WC08281`](flutter-widget-material-a-c-runs.md#wc08281) | `material.AdaptiveTextSelectionToolbar.selectable` | `onCopy,onSelectAll,onShare,selectionGeometry,anchors` | 6 |
| [`WC25094`](flutter-widget-material-s-runs.md#wc25094) | `material.SearchDelegate.new` | `-` | 7 |
| [`WC42736`](flutter-widget-widgets-l-p-runs.md#wc42736) | `widgets.OverlayPortal.targetsRootOverlay` | `controller,overlayChildBuilder` | 4 |
| [`WC45704`](flutter-widget-widgets-slivers-runs.md#wc45704) | `widgets.SliverGrid.extent` | `maxCrossAxisExtent` | 6 |
| [`WC45924`](flutter-widget-widgets-slivers-runs.md#wc45924) | `widgets.SliverPrototypeExtentList.list` | `children,prototypeItem` | 6 |
| [`WC38428`](flutter-widget-widgets-slivers-runs.md#wc38428) | `widgets.SliverSemantics.fromProperties` | `properties` | 8 |
| [`WC45663`](flutter-widget-widgets-slivers-runs.md#wc45663) | `widgets.SliverVariedExtentList.builder` | `itemBuilder,itemExtentBuilder` | 8 |
| [`WC45672`](flutter-widget-widgets-slivers-runs.md#wc45672) | `widgets.SliverVariedExtentList.list` | `children,itemExtentBuilder` | 6 |
| [`WC41560`](flutter-widget-widgets-slivers-runs.md#wc41560) | `widgets.SliverVisibility.maintain` | `sliver` | 4 |

`SearchDelegate`는 추상 타입이다. 구체 하위 클래스와 상위 인수를 별도로 따라간다. `selectable`, `targetsRootOverlay`와 슬리버 변형은 비슷한 필드에 닿아도 생성자 ID를 유지한다. 범위는 `SelectableRegion`에서 시작한다. 직접 표현식이 없다는 사실로 런타임 지원 여부를 정할 수 없다.

## 부록의 수록 범위

| 그룹 | 타입 | `WC` | 입력 | `T` | `E` | `U` | 블록 | `testWidgets` | 전달 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [`cupertino`](flutter-widget-cupertino-runs.md) | 58 | 81 | 904 | 3489 | 323 | 92 | 1426 | 3383 | 636 |
| [`material-a-c`](flutter-widget-material-a-c-runs.md) | 40 | 59 | 794 | 1238 | 526 | 52 | 941 | 1186 | 489 |
| [`material-d-i`](flutter-widget-material-d-i-runs.md) | 51 | 66 | 978 | 1991 | 325 | 117 | 1404 | 1902 | 719 |
| [`material-j-r`](flutter-widget-material-j-r-runs.md) | 46 | 53 | 814 | 8561 | 827 | 96 | 4614 | 8325 | 622 |
| [`material-s`](flutter-widget-material-s-runs.md) | 26 | 34 | 655 | 3144 | 644 | 23 | 2413 | 3018 | 449 |
| [`material-t-z`](flutter-widget-material-t-z-runs.md) | 26 | 28 | 416 | 2036 | 254 | 69 | 1309 | 1951 | 343 |
| [`widgets-a-b`](flutter-widget-widgets-a-b-runs.md) | 39 | 42 | 295 | 1875 | 109 | 256 | 1389 | 1777 | 220 |
| [`widgets-c-d`](flutter-widget-widgets-c-d-runs.md) | 40 | 42 | 232 | 12012 | 1203 | 494 | 6655 | 11331 | 193 |
| [`widgets-e-k`](flutter-widget-widgets-e-k-runs.md) | 48 | 66 | 762 | 3991 | 663 | 470 | 2403 | 3761 | 507 |
| [`widgets-l-p`](flutter-widget-widgets-l-p-runs.md) | 49 | 67 | 504 | 4061 | 394 | 577 | 2399 | 3805 | 380 |
| [`widgets-q-s`](flutter-widget-widgets-q-s-runs.md) | 59 | 68 | 476 | 8971 | 705 | 743 | 4635 | 8516 | 408 |
| [`widgets-slivers`](flutter-widget-widgets-slivers-runs.md) | 33 | 48 | 320 | 1273 | 112 | 37 | 523 | 1197 | 203 |
| [`widgets-t-z`](flutter-widget-widgets-t-z-runs.md) | 29 | 36 | 318 | 9886 | 1929 | 226 | 4842 | 9296 | 258 |
| `cupertino` · 보조 타입 | 1 | 1 | 6 | 23 | 4 | 2 | 18 | 23 | 6 |
| `material-j-r` · 보조 타입 | 2 | 2 | 28 | 117 | 7 | 1 | 44 | 111 | 26 |
| `material-s` · 보조 타입 | 2 | 2 | 14 | 96 | 8 | 0 | 50 | 96 | 7 |
| `widgets-a-b` · 보조 타입 | 1 | 1 | 7 | 9 | 0 | 1 | 9 | 0 | 7 |
| `widgets-e-k` · 보조 타입 | 1 | 1 | 3 | 9 | 0 | 1 | 3 | 1 | 3 |

`T`, `E`, `U`는 테스트 파일, API 예제, SDK 라이브러리에서 해석한 직접 생성 표현식 수다. `Blocks`는 표현식을 감싼 서로 다른 `testWidgets`와 `test` 등록 수다. `testWidgets`는 이 등록 안의 생성 표현식 수다. `Supplied`는 세 출처 중 한 곳 이상에서 직접 전달된 서로 다른 입력 위치 수다. 등록 하나가 여러 호출이나 그룹을 포함할 수 있다.

| `TEU` | `100` | `010` | `001` | `110` | `101` | `011` | `111` | `000` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| cupertino · `WC` | 9 | 1 | 6 | 30 | 16 | 0 | 19 | 1 |
| cupertino · `input` | 265 | 13 | 111 | 109 | 83 | 11 | 50 | 268 |
| material-a-c · `WC` | 12 | 0 | 4 | 20 | 12 | 0 | 10 | 1 |
| material-a-c · `input` | 252 | 6 | 62 | 70 | 61 | 1 | 37 | 305 |
| material-d-i · `WC` | 3 | 1 | 6 | 25 | 17 | 0 | 14 | 0 |
| material-d-i · `input` | 287 | 15 | 116 | 102 | 142 | 3 | 54 | 259 |
| material-j-r · `WC` | 3 | 0 | 4 | 25 | 15 | 0 | 8 | 0 |
| material-j-r · `input` | 273 | 12 | 79 | 103 | 123 | 3 | 55 | 194 |
| material-s · `WC` | 8 | 0 | 1 | 13 | 6 | 0 | 7 | 1 |
| material-s · `input` | 259 | 5 | 21 | 79 | 55 | 1 | 36 | 213 |
| material-t-z · `WC` | 2 | 0 | 1 | 7 | 12 | 0 | 6 | 0 |
| material-t-z · `input` | 122 | 0 | 50 | 48 | 81 | 4 | 38 | 73 |
| widgets-a-b · `WC` | 9 | 0 | 1 | 9 | 9 | 0 | 15 | 0 |
| widgets-a-b · `input` | 84 | 3 | 23 | 34 | 39 | 1 | 43 | 75 |
| widgets-c-d · `WC` | 4 | 0 | 1 | 6 | 15 | 0 | 16 | 0 |
| widgets-c-d · `input` | 52 | 0 | 13 | 19 | 58 | 0 | 51 | 39 |
| widgets-e-k · `WC` | 13 | 0 | 3 | 11 | 13 | 1 | 26 | 0 |
| widgets-e-k · `input` | 199 | 10 | 43 | 32 | 140 | 4 | 82 | 255 |
| widgets-l-p · `WC` | 3 | 0 | 5 | 6 | 23 | 0 | 29 | 1 |
| widgets-l-p · `input` | 115 | 3 | 55 | 22 | 104 | 0 | 81 | 124 |
| widgets-q-s · `WC` | 3 | 0 | 2 | 8 | 22 | 0 | 32 | 0 |
| widgets-q-s · `input` | 85 | 2 | 29 | 32 | 169 | 2 | 89 | 68 |
| widgets-slivers · `WC` | 9 | 0 | 1 | 16 | 7 | 0 | 9 | 6 |
| widgets-slivers · `input` | 120 | 2 | 6 | 31 | 25 | 0 | 19 | 117 |
| widgets-t-z · `WC` | 5 | 0 | 0 | 2 | 16 | 1 | 12 | 0 |
| widgets-t-z · `input` | 62 | 0 | 60 | 19 | 78 | 4 | 35 | 60 |

`TEU`의 세 자리는 해당 순서의 출처에서 발견했는지 나타낸다. `010`은 예제에만, `011`은 예제와 라이브러리에 있다. 보조 타입을 포함하여 생성자 또는 위치를 여덟 그룹 중 한 곳에서만 센다. `000`은 직접 근거가 없는 경우다. 도우미, 간접 팩터리 경로, 생성자 참조, 상위 생성자 전달이나 외부 앱에서 API를 쓸 가능성은 남는다.

## 각 사례의 대조 조건

1. 앱 판본, SDK, 대상, 호스트, 글꼴, 에셋, 시각, 시드, 로캘, 방향과 픽셀 비율을 고정한다. 논리 크기 `390×844`에서 시작하고 해당할 때 `1440×920`도 반복한다. 동작 전 초기 상태를 보존한다.
2. 필수 목록과 [인자 기본값](flutter-input-paths.md)을 쓴다. 위치마다 [입력 지도](flutter-widget-roles.md)에서 유효한 대안 하나를 시험한다. 생략, 허용된 널과 명시값을 구분한다. 적용되는 각 조건은 나머지 조건을 충족한 채 통과와 거부를 비교한다. 단언 모드를 기록한다. 타입 오류, 생성 거부와 플랫폼 부재는 중단 지점이 다르다.
3. 입력을 고정해 소유자별 변경을 준다. 요청, 수락한 값, 첫 변경 프레임, 안정 상태와 같은 키의 재구성을 남긴다. 새 키로 반복한다. 전후 접근성 역할, 이름, 값, 영역, 동작과 순서를 확인한다. 상호작용이 없는 객체는 가장 가까운 소비자를 시험하고 없으면 기록한다.
4. 변경 사이 기준 상태로 돌아간다. 밝은 테마에서 어두운 테마로 바꾼다. 글자 배율 `1.0`과 `2.0`을 대조하고 기준 크기 두 개에 비선형 배율을 준다. 방향은 독립적으로 확인한다. 최종 전경·배경, 대비, 줄바꿈, 적중 영역과 잘림을 본다. 의존성이 없으면 유지되는지 확인한다. 관측할 수 없으면 `unverified`로 둔다.
5. [공식 호스트 근거](flutter-host.md)를 정확한 선언과 이벤트 기록에 독립적으로 대조한다. [모델 변환](flutter-conversion.md), 공통 `dui-layout` 배치와 GPUI 그리기를 나눠 본다. 출처, 부분, 순서, 단위, 모델 누락과 그리기 한계를 [대조 기록](flutter-evidence.md)에 보존한다. 다시 불러온 뒤와 새로 시작한 경우를 비교한다. 확인 불가한 네이티브 표면은 성공에서 제외한다.

| 준비 | 반복 조건 |
| --- | --- |
| <a id="setup-control"></a> `control` | 부모 값과 기록기를 연결한다. 요청을 수락하거나 유지하고 실제 비활성 조건으로 반복한다. |
| <a id="setup-input"></a> `input` | 별도 초점 대상을 둔다. 취소를 포함해 포인터, 키보드와 접근성 실행을 나눠 본다. |
| <a id="setup-overlay"></a> `overlay` | 탐색기, 오버레이와 식별한 기준점을 둔다. 삽입, 초점, 차단, 닫힘과 반환을 분리한다. |
| <a id="setup-edit"></a> `edit` | 합성 문서, 초점, 선택과 동작 기록기를 둔다. 프레임워크 편집과 시스템 서비스를 분리한다. |
| <a id="setup-clock"></a> `clock` | 각 애니메이션이나 티커를 제어한다. 시작, 중간, 끝을 고정해 기록하고 한 번 되돌린다. 무한 애니메이션의 안정화를 기다리지 않는다. |
| <a id="setup-route"></a> `route` | 알려진 초기 스택과 결과 기록기를 쓴다. 성공한 전환과 취소한 전환을 기록하고 복원을 따로 본다. |
| <a id="setup-box"></a> `box` | 측정한 자식과 크기가 제한된 부모를 쓴다. 고정 제약과 느슨한 제약, 좁은 경우를 비교한다. 그리기 전 배치를 읽는다. |
| <a id="setup-scroll"></a> `scroll` | 유한 뷰포트와 고정 키를 두고 위치를 기록한다. 사용자 드래그, 프로그램 이동, 초과 스크롤과 정지를 구분한다. |
| <a id="setup-scope"></a> `scope` | 구독 자식과 구독하지 않는 형제를 둔다. 상위를 같은 값, 다른 값으로 바꾸고 제거한다. |
| <a id="setup-view"></a> `view` | 뷰, 안전 영역과 장치 수치를 고정한다. 한 번에 하나만 바꾸고 루트와 하위 값을 함께 기록한다. |
| <a id="setup-sem"></a> `sem` | 경계와 포인터 입력을 고정하고 접근성 트리를 따로 기록한다. 같은 트리가 유지되는 동안에만 노드 ID를 대조한다. 플랫폼 읽기는 분리한다. |
| <a id="setup-debug"></a> `debug` | 단언, 빌드 모드와 검사 설정을 고정하고 다른 모드와 대조한다. 소스 위치별 진단을 남긴다. |
| <a id="setup-asset"></a> `asset` | 지정한 로컬 시험 데이터만 쓴다. 키 조회, 전달, 디코딩, 캐시, 배치와 그리기를 나눈다. 외부 요청을 허용하지 않는다. |
| <a id="setup-target"></a> `target` | 대상 분기와 호스트를 고정한다. 프레임워크 요청, 시험 대역과 응답을 독립 플랫폼 출력과 분리한다. 미지원 분기에서 멈춘다. |
| <a id="setup-desktop"></a> `desktop` | 데스크톱 대상도 목록에 둔다. 해당 호스트에서만 전용 표면을 확인한다. 휴대전화 판정에서는 제외한다. |

테마 사례는 선택한 필드와 SDK에서 해석한 읽기 위치를 연결한다. 읽는 곳은 하위 노드나 상속 도우미일 수 있다. 주변 입력을 고정하고 필드 하나를 바꾼다. 지역 재정의와 영향받지 않는 형제를 다시 확인한다. 읽기만으로 우선순위나 변환값이 확정되지 않는다.

## 두 근거 파일 읽기

[원본 파일](../evidence/flutter/3.50.4/sources.tsv)에서 위치를 찾는다. [레코드 기준](flutter-record-fields.md)은 파일, 위치와 해시를 고정한다. 스냅숏의 테스트 소스 `998`개, API 예제 소스 `581`개와 라이브러리 파일 `714`개의 해석한 AST 호출을 대조한다. 직접 생성자 대상만 센다. 전달 표현식을 해석된 매개변수 식별자와 연결하고 앞서 얻은 참조 위치와 독립적으로 대조한다. 입력과 테스트를 읽었으며 앱이나 테스트를 실행하지 않았다. 이 문서의 모든 사례는 `unverified`다.

| 파일과 열 | 해석 |
| --- | --- |
| `calls` · `case`, `id`, `path`, `class`, `group` | [호출표](../evidence/flutter/3.50.4/widget-forms.tsv)에 연결한다. `group`은 기존 `C` 또는 `W` 사례다. `inputs`, `required`와 `conditions`는 인자 수, 필수 이름과 생성자 조건이다. |
| `test`, `example`, `sdk`, `widgetCalls` | 생성자 행은 호출 위치, 인자 행은 실제 전달을 센다. `widgetCalls`는 가장 가까운 확인된 `testWidgets` 등록 안에 있는 경우로 테스트 수를 제한한다. |
| `shapes`, `registrations`, `externalArgs`, `allArgs` | 서로 다른 전달 위치 집합 수, 감싼 테스트 등록 수, 테스트나 예제에서 전달한 위치 수, 모든 출처에서 전달한 위치 수다. 값은 집합 대조에 넣지 않는다. |
| `testAt`, `exampleAt`, `sdkAt`, `testGiven`, `exampleGiven`, `sdkGiven` | 출처별 호출 위치 하나와 작성 순서의 인자 순번이다. `testWidgets`, `test` 블록, 단언과 준비 이름, 전달 범위, 앞 위치 순으로 우선한다. 대시는 근거 없음 또는 빈 목록이다. |
| `context`, `block`, `blockWords` | `file`은 확인한 등록 밖이다. `blockWords`는 중첩 코드를 포함한 해당 어휘 블록에서 일부 해석된 `flutter_test` 동작이 처음 나오는 위치다. 근처의 탭이나 검증만으로 대상이나 실행을 확인할 수 없다. |
| `inputs` · `input`, `name`, `check`, `omission`, `literalNull` | `input`으로 [대조표](flutter-widget-roles.md)에 연결한다. 빠진 경우를 시험하기 전 생략과 널 허용을 확인한다. |
| `omitted`, `omittedAt`, `nulls`, `nullAt`, `expressions` | 생략과 명시적 널 리터럴의 수와 예시 하나씩을 둔다. `expressions`는 전달 표현식의 가장 바깥 구문 형태별 수다. 변수나 호출의 값도 널일 수 있다. 호출 자체가 없으면 생략과 전달 모두 0이다. |
| `testValue`, `exampleValue`, `sdkValue` | 해당 `At` 열의 전달 호출 안에서 인자가 시작하는 곳이다. 이름 있는 인자는 레이블에서 시작한다. 인자별로 생성자 행과 다른 예시가 선택될 수 있다. |
