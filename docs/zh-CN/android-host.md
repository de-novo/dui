[English](../en/android-host.md) | 简体中文 | [한국어](../ko/android-host.md)

# Android 构建产物与宿主证据

[屏幕发现](android-ui.md) · [渲染器](render-android.md) · [SDK 与库哈希](../evidence/android/entry/archives.tsv) · [#1495](https://github.com/de-novo/dui/issues/1495) · [Material 宿主清单](android-view-host.md) · [Compose 宿主输入](android-compose-host.md) · [Compose 帧证据](android-compose-observations.md)

**受限宿主上执行 Android 应用仍未验证。** 以 [`68fb2fd417b090eecbd9cf563bd56323a6cc83d4`](https://github.com/de-novo/dui/commit/68fb2fd417b090eecbd9cf563bd56323a6cc83d4) 为基线，选取项目的一个构建变体，从入口追踪到首个变化帧。默认路径不运行模拟器。本次未运行 Android 构建或运行时工具。

## 将构建与屏幕对应

2026-12-29 · 已复核 17 份[固定归档](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/reference/pins.json)。SDK 和源码包的 `source.properties` 显示 API 37.2、扩展 24，修订号分别为 2 和 1。14 个 [Compose](https://developer.android.com/jetpack/androidx/releases/compose) Android 模块为 1.13.1，[Material 3](https://developer.android.com/jetpack/androidx/releases/compose-material3) 为 1.5.0。另以 `supplement` 记录 15 个对应的源码 JAR 哈希。仓库固定值和新增源码哈希各有来源。以上均为参考输入。单独记录实际项目的编译器、[AGP 与 Gradle](https://developer.android.com/build/releases/gradle-plugin)、JDK、编译、最低和目标 SDK、解析后的模块图与锁文件。

| 层级 | 输入与产物 | 停止条件 |
| --- | --- | --- |
| [Gradle](https://developer.android.com/build/build-variants) | 记录[项目任务](https://developer.android.com/build/building-cmdline)、模块、产品风味维度、构建类型、源集、应用 ID 及合并后的启动器、别名、深层链接和主题。核对保存版本和所有生成输入。 | 调试清单可能覆盖主清单。构建失败或不完整时无法验证最近保存的状态。 |
| [AAPT2](https://developer.android.com/tools/aapt2) · [Views](https://developer.android.com/guide/topics/ui/declaring-layout) | 追踪编译资源从链接到包内 XML、资源表 ID、所选样式、可绘制对象及字符串。记录[限定符](https://developer.android.com/guide/topics/resources/providing-resources)、密度、语言区域、方向、夜间模式、窗口尺寸和字体缩放。跟踪加载、父布局参数和运行时赋值。 | 引用未解析、默认资源缺失或覆盖不明时保留待定值。代码创建的子项可能不在 XML 中。 |
| [AAR](https://developer.android.com/studio/projects/android-library) · Compose | 核对库清单、`classes.jar` 和存在的资源与原生输入。记录项目的官方 Kotlin 编译器及 Compose 插件。将 `setContent` 与实际组合、参数、已保存状态、主题及有序修饰符链关联。 | 库声明及生成的 JVM 方法无法确定当前分支。保留压缩工具产生的源码映射，独立观测重组。 |
| [APK](https://developer.android.com/studio/debug/apk-analyzer) · [AAB](https://developer.android.com/guide/app-bundle/app-bundle-format) | 对产物取哈希，核对清单、DEX、资源、素材和原生库。对应用包使用目标设备对应的 [APK 集](https://developer.android.com/tools/bundletool)及实际安装的基础包、功能包与配置拆分包。 | 仅凭 AAB 无法确定已安装内容。接受帧前核对获得焦点的 Activity、活动窗口、任务、显示设备和资源配置。 |

## 无模拟器时的观察范围

| 路径 | 可观察内容 | 缺少的证据 |
| --- | --- | --- |
| [Layout Editor](https://developer.android.com/studio/views/layout-editor) · [XML helper](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android.mjs#L212-L296) | 预览所选布局与配置。仓库辅助程序另行读取元素顺序、字节范围和声明值，并可接收[资源输入](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android-app.mjs)。 | 加载异常、自定义绘制、动态添加、服务结果与最终事件分发要分别观测。 |
| [Compose Preview](https://developer.android.com/develop/ui/compose/tooling/previews) | 检查指定参数与配置。将预览数据、检查模式、局部效果和交互状态记录为预览输入。 | 无法访问网络和文件，部分 `Context` API 受限。依赖缺失可能导致 `ViewModel` 无法创建。 |
| [Compose Preview Screenshot Testing](https://developer.android.com/studio/preview/compose-screenshot-testing) | 可选的宿主图像比较。文档列出的纯 Gradle 最低版本为 AGP 8.5.0 和 Kotlin 1.9.20。完整 IDE 集成为 AGP 9.0 和 Kotlin 2.2.10。两者均列出 JDK 17 和插件 0.0.1-alpha16 或以上版本。启用前复核项目。 | 实验性配置与基准图像要和常规映射分开。宿主图像一致仍无法验证输入、实际字体、无障碍及设备渲染。 |
| [Robolectric](https://developer.android.com/training/testing/local-tests/robolectric) | 项目已有测试可在 JVM 上检查资源及局部生命周期分支。记录其 SDK 配置和替代行为。 | 与官方渲染器及应用运行证据分开。缺失的原生、窗口或服务行为仍待核验。 |

## 既有宿主测量记录

[案例](../evidence/android/entry/cases.tsv)使用 `pack` 和 `key` 的组合。6 组共 1,279 行，仅按名称有 1,041 种。[宿主统计](../evidence/android/entry/hosts.tsv)还列出未计入案例的 147 个长度输入文件和 7 个绘制分组。帧列保留已存数字。`frame1x` 表示字段是否存在，`scenes` 列出已存主题，`sourceLabelSha256Prefix` 是来源标签哈希的前 16 位十六进制数字。相同标签不保证参数一致。

| 分组与数量 | 已记录的宿主 | 首次对比 |
| --- | --- | --- |
| `android-layouts` 35 · `android` 179 · `android-material` 319 · `android-material2` 224 | [Layoutlib 17.1.1](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android-host/setup.sh#L9-L35)，工具 32.5.3。[会话](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android-host/src/dui/host/Studio.java#L61-L81) API 37，[手机](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android-host/src/dui/host/Folder.java#L12-L37) 411 × 891 dp，`en-US`，无窗口装饰，[1× 和 2×](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android-host/src/dui/host/Host.java#L124-L141) 明暗主题。已存 Android 17 构建记录的 SDK 为 37.2。Material 分组标明 Material Components 1.14.0。 | `AV01` · [显式选中](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android-host/app/res/layout/switch_tint.xml#L1-L6)和[省略](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android-host/app/res/layout/switch_tint_off.xml#L1-L5)都记录为 47 × 27。比较实际选中状态、滑块、轨道、禁用着色、触摸区域和朗读值。空颜色数组无法证明着色。 |
| `compose-styles` 48 | [Android Compose 宿主](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/compose-android-host/src/main/kotlin/ComposePage.kt#L17-L65)构造生命周期与已保存状态所有者，使用 [Kotlin 2.5.0 和 JDK 21](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/compose-android-host/build.gradle.kts)。[类路径](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android-host/compose.txt#L10-L23)为 Compose 1.14.0-alpha01。用项目的稳定运行时复核。 | `AC03` · [文本动效](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/compose-android-host/src/main/kotlin/StyleCases.kt#L156-L162)记录 `Static` 为 67 × 20，`Animated` 为 68 × 20。固定字体、文本、行高、比例和方向。在判断宽度差之前先看字形前进量和基线。 |
| `compose` 474 | [桌面](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/compose-host/src/main/kotlin/Host.kt#L150-L187) `ImageComposeScene` 使用 [Compose Multiplatform 1.13.0](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/compose-host/build.gradle.kts)。浅色 474 项，深色 418 项。 | 缺少深色记录的 56 项保留待核验。独立比较 Android 文本、窗口标志、输入和系统界面。 |

## 基准捕获与误判防范

Android [计划分支](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/android.rs#L742-L818)可在没有 ADB 时完成。仅在准备好的设备或模拟器上显式选择捕获时使用 [ADB 渲染器](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/android.rs#L623-L703)。核对安装版本及前台包名。深层链接优先于 Activity，随后可以有按键事件，默认等待 200 ms。宽度为请求值。`resizeDevice` 为真时会改变显示大小。记录前后的物理尺寸、覆盖尺寸、密度、边衬和键盘。不要在使用中的个人设备上做此测试。

PNG 签名有效时，层级导出仍可能失败。捕获代码在失败时使用空 XML，依然可能返回 `ready` 和 `settled`。每项判断都需要非空且状态匹配的依据。[节点读取器](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui-core/src/android.rs#L629-L686)可能以 `content-desc` 替代空文本，过滤非正尺寸，并给 ID 附加出现次数。区分绘制的字符串和无障碍描述、复用标识和同级重排。

独立验证时收集应用自身的[生命周期](https://developer.android.com/guide/components/activities/activity-lifecycle)记录、[Espresso](https://developer.android.com/training/testing/espresso) View 断言或 [Compose 测试](https://developer.android.com/develop/ui/compose/testing)语义、[UI Automator](https://developer.android.com/training/testing/ui-automator)和同一时刻的截图。注明哪些检查共用来源。将文本、目标、几何、绘制顺序和状态变化与版本化模型及两端 GPUI 输出核对。把[配置变化](https://developer.android.com/guide/topics/resources/runtime-changes)及保存版本与全新运行复核。

<a id="column"></a>

## Android 渲染器分母核对

阅读旧版[渲染器报告](render-android.md)时参照[列对比](../evidence/android/entry/column.tsv)和[变化的 199 行](../evidence/android/entry/column-diff.tsv)。单元名称来自对应版本。它们无法衡量发现能力、实际 Android 功能或 GPUI 支持。

| 版本 | 总数 | 样式 | 已支持 | 缺少证据 | 未实现 | 平台缺失 |
| --- | --- | --- | --- | --- | --- | --- |
| [`00f120a41`](https://github.com/de-novo/dui/commit/00f120a41a40012edf0f9816ca8f140113efd0fa) | 1,453 | 1,428 | 217 | 1,236 | 0 | 0 |
| [`68fb2fd41`](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/rules/render/android.json) | 1,648 | 1,623 | 217 | 1,329 | 98 | 4 |

原有 1,453 个键的状态不变。支持的 217 项包括样式 211 项、`when` 5 项、`node.layer` 1 项。9 个角色和 10 个动效仍未支持。新增样式 195 项中 97 项缺少证据，98 项未实现。4 项 `baseline` 的原因改为 `platform-lacks`。

[预期值](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/adapters/render-android/fixtures/expectations.json)和对应的样例组件 ID 恰好覆盖原来的 1,453 个键。[检查程序](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/adapters/render-android/tools/check.py#L103-L126)仍要求 1,453 个派生键，并单独对照[派生集合](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/adapters/render-android/tools/cells.py#L114-L126)和该列。依赖新结果之前先统一生成过程、检查程序、样例和证明范围。本次未运行该检查程序或改写结论。
