[English](../en/flutter-origin-system.md) | [简体中文](../zh-CN/flutter-origin-system.md) | 한국어

# Flutter 시스템과 엔진에서 오는 값

[분석 결과](flutter-origins.md) · [표 읽기](flutter-origin-fields.md) · [객체 값](flutter-origin-objects.md) · [기하와 배치](flutter-origin-geometry.md) · [시간에 따른 변화](flutter-origin-session.md) · [같은 이름](flutter-origin-spelling.md)

[dui `448fb8562`](https://github.com/de-novo/dui/tree/448fb856256a5aec3d160c156a64726b565a467c) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

이 키 `62`개는 값의 출처, 단위, 읽은 시점을 함께 보존한다. 각 묶음의 첫 선언에 링크를 달았다. 나머지 위치는 [`keys`](../evidence/flutter/3.50.4/origins/keys.tsv) 에서 `fr`로 찾는다. 제안한 비교는 모두 `unverified`다.

[`keys`](../evidence/flutter/3.50.4/origins/keys.tsv) · [`dispatch`](../evidence/flutter/3.50.4/origins/dispatch.tsv) · [`bindings`](../evidence/flutter/3.50.4/origins/bindings.tsv) · [`members`](../evidence/flutter/3.50.4/origins/members.tsv) · [`writes`](../evidence/flutter/3.50.4/origins/writes.tsv) · [`uses`](../evidence/flutter/3.50.4/origins/uses.tsv)

## 화면과 구성

| ID | `fr` | 첫 선언 | 값의 출처와 한계 | 검증 제안 |
| --- | --- | --- | --- | --- |
| `FO01` | `fr0263`, `fr0269–0271`, `fr0395–0398` | [`Display.size`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/window.dart#L31) | `Display.size`는 디스플레이 전체의 물리 픽셀 크기다. 뷰는 일부만 차지할 수 있다. [메트릭 처리부](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/hooks.dart#L223)는 변마다 `viewPadding − viewInsets`와 영 중 큰 값을 여백으로 쓴다. 초기 여백은 영이다. 모서리 반지름은 없을 수 있다. | 뷰와 배율을 고정한다. 하단 `24`에 가림을 `0 → 10 → 32`로 바꾼다. 단위 변환 전 기대값은 `24 → 14 → 0`이다. 반지름 부재와 측정된 영을 구분한다. |
| `FO02` | `fr0303–0309`, `fr0347–0349` | [`PlatformDispatcher.letterSpacingOverride`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1160) | [초기 설정](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1905)은 `light`, `1.0`과 선택적 간격 재정의를 쓴다. 첫 로캘을 택하며 빈 목록이면 `und`다. `SingletonFlutterWindow`는 디스패처에 위임한다. | 첫 두 로캘의 순서를 바꾼다. 밝기와 배율은 따로 바꾼다. 간격 재정의별로 호스트가 허용할 때만 생략, 영, 양수를 기록한다. 같은 갱신 시점에 위임된 값을 대조한다. |
| `FO03` | `fr0353–0372` | [`SystemColorPalette.accentColor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1763) | [밝은 팔레트와 어두운 팔레트](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1743)는 `brightness`를 저장한다. 이 소스의 나머지 팔레트 게터 `19`개는 [예외를 던진다](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L1768). | 접근을 하나씩 분리해 오류를 보존한다. Material [색 구성](flutter-palette.md)으로 플랫폼 값을 채우지 않는다. |

## 디코딩 결과와 그리기

| ID | `fr` | 첫 선언 | 값의 출처와 한계 | 검증 제안 |
| --- | --- | --- | --- | --- |
| `FO04` | `fr0274`, `fr0276–0277` | [`FrameInfo.image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2337) | [프레임](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2325)이 이미지 핸들을 가진다. [비공개 생성자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1975)가 정수 너비와 높이를 받는다. 이 픽셀 수, 기술자의 크기, 논리 출력 크기를 구분한다. | 같은 바이트로 크기 변경 요청 유무를 비교한다. 프레임 번호, 디코딩 크기, 배율, 해제를 기록한다. [`FO60`](flutter-origin-spelling.md)은 독립 대조한다. |
| `FO05` | `fr0338`, `fr0350` | [`Rect.size`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L708) | `Rect.size`는 부호 있는 변의 차를 쓴다. `Size.aspectRatio`는 높이가 영이 아니면 나눈다. 높이가 어느 부호의 영이든 너비가 양수면 `+∞`, 음수면 `−∞`, 나머지는 `0`이다. | 좌우 변을 뒤집는다. 너비 `−2, 0, 2`와 높이 `2, +0.0, −0.0`을 조합한다. 모델 변환 전에 비유한 값을 명시한다. |
| `FO06` | `fr0287–0298` | [`Paint.blendMode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1433) | 새 `Paint`는 `fill`, 불투명 검정, `srcOver`, 안티앨리어싱 켬, 반전 끔, 품질 `none`에 색·이미지 필터 없음이다. 선은 너비 `0`, `butt`, `miter`로 시작한다. [마이터 접근자](flutter-accessors.md)는 인코딩된 차를 읽는다. | 채움과 선을 비교한다. 한도 `4`와 `6`의 예상 읽기는 `0`과 `2`다. [엔진의 덧셈](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting/paint.cc#L180)은 별도로 확인한다. 부동소수점 정밀도와 필터 순서를 보존한다. |
| `FO07` | `fr0299–0300` | [`Paragraph.height`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L3043) | 네이티브 문단은 최대 배치 너비와 높이를 [보고한다](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text/paragraph.cc#L29). 최장 행과 `TextPainter` 내용 너비는 별도 관측값이다. | 같은 글리프를 `160`과 `320`에 배치한다. 글자를 키워 반복한다. 수치 비교 전에 줄바꿈 위치와 폰트 식별자를 남긴다. |
| `FO08` | `fr0302` | [`Path.fillType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2918) | `Path.fillType` 기본값은 `nonZero`다. Dart 인덱스는 [네이티브 경로 상태](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting/path.cc#L39)에서 읽는다. | 방향이 같은 중첩 윤곽 두 개를 고정한다. `evenOdd`로 바꾼다. 중앙의 포함 여부와 픽셀을 따로 비교한다. |

## 자원과 플랫폼 설정 변경

| ID | `fr` | 첫 선언 | 값의 출처와 한계 | 검증 제안 |
| --- | --- | --- | --- | --- |
| `FO09` | `fr2575` | [`ImageCache.maximumSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_cache.dart#L96) | `ImageCache.maximumSize` 기본값은 항목 `1000`개다. 세터는 음수가 아닌지 단언한다. `0`으로 바꾸면 `clear`를 호출하고 그 외 변경은 한도를 확인한다. | 키 두 개를 두고 한도를 `1`, `0` 순서로 낮춘다. 바이트 수, 대기 중인 항목, 살아 있는 핸들을 분리한다. `−1`은 단언 사례로만 둔다. |
| `FO10` | `fr2609` | [`ShaderWarmUp.size`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/shader_warm_up.dart#L61) | `ShaderWarmUp.size`의 기본 구현은 `100 × 100`을 반환한다. 모바일 범위에 선택된 구체 자손이 없다. | 앱 하위 타입이 확인될 때만 상속 크기와 재정의 크기를 기록한다. 이 표면은 화면 경계에서 제외한다. |
| `FO11` | `fr3651` | [`SystemTextScaler.textScaleFactor`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2541) | [생성 시](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L2522) 디스패처 배율을 저장한다. `scale`은 주어진 글자 크기의 변환을 디스패처에 요청한다. 저장된 배율 하나로 모든 비선형 결과를 설명할 수 없다. | 접근성 설정을 바꾸기 전후로 글자 크기 `12, 16, 32`를 쓴다. 기존 객체, 새 객체와 실제 배치를 비교한다. 플랫폼 호출 불가도 기록한다. |
| `FO12` | `fr3000` | [`SystemContextMenuController.isVisible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2923) | 마지막으로 표시한 컨트롤러가 자신이며 시스템이 메뉴를 숨기지 않았을 때 표시 상태다. [반복 요청](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L3052)은 대상과 항목을 확인한다. | 지원 호스트에서 열기, 반복, 시스템 숨김, 다시 열기를 추적한다. 컨트롤러 플래그와 네이티브 표면의 확인 근거를 분리한다. |
