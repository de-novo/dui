[English](../en/flutter-host-evidence.md) | [简体中文](../zh-CN/flutter-host-evidence.md) | 한국어

# Flutter 참조 호스트와 보존된 비교 자료

[dui 0fe27945f](https://github.com/de-novo/dui/tree/0fe27945f940c353290b38ff82fcdfd32a3bd306)에는 [호스트 패키지](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/pubspec.yaml)의 테스트 파일 17개와 Flutter 근거 디렉터리 9개가 있다. 선택된 테스트 장면은 [#2038](https://github.com/de-novo/dui/issues/2038)의 대조군으로 쓸 수 있다. 임의 앱의 CLI 실행이나 다시 불러오기를 입증하지는 않는다. 이번 독립 파일 검토에서는 Flutter 테스트, 렌더러, 앱 실행과 빌드를 수행하지 않았다.

## 주요 측정 도구가 기록하는 것

- [러너](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-controls.mjs#L34)는 `SFNS.ttf`가 없을 때 일반 컨트롤 실행을 `material3`로 제한한다. 스타일 실행은 분기가 다르다. 필터와 실제 선택한 패키지를 기록한다. [호스트](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L100)는 글꼴을 명시적으로 로드하며 Cupertino 계열은 조건부로 로드한다. 글꼴 부족으로 빠진 픽스처는 근거가 없는 상태다.
- [설정](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L113)은 뷰 배율을 1로 고정하고 전통적 포커스 표시와 실제 그림자를 사용하며 스타일 사례에서는 커서를 고정한다. 1×와 2× [부분 그림](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L85)은 출력 표본 배율을 바꾼다. 기기 픽셀 비율 변경을 대신할 수 없다. 자르는 경계, 부분, 여백과 변환을 남긴다.
- [상태 집합](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L126)이 장면 빌더에 들어간다. 사례에 따라 동작을 실행하거나 누르고 있을 수 있다. 사건별로 확인한다. [테마 반복](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L133)은 새 키를 사용해 밝은 테마에서 어두운 테마 순서로 진행한다. 매회 [프레임과 라벨](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L152)을 할당하고 반복 후 [기하와 부분 기록 하나](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart#L187)를 저장한다. 마지막 값은 어두운 테마에서 온다. 테마별 측정값과 그림은 남지만 두 기하가 같다고 추론할 수 없다. 양쪽을 독립적으로 기록한 다음 같은 하위 트리를 유지하며 밝기를 바꾼다.

## 테스트 파일과 범위

| 파일 | 측정 대상 | 파일 내 `DUI_` 뒤 이름 |
| --- | --- | --- |
| [caret_controls_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/caret_controls_test.dart) | 포커스된 삽입 사각형과 작성한 설정 | `CARET_OUT`, `DRAW_FONTS` |
| [caret_layers_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/caret_layers_test.dart) | 뷰 배율별 편집 레이어 | `CARET_LAYERS_OUT`, `DRAW_FONTS` |
| [drawing_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/drawing_test.dart) | 둥근 초타원 경로 표본 | `FLUTTER_OUT` |
| [focus_controls_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/focus_controls_test.dart) | 돋보기 오프셋, 커서 모서리와 대조군 | `DRAW_FONTS`, `FOCUS_OUT` |
| [host_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/host_test.dart) | 컨트롤과 스타일 사실, 그림과 상태 | `CUPERTINO_ICONS`, `FLUTTER_FONTS`, `FLUTTER_KINDS`, `FLUTTER_LOOKS`, `FLUTTER_OUT`, `FLUTTER_STYLES` |
| [layer_blend_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/layer_blend_test.dart) | 잘린 저장 레이어, 혼합과 입력 페인트 | `FLUTTER_BLEND_OUT` |
| [line_metrics_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/line_metrics_test.dart) | 문단 줄 높이와 행간 | `FLUTTER_FONTS` |
| [material_caret_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/material_caret_test.dart) | Material 필드 커서 너비와 비활성 대조군 | `CARET_METRICS_OUT`, `DRAW_FONTS`, `FLUTTER_FONTS`, `MATERIAL_CARET_OUT` |
| [metric_controls_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/metric_controls_test.dart) | 지정 글꼴의 스크롤바, 돋보기와 커서 | `DRAW_FONTS`, `METRIC_OUT` |
| [metric_lengths_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/metric_lengths_test.dart) | 글꼴 문맥별 너비와 높이 단위 단계 | `DRAW_FONTS`, `METRIC_OUT` |
| [motion_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/motion_test.dart) | 호, 시뮬레이션과 위젯 전환 표본 | `MOTION_OUT` |
| [physics_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/physics_test.dart) | 놓은 뒤 스크롤 물리 | `PHYSICS_OUT` |
| [routes_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/routes_test.dart) | Android Material 경로 진입과 복귀 표본 | `ROUTES_OUT` |
| [sparkle_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/sparkle_test.dart) | 잉크 반짝임 픽셀 표본 | `SPARKLE_OUT` |
| [stretch_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/stretch_test.dart) | Impeller 늘이기 셰이더 표본 | — |
| [strut_resets_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/strut_resets_test.dart) | 문단 갱신, 복원과 새 대조군 | `DRAW_FONTS`, `RESET_FIRST`, `STRUT_RESETS` |
| [theme_test.dart](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/scripts/platforms/flutter-host/test/theme_test.dart) | 상위 테마 역할과 칩 라벨 측정값 | `FLUTTER_FONTS`, `FLUTTER_SEED`, `FLUTTER_THEME` |

## 보존된 자료 독립 확인

파일 1,267개에는 PNG 770개, JSON 451개, JSONL 2개와 MP4 10개가 포함된다. JSON과 빈 줄을 제외한 JSONL 레코드를 읽고 PNG 청크와 압축 해제를 검사했다. libpng 1.6.59로 그림을 디코딩하고 영상 스트림 메타데이터를 읽었다. 영상 내용은 재생하지 않았다. 표의 링크에서 디렉터리별 원래 방법과 판본을 확인한다. 해시는 상대 경로를 경로 구성 요소 순으로 정렬한 뒤 POSIX 경로, 탭, 파일의 소문자 SHA-256과 줄바꿈을 UTF-8로 이어 붙여 전체 SHA-256의 앞 16자리를 취한다.

각 쌍은 보존된 참조와 크기가 같은 후보를 원래 좌표에서 비교한다. **완전 일치**는 디코딩한 모든 RGBA8 값이 같아야 한다. **RGB ≤ 2**는 완전 일치를 포함해 모든 RGB 채널 절대 차이가 2 이하여야 한다. 알파는 따로 확인한다. 배율 조정, 정렬 탐색, 자르기 조정, 이웃 허용 오차는 없다. 이 기준을 제품 합격선으로 간주하지 않는다.

| 자료 | 파일 | PNG | 쌍 | 완전 일치 | RGB ≤ 2 | 최대 RGB 차이 | 알파 차이 쌍 | SHA-256 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [flutter-caret](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-caret/README.md) | 21 | 12 | 4 | 4 | 4 | 0 | 0 | `2eede678fdde9e7b` |
| [flutter-caret-proof](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-caret-proof/README.md) | 56 | 24 | 12 | 12 | 12 | 0 | 0 | `ebcf70fb677767b0` |
| [flutter-chip-avatar](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-chip-avatar/README.md) | 38 | 30 | 10 | 0 | 0 | 116 | 6 | `9e772e67f3a43367` |
| [flutter-focus-controls](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-focus-controls/README.md) | 231 | 160 | 92 | 60 | 60 | 176 | 0 | `52e84e7c69ed42a7` |
| [flutter-layer-blend](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-layer-blend/README.md) | 63 | 44 | 20 | 0 | 20 | 2 | 0 | `74dae746bec3d244` |
| [flutter-metric-lengths](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-metric-lengths/README.md) | 283 | 164 | 48 | 40 | 40 | 176 | 0 | `3a8859016365f83a` |
| [flutter-strut](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-strut/README.md) | 69 | 48 | 16 | 0 | 0 | 210 | 0 | `b7c5409adc23888e` |
| [flutter-strut-resets](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-strut-resets/README.md) | 496 | 280 | 112 | 0 | 0 | 210 | 0 | `2fe13028f7a657dc` |
| [flutter-theme](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-theme/README.md) | 10 | 8 | 2 | 0 | 0 | 176 | 0 | `fb9b08d17390abb9` |
| 합계 | 1267 | 770 | 316 | 116 | 136 | 210 | 6 | — |

비교에 사용한 PNG 경로는 580개다. 나머지 190개에는 이전 후보, 짝이 없는 입력, 순서 대조군과 합성 예시가 있다. 경로 기준 316쌍을 그림 크기와 디코딩한 픽셀 기준으로 묶으면 순서를 구분한 서로 다른 202쌍이 남고, 그중 86쌍은 양쪽이 같다. 판본별 관측이 서로 연관되며 글꼴, 뷰, 판정 기준도 다르다. 완전 일치 건수를 전체 쌍으로 나누면 지원 범위를 잘못 나타낸다.

## 쌍 선정과 진단

| 폴더 접미사 | 참조와 후보 | 남겨야 할 점 |
| --- | --- | --- |
| `caret`, `caret-proof` | `sdk` → `after`, `row-sdk` → `row-after`. 증명 자료는 `sdk`와 `dui` 아래 같은 경로로 대응한다. | 빈 필드는 같을 수 있다. [문자열 사례](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-caret/README.md)는 글리프가 있을 때 차이가 남았다고 기록한다. |
| `chip-avatar`, `theme` | 같은 이름의 `-flutter` 또는 `-official` → `-gpui`. | 칩 표본 6개의 알파도 다르다. 아이콘 슬롯, 글리프와 합성을 구분한다. 여기서는 테마 2쌍만 비교했다. 원래 134장 보고서는 범위가 더 넓다. |
| `focus-controls` | [사례명](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/adapters/render-gpui/scripts/flutter-focus/controls.mts#L12)과 [대응 규칙](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/adapters/render-gpui/scripts/flutter-focus/measure.mts#L49)으로 지정, 변경, 미지정을 직접값, 변경값, 제거에 대응한다. 두께를 제외하고 미지정과 대조군도 비교한다. | RGB 차이 픽셀 수, 2 초과 수와 최댓값이 92건 모두 [저장값](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-focus-controls/direct.json)과 같다. 돋보기 X와 커서 높이는 전부 같다. 커서 너비와 스크롤바 두께는 제거 후 달라진다. 둥근 커서 변형에도 차이가 남는다. |
| `layer-blend`, `strut` | `native`와 `dui` 아래 같은 이름. | `history.tsv`와 `windows.tsv`에서 레이어 20쌍과 스트럿 16쌍의 양쪽 파일 해시와 화면 RGB 차이 수가 재현됐다. 레이어 전부에 작지만 0이 아닌 오차가 있다. 문단 줄 측정값과 글리프 픽셀은 분리한다. |
| `metric-lengths` | `native` 또는 `controls`와 `dui`의 같은 이름에 크기와 배율별 [삭제 대조군 셋](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/adapters/render-gpui/scripts/flutter-focus.test.mts#L44)을 추가한다. | 차이 8건은 `caretNoWidth`와 `leftNoWidth`다. 명시적 설정에서 삭제 동작을 추론하지 않는다. |
| `strut-resets` | [비교](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/adapters/render-gpui/scripts/strut-resets/measure.mts#L138)는 `before`와 `given`을 같은 이름끼리, `cold` → `given`, `absent` → `omitted`로 대응한다. | [파일 해시](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/.github/pr-evidence/flutter-strut-resets/results.json) 490개가 모두 맞는다. 파일 식별이 안정적이면 배치나 그리기가 달라도 대조할 수 있다. 새 실행과 갱신 실행을 분리한다. |

각 판본에 맞는 회귀 예시로 쓴다. [새 호스트 비교](flutter-host-scenarios.md)는 입력을 새로 고정해야 한다. 참조 기하, 그림과 점수는 변환과 배치 입력에서 제외한다.
