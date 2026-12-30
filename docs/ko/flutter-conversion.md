[English](../en/flutter-conversion.md) | [简体中文](../zh-CN/flutter-conversion.md) | 한국어

# Flutter 값 변환과 Rust 판단 기준

[수신자, 규칙, 분기, 속성별 조회](flutter-registry.md) · [대조 사례](flutter-registry-cases.md)

[같은 판본](flutter-model.md)과 [SDK 기준](flutter-audit.md)을 쓴다. [#2033](https://github.com/de-novo/dui/issues/2033)의 검토 단위는 질문마다 다르다. 공용 리더는 한 번, 규칙 적용은 각 정의 지점에서 한 번, 별칭 조건은 개별로 센다. [SDK 값 영역](flutter-values.md), 규칙 수용, 버전 모델, 기하, 그리기와 원본 근거는 별개다.


## 식별자와 분모

| 판단 | 판본 안의 키 | 수 | 한계 |
| --- | --- | --- | --- |
| Rust 분기 | [영역](../../crates/dui-native-map/src/areas.rs), 값 또는 그룹, `kind` | 57 | 값 48개와 그룹 9개 등록이다. 다른 플랫폼의 네이티브 정의에도 있는 이름은 30개, 여기서 Flutter에만 있는 이름은 27개다. |
| 입력 정의 | [등록부](../../rules/input/native.v1.json)의 `input` | 366 | 쓰기가 없는 6개도 포함한다. |
| 쓰기 지점 | 정의와 `single`, `writes`의 0부터 시작하는 인덱스 또는 `list` | 612 | 단일 188개, 인덱스 423개와 목록 1개다. |
| 활성 쓰기 대안 | 지점, `by`의 경우 또는 `-`, 유효 `kind` | 634 | 19개 지점에 경우 47개가 있다. 6개는 명시적으로 건너뛰고 41개는 선택한다. 건너뛰는 경우도 음성 검사로 남긴다. |
| 값 조회 | 대안과 `values` 키 | 485 | 207개 대안에 조회 표가 있다. 다른 62개는 `constant`를 쓴다. 둘 다 SDK 값 가짓수를 뜻하지 않는다. |
| 별칭 연결 | [경로](../../rules/input/native-inputs/flutter.v1.json), 정의, `on`, `state` | 2,251 | 리더를 공유하고 노출 경로는 각각 유지한다. |

집합은 서로 겹치므로 합산하지 않는다. 대안 634개는 `Flutter/`를 뺀 표기, 지점, 경우와 종류로 행을 만든다. 문자열 네 개를 코드 포인트 사전순으로 정렬한다. 탭으로 구분하고 줄마다 LF를 붙이며 헤더는 없다. UTF-8 SHA-256은 `fdfa92573649e7d1c709f9d7b62a7841c38bc3d84f5adebee8c73aa7770cb6ff`이다. 판본을 비교하기 전에 상속된 설정, 건너뜀, 기본값, 누락, 해제, 값, 상수, 우선순위와 의존성을 속성으로 보존한다.


## 단일 값과 그룹 리더


연결한 등록 지점을 따른다. `V`는 값과 규칙 맥락을 받고 `G`는 여러 사실을 합친다. 등록부 안에서 `S`는 여러 툴킷이 쓰고 `F`는 Flutter만 쓴다. 수는 종류별 대안과 고유 도달 가능 속성이다. 예시는 입력 정의이고 마지막 열은 조건 또는 검사다. 값 리더 전에 [상수 조회](../../crates/dui-native-map/src/foundation/convert.rs)를 확인하고, 지원으로 보기 전에 [요소별 필요 조건](../../crates/dui-native-map/src/inputs/register.rs)을 확인한다.

| `kind` | 범위 | 대안 | 속성 | 예시 | 경계 또는 검사 |
| --- | --- | --- | --- | --- | --- |
| [`givenOutline`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/drawing/mod.rs#L58) | `VF` | 2 | 2 | `widgets.ClipPath.clipper` | null은 `none`이다. 해석된 윤곽 종류 하나를 요구하고 잘림과 경로 좌표를 본다. |
| [`unitRect`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/drawing/mod.rs#L82) | `VS` | 1 | 1 | `widgets.Image.centerSlice` | 이미지 변과 원점을 정규화한다. 단위 사각형, 빈 영역과 바깥을 허용 오차 `1e-9`로 본다. |
| [`alignmentPercent`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L274) | `VF` | 2 | 2 | `widgets.Transform.alignment` | 해석된 축마다 `(n + 1) × 50` 퍼센트다. |
| [`constant`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L264) | `VS` | 62 | 41 | `cupertino.CupertinoButton.focusColor` | 동반 쓰기도 지정된 상수를 읽는다. 적용 조건을 본다. |
| [`degrees`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L276) | `VS` | 1 | 1 | `widgets.AnimatedRotation.turns` | `turns × 360`을 소수 6자리로 반올림한다. 애니메이션 시간은 따로 둔다. |
| [`dp`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L283) | `VS` | 159 | 43 | `cupertino.CupertinoButton.minSize` | 배율과 보정 전 유한 `dp` ≥ 0. |
| [`family`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L279) | `VS` | 3 | 1 | `painting.TextStyle.fontFamily` | 빈 값 제외, UTF-16 단위 256개 이하, 앞 공백과 따옴표 확인. |
| [`fontWeight`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L311) | `VS` | 4 | 2 | `painting.TextStyle.fontWeight` | 단위 없는 정수 [1,1000]. 가변 축은 분리한다. |
| [`fraction`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L273) | `VS` | 6 | 4 | `cupertino.CupertinoSheetTransition.topGap` | 단위 없는 `n` → `100n` 퍼센트. 음수와 > 1을 따로 확인한다. |
| [`keyword`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L269) | `VS` | 184 | 84 | `cupertino.CupertinoDialogAction.isDefaultAction` | 등록 키, 생략과 미등록을 시험한다. 정확한 표기와 단위를 유지한다. |
| [`keywordSet`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L272) | `VS` | 3 | 1 | `painting.TextStyle.decoration` | 복수 값, 중복과 표 밖 값을 검사한다. |
| [`nonnegative`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L297) | `VS` | 4 | 4 | `dart:ui.Paint.strokeMiterLimit` | 단위 없이 ≥ 0. 영과 음수를 본다. |
| [`nonnegativeInteger`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L305) | `VS` | 1 | 1 | `material.TextField.minLines` | 단위 없는 정수 ≥ 0. 더 엄격한 위젯 제약도 확인한다. |
| [`number`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L293) | `VS` | 4 | 1 | `cupertino.CupertinoPicker.offAxisFraction` | 단위 없는 유한값에 배율, 덧셈과 범위를 순서대로 적용한다. |
| [`opacity`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L294) | `VS` | 3 | 1 | `rendering.OpacityLayer.alpha` | 배율 적용값 [0,1]. 레이어 알파를 255로 나눠 확인한다. |
| [`positive`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L296) | `VS` | 30 | 9 | `cupertino.CupertinoMagnifier.magnificationScale` | 단위 없이 > 0, 영을 거부한다. |
| [`positiveDp`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L285) | `VS` | 7 | 7 | `dart:ui.Paint.strokeWidth` | 유한 `dp` > 0. 0인 가는 선은 별도 확인한다. |
| [`positiveInteger`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L299) | `VS` | 3 | 2 | `material.RangeSlider.divisions` | 덧셈과 범위 검사 전 단위 없는 정수 ≥ 1. |
| [`quotedFamily`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L280) | `VF` | 1 | 1 | `widgets.Text.strutStyle` | 254바이트 경계, 뒤 공백, 쉼표와 역슬래시를 본다. |
| [`quotedText`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L281) | `VS` | 4 | 1 | `painting.TextStyle.locale` | ASCII 문자·숫자·하이픈 1–64개다. 로캘 구분자를 비교한다. |
| [`rgba`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L278) | `VS` | 38 | 22 | `cupertino.CupertinoButton.focusColor` | 단위 없는 `currentcolor` 또는 RGBA 순서의 정수 바이트 4개 [0,255]. |
| [`signedDp`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L284) | `VS` | 21 | 14 | `cupertino.CupertinoListSection.topMargin` | `dp`와 같고 음수도 허용한다. |
| [`signedInteger`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L298) | `VS` | 4 | 1 | `rendering.RenderViewportBase.paintOrder` | 단위 없는 정수다. 음수 순서와 소수 거부를 본다. |
| [`uniformScale`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/foundation/kinds.rs#L277) | `VS` | 1 | 1 | `widgets.AnimatedScale.scale` | 두 축에 같은 단위 없는 유한 배율이다. 반사와 특이 변환을 확인한다. |
| [`alignmentPosition`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/declarations/typed.rs#L91) | `VF` | 1 | 1 | `widgets.Image.alignment` | 단위 없는 두 축을 받아 각각 `(n + 1) / 2`로 바꾼다. |
| [`cornerClip`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/declarations/typed.rs#L93) | `VF` | 1 | 1 | `widgets.ClipRRect.borderRadius` | 모서리마다 가로와 세로 반경, 음수가 아닌 `dp` 8개다. |
| [`flutterBlurRadius`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/declarations/typed.rs#L95) | `VF` | 1 | 1 | `painting.BoxDecoration.boxShadow` | 음수가 아닌 `dp` 반경 `r`이다. 영은 영, 양수는 `2 × (0.57735r + 0.5)`다. |
| [`flutterShadows`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/declarations/typed.rs#L96) | `VF` | 3 | 1 | `painting.TextStyle.shadows` | 순서가 있는 레이어 최대 32개, `dp` 이동, 흐림 시그마의 두 배다. 빈 목록과 색 누락을 본다. |
| [`boxShadows`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L193) | `VS` | 2 | 1 | `painting.BoxDecoration.boxShadow` | 제한된 레이어 목록에서 칠 순서를 유지한다. 퍼짐, 흐림 스타일과 여러 색을 본다. |
| [`circle`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L215) | `VF` | 4 | 4 | `painting.BoxDecoration.shape` | 너비와 높이가 필요하다. 같은 치수와 단위, 직사각형을 본다. |
| [`combination`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L218) | `VS` | 1 | 1 | `widgets.Text.textHeightBehavior` | 줄 높이 플래그 둘을 함께 조회한다. 네 조합과 생략을 별도 시험한다. |
| [`edgeLine`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L214) | `VF` | 2 | 1 | `material.InputDecoration.border` | 음수 아닌 폭, 해석된 색과 지정한 변이다. 영 폭과 안쪽 그림자를 본다. |
| [`equalTracks`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L202) | `VS` | 2 | 2 | `rendering.SliverGridDelegateWithFixedCrossAxisCount.crossAxisCount` | 정수 트랙 수 [1,1000]. 간격과 가용 공간의 영향을 비교한다. |
| [`families`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L201) | `VS` | 3 | 1 | `painting.TextStyle.fontFamilyFallback` | 요구한 첫 글꼴까지 총 1–64개 이름이다. 인용과 대체 순서를 본다. |
| [`flutterFilter`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L196) | `VF` | 1 | 1 | `widgets.ImageFiltered.imageFilter` | 행렬 분기 또는 같은 비음수 시그마와 생략·`decal` 타일 모드를 본다. |
| [`fontAxes`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L198) | `VS` | 2 | 1 | `widgets.DefaultTextStyle.style` | 태그당 출력 가능한 ASCII 바이트 4개와 수치 축 값이다. 빈 설정을 본다. |
| [`fontFeatures`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L197) | `VS` | 3 | 1 | `painting.TextStyle.fontFeatures` | 태그당 출력 가능한 ASCII 바이트 4개와 논리값 또는 음수가 아닌 정수다. |
| [`maskGlyph`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L219) | `VS` | 1 | 1 | `material.TextField.obscuringCharacter` | 제어 문자, 큰따옴표와 역슬래시를 뺀 스칼라 하나다. Dart 문자열 길이와 비교한다. |
| [`matrix`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L216) | `VF` | 1 | 1 | `widgets.Transform.transform` | 아핀 6개와 공간 16개 성분, 순서, 이동 단위와 특이성을 본다. |
| [`offsetPart`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L190) | `VF` | 10 | 4 | `cupertino.CupertinoMagnifier.additionalFocalPointOffset` | 해석된 이동에서 요청한 좌표와 단위를 선택한다. |
| [`quarterTurns`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L189) | `VF` | 2 | 1 | `rendering.RenderRotatedBox.quarterTurns` | 정수를 4로 나눈 나머지로 −1은 3이 된다. 바뀐 배치 축을 본다. |
| [`reservedMargin`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L187) | `VF` | 2 | 2 | `material.MenuAnchor.reservedPadding` | 100퍼센트에서 해석된 비음수 양쪽 길이를 뺀다. |
| [`strokeAlign`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L191) | `VF` | 2 | 1 | `material.CircularProgressIndicator.strokeAlign` | [−1,1]을 받는다. 안, 중앙과 바깥 선 배치를 본다. |
| [`strokeOffset`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L213) | `VF` | 4 | 1 | `material.InputDecoration.border` | 폭 단위로 `width × (align − 1) / 2`를 쓴다. |
| [`surfaceTint`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L220) | `VF` | 1 | 1 | `material.Material.surfaceTintColor` | 표면색과 높이가 필요하다. 투명 색조와 인접 높이 단계를 본다. |
| [`track`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L204) | `VF` | 1 | 1 | `widgets.Table.defaultColumnWidth` | 해석된 기본 트랙 하나다. 고정, 비율과 내재 크기 키워드를 비교한다. |
| [`tracks`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L203) | `VF` | 1 | 1 | `widgets.Table.columnWidths` | 트랙 1–1,000개다. 잘못된 항목, 명시적 비율과 최솟값을 본다. |
| [`translateFraction`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L217) | `VF` | 1 | 1 | `widgets.AnimatedSlide.offset` | 올바른 상자를 기준으로 두 성분을 계산한다. 비율을 유지하고 크기를 바꾼다. |
| [`decorationFill`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/drawing/groups.rs#L18) | `GF` | 9 | 1 | `painting.BoxDecoration.gradient` | 방향에 맞게 그라데이션, 색상과 이미지 순서를 조립한다. 한 번에 한 층씩 뺀다. |
| [`flutterForeground`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/drawing/groups.rs#L28) | `GF` | 1 | 1 | `widgets.Container.foregroundDecoration` | 투명도와 잘림을 유지해 같은 장식이 내용 앞과 뒤에 있을 때를 비교한다. |
| [`fontAxisSet`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/declarations/typed.rs#L101) | `GS` | 5 | 1 | `painting.TextStyle.fontVariations` | 전체 가변 설정과 개별 축을 태그별로 합친다. 중복 태그와 누락을 시험한다. |
| [`badgePoint`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L252) | `GF` | 2 | 4 | `material.Badge.alignment` | 앵커와 이동은 방향, 크기와 배지 내용에 의존한다. 좌우 반전을 본다. |
| [`boxOffset`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L249) | `GS` | 1 | 4 | `material.PopupMenuButton.offset` | 전체와 분리한 이동값, 방향이 없고 가로 이동이 영이 아닌 경우를 본다. |
| [`followerLink`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L250) | `GF` | 6 | 5 | `rendering.FollowerLayer.linkedOffset` | 레이어 식별자, 두 앵커, 이동과 연결 유무별 가시성을 추적한다. |
| [`menuPoint`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L251) | `GF` | 3 | 4 | `material.MenuAnchor.alignmentOffset` | 앵커, 정렬 이동과 방향이다. 하위 메뉴와 패딩을 바꾼다. |
| [`scrollbarMargins`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L248) | `GF` | 6 | 4 | `widgets.RawScrollbar.crossAxisMargin` | 실제 스크롤 범위에서 주축·교차축 여백, 위치와 방향을 본다. |
| [`tooltipGap`](https://github.com/de-novo/dui/blob/63b769c91f46447a412049166a4da6426f56e856/crates/dui-native-map/src/inputs/register.rs#L253) | `GF` | 1 | 2 | `material.Tooltip.verticalOffset` | 앵커와 대상 높이를 기준으로 세로 간격을 푼다. 위아래 배치를 본다. |

## 의미가 달라지는 경계


특정 소스 경로에서 예상한 결과다. 제품 결과를 기록하려면 전체 호출자, 바인딩과 렌더러를 확인한다. [수치 리더](../../crates/dui-native-map/src/foundation/kinds.rs), [구조화 값](../../crates/dui-native-map/src/inputs/shapes.rs), [선언 리더](../../crates/dui-native-map/src/inputs/declarations/values.rs), [그리기](../../crates/dui-native-map/src/inputs/paint.rs)와 [배치](../../crates/dui-native-map/src/inputs/placement.rs)를 본다.

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| K01 | [Slider](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L209)의 분할 수 생략, 0, 1, 999와 1,000. 좁고 넓은 트랙에서 반복한다. | null은 연속 모드다. 디버그에서 0을 거부한다. 1을 더한 뒤 규칙은 2와 1,000을 받고 1,001을 거부한다. [그리기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L1817)는 간격과 눈금 폭 3배를 비교한다. 위치와 이벤트 증분은 나눠 본다. <a id="case-k01"></a> |
| K02 | [가림 문자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L330)에 점, 보충 평면 스칼라, 큰따옴표와 두 글자, `obscureText` 참·거짓 | 보충 평면 스칼라는 [Dart 길이](https://api.dart.dev/dart-core/String/length.html) 2, [Rust 스칼라 수](https://doc.rust-lang.org/std/primitive.str.html#method.chars) 1이다. 큰따옴표는 길이 단언을 통과하나 `maskGlyph`에서 거부된다. 거짓이면 쓰기를 건너뛰지만 생성자는 길이를 검사한다. <a id="case-k02"></a> |
| K03 | [Paint 선](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1477)의 폭 0, 0.5와 1을 두 밀도에서 보고 채우기로 바꾼다. | SDK에서 0인 가는 선은 `positiveDp`를 통과하지 못한다. 이 차이를 남기고 [그리기 경로](flutter-paint.md)와 선의 적용 여부를 독립 비교한다. <a id="case-k03"></a> |
| K04 | [이미지 중앙](https://api.flutter.dev/flutter/widgets/Image/centerSlice.html) 크기 200 × 100픽셀, 배율 2, 논리 변 (10,5,80,35). 배율, 치수와 원점 근거를 하나씩 뺀다. | [쌍 입력](../../crates/dui-native-map/examples/bridge/around/scroll/measured.rs)은 `x=0.1 y=0.1 width=0.7 height=0.6`, 아래 방향 Y를 만든다. 축 지정이 없으면 [리더](../../crates/dui-native-map/src/drawing/image.rs)는 y를 0.3으로 뒤집는다. 여기서 배율 생략 시 1이다. 이미지 치수 누락은 드러내야 한다. <a id="case-k04"></a> |
| K05 | 첫 상승부 끄기와 마지막 하강부 켜기, 각각 반전·생략 | 조회 조합, 결과 `textBoxTrim`, 기준선과 실측 잉크를 따로 남긴다. 대체 글꼴로 다시 본다. <a id="case-k05"></a> |
| K06 | [상자 그림자](../../crates/dui-native-map/src/inputs/paint.rs) 반경 0에서 4, 두 색 겹침 | 모델 흐림 0과 5.6188을 보고 순서를 뒤집은 뒤 첫 층을 뺀다. 시그마 입력에는 다른 변환을 쓴다. <a id="case-k06"></a> |
| K07 | [단어 간격](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/text_style.dart#L641) −2, 0, 2 논리 픽셀, 단위 오류와 누락 | `signedDp`는 `dp` 음수를 허용한다. 연속 공백, 줄바꿈과 글리프 위치를 비교한다. 일반 성공 예시로는 Flutter 근거를 얻지 못한다. <a id="case-k07"></a> |

실제 CLI 결과로 판정하기 전에 [이전 범위](flutter-migration.md)와 [전체 경로 사례](flutter-traces.md)를 확인한다.
