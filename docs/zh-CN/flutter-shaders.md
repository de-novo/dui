[English](../en/flutter-shaders.md) | 简体中文 | [한국어](../ko/flutter-shaders.md)

# Flutter 片元程序和滤镜证据

[资源](flutter-assets.md) · [绘制](flutter-paint.md) · [宿主](flutter-host.md) · [场景](flutter-resource-scenarios.md)

在 Flutter 3.50.4 的 `fd84ba6db81a704a5cc59ea539c3ecc244c930b3` 中，分别核对[声明的片元着色器](https://docs.flutter.dev/ui/design/graphics/fragment-shaders)、编译产物、已加载程序、各实例参数、绘制或滤镜输入与观测像素。本清单覆盖 `dart:ui` 片元着色器。独立 GPU 库、平台视图和外部纹理需要各自来源。

## 从键到后端


[应用和包条目](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L1100) 可含转换器。对照[构建目标](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/assets.dart#L163) 及[资源包构建器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/bundle_builder.dart#L211)。保留原始输入、转换后的源码、包含依赖、编译器标识、目标列表及输出哈希。[宿主编译器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/tools/shader_compiler.dart#L215) 是 `impellerc`。在同一机器上，[目标列表](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/tools/shader_compiler.dart#L164) 也随所请求的目标变化。

| 目标 | 初始输出请求 |
| --- | --- |
| Android | `--sksl`, `--runtime-stage-gles`, `--runtime-stage-gles3`, `--runtime-stage-vulkan` |
| iOS | `--runtime-stage-metal` |
| `tester` | `--sksl`, `--runtime-stage-vulkan` |

含 SkSL 的多目标编译失败时，[重试](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/tools/shader_compiler.dart#L258) 会移除 SkSL。即使重试成功也会有 Skia 警告。检查实际阶段。[`FragmentProgram.fromAsset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5440) 按 URI 编码的资源键查找已完成的程序。未命中会调度微任务，完成前的并发请求需另查。原生加载检查[映射、格式和后端](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting/fragment_program.cc#L138)。找到资源也可能缺少当前阶段。

## 参数布局与失败条件


加载后的程序能创建多个[可变着色器实例](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5611)。逐次采集实例、绘制顺序和值。[数字槽](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6066) 是 `Float32List` 索引。采样器采用独立索引。保留[统一变量元数据](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5553)、声明顺序、数组索引和分量。着色器位置不能直接用作展平后的浮点偏移。

| 按名获取 | 数组 | 每个元素的浮点数 |
| --- | --- | --- |
| [`getUniformFloat`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6094) | [`getUniformFloatArray`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6290) | 1 |
| [`getUniformVec2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6122) | [`getUniformVec2Array`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6308) | 2 |
| [`getUniformVec3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6142) | [`getUniformVec3Array`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6333) | 3 |
| [`getUniformVec4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6162) | [`getUniformVec4Array`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6355) | 4 |
| [`getUniformMat2`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6180) | [`getUniformMat2Array`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6385) | 4 |
| [`getUniformMat3`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6198) | [`getUniformMat3Array`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6411) | 9 |
| [`getUniformMat4`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6226) | [`getUniformMat4Array`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6448) | 16 |

| 用途 | 独立核对 |
| --- | --- |
| [查找](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6007) · [数组](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6248) | 缺名或分量数不符可能导致 `ArgumentError`。标量分量索引默认 0，必须小于报告大小。向量和矩阵检查大小。数组大小必须能被元素宽度整除。`Vec4` 和 `Mat2` 宽度相同，单凭大小不能确定预期形状。 |
| [采样器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6478) · [原生](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting/fragment_shader.cc#L63) | 记录图片摘要、尺寸及默认为 `none` 的 `filterQuality`。检查无效索引、已释放图片和线程限制。两个轴均钳制采样。引擎在公开浮点槽后存储图片尺寸。 |
| [`Paint.shader`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L1632) | 设置器在断言中检查释放状态及[全部采样器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting/fragment_shader.cc#L51)。记录断言模式。未经检查的调用不能证明有效。 |
| [`ImageFilter.shader`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4426) · [检查](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L4464) | 需要 Impeller，否则抛出 `UnsupportedError`。引擎提供首个 `vec2` 和首张纹理。检查至少 2 个浮点值以及[至少 1 个采样器且所有后续采样器已绑定](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting/fragment_shader.cc#L132)，失败为 `StateError`。仅凭数量无法证明首个声明类型。核对 OpenGL ES 纵向方向和默认质量 `none`。 |
| [重载](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5487) · [释放](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6508) | 复查实例状态、槽标识和采样器绑定。[已存数组槽](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L6265) 保存分量 `j` 与初始地址 `base + i × width + j`。[重绑](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L5499) 使用 `newBase + j`。将 `Vec2` 数组元素 0 和 1 的留存句柄与新取句柄对照。重载后的冲突是源码推测，运行时未验证。 |

## 两个内置程序


[框架着色器条目](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L626) 与是否包含 Material 字体独立，已有键优先。源码目录存在时检查 [`shaders/ink_sparkle.frag`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L803) 和 [`shaders/stretch_effect.frag`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L829)。[独立包](flutter-packages.md) `material_ui` 1.5.0 请求 `packages/material_ui/shaders/ink_sparkle.frag`。此处源码只在版权声明第 3 行不同，键与摘要仍不同。

| 程序 | 统一变量 | 类型 | 浮点索引或采样器 |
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

- [墨水效果](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_sparkle.dart#L239) 在就绪前跳过绘制。[写入](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_sparkle.dart#L293) 覆盖 28 个浮点值，从 0 到 27。记录按压位置、裁剪、617 ms 动画、缩放和种子。启用断言时[未指定的种子](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_sparkle.dart#L163) 被赋为常量 [1337](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/ink_sparkle.dart#L419)。没有该赋值时随机性可能影响结果。
- [拉伸](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/stretch_effect.dart#L31) 默认为 0，断言 `[-1,1]`。不支持时[单轴缩放](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/stretch_effect.dart#L93) 倍数为 `1 + abs(strength)`。支持时[启用条件](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/stretch_effect.dart#L180) 是绝对值大于 [`1e-10`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/constants.dart#L71)。加载前使用恒等滤镜。加载后索引 0、1 和采样器 `S0` 由引擎提供。浮点值 2–5 为 1.0、水平值、垂直值和 0.7。非活动轴为零。比较边界时纳入[角点](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/stretch_effect.dart#L224)。

## 已保存证据和模型边界


独立于渲染器解码[已存 RGBA](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/fixtures/native-motion/flutter-sparkle.json)。[样例](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/scripts/platforms/flutter-host/test/sparkle_test.dart#L18) 采用 60 × 24 方框、相对于中心的按压位置 `(-18, -6)`、种子 1337，并在推进时间前真实等待 100 ms。输出比例是 `toImage` 的参数。记录标为 `impeller: false`。每个解码长度均为宽 × 高 × 比例平方 × 4。

| ms | 比例 | 像素 | 透明度 > 0 | 最大透明度字节 | RGBA SHA-256 前缀 |
| --- | --- | --- | --- | --- | --- |
| 40 | 1 | 1440 | 28 | 97 | `cebda6c02f78` |
| 120 | 1 | 1440 | 1173 | 155 | `a6ecf25c3330` |
| 240 | 1 | 1440 | 1440 | 153 | `ec4a74c33277` |
| 400 | 1 | 1440 | 1440 | 90 | `9d46d0b6aaf6` |
| 560 | 1 | 1440 | 1440 | 24 | `efdb5458f74e` |
| 240 | 2 | 5760 | 5760 | 153 | `579363f59d7c` |

这 6 个观测无法覆盖大部分时间和比例组合。针对[涟漪模型](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/docs/en/source-model.md#L1995) 和[运动层](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/native-map/motion-sparkles.mjs#L84)，核对已有的[直接](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/ripple/tests.rs#L124)及[转换后](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/adapters/render-gpui/src/ripple/tests.rs#L195)比较标准。两者均未重跑。其他效果按含义检查[蒙版输入](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/rules/input/drawing.v1.json#L544)或[已执行图像记录](https://github.com/de-novo/dui/blob/86c9901a8bb63fa69140da01cb6b12eb95f15e31/docs/en/source-model.md#L853)。记录需要实际执行和全部输入。缺少运行结果时保持未解析或附理由的 `unrenderable`。跨后端一致性保留 `unverified`。

SDK 独立核对依据包括[数组访问](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/fragment_shader_test.dart#L507)、[交错采样器](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/fragment_shader_test.dart#L1413)、[错误键](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/fragment_shader_test.dart#L1431)及[滤镜布局](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/testing/dart/fragment_shader_test.dart#L1554)。这些是源码参考，本次未编译或执行着色器。
