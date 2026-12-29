[English](../en/android-ui.md) | 简体中文 | [한국어](../ko/android-ui.md)

# Android 屏幕分析

[清单](platform-inventory.md) · [构建产物与宿主](android-host.md) · [可选 Android 渲染器](render-android.md) · [模型输入](android-inputs.md) · [控件](android-controls.md) · [Views SDK](android-sdk.md) · [View 场景](android-views.md) · [Compose SDK](android-compose-sdk.md) · [Compose 场景](android-compose.md) · [Material 与 AndroidX](android-libraries.md) · [实际项目对照](android-projects.md) · [演示候选](android-demos.md)

[v0.0.5](https://github.com/de-novo/dui/issues/2243) 在比较像素前先识别 Activity 实例、窗口和当前可见 UI 的所有者。一个 Activity 可包含 View 层级、多个 Compose 根或两者。清单路由本身无法确定可见屏幕。基线 [`68fb2fd417b090eecbd9cf563bd56323a6cc83d4`](https://github.com/de-novo/dui/commit/68fb2fd417b090eecbd9cf563bd56323a6cc83d4)，审查于 2026-12-29。[dui 来源哈希](../evidence/android/entry/dui.tsv)。本次未构建或运行模拟器和设备。

## CLI 的选择路径

追踪未指定运行目标的 `dui map PROJECT`。记录根目录、配置与选中的适配器，依次核对下列分支。

| 阶段 | 代码路径 | 验证边界 |
| --- | --- | --- |
| 1 · [`target`](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/native_map.rs#L26-L74) | 在[最初的框架分支](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/screen_map.rs#L24-L105)之后，字符串 `host`、`path` 或 `surface` 会跳过原生选择器。否则优先检查 `appRoot` 中匹配的 JavaScript 包、`pubspec.yaml` 和 Swift 项目，再检查项目的 `sourcePreviews`。 | 其他技术栈的 Android 子目录可能走另一条发现路径。检查返回的归档。 |
| 2 · [`classify_map_surface`](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui-core/src/surface.rs#L104-L151) | 前面的路径没有返回时，显式 `host` 优先。`surface` 可选 `android` 或 `android-mobile`。自动检测先处理 Next、静态 HTML、Vite 或 `package.json`，再判断 Android 清单。省略[移动宽度](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/surface.rs#L61-L146)时为 `[390]`。 | 核对选中的 Android 模块。声明宽度无法证明设备视口、密度或实际边衬。 |
| 3 · [`AndroidManifest.xml`](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/android.rs#L37-L74) | 检查根目录、`src/main` 以及符合条件的直接子目录中的 `src/main`。对路径排序，跳过隐藏、构建、测试和符号链接子目录。[读取](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui-core/src/android.rs#L193-L275)有静态名称的 Activity。禁用或动态声明可能留下限制说明。 | 分别核对别名、深层模块、变种、占位符、库、拆分模块和所选[合并清单](https://developer.android.com/build/manage-manifests)。 |
| 4 · [`android-manifest`](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/android.rs#L246-L407) | [收集器](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/android.rs#L113-L190)使用配置或 [Gradle](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui-core/src/android.rs#L374-L392) 的包信息补缺。Gradle 扫描优先取带引号的 `applicationId`，其次为 `namespace`。按组件、类名与原名称去重。核对指定路由、启动项、其他 Activity、[来源和限制](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/android.rs#L410-L453)。 | [计划测试](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/android.rs#L866-L924)预期 `/MainActivity` 和 `/SettingsActivity`，计划 2 项、捕获 0 项、验证 0 项。[缓存列表](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/android.rs#L519-L570)上限为 500 个文件。将边界外的编辑与全新运行对比。 |

## 两个开关与不同的输入

[Kotlin 预览样例](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/fixtures/source-preview/Settings.kt#L1-L17)和 [Android 应用样例](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/fixtures/android-compose/src/main/java/sh/dui/fixture/SettingsActivity.kt#L26-L55)都显示 Notifications 和 Reminders。两者互换会改变首帧。

| 案例 | 初值与首次点击预期 | 证据边界 |
| --- | --- | --- |
| `AC01` · [`sourcePreviews`](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/native_map/previews.rs#L110-L163) | [Kotlin 2](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/source-preview.mts#L62-L95) 将入口和本地基础组件一起编译。[布尔槽](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/adapters/source-preview/kotlin/Runtime.kt#L14-L47)从 `false / true` 开始。点击首个开关，预期 `true / true` 且状态文本改变。 | [辅助程序](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/source-preview.mts#L155-L197)最多检查 32 个状态，每帧 16 个开关，单次观测调用限时 10 秒。[就绪](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/check-source-preview-map.mts#L28-L71)时捕获数仍可为 0。无法据此确认 Android 组合、布局或设备输入。 |
| `AC02` · [`SettingsActivity`](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/fixtures/android-compose/src/main/AndroidManifest.xml) | [`/settings`](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/fixtures/android-compose/dui.json#L1-L7)选定 Activity。每行的 `remember` 状态从 `false / false` 开始。点击第一个，预期 `true / false`。核对各标签与说明、安全绘制边距和行内 16 dp 间距。 | 此处没有对应状态行。单独检查重建。[应用构建](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/fixtures/android-compose/build.gradle.kts)固定了 2026.11.01 BOM。确认交互前需要实际帧和语义信息。 |

`AC02` 应点击开关本身。另用行点击作为反例。区分导入图片、截屏、UI Automator 节点、模型属性和独立验证的查看器输出。
