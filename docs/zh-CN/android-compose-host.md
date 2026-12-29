[English](../en/android-compose-host.md) | 简体中文 | [한국어](../ko/android-compose-host.md)

# Compose UI · Android 宿主可检验哪些画面

[Android 宿主](android-host.md) · [Material Views](android-view-host.md) · [Compose](android-compose.md) · [SDK](android-compose-sdk.md) · [#1495](https://github.com/de-novo/dui/issues/1495) · [Compose 帧证据](android-compose-observations.md)

对 `AC03` 检查记录的控件和字体。对 `AC02` 先定位应用构建。[宿主](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/compose-android-host/src/main/kotlin/ComposePage.kt#L20-L65)自行构造内容，缺少生命周期所有者时恢复空的保存状态并提供已恢复运行的生命周期。[58 个库](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/compose.txt#L1-L58)中缺少[设置屏幕](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/fixtures/android-compose/src/main/java/sh/dui/fixture/SettingsActivity.kt#L26-L55)使用的 `activity-compose` 和 `material3-android`。重放此列表无法确定该活动的状态和像素。

2026-12-29 · [dui `26c6fe60389fa7884a05565451ca4b009087b67b`](https://github.com/de-novo/dui/commit/26c6fe60389fa7884a05565451ca4b009087b67b) · [`dui.tsv`](../evidence/android/compose-host/dui.tsv) · [`archives.tsv`](../evidence/android/compose-host/archives.tsv) · [`setup.tsv`](../evidence/android/compose-host/setup.tsv) · [`platform.tsv`](../evidence/android/compose-host/platform.tsv)

静态核对已有源码、归档和类文件。未运行应用、宿主、编译器、模拟器或仿真器。下述条件性故障是检验目标。运行时可达性、转换、绘制和独立比对仍**未经验证**。

## 判断交互前先检查第一次滚动

[`build-refs.tsv`](../evidence/android/compose-host/build-refs.tsv) · [`reads.tsv`](../evidence/android/compose-host/reads.tsv) · [`sources.tsv`](../evidence/android/compose-host/sources.tsv) · [`dispatcher.tsv`](../evidence/android/compose-host/dispatcher.tsv)

[宿主类](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/material-src/android/os/Build.java#L7-L29)提供 `SDK_INT`，缺少区分 SDK 次版本的 [`SDK_INT_FULL`](https://developer.android.com/reference/android/os/Build.VERSION#SDK_INT_FULL)。Layoutlib 中该字段属于另一个二进制名称 `android.os._Original_Build$VERSION`。库常量池中对 `Build` 和 `Build.VERSION` 的 310 个字段引用有 308 个匹配所提供的声明。其余 2 个对应 3 条 `getstatic` 指令。[Android 37.2 源码](../evidence/android/entry/archives.tsv)中 `src/android/os/Build.java` 第 456、1294–1300、1515–1534 行给出边界值。

| 路径与源码行 | 读取完整版本的条件 | 保留证据 |
| --- | --- | --- |
| `AndroidComposeView` · 3761 | 滚动变化时主 API ≥ 36，接下来判断是否达到 36.1。 | 调用前后的偏移、可见键、无障碍通知和视图树观察者。 |
| `AndroidComposeView` · 2942 | 非触摸模式下旋转导航，滚动轴 ≠ 0且主 API ≥ 37。与 37.1 比较。 | 分别比较轴值为 0 和触摸模式。记录焦点目标、阈值和事件消费。 |
| `BuildCompat.isAtLeastB_1` · 338 | 在主 API ≥ 36 调用时检查 36.1。 | 先确定真实调用者。仅此引用无法确定画面变化。 |

两份平台归档均记录 37.2。如果加载所提供的类且 JVM 解析该缺失字段，[字段解析](https://docs.oracle.com/javase/specs/jvms/se21/html/jvms-5.html#jvms-5.4.3.2)将以 `NoSuchFieldError` 失败。记录类来源、实际版本、首条失败指令和最后成功帧。区分首次绘制成功和滚动完成。

## 像素比对前核对输入

[`compiler.tsv`](../evidence/android/compose-host/compiler.tsv) · [`fixture.tsv`](../evidence/android/compose-host/fixture.tsv) · [`differences.tsv`](../evidence/android/compose-host/differences.tsv) · [`duplicates.tsv`](../evidence/android/compose-host/duplicates.tsv) · [`symbols.tsv`](../evidence/android/compose-host/symbols.tsv) · [`resource-refs.tsv`](../evidence/android/compose-host/resource-refs.tsv)

58 个库和包含两种本机选项的 13 个设置文件均与哈希匹配。一台宿主只计选中的本机文件。表引用的首个数据行为 2。归档清单和源码的行号从 1 开始。

| 边界 | 静态结果与待核验内容 |
| --- | --- |
| [Layoutlib](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/setup.sh#L8-L38) · [Studio](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/src/dui/host/Studio.java#L33-L53) | 17.1.1 与工具 32.5.3。选择匹配的本机目标。设置默认 `mac-arm`，Studio 在非 Mac 宿主上选 `linux`。各有 272 个文件，含 208 个字体文件的 268 个共同路径字节相同。各自独有的 4 个路径是本机库及其许可。输入相同不足以证明栅格化相同。 |
| [Libraries](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/libraries.mjs#L79-L100) · [AAR](https://developer.android.com/studio/projects/android-library) | 44 个 AAR 和 14 个 JAR 含 10427 个普通类条目，其中公开 7571 个。排除模块描述符和多版本元数据。使用 14 个直接 JAR 及每个 AAR 的主类归档。另记 15 个静态检查归档、检查器归档及 `graphics-path` 的 4 个本机文件。存在不等于已加载。 |
| [Classpath](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-controls.mjs#L74-L129) | 在加入生成类前与 9 个所选设置 JAR 比较。43435 个不同类路径中有 58 个出现两次。57 个注解类字节相同。`ListenableFuture` 的公开签名相同但字节不同。判断冲突前确认实际加载的类。 |
| [Kotlin](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/compose-android-host/build.gradle.kts#L4-L24) · [Gradle](https://docs.gradle.org/current/userguide/dependency_locking.html) | 项目选择 Kotlin 和 Compose 插件 2.5.0、JDK 21。20 个锁定坐标中有 3 个也出现在库清单中。按配置比对标准库 2.5.0 / 2.2.20、协程 1.8.0 / 1.9.0、注解 13.0 / 23.0.0。启动路径滤去设置用标准库 2.2.10。分别核验编译路径与进程路径。 |
| [Fixture](../evidence/android/trials/modules.tsv) · [SDK](../evidence/android/compose/modules.tsv) | 宿主的 14 个 Compose 1.14.0-alpha01 归档中，10 个与已有 SDK 哈希一致。对照 19 个样例引用中的 13 个共有模块。样例的 34363 个与宿主的 35102 个公开成员键中，33935 个匹配。按二进制所有者、成员种类、名称与描述符检查宿主独有的 1167 个和样例独有的 428 个，包含合成键。不匹配可能源于描述符变化。其他 6 个样例引用在该清单中缺少相应模块。 |
| `R.txt` | 427 个符号覆盖 264 个不同的类型与名称对。另保留 19 个数组和 120 个索引。289 个常量池引用的所有者、字段和描述符均匹配。5 个跨模块引用涉及已消耗的边衬、生命周期和保存状态。需在原屏幕上核验生效的资源 ID、所有者及所选配置。 |

## 首批待采集的观测

[宿主记录](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/src/dui/host/Host.java#L59-L111)将所给树与几何及部件信息关联。[硬件标记](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/src/dui/host/Studio.java#L85-L92)由宿主设置。单独留存真实绘制输出。[预览](https://developer.android.com/develop/ui/compose/tooling/previews)和[截图测试](https://developer.android.com/develop/ui/compose/tooling/screenshot-testing)可以在无模拟器时提供隔离控件。独立[应用测试](https://developer.android.com/develop/ui/compose/testing)在默认路径外使用设备或明确选择的模拟器。

| 用例 | 观测与比对 |
| --- | --- |
| CH01 | 在新页面重复同一文本控件两次，再复用根节点。跟踪生命周期所有者及 `dispatcher.tsv` 中的两个字段。若第二次效果缺失，先检查时钟与回调，再判断文字未更新是否因转换所致。 |
| CH02 | 固定字体文件，分别改变显示密度与字体缩放，再切换主题。比较行数、字形前进宽度、缩放边界和前景色。使用应用后备字体复查。 |
| CH03 | 在真实可滚动屏幕上比较静止、首次消耗滚动和取消手势。记录上述条件读取、边界及后续可达操作。若宿主没有相应用例，保留未确定状态。 |
| CH04 | 在 `AC02` 分别及一起比较两个开关。重建后重复。将应用初始状态和恢复状态与新宿主及复用所有者的结果对照。应用跟踪、模型事实、GPUI 绘制和原生参照各自保存。 |
