[English](../en/flutter-icons.md) | [简体中文](../zh-CN/flutter-icons.md) | 한국어

# Flutter 아이콘 식별, 글꼴과 변형

[글꼴](flutter-fonts.md) · [애니메이션 경로](flutter-animated-icons.md) · [패키지](flutter-packages.md) · [시나리오](flutter-resource-scenarios.md)

두 이름이 같은 모양이어도 작성한 이름을 보존한다. 이름은 상수, 플랫폼 게터나 그림을 고른다. 글꼴과 코드포인트는 글리프를 고를 수 있다. 이것만으로 선택한 빌드의 포함 여부나 픽셀 일치는 알 수 없다.

## 범위와 식별 대조


[공식 분석기](flutter-declarations.md)로 [`Icons`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icons.dart#L167), [`CupertinoIcons`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/icons.dart#L63), [`AnimatedIcons`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/animated_icons/animated_icons_data.dart#L27)의 공개 정적 상수를 평가했다. Flutter 3.50.4의 `fd84ba6db81a704a5cc59ea539c3ecc244c930b3`와 `material_ui` 1.5.0, `cupertino_ui` 1.1.1 사이에서 이름 10,163개와 대조 필드가 일치했다. `IconData` 10,147개, Cupertino 문자열 상수 2개, 애니메이션 상수 14개다. `IconData`는 패밀리, 패키지, 대체, 정수 코드포인트와 방향 플래그를 확인하고 애니메이션 표본은 [별도 대조](flutter-animated-icons.md)했다. 적응형 게터 20개는 별도다.

| 항목 | [Material](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/flutter-material-icons.v1.json) | [Cupertino](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/icons/cupertino-icons.v1.json) |
| --- | --- | --- |
| 패밀리 | `MaterialIcons` | `packages/cupertino_icons/CupertinoIcons` |
| 이름 · 고유 코드포인트 · 고유 글리프 ID | 8,825 · 8,622 · 8,622 | 1,322 · 1,234 · 1,214 |
| 반전 이름 · 기본 다국어 평면 밖의 이름 | 303 · 2,254 | 4 · 0 |
| 별칭이 있는 코드포인트 · 해당 이름 · 최대 그룹 | 203 · 406 · 2 | 84 · 172 · 4 |
| 원본 글꼴 `cmap` · 상수 밖 · 필요한 항목 중 누락 | 8,667 · 45 · 0 | 1,274 · 40 · 0 |
| 글리프 0을 포함한 `maxp.numGlyphs` | 8,661 | 1,257 |
| 표와 이름, 코드포인트 또는 RTL 불일치 | 0 | 0 |

[dui 표](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/icon-tables.mjs#L137)의 출처는 `31362466d292b7be3d21fdc77555391dcde00c32`다. 애니메이션 데이터를 포함한 기록 해시 16개 모두 고정 Flutter 파일과 일치했다. 비어 있지 않은 스타일 열을 상수명으로 복원해 양방향으로 비교한다. `class_`와 `class`를 구분한다. Material 기본 키 2,235개의 채움, 외곽선, 둥근 모서리, 각진 모서리별 수는 2,231, 2,194, 2,200, 2,200이다. 나머지 115칸은 없는 조합이다. 곱집합을 채우려고 없는 이름을 만들지 않는다.

Cupertino의 `share`와 `square_arrow_up`은 `U+F4CA`를 공유한다. [`share_up`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/icons.dart#L423)은 `U+F220`이다. 이 파일에서는 두 코드포인트가 글리프 941에 연결된다. Material에서는 서로 다른 2,230개가 `U+FFFF`를 넘는다. 유니코드 스칼라를 비교하고 정확한 글꼴 해시를 보존하며 다른 파일에서 글리프 번호를 재사용하지 않는다.

## 독립 파일 대조


[Material 보관 파일 판본](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/bin/internal/material_fonts.version)과 [`cupertino_icons` 1.0.9](https://pub.dev/packages/cupertino_icons/versions/1.0.9)의 [Cupertino 잠금](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock#L229)을 쓴다. 원본 글꼴을 꺼내기 전후 SHA-256을 남긴다. 여기에는 글꼴을 포함하지 않는다.

| 입력 | SHA-256 |
| --- | --- |
| `fonts.zip` | `e56fa8e9bb4589fde964be3de451f3e5b251e4a1eafb1dc98d94add034dd5a86` |
| `MaterialIcons-Regular.otf` | `d9865b671a09d683d13a863089d8825e0f61a37696ce5d7d448bc8023aa62453` |
| `cupertino_icons-1.0.9.tar.gz` | `41e005c33bd814be4d3096aff55b1908d419fde52ca656c8c47719ec745873cd` |
| `CupertinoIcons.ttf` | `67c44fe9183b002e79dde7f6977e2988661c9a3e4a3c5fce968787efdbed823c` |

각 파일의 유니코드 [`cmap`](https://learn.microsoft.com/en-us/typography/opentype/spec/cmap) 중 존재하는 형식 4와 12를 읽는다. 글리프 0을 제외하고 중첩 항목의 일치와 [`maxp`](https://learn.microsoft.com/en-us/typography/opentype/spec/maxp) 인덱스 경계를 확인한다. 두 파일 모두 코드포인트 집합이 별도 `fc-query` 문자 집합과 일치했다. 외곽선, 실행 시 선택, 내장 부분집합과 렌더링은 미검증이다.

## 플랫폼 선택과 스타일


모든 행의 세 열에서 기본형과 `_outlined`, `_rounded`, `_sharp` 접미사를 비교한다. [SDK 게터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/icons.dart#L20) 20개 모두 두 분기에서 [검증 표 전개](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/icon-names.mjs#L43)와 일치한다. 게터는 `defaultTargetPlatform`을 읽는다. 실제 대상과 테마 플랫폼을 독립 기록한다. [판정 스크립트](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/content-verdicts.mjs#L141)는 `apple: false`를 준다. 이 결과로 양쪽 분기가 검증되지는 않는다.

| `Icons.adaptive` | Android · Fuchsia · Linux · Windows | iOS · macOS |
| --- | --- | --- |
| `arrow_back` | `arrow_back` | `arrow_back_ios` |
| `arrow_forward` | `arrow_forward` | `arrow_forward_ios` |
| `flip_camera` | `flip_camera_android` | `flip_camera_ios` |
| `more` | `more_vert` | `more_horiz` |
| `share` | `share` | `ios_share` |

| 단계 | 읽기와 검증 |
| --- | --- |
| [`Icon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L76) · [테마](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon_theme.dart#L64) | 명시적 재정의를 우선한다. [테마 대체값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon_theme_data.dart#L50)은 크기 24, 채움 0, 굵기 400, 등급 0, 광학 크기 48, 검정, 불투명도 1, 그림자 없음, 글자 배율 꺼짐이다. 지정한 채움은 `[0,1]`, 굵기와 광학 크기는 0 초과로 단언 검사한다. `fontWeight`와 `weight`는 별개다. |
| [배율](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L267) · [색](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L293) · [축](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L307) | 배율을 켜면 선택 크기를 지역 텍스트 배율기로 변환한다. 널 아이콘도 라벨을 담을 정사각형을 유지한다. 글리프는 색에 테마 불투명도를 적용하고 명시한 혼합 모드는 전경 페인트로 처리한다. 일반 변형 생성자로 `FILL`, `wght`, `GRAD`, `opsz`를 보낸다. 태그와 서체 범위를 재검사한다. |
| [방향](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon.dart#L333) · [검증 도구](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/icon-names.mjs#L35) | RTL에서 방향 플래그가 켜진 글리프는 중앙 기준 좌우 반전된다. 바깥 시맨틱 라벨과 글리프 제외를 보존한다. 검증 도구는 패키지 이름보다 한정하지 않은 Cupertino 패밀리를 앞에 둔다. SDK가 요청한 패키지 한정 이름과 충돌을 점검한다. |
| [모델](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/docs/en/source-model.md#L1085) · [리더](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/crates/dui-native-map/src/content/widgets/values/styles.rs#L163) · [페인팅](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/symbol/glyph.rs#L37) | 이름 검증 표와 Rust 사용자 글리프 리더를 구분한다. `symbol` 식별, 문자, 패밀리 순서와 첨부 바이트를 비교한다. 설치 글꼴에 앞서 파일 분기를 본다. [축 검사](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/symbol/glyph.rs#L57)는 존재하는 축을 범위로 제한하고 가변 서체에 없는 축은 거부할 수 있다. 글리프 없음, 글꼴 없음, 외곽선 비어 있음은 다르다. |

## 빌드의 글리프 축소 결정


1. [도구](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L95)는 글꼴 manifest, `true`인 트리 셰이킹 플래그, 디버그 외 모드를 요구한다. [입력 파일](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L188)이 존재하고 12바이트 이상이며 지원 MIME 형식이어야 한다. 파일별 [축소 또는 복사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/assets.dart#L156)를 확인한다.
2. [사용 기록](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L106)과 패키지 한정 패밀리, 코드포인트를 비교한다. 기록 부재, [비상수 사용](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L381), [여러 파일로 된 아이콘 패밀리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L305)는 실패 경로가 있다. [패밀리 누락](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L141)은 별도로 기록된다.
3. 포함됐지만 사용 기록이 없는 [알려진 패밀리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L277)는 `MaterialIcons`에서 57415, `packages/cupertino_icons/CupertinoIcons`에서 62418을 남길 수 있다. 해당 값이 있어도 앱이 참조했다는 증거는 아니다. 개발자 설치 글꼴과 독립적으로 선택한 빌드 파일에서 같은 코드포인트 검사를 한다.
