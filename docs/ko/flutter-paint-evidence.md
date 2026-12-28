[English](../en/flutter-paint-evidence.md) | [简体中文](../zh-CN/flutter-paint-evidence.md) | 한국어

# Flutter 화면 재현 근거

[값별 점검](flutter-paint-values.md) · [줄과 기준선](flutter-paint-text.md) · [편집과 선택](flutter-paint-controls.md) · [화면 사례](flutter-paint-cases.md) · [표 읽기](flutter-paint-fields.md)

[dui `cb5e0551d`](https://github.com/de-novo/dui/tree/cb5e0551d69efbdcc4a504c33c34d3bfa8b90f34) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

**포커스가 있는 입력란, 삽입 위치, 다음 줄의 위치부터 확인한다.** 빈 입력란이 일치해도 단어 중간에 커서를 놓으면 차이가 생길 수 있다. 같은 입력의 문단도 처음 표시할 때와 갱신할 때 결과가 달라질 수 있다. 기존 비교 자료에서 둘 다 확인했다.

| 화면 증상 | 근거가 보여 주는 것 | 다음 점검 |
| --- | --- | --- |
| 캐럿이 처음에 남음 | 삽입 위치가 처음이 아닌 80건 모두 차이가 있다. 이 경로는 SDK 위치를 측정용으로만 기록한다. 글리프 차이도 가능하다. | [`FP01–05`](flutter-paint-cases.md) · [`caret`](../evidence/flutter/3.50.4/paint/caret.tsv) |
| 선택 범위·핸들 오류 | 모델이 강조와 핸들 스타일을 표현해도 실제 표시에는 선택 영역, 원인, 컨트롤 종류, 끝점 좌표가 필요하다. | [`FP06–09`](flutter-paint-cases.md) · [`selectionHandles`](flutter-paint-controls.md) |
| 변경 후 글자 이동 | 새로 시작하면 줄 기준선 84개가 일치한다. 갱신하면 72개만 일치한다. 두 상태와 원래 값으로 복원한 상태를 보존한다. | [`FP10–12`](flutter-paint-cases.md) · [`strut`](../evidence/flutter/3.50.4/paint/strut.tsv) |
| 팝업·스크롤 막대·그림자·레이어 차이 | 가용 공간, 스크롤 축, 양수 높이, 합성 문맥을 먼저 확인한다. 앞선 비교가 실패하면 Flutter 근거가 있어도 미지원 상태가 유지될 수 있다. | [`FP13–17`](flutter-paint-cases.md) · [`pv2589–2601`](flutter-paint-values.md) |

## 어떤 비교가 채택됐는가

[모델](flutter-model.md)은 Flutter 입력을 속성 200개에 연결한다. [`properties`](../evidence/flutter/3.50.4/paint/properties.tsv)는 GPUI가 채택한 근거별로 구체적인 예시를 집계한다. [`cells`](../evidence/flutter/3.50.4/paint/cells.tsv)에는 속성과 값을 합친 전체 키가 있다. 구체적인 예시 3,435개 중 3,271개가 지원이고 164개는 그 외 결과다. 별도 `unresolved` 200개는 값이 없을 때의 대체 표시다. 이는 공통 렌더러의 예시 수다. Flutter 화면의 재현율은 알 수 없다.

| 채택 출처 | 예시 | 한계 |
| --- | --- | --- |
| `browser` | 2,702 | 공통 값의 기존 비교다. 이 키와 정확히 일치하는 Flutter 기록은 없다. |
| `flutter · direct` | 28 | 기록된 조건에서 화면이 일치하고 값 제거 시 변화가 있었다는 판정이다. |
| `flutter · equivalent` | 402 | 검증한 이미지를 재사용한다. 원래 비교 대상, 결정된 값, 제거 대조군을 함께 본다. |
| `otherHost` | 139 | 106개는 Flutter 기록이 없다. 나머지 33개에는 직접 비교 3개, 재사용 29개, 가시적 변화 없음 1개가 있다. |
| `unproved` | 154 | 앞 단계 판정 실패 47개, 호스트 기록 없음 96개, 채택 가능한 결과 없음 9개, 이미지 비교 미통과 2개다. |
| `placeholder` | 10 | 배경 흐림, 그림자 이동·흐림·확장, 테두리 너비의 백분율 길이다. |

Flutter가 채택된 430개는 속성 24개에 걸쳐 있다. `caretColor=color`, `caretWidth=length:dp`, `scrollbarPlacement=left`는 Flutter 직접 근거가 있어도 먼저 조건을 만족한 다른 호스트가 채택됐다. `blendMode=plus`는 직접 비교(`ph001`)와 앞 단계 판정 실패(`pv2589`)가 공존해 종합 상태가 미지원이다. [`host`](../evidence/flutter/3.50.4/paint/host.tsv)에는 키 509개의 기록 520개를 모두 남겼다. 483개 키는 속성 200개에 속한다. 나머지 26개는 `pixelSnapping`과 `scrollbarThickness`다. 출처 경로가 확인될 때까지 Flutter 스타일 입력 집계에서 분리한다.

<a id="other-starts"></a>

## 어떤 입력이 이 속성으로 이어지는가

[dui `5c0f16d45`](https://github.com/de-novo/dui/tree/5c0f16d450b5668a46a3187ec2321cdb0edb21a3) 기준으로 [`properties`](../evidence/flutter/3.50.4/ui/properties.tsv)와 [`receivers`](../evidence/flutter/3.50.4/ui/receivers.tsv) 또는 [생성자 조회](flutter-widget-roles.md#lookup)에서 시작한다. 7,526곳 중 필드나 게터 경유 속성 후보가 있는 곳은 2,405곳, 중첩 멤버 경유는 327곳이다. 129곳이 겹쳐 합집합은 2,603곳이다. 나머지 4,923곳은 키, 이벤트, 콘텐츠, 접근성과 다른 의존성을 포함한다. 먼저 [화면 영향](flutter-screen-effects.md)을 확인한다.

| `link` | 속성 | `positive` | `mixed` | `onlyNeg` |
| --- | --- | --- | --- | --- |
| receiver | 73 | 53 | 16 | 4 |
| member | 8 | 3 | 4 | 1 |
| both | 110 | 94 | 16 | 0 |
| separate | 9 | 7 | 2 | 0 |
| Σ | 200 | 157 | 38 | 5 |

등록 키별 `joins`는 필드와 게터 일치 쌍이다. `plain`은 `storage`의 일부다. `ignored`의 이름 쌍은 제외한다. 묶음은 `expanded`로 경로 수를 찾고 [각 멤버를 확인](flutter-bundle-fields.md)한다. `leaves`는 들어오는 경로 수, `parents`는 그 루트 목록이다. 첫 연결의 수신 키는 2,034개다. 묶음 루트 120개에서 후보 경로 8,712개가 멤버 키 703개로 이어진다. 두 집합은 키 22개를 공유한다. 전체 키 3,740개 중 1,025개는 두 검색 밖에 있다. 다른 출처를 찾도록 남긴다.

속성별 `inputs`와 `viaMember`는 경로마다 고유 위치를 센다. `overlap`을 빼면 `either`다. `missing`은 그 합집합에서 직접 인수 공급이 없는 수다. [그리기 열](flutter-paint-fields.md)은 독립된 보관 사례다. 다른 생산자의 성공 사례도 있다. 개별 값을 확인하려면 실제 상태, 단위, 층, 기록 주체, 보이는 결과를 요구한다.

| 별도 출발점 | 속성 | 개별 대조 |
| --- | --- | --- |
| [`fr2595`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_painter.dart#L106) · [`fr2598`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/placeholder_span.dart#L45) | `verticalAlign` | 기준선과 높이를 아는 인라인 자식을 넣는다. 기본 하단, 가운데, 텍스트 기준선을 제공한 기준선 정렬을 비교한다. [필요한 기준선](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/widget_span.dart#L82)을 생략해 디버그 조건도 본다. 줄과 자식 원점을 확인한다. |
| [`fr0295`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1505) · [`fr0296`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1545) | `strokeLineJoin` · `strokeMiterlimit` | 0이 아닌 고정 선 폭으로 예각 하나를 그린다. 각진 이음, 모따기, 둥근 이음을 비교한다. 각진 이음의 기본 제한 4를 0으로 바꿔 끝을 본다. 선 영역을 먼저 확인한다. |
| [`fr0302`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2920) | `fillRule` | 같은 방향의 중첩 윤곽 두 개를 쓴다. 기본 비영 감기와 홀짝 채움의 중앙 픽셀을 보고 안쪽 방향을 뒤집는다. 잘림은 따로 확인한다. |
| [`fr2666`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L710) | `textFillColor` · `textStrokeColor` · `textStrokeWidth` | 같은 글리프의 전경을 채움과 선으로 바꾼다. 폭 1과 3을 쓴다. 내부, 가장자리와 기준선을 기록한다. [색 충돌](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L511)은 별도로 본다. 이 수신자는 다른 형식으로 `color`에도 연결된다. |
| [`fr3537`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L75) · [`fr3695`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L419) | `initialScrollOffsetX` · `initialScrollOffsetY` | 축마다 범위 안에서 기본 0, 초기 40, 이전 저장 80을 비교한다. [위치 유지](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L100)를 바꾸고 컨트롤러를 교체한다. 추적형은 실제 마지막으로 갱신한 연결 위치를 본다. 축마다 보이는 항목과 첫 적중을 남긴다. |

## 우선 조사할 항목

미지원 예시가 있는 속성 43개에서 [등록 규칙이 기록할 수 있는 값 형태](flutter-paint-values.md)를 대조했다. 미지원 예시 164개 중 31개가 속성 15개의 직접 기록 형태와 일치한다. 지원된 구체 예시가 전혀 없는 속성 5개의 형태 7개를 우선 본다. 대상 화면에서 해당 값에 도달할 수 있는지 먼저 확인한다. 나머지 133개는 간접 경로, 상속, 토큰, 단위 또는 다른 출처 점검에 남긴다.

[원본 측정과 판정 규칙](flutter-paint-fields.md)의 판본은 따로 구분한다. 기존 파일을 정적으로 재점검했다. 앱과 렌더러를 실행하지 않았다. 다음 버전, 두 뷰어, 기기 입력과 실제 앱 흐름은 `unverified`다. 향후 시연은 이 검증을 대신할 수 없다.
