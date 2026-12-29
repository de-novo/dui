[English](../en/flutter-paint.md) | [简体中文](../zh-CN/flutter-paint.md) | 한국어

# Flutter 그리기, 그림 기록과 리소스

표를 보기 전에 [마이터 한계](flutter-accessors.md)를 확인한다. 이 SDK 판본에서는 외곽선의 기본 한계와 게터가 반환하는 값이 다르다.

[W45–W48과 W53](flutter-widget-scenarios.md)의 [고정 SDK](flutter-audit.md)와 [DUI 기준](https://github.com/de-novo/dui/tree/2533adf13b631aad0ce9aeac82ed48e347987050)이다. P01–P20은 제안한 비교다. 페인터·프로그램·기기는 실행하지 않았다.

## 위젯에서 호출까지

[CustomPaint](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L847)는 자식이 없으면 제약 안에서 `Size.zero`를 요청한다. `isComplex`와 `willChange`의 기본값은 모두 거짓이며 캐시 힌트다. [RenderCustomPaint](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L636)는 페인터, 자식, 전경 페인터 순으로 그린다. 각 호출 시점의 오프셋, 크기, 클립, 변환과 가변 인자 사본을 상위 레이어 및 콘텐츠 경계와 함께 기록한다.

[페인터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L206) 알림은 빌드와 레이아웃을 거치지 않고 다시 그릴 수 있다. `shouldRepaint`는 델리게이트를 비교한다. 크기 변경도 별도로 그리기를 유발할 수 있다. [의미 정보](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L244)와 [적중 검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/custom_paint.dart#L557)를 따로 확인한다. 적중 결과가 null이면 배경은 적중, 전경은 비적중으로 본다.

[Canvas](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6877)에 선언된 공개 메서드는 팩토리와 상속 멤버를 빼면 39개다. [그리기 규칙](../../rules/input/drawing.v1.json)의 `Flutter/dart:ui.Canvas.` 뒤 이름과 정확히 비교했다. 일치한 26개를 연산별로 묶었다.

| 연산 | SDK |
| --- | --- |
| `save` | `save` |
| `saveLayer` | `saveLayer` |
| `restore` | `restore` |
| `translate` | `translate` |
| `scale` | `scale` |
| `rotate` | `rotate` |
| `skew` | `skew` |
| `concat` | `transform` |
| `clipRect` | `clipRect` |
| `clipPath` | `clipRRect`, `clipRSuperellipse`, `clipPath` |
| `color` | `drawColor`, `drawPaint` |
| `line` | `drawLine` |
| `rect` | `drawRect` |
| `roundRect` | `drawRRect` |
| `path` | `drawRSuperellipse`, `drawPath` |
| `oval` | `drawOval` |
| `circle` | `drawCircle` |
| `arc` | `drawArc` |
| `image` | `drawImage`, `drawImageRect` |
| `points` | `drawPoints` |
| `vertices` | `drawVertices` |

## 나머지 메서드 13개

| SDK | 판정 |
| --- | --- |
| `getSaveCount`, `getTransform`, `getLocalClipBounds`, `getDestinationClipBounds` | 스택, 행렬, 보수적 경계의 조회다. 결과로 다음 호출을 선택하면 의존성을 보존한다. |
| `restoreToCount` | 상태 변경이다. 레이어 경계를 포함한 호출 직전 깊이와 목표 깊이가 필요하다. |
| `drawDRRect` | 중첩된 둥근 사각형의 반지름과 구멍을 보존하고 채우기 규칙과 선을 따로 검사한다. |
| `drawImageNine` | 원본 픽셀의 중앙 영역과 대상 직사각형, 늘일 구간이 필요하다. |
| `drawPicture`, `drawParagraph` | 중첩 그림 기록 또는 글꼴·오프셋을 포함한 배치 완료 텍스트 런이 필요하다. |
| `drawRawPoints` | 쌍을 검증한 뒤 점 목록으로 바꿀 후보이다. 모드, 끝 모양과 헤어라인을 보존한다. |
| `drawAtlas`, `drawRawAtlas` | 스프라이트 사각형의 순서와 변환, 색, 내부 혼합, 페인트, 컬링을 보존한다. |
| `drawShadow` | 경로, 고도, 가림체의 불투명도, 배율, 광원 가정을 보존한다. 플랫폼 비교가 필요하다. |

## 추가 그리기 경로 12개

| 연산 | SDK |
| --- | --- |
| `clipPath` | `rendering.ClipPathLayer.clipPath`, `rendering.ClipRRectLayer.clipRRect`, `rendering.ClipRSuperellipseLayer.clipRSuperellipse`, `rendering.ClipRectLayer.clipRect` |
| `foreground` | `rendering.RenderCustomPaint.foregroundPainter`, `rendering.RenderEditable.foregroundPainter`, `widgets.CustomPaint.foregroundPainter` |
| `background` | `rendering.RenderEditable.painter` |
| `contentMask` | `rendering.RenderShaderMask.shaderCallback`, `rendering.ShaderMaskLayer.shader`, `widgets.ShaderMask.shaderCallback` |
| `calls` | `widgets.SnapshotWidget.painter` |

[네이티브 수신자 인벤토리](flutter-declarations.md)에도 있는 경로는 `rendering.RenderShaderMask.shaderCallback`과 `widgets.ShaderMask.shaderCallback`이다. `widgets.CustomPaint.painter`와 `rendering.RenderCustomPaint.painter`의 독립 키는 여기에 없다. [호출 변환기](../../crates/dui-native-map/src/drawing/calls/mod.rs)는 기록된 호출을 받는다. 관측 경로로 집계하기 전에 각 기록 생산자를 따로 입증한다.

[PictureRecorder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8612)가 기록을 끝낸다. [Picture](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8444)의 공개 선언 메서드 `toImage`, `toImageSync`, `dispose`는 래스터화와 수명을 다룬다. 원래 호출을 순회하는 공개 API는 없다. 오프스크린 래스터로 픽셀을 비교할 수 있지만 경로, 입력 이름, 이벤트 대상, 소유자를 복원할 수 없다.

## 페인트와 색의 값 범위


[Paint](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1288)에는 조회·설정 쌍 14개와 생성자 2개, `toString`이 있다. `Paint.from`은 복사 시점의 원본에서 읽는다. 새 인스턴스의 초기값과 `dart:ui.Paint`의 직접 수신 경로 목적지를 대조했다. `context`는 규칙 판정이고 줄표는 경로가 없다는 뜻이다.

| SDK | 초기값 | DUI |
| --- | --- | --- |
| `isAntiAlias` | `true` | `edgeRendering` |
| `color` | `0xFF000000` | `context` |
| `blendMode` | `srcOver` | `blendMode` |
| `style` | `fill` | `context` |
| `strokeWidth` | `0.0` | `strokeWidth` |
| `strokeCap` | `butt` | `strokeLineCap` |
| `strokeJoin` | `miter` | `strokeLineJoin` |
| `strokeMiterLimit` | [외곽선 `4.0`, 게터 `0.0`](flutter-accessors.md) | `strokeMiterlimit` |
| `maskFilter` | `null` | — |
| `filterQuality` | `none` | `imageSampling` |
| `shader` | `null` | — |
| `colorFilter` | `null` | `filter` |
| `imageFilter` | `null` | `filter` |
| `invertColors` | `false` | `filter` |

| 타입 | 값 |
| --- | --- |
| `dart:ui.PaintingStyle` | `fill`, `stroke` |
| `dart:ui.StrokeCap` | `butt`, `round`, `square` |
| `dart:ui.StrokeJoin` | `miter`, `round`, `bevel` |
| `dart:ui.BlurStyle` | `normal`, `solid`, `outer`, `inner` |
| `dart:ui.FilterQuality` | `none`, `low`, `medium`, `high` |
| `dart:ui.TileMode` | `clamp`, `repeated`, `mirror`, `decal` |
| `dart:ui.ColorSpace` | `sRGB`, `extendedSRGB`, `displayP3` |
| `dart:ui.ImageByteFormat` | `rawRgba`, `rawStraightRgba`, `rawUnmodified`, `rawExtendedRgba128`, `png` |
| `dart:ui.Clip` | `none`, `hardEdge`, `antiAlias`, `antiAliasWithSaveLayer` |
| `dart:ui.ClipOp` | `difference`, `intersect` |
| `dart:ui.PathFillType` | `nonZero`, `evenOdd` |
| `dart:ui.PathOperation` | `difference`, `intersect`, `union`, `xor`, `reverseDifference` |
| `dart:ui.PointMode` | `points`, `lines`, `polygon` |
| `dart:ui.VertexMode` | `triangles`, `triangleStrip`, `triangleFan` |
| `painting.BoxShape` | `rectangle`, `circle` |
| `painting.BorderStyle` | `none`, `solid` |
| `painting.ImageRepeat` | `repeat`, `repeatX`, `repeatY`, `noRepeat` |
| `painting.BoxFit` | `fill`, `contain`, `cover`, `fitWidth`, `fitHeight`, `none`, `scaleDown` |

[Color](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L132)는 하위 32비트를 ARGB로 읽는다. `fromARGB`는 각 정수를 8비트로 마스킹한다. `fromRGBO`는 RGB에 마스크를 적용하고 입력한 실수 불투명도를 유지한다. `from`은 실수를 저장한다. 통상 알파는 [0, 1]이며 기본 색공간은 `sRGB`다. `extendedSRGB`의 RGB는 그 범위를 넘을 수 있다. 원본 성분과 색공간, 알파 사전 곱 여부를 보존한다. [정수화](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L221)는 채널에 255를 곱해 반올림하고 [0, 255]로 제한한다. 이때 정밀도와 색공간 표지가 사라진다.

[혼합 모드표](../../rules/input/flutter-blends.v1.json)는 [SDK 값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L582) 29개와 정확히 일치한다. [레이어 기본값](../../crates/dui-native-map/src/flutter/defaults.rs)이 이 표를 조회한다. 이름이 바뀐 항목과 같은 항목을 차례로 정리했다. 별도 어휘인 [DrawBlend](../../crates/dui-core/src/source_model/drawing.rs)를 적용하기 전에 혼합 단계, 소스와 대상, 덮는 범위를 확인한다.

| SDK | DUI |
| --- | --- |
| `srcOver` | `normal` |
| `src` | `source` |
| `dst` | `destination` |
| `srcIn` | `source-in` |
| `dstIn` | `destination-in` |
| `srcOut` | `source-out` |
| `dstOut` | `destination-out` |
| `srcATop` | `source-atop` |
| `dstATop` | `destination-atop` |
| `dstOver` | `destination-over` |
| `colorDodge` | `color-dodge` |
| `colorBurn` | `color-burn` |
| `hardLight` | `hard-light` |
| `softLight` | `soft-light` |
| `clear`, `xor`, `plus`, `modulate`, `screen`, `overlay`, `darken`, `lighten`, `difference`, `exclusion`, `multiply`, `hue`, `saturation`, `color`, `luminosity` | 동일 |

## 도형과 그리기 순서

| 입력 | 조건과 비교 |
| --- | --- |
| [Canvas](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L7031) | 저장 깊이 1에서 시작한다. 저장마다 변환과 클립을 추적한다. `saveLayer`는 복원할 때 묶음을 합성한다. null 가능한 경계와 클립을 구분한다. `clipRect`는 교집합과 앤티앨리어싱이 기본이다. 차집합 클립을 명시한다. |
| [Path](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L2903) | 하위 경로, 절대·상대 제어점, 원뿔 곡선 가중치, 감기 규칙, 닫힘, 불리언 연산과 변환을 보존한다. 캔버스 호는 라디안이고 `arcToPoint`의 타원 회전은 도다. 변경마다 경로 측정치를 다시 얻는다. |
| [BorderSide](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/borders.dart#L65), [BoxShadow](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_shadow.dart#L32) | 기본은 안쪽 검은 실선, 폭 1이다. 폭은 0 이상이며 영이어도 헤어라인일 수 있다. 정렬 −1, 0, 1은 안쪽, 중앙, 바깥쪽이다. 소수, 논리적 시작·끝, 그림자 오프셋, 확산, 흐림 반경과 스타일을 보존한다. |
| [BoxDecoration](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/box_decoration.dart#L572) | 기본 모양은 사각형이다. 그림자, 배경 페인트, 이미지, 테두리 순이다. 한 페인트의 색과 그라디언트, 방향별 반경과 배경 혼합을 확인한다. 원에 모서리 반경을 지정하면 디버그 검사에 실패한다. 자식 클립은 따로 본다. |

## 그라디언트, 이미지와 프로그램

| 입력 | 해석 경계 |
| --- | --- |
| [LinearGradient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L397), [RadialGradient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L676), [SweepGradient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L1003) | 선형 기본 방향은 왼쪽 중앙에서 오른쪽 중앙이다. 방사형 기본은 가운데, 짧은 변의 0.5배 반경과 초점 반경 0이다. 각도형 기본은 0에서 2π 라디안까지다. 방향별 정렬과 경계, 지역 변환을 해석한다. 타일 기본은 `clamp`다. |
| [Gradient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/gradient.dart#L207), [dart:ui.Gradient](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5325) | 프레임워크는 중단점 생략 시 균등 위치를 만든다. 엔진 생성자는 생략 시 색이 정확히 2개여야 한다. 목록을 주면 색 수와 길이가 같아야 한다. 중복 위치, 입력 순서와 [0, 1] 밖의 값은 적용 위치와 따로 둔다. |
| [Image](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L353), [FadeInImage](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L92), [Icon](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L74) | 공급자, 패키지, 번들, 픽셀 비율, 변형, 원본 크기, 디코드 목표, 로딩, 첫 프레임, 애니메이션, 오류, 레이블, 이전 이미지 유지 여부를 확인한다. 글리프는 코드 포인트, 글꼴군, 패키지, 가변 축과 방향을 추적한다. 네트워크 차단 상태에서 모르는 자산은 미해결로 둔다. |
| [Image.asset](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L710), [AssetImage](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_resolution.dart#L328), [ResizeImage](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1259) | 배율을 지정하면 정확한 자산을 선택한다. 생략하면 매니페스트와 환경을 확인한다. 캐시 폭·높이를 기본값이 거짓인 `useLogicalCacheSize`와 대조한다. [스트림](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L360) 키와 프레임 수명을 추적한다. |
| [DecorationImage](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration_image.dart#L391), [paintImage](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration_image.dart#L586) | 주 이미지 프레임이 있으면 쓰고 없으면 대체 이미지를 쓴다. 장식과 이미지 배율을 곱한다. 초기 불투명도와 장식 배율은 1, 가운데 정렬, 중간 샘플링, 반복·반전·앤티앨리어싱 없음이다. 맞춤 생략 시 중앙 슬라이스가 없으면 `scaleDown`, 있으면 `fill`이다. 방향과 반복 적용 전 원본 영역을 확인한다. |
| [ShaderMask](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L433), [BackdropFilter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L650), [ImageFiltered](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image_filter.dart#L39), [ColorFiltered](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/color_filter.dart#L36) | 셰이더 마스크는 기본 `modulate`로 자식에 적용한다. 배경 필터는 기본 활성, `srcOver`이며 클립 안에서 앞서 그린 내용을 샘플링한다. 공유 배경 키, 중간 묶음, 자식 전용 필터와 색 행렬 순서를 확인한다. 강도 영과 비활성은 구분한다. |

[ImageFilter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4361)는 축별 흐림 시그마, 팽창·침식 반경, 행렬 샘플링, 안쪽부터 적용하는 합성을 구분한다. [FragmentProgram](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5417)은 자산을 불러오고 [FragmentShader](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5989)는 가변 유니폼과 샘플러를 보유한다. 프로그램 식별자, 좌표, 백엔드, 배열·행렬을 포함한 유니폼, 샘플러 인덱스, 색공간, 해제와 프레임을 기록한다. [셰이더 필터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4464)는 Impeller가 필요하다. 첫 `vec2`와 첫 샘플러는 텍스처 크기와 입력용이다. 사용 가능 여부, 셰이더 계약과 백엔드 방향을 따로 확인한다. [셰이더 규칙](../../rules/input/shaders.v1.json)의 심볼 37개는 `usr`를 사용하며 Flutter 프로그램 추적 근거가 없다.

[Texture](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/texture.dart#L36), [AndroidView](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L70), [UiKitView](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L313), [PlatformViewSurface](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1390)는 별도 생산자가 필요하다. [SceneBuilder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/compositing.dart#L550)는 식별자와 기하를 받을 수 있다. 내용이 불명확하면 자리 표시자를 유지한다. 합성, 오버레이, 제스처 소유권, 접근성, 해제는 대상 환경에서 확인한다.

## 프레임 비교

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| P01 | 같은 페인트로 빨간색과 파란색 사각형을 차례로 그리고 사용한 경로를 수정한다. | 이전 기록은 원래 색과 기하를 유지해야 한다. 대조군에서는 페인터와 자식 순서를 뒤집는다. <a id="case-p01"></a> |
| P02 | 두 번 저장한 뒤 평행 이동, 배율 변환을 적용하고 1로 복원해 변환을 읽는다. | 시작 변환과 대상 클립을 비교한다. 저장이 누락되면 잘못된 기록임을 드러낸다. <a id="case-p02"></a> |
| P03 | 둥근 사각형에 경로 교집합을 취하고 사각형을 뺀다. | 앤티앨리어싱을 켜고 끈 상태의 구멍과 가장자리를 비교한다. 경계만으로는 구멍이 드러나지 않는다. <a id="case-p03"></a> |
| P04 | 투명 바탕에 불투명 도형을 겹치고 묶음 불투명도 0.5와 개별 0.5를 비교한다. | 양자화 전 소스 오버의 이상적 중첩 알파는 각각 0.5와 0.75다. 레이어 경계를 검사한다. <a id="case-p04"></a> |
| P05 | 공유 캔버스에서 앞선 내용 위에 `dstOut`을 적용한 뒤 `saveLayer`로 분리한다. | 복원마다 어느 대상이 지워졌는지 확인한다. 반투명 색으로 `modulate`와 `multiply`를 구분한다. <a id="case-p05"></a> |
| P06 | `Color(0x00FF0000)`, `Color.fromARGB(256, 255, 0, 0)`, 이어서 알파 0.5를 쓴다. | 앞의 둘은 투명한 빨강이다. 마지막 정수 알파는 128이다. 확장색은 `rawExtendedRgba128`과 원본 색공간으로 기록한다. <a id="case-p06"></a> |
| P07 | 색 3개에 중단점을 생략한 뒤 위치 2개만 준다. | 프레임워크 생략 결과는 [0, 0.5, 1]이다. 엔진 직접 생략과 목록 불일치는 `ArgumentError`다. <a id="case-p07"></a> |
| P08 | 200 × 80에 반경 0.5인 방사형 그라디언트를 두고 정렬 방향을 뒤집고 지역 회전을 추가한다. | 초기 반경 40이다. 중심, 초점, 이음새와 변환 순서를 비교한다. 디버그에서 시작각과 끝각이 같은 경우를 검사한다. <a id="case-p08"></a> |
| P09 | 폭 0을 픽셀 비율 1과 3에서 그린 뒤 `BorderStyle.none`을 적용한다. | 기기 헤어라인, 테두리 없음, 끝과 연결을 구분한다. 마이터 한계 0과 급한 꺾임을 추가한다. <a id="case-p09"></a> |
| P10 | 좌표 3쌍을 선 모드에 넣고 다음에는 원시값 5개를 준다. | 선분 하나와 쓰지 않은 점 하나가 남는다. [홀수 좌표 수](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8248)는 변환 전에 예외가 난다. <a id="case-p10"></a> |
| P11 | [원시 아틀라스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L8347)에 변환값 8개, 사각형 값 8개, 색 2개와 모드를 준다. | 스프라이트 2개를 비교한다. 한 목록을 줄이거나 색을 추가해 길이 오류를 확인한다. 색만 주고 모드를 빼면 디버그 단언이 있다. <a id="case-p11"></a> |
| P12 | [정점](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6592)을 스트립, 팬, 인덱스 삼각형으로 준다. | 삼각형 순서, 텍스처 좌표, 정점 색과 셰이더, 최종 대상 혼합을 대조한다. 불완전한 기하는 제외한다. <a id="case-p12"></a> |
| P13 | 1×, 3× 자산만 주고 픽셀 비율 1.2, 2, 2.1을 적용한다. | [선택](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_resolution.dart#L364)은 각각 3×, 1×, 3×다. 배율 명시와 매니페스트 누락은 별도로 확인한다. <a id="case-p13"></a> |
| P14 | 중앙 슬라이스로 맞춤을 생략한 뒤 `cover`, `none`을 준다. | 아홉 영역을 [디버그 제약](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration_image.dart#L627)과 비교한다. 뒤의 두 경우는 중앙 슬라이스 단언을 위반한다. <a id="case-p14"></a> |
| P15 | 자산 대기, 대체 이미지, 공급자 교체, 실패, 복구, 애니메이션 한 프레임을 순서대로 준다. | 스트림 키, 이전 픽셀, 의미 레이블, 프레임 인덱스와 오류 빌더를 추적한다. 상태별 근거를 요구한다. <a id="case-p15"></a> |
| P16 | 자식 필터와 겹치는 배경 필터를 클립 안에 두고 그룹 공유를 바꾼다. | 입력 표면, 순서, 경계와 레이어 수를 비교한다. 시그마가 영이어도 활성 여부를 기록한다. <a id="case-p16"></a> |
| P17 | 호출 사이에 유니폼을 바꾸고 샘플러 제거와 백엔드 변경을 시험한다. | 정상 프레임, 잘못된 필터 상태, 기능 부재, 미로드 자산을 구분한다. 단색으로 대체하지 않는다. <a id="case-p17"></a> |
| P18 | `shouldRepaint`가 거짓인 동안 크기를 바꾸고 다음 델리게이트에서 의미 정보만 변경한다. | 실제 그리기 호출과 `shouldRebuildSemantics`를 독립 검사한다. 사용자 정의 적중 영역의 전후를 비교한다. <a id="case-p18"></a> |
| P19 | 비균일 배율로 중첩 그림과 배치한 문단을 그린다. | 명령 출처, 기준선, 이미지 배율과 클립을 검사한다. 픽셀만 있으면 내부 호출은 미확인이다. <a id="case-p19"></a> |
| P20 | 불투명도를 적용한 플랫폼 뷰에 텍스처와 오버레이를 겹치고 뷰를 제거한다. | 식별자, 할당, 쌓임 순서, 포커스, 적중과 해제를 비교한다. 대상 픽셀이 없으면 `unverified`다. <a id="case-p20"></a> |

사례마다 기록한 연산, [그리기 모델](source-model.md), [GPUI 문제 또는 결과](../../adapters/render-gpui/src/shared/drawing.rs)와 같은 글꼴·배율·백엔드·프레임의 독립 기준을 남긴다. 지원하지 않는 호출은 이름과 이유를 명시한다. 기록이 없으면 명령은 미해결이다. 알려진 그림을 그릴 수 없으면 이유와 함께 `unrenderable`이다. 최신 용어는 [SDK API](https://api.flutter.dev/flutter/dart-ui/Canvas-class.html)와 [셰이더 가이드](https://docs.flutter.dev/ui/design/graphics/fragment-shaders)를 참고한다.
