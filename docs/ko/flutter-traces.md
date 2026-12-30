[English](../en/flutter-traces.md) | [简体中文](../zh-CN/flutter-traces.md) | 한국어

# Flutter 근거 추적 사례

전체 프로젝트 대조 계획은 [Compass 컨트롤](flutter-search-model.md)과 [시나리오](flutter-search-scenarios.md)를 본다.

[모델 기준](flutter-model.md)에서 [#2033](https://github.com/de-novo/dui/issues/2033)의 네 비교 유형을 다룬다. [#2038](https://github.com/de-novo/dui/issues/2038)을 위한 검사 제안이다. [경로 탐색과 변환](flutter-migration.md)은 현재 분리돼 있다. 아래 결과로 배포된 Flutter 런타임이 검증됐다고 볼 수 없다.

각 사례에 프로젝트와 SDK 판본, 호스트, 빌드 모드, 선택 화면, 소스 범위, 선언과 인스턴스 ID, 부분, 상태, 순서가 있는 이벤트, 제약, 밀도, 방향, 로캘, 테마, 글자 배율 함수, 글꼴 파일, 시계, 값과 단위, 보조 입력, 유효 출처, 모델 판본과 기준 식별자를 남긴다. SDK 비교 근거는 변환에 넣은 사실과 독립적으로 구한다. 결과를 좌우하는 조건이 바뀌면 기존 비교의 효력을 중단한다.


<a id="case-t01"></a>

## T01 · 표현과 제거

| 단계 | 근거와 거부 조건 |
| --- | --- |
| 선언 | [TextField](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L291)에서 폭을 생략하거나 6과 10으로 준다. 선택, 포커스, 깜박임 위상, 빈 내용, 글꼴, 방향과 밀도를 고정한다. 비활성, 어두운 테마와 큰 글자를 한 번에 하나씩 바꾼다. |
| 관측 | 인자, [전달값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1727), [EditableText](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L904)와 배치 후 커서 사각형을 비교한다. 위젯 기본은 2.0, 직접 [렌더 객체](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L317)의 기본은 1.0이다. 구분해 남긴다. |
| 변환 | `material.TextField.cursorWidth`를 `dp`에서 텍스트 부분의 `caretWidth`까지 추적한다. Flutter 논리값과 단위 변환을 남긴다. 단위 누락·미상은 해결 전까지 미해결이다. 정의를 공유하는 다른 [경로](flutter-model.md)의 자체 기본값도 비교한다. |
| 배치와 그리기 | 먼저 배치 줄, 기준선, 메트릭, 내용 경계와 방향을 비교한다. [컨트롤 글자](../../adapters/render-gpui/src/shared/control_text.rs)가 첫 줄 위치를 준다. [커서 그리기](../../adapters/render-gpui/src/shared/caret.rs)는 태그와 포커스 표시를 확인하고 모델 폭을 쓴다. 내용이 있는 필드, 줄 중간 커서와 RTL을 원본과 다시 비교한다. |
| 검증 | [기존 비교](../../.github/pr-evidence/flutter-caret-proof/README.md)는 390 × 844와 1440 × 920에서 1×와 2×의 일치 대조군을 기록했다. 위젯 모양을 유지하고 작성한 폭만 지워 반복한다. 일반 필드에서 폭을 지우면 다른 기본값을 시험한다. 반경과 레이어는 미검증으로 남긴다. |
| 충돌 | 처음과 갱신 시 −2를 준다. [API 설명](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L1690)은 음수로 방향을 뒤집을 수 있다고 한다. [생성자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L349)는 음수 아님을 단언하고 [쓰기 멤버](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1083)에는 그 단언이 없으며 `dp`는 음수를 거부한다. 디버그와 릴리스를 따로 시험한다. 절댓값으로 바꾸지 않는다. |

<a id="case-t02"></a>

## T02 · 조회와 배치

| 단계 | 근거와 거부 조건 |
| --- | --- |
| 선언 | [CarouselController](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart#L1900)의 초기 항목을 2로 둔다. 가중치 [1,6,1], 항목 수와 폭을 고정한다. `consumeMaxWeight`와 무한 모드를 각각 바꾼다. |
| 관측 | 연결 전, 첫 배치 후, 스크롤 후, 크기 변경과 분리 후의 위치를 기록한다. 단일 위치가 연결된 경우에만 [읽는다](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart#L1910). 연결이 없거나 여러 개면 디버그 거부 사례다. [가중치 보정과 순환](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/carousel.dart#L1710)을 보존한다. |
| 변환 | [캐러셀 처리기](../../crates/dui-native-map/examples/bridge/around/scroll/viewport.rs)는 뷰포트와 가중치 또는 크기를 요구한다. 초기 또는 선두 항목이 있으면 이동값 누락을 허용할 수 있다. 초기 선언, 관측된 인덱스와 측정 이동값을 나눈다. 양 끝 부분 항목과 각 인스턴스를 보존한다. |
| 배치와 검증 | [스크롤 사례](flutter-scroll.md)와 C48을 독립적으로 얻은 항목 인덱스, 사각형, 가시 비율과 적중 대상과 대조한다. 스크롤 후 실제 이동값을 지운다. 그럴듯한 초기 그림으로 현재 위치를 검증할 수 없다. |

<a id="case-t03"></a>

## T03 · 외부 상태로 제어되는 상호작용

| 단계 | 근거와 거부 조건 |
| --- | --- |
| 선언 | [Slider](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L177), 범위 [0,1], 값 0.5, 분할 4개다. 회차마다 콜백, 범위, 상위 상태 반영 또는 테마 중 하나만 바꾼다. 값이 유효한 같은 양 끝점도 포함한다. |
| 관측 | 드래그, 취소와 놓기를 분리한다. [변경 필터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L717), 시작·종료 콜백, 재빌드 전 값, 반영 후와 안정화 후 값을 본다. [_enabled 읽기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L666)는 콜백 유무를 본다. [Material 렌더 입력](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L993)은 `max > min`도 필요하다. 모양과 실제 활성 동작을 따로 확인한다. |
| 변환 | [바인딩](../../rules/controls/bindings.v1.json)은 null `onChanged`를 비활성과 연결한다. 해당 부분의 유효 범위와 상태를 보존한다. [K01](flutter-conversion.md) 기준 가능한 눈금은 5개다. `thumbColor`는 공유 정의로 `controlThumbColor`에 도달할 수 있다. 스타일 경로만으로 콜백 재현이 입증되지는 않는다. |
| 검증 | 손잡이 중심, 눈금 가시성, [증감 동작](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L1957)과 이벤트 기록을 본다. 같은 제스처 후 상위 상태 갱신을 보류한다. 일시적으로 그려진 위치와 지속된 값을 따로 확인한다. 좁은 폭과 RTL에서 반복한다. |

<a id="case-t04"></a>

## T04 · 접근성 동작

| 단계 | 근거와 거부 조건 |
| --- | --- |
| 선언 | [Semantics](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7871)에 라벨, 버튼 플래그와 호출 횟수를 세는 `onTap`을 준다. 별도 포인터 콜백, 의미 콜백 생략, 하위 병합, 제외와 비활성 컨트롤을 비교한다. |
| 관측 | 의미 트리를 켠다. [렌더 주석](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7916), 최종 노출 노드, 역할, 플래그, 동작 마스크, 사각형, 포커스와 순서를 남긴다. [노드 ID로 탭](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L5327)을 전달한 뒤 포인터 입력을 따로 실행한다. 재빌드 후 노드를 다시 찾는다. |
| 변환 | 시각 노드와 [의미 노드](flutter-semantics.md)의 다대다 연결을 보존한다. 생략, 거짓과 참을 나눈다. 시각적 `button` 역할만으로 병합 노드의 동작 대상과 라벨 소유자를 표현할 수 없다. |
| 검증 | 원본 의미 트리와 동작별 콜백 횟수, 결과 상태를 비교한다. 픽셀이 같아도 된다. OS별 접근성 연결, 포커스 이동과 음성 결과는 별도 검사한다. 관측하지 못한 OS 동작은 미확인이다. |

## 사례를 판정하기 전 결정할 사항


- [NativeFact](../../crates/dui-native-map/src/foundation/fact.rs)에는 `platform`, `path`, `value`, `unit`, `from`과 `problem`이 있다. 인스턴스, 부분, 순서, 상태, 출처와 프레임을 바깥 레코드에서 유지하는 방법을 정한다. 호스트 결과를 소스 ID에 배정하기 전에 명시적 연결을 요구한다.
- [스키마](../../schemas/source-model.v1.schema.json)의 `elementRole` 선택지는 10개, `control.state` 항목은 11개다. 시각 역할과 노출된 의미를 나눈다. 순서가 있는 동작, 탐색, 역할 변경, 콜백 영향과 전후 상태의 보존 방식을 정한다.
- 알 수 없는 입력, 판정된 제외, 맥락 부족, 명명된 값, 미해결 값과 조회 실패의 [변환 사유](../../crates/dui-native-map/src/foundation/reason.rs)를 보존한다. 알려진 속성의 미해결 값과 표현할 수 없는 우선값을 구분한다. [로드맵](roadmap.md)에 따르면 후자는 `unmodeledStyle`에 두지만 현재 스키마에는 `cssProperty`가 필수다. CSS를 꾸며 내거나 원문을 적용하지 않고 네이티브 출처를 담는 방식을 정한다.
- 관측할 수 없는 동작은 미확인, 비교 근거가 없으면 `unverified`다. 렌더러에 개념이 없으면 미지원으로 보고한다. 그릴 수 없는 사례는 이유와 함께 `unrenderable`로 남긴다. 이후 그림이 우연히 같아도 해당 단계와 음성 사례를 보존한다.
