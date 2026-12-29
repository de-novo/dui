[English](../en/flutter-shaders.md) | [简体中文](../zh-CN/flutter-shaders.md) | 한국어

# Flutter 프래그먼트 프로그램과 필터 근거

[자산](flutter-assets.md) · [페인팅](flutter-paint.md) · [호스트](flutter-host.md) · [시나리오](flutter-resource-scenarios.md)

Flutter 3.50.4의 `fd84ba6db81a704a5cc59ea539c3ecc244c930b3`에서 [선언한 프래그먼트 셰이더](https://docs.flutter.dev/ui/design/graphics/fragment-shaders), 컴파일 결과, 로드한 프로그램, 인스턴스별 인수, 그리기 또는 필터 입력과 관측 픽셀을 각각 대조한다. 이 목록은 `dart:ui` 프래그먼트 셰이더를 다룬다. 별도 GPU 라이브러리, 플랫폼 뷰나 외부 텍스처는 독립 출처가 필요하다.

## 키에서 백엔드까지


[앱과 패키지 항목](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L1100)에는 변환기가 있을 수 있다. [빌드 대상](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/assets.dart#L163)과 [번들 빌더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/bundle_builder.dart#L211)를 대조한다. 원본 입력, 변환한 소스, 포함한 의존 파일, 컴파일러 식별, 대상 목록과 출력 해시를 보존한다. [호스트 컴파일러](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/tools/shader_compiler.dart#L215)는 `impellerc`다. 같은 장비에서도 요청 대상에 따라 [대상 목록](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/tools/shader_compiler.dart#L164)이 달라진다.

| 대상 | 최초 출력 요청 |
| --- | --- |
| Android | `--sksl`, `--runtime-stage-gles`, `--runtime-stage-gles3`, `--runtime-stage-vulkan` |
| iOS | `--runtime-stage-metal` |
| `tester` | `--sksl`, `--runtime-stage-vulkan` |

SkSL을 포함한 복수 대상 컴파일 실패 시 [재시도](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/tools/shader_compiler.dart#L258)는 SkSL을 뺀다. 재시도 성공 시에도 Skia 경고가 있다. 실제 단계를 확인한다. [`FragmentProgram.fromAsset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5440)은 URI 인코딩한 자산 키로 완료된 프로그램을 찾는다. 없으면 마이크로태스크를 예약하므로 완료 전 동시 요청은 따로 확인한다. 네이티브 로드는 [매핑, 형식과 백엔드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting/fragment_program.cc#L138)를 확인한다. 자산이 있어도 활성 단계가 없을 수 있다.

## 인수 배치와 실패 조건


로드한 프로그램은 [변경 가능한 셰이더 인스턴스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5611)를 여러 개 만들 수 있다. 사용할 때마다 인스턴스, 그리기 순서와 값을 수집한다. [숫자 슬롯](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6066)은 `Float32List`의 인덱스다. 샘플러는 인덱스가 별개다. [유니폼 메타데이터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5553), 선언 순서, 배열 인덱스와 성분을 보존한다. 셰이더 위치를 일렬로 펼친 실수 오프셋으로 쓰지 않는다.

| 이름 조회 | 배열 | 원소당 실수 |
| --- | --- | --- |
| [`getUniformFloat`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6094) | [`getUniformFloatArray`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6290) | 1 |
| [`getUniformVec2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6122) | [`getUniformVec2Array`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6308) | 2 |
| [`getUniformVec3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6142) | [`getUniformVec3Array`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6333) | 3 |
| [`getUniformVec4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6162) | [`getUniformVec4Array`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6355) | 4 |
| [`getUniformMat2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6180) | [`getUniformMat2Array`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6385) | 4 |
| [`getUniformMat3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6198) | [`getUniformMat3Array`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6411) | 9 |
| [`getUniformMat4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6226) | [`getUniformMat4Array`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6448) | 16 |

| 사용 | 독립 대조 |
| --- | --- |
| [조회](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6007) · [배열](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6248) | 이름 누락이나 성분 수 불일치는 `ArgumentError`가 날 수 있다. 스칼라 성분 인덱스 기본값은 0이며 보고 크기 미만이어야 한다. 벡터와 행렬은 크기를 검사한다. 배열은 원소 크기로 나누어떨어져야 한다. `Vec4`와 `Mat2`의 폭이 같아 크기만으로 의도한 형태를 알 수 없다. |
| [샘플러](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6478) · [네이티브](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting/fragment_shader.cc#L63) | 이미지 해시, 치수, 기본값 `none`인 `filterQuality`를 기록한다. 잘못된 인덱스, 폐기한 이미지와 스레드 제약을 검사한다. 양 축의 샘플링은 경계값으로 제한된다. 엔진은 공개 실수 슬롯 뒤에 이미지 치수를 저장한다. |
| [`Paint.shader`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1632) | 세터는 단언 안에서 폐기 여부와 [전체 샘플러](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting/fragment_shader.cc#L51)를 검사한다. 단언 모드를 남긴다. 검사하지 않은 호출은 검증 근거가 되지 않는다. |
| [`ImageFilter.shader`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4426) · [검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4464) | Impeller가 필요하며 없으면 `UnsupportedError`다. 엔진이 첫 `vec2`와 첫 텍스처를 준다. 실수 2개 이상과 [샘플러 1개 이상 및 후속 샘플러 전체 바인딩](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting/fragment_shader.cc#L132)을 검사하고 실패 시 `StateError`다. 개수로 첫 선언 타입을 증명할 수 없다. OpenGL ES 세로 방향과 기본 품질 `none`을 확인한다. |
| [재로드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5487) · [폐기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6508) | 인스턴스 상태, 슬롯 식별과 샘플러 연결을 다시 본다. [저장한 배열 슬롯](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6265)은 성분 `j`와 초기 주소 `base + i × width + j`를 담는다. [재연결](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5499)은 `newBase + j`를 쓴다. `Vec2` 배열 원소 0과 1의 기존 핸들을 새 핸들과 비교한다. 재로드 후 충돌은 소스에서 예측한 결과로 실행 미검증이다. |

## 내장 프로그램 두 개


[프레임워크 셰이더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L626)는 Material 글꼴 포함과 독립적으로 고려하며 기존 키가 우선이다. 소스 디렉터리가 있으면 [`shaders/ink_sparkle.frag`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L803)와 [`shaders/stretch_effect.frag`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L829)를 본다. [분리 패키지](flutter-packages.md) `material_ui` 1.5.0은 `packages/material_ui/shaders/ink_sparkle.frag`를 요청한다. 소스 차이는 저작권 표기 3행뿐이다. 키와 해시는 여전히 다르다.

| 프로그램 | 유니폼 | 타입 | 실수 인덱스 또는 샘플러 |
| --- | --- | --- | --- |
| `ink_sparkle` | [`u_color`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/shaders/ink_sparkle.frag#L13) | `vec4` | `0–3` |
| `ink_sparkle` | [`u_composite_1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/shaders/ink_sparkle.frag#L15) | `vec4` | `4–7` |
| `ink_sparkle` | [`u_center`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/shaders/ink_sparkle.frag#L16) | `vec2` | `8–9` |
| `ink_sparkle` | [`u_max_radius`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/shaders/ink_sparkle.frag#L17) | `float` | `10` |
| `ink_sparkle` | [`u_resolution_scale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/shaders/ink_sparkle.frag#L18) | `vec2` | `11–12` |
| `ink_sparkle` | [`u_noise_scale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/shaders/ink_sparkle.frag#L19) | `vec2` | `13–14` |
| `ink_sparkle` | [`u_noise_phase`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/shaders/ink_sparkle.frag#L20) | `float` | `15` |
| `ink_sparkle` | [`u_circle1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/shaders/ink_sparkle.frag#L21) | `vec2` | `16–17` |
| `ink_sparkle` | [`u_circle2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/shaders/ink_sparkle.frag#L22) | `vec2` | `18–19` |
| `ink_sparkle` | [`u_circle3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/shaders/ink_sparkle.frag#L23) | `vec2` | `20–21` |
| `ink_sparkle` | [`u_rotation1`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/shaders/ink_sparkle.frag#L24) | `vec2` | `22–23` |
| `ink_sparkle` | [`u_rotation2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/shaders/ink_sparkle.frag#L25) | `vec2` | `24–25` |
| `ink_sparkle` | [`u_rotation3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/shaders/ink_sparkle.frag#L26) | `vec2` | `26–27` |
| `stretch_effect` | [`u_size`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shaders/stretch_effect.frag#L11) | `vec2` | `0–1` |
| `stretch_effect` | [`u_texture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shaders/stretch_effect.frag#L12) | `sampler2D` | `S0` |
| `stretch_effect` | [`u_max_stretch_intensity`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shaders/stretch_effect.frag#L15) | `float` | `2` |
| `stretch_effect` | [`u_overscroll_x`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shaders/stretch_effect.frag#L18) | `float` | `3` |
| `stretch_effect` | [`u_overscroll_y`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shaders/stretch_effect.frag#L21) | `float` | `4` |
| `stretch_effect` | [`u_interpolation_strength`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shaders/stretch_effect.frag#L24) | `float` | `5` |

- [잉크](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_sparkle.dart#L239)는 준비 전 페인팅을 건너뛴다. [쓰기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_sparkle.dart#L293)는 실수 28개, 0부터 27까지다. 누른 위치, 클리핑, 617 ms 애니메이션, 배율과 시드를 기록한다. [지정하지 않은 시드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_sparkle.dart#L163)는 단언 시 상수 [1337](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_sparkle.dart#L419)을 쓴다. 그 할당이 없으면 무작위성이 결과에 영향을 줄 수 있다.
- [늘림](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/stretch_effect.dart#L31)의 기본값은 0이며 `[-1,1]`을 단언한다. 미지원 시 [한 축을](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/stretch_effect.dart#L93) `1 + abs(strength)`배로 늘린다. 지원 시 [활성화](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/stretch_effect.dart#L180)에는 절댓값이 [`1e-10`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/constants.dart#L71)보다 커야 한다. 로드 전은 항등 필터다. 로드 후 인덱스 0과 1, 샘플러 `S0`은 엔진이 맡는다. 실수 2–5는 1.0, 가로 값, 세로 값, 0.7이다. 비활성 축은 영이다. 경계 비교에 [모서리 점](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/stretch_effect.dart#L224)도 포함한다.

## 저장된 근거와 모델 경계


[기록된 RGBA](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/fixtures/native-motion/flutter-sparkle.json)를 렌더러와 독립적으로 해독한다. [픽스처](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/flutter-host/test/sparkle_test.dart#L18)는 60 × 24 상자, 중앙 상대 누름 `(-18, -6)`, 시드 1337과 시간 진행 전 실제 100 ms 대기를 사용한다. 출력 배율은 `toImage` 인수다. 기록에는 `impeller: false`가 있다. 해독 길이는 모두 폭 × 높이 × 배율 제곱 × 4와 일치한다.

| ms | 배율 | 픽셀 | 알파 > 0 | 최대 알파 바이트 | RGBA SHA-256 앞부분 |
| --- | --- | --- | --- | --- | --- |
| 40 | 1 | 1440 | 28 | 97 | `cebda6c02f78` |
| 120 | 1 | 1440 | 1173 | 155 | `a6ecf25c3330` |
| 240 | 1 | 1440 | 1440 | 153 | `ec4a74c33277` |
| 400 | 1 | 1440 | 1440 | 90 | `9d46d0b6aaf6` |
| 560 | 1 | 1440 | 1440 | 24 | `efdb5458f74e` |
| 240 | 2 | 5760 | 5760 | 153 | `579363f59d7c` |

관측 6개로는 시간과 배율 조합 대부분을 알 수 없다. 특정 [물결 모델](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/docs/en/source-model.md#L1995)과 [모션 레이어](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/motion-sparkles.mjs#L84)는 기존 [직접](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/ripple/tests.rs#L124) 및 [변환 후](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/ripple/tests.rs#L195) 비교 기준을 본다. 두 비교를 재실행하지 않았다. 다른 효과는 의미에 따라 [마스크 입력](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/input/drawing.v1.json#L544) 또는 [실행 그림 기록](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/docs/en/source-model.md#L853)을 본다. 기록에는 실제 실행과 전체 입력이 필요하다. 실행 결과가 없으면 미해결 또는 이유가 있는 `unrenderable`로 둔다. 백엔드 간 동등성은 `unverified`로 남긴다.

SDK 독립 대조 근거는 [배열 접근](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/fragment_shader_test.dart#L507), [중간 샘플러](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/fragment_shader_test.dart#L1413), [잘못된 키](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/fragment_shader_test.dart#L1431), [필터 배치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/fragment_shader_test.dart#L1554)다. 소스 참조이며 이번 조사에서 셰이더를 컴파일하거나 실행하지 않았다.
