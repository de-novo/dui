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

## 우선 조사할 항목

미지원 예시가 있는 속성 43개에서 [등록 규칙이 기록할 수 있는 값 형태](flutter-paint-values.md)를 대조했다. 미지원 예시 164개 중 31개가 속성 15개의 직접 기록 형태와 일치한다. 지원된 구체 예시가 전혀 없는 속성 5개의 형태 7개를 우선 본다. 대상 화면에서 해당 값에 도달할 수 있는지 먼저 확인한다. 나머지 133개는 간접 경로, 상속, 토큰, 단위 또는 다른 출처 점검에 남긴다.

[원본 측정과 판정 규칙](flutter-paint-fields.md)의 판본은 따로 구분한다. 기존 파일을 정적으로 재점검했다. 앱과 렌더러를 실행하지 않았다. 다음 버전, 두 뷰어, 기기 입력과 실제 앱 흐름은 `unverified`다. 향후 시연은 이 검증을 대신할 수 없다.
