[English](../en/android-compose-observations.md) | 简体中文 | [한국어](../ko/android-compose-observations.md)

# Android Compose · 已存帧能说明什么

[Compose](android-compose.md) · [宿主输入](android-compose-host.md) · [模型](mobile-model.md) · [界面重现优先级](roadmap.md#visual-priority)

**从项目符号间距开始。** `cases.tsv` 第 4 行与第 50 行都是 `style.bullets_default`。前者是常规用例，后者是保留浅色图像的独立对照。在 `groups.tsv` 第 2 行固定直径为 0.25 em，比较第 50、56、60 行。只有内边距变为 0.25 em、0.5 em 和 0。核对标记边缘和两行文字的起点。每个倍率下这 3 个对照的外框尺寸相同。

[`cases.tsv`](../evidence/android/compose-observations/cases.tsv) · [`nodes.tsv`](../evidence/android/compose-observations/nodes.tsv) · [`facts.tsv`](../evidence/android/compose-observations/facts.tsv) · [`theme.tsv`](../evidence/android/compose-observations/theme.tsv) · [`groups.tsv`](../evidence/android/compose-observations/groups.tsv)

## 哪些事实来自宿主

[dui `7b37090318ef917400ed11a9585b4f8324a834e1`](https://github.com/de-novo/dui/commit/7b37090318ef917400ed11a9585b4f8324a834e1) · [`dui.tsv`](../evidence/android/compose-observations/dui.tsv) · [ComposeCases](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/ComposePage.kt#L57-L65) · [LengthCases](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/LengthCases.kt#L28-L78) · [StyleCases](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/StyleCases.kt#L47-L55) · [TextCases](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/TextCases.kt#L19-L49) · [LightCases](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/LightCases.kt#L59-L98)

[常规目录](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/rules/controls/measured/compose-styles.v1.json)有 48 个用例，[对照文件](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/.github/pr-evidence/compose-style-controls/native/facts-0.json)有 39 个。只有 `style.bullets_default` 和 `style.text_background_border` 重叠。除 `scenes` 外字段一致。每个 ID 都保留两份记录。两份资料均使用 Android 17、SDK 37.2、构建 `CLR4.261002.059`，宿主尺寸为 411 × 891。[类路径](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/android-host/compose.txt#L10-L23)采用 Compose 1.14.0-alpha01，需核对项目实际选用的依赖。

| 字段 | 常规目录 | 对照 | 解读方式 |
| --- | --- | --- | --- |
| `tree` | 131 / 362 | 144 / 451 | 与可组合项一并编写的节点数与事实数。把参数与子项顺序同模型输出对比。 |
| `parts` | 3 / 0 | 3 / 0 | 每个用例只有边界相同的 `Room` → `ComposeView` → `AndroidComposeView`，标签数为 0。内部位置、语义和操作须另行观测。 |
| `states` | 1 | 0 | 只有光标请求 `focused`。核对实际焦点、选区和键盘影响。空列表不能排除其他状态。 |
| `scenes` | 96 | 78 | 浅色与深色条目的颜色列表均为空。常规目录中的 `measured` 是空对象，对照中省略了该字段。两份资料的 34 个主题键在两种模式下取值均不同。主题值无法定位实际绘制的像素。 |
| `frame1x` | 11 | 30 | [宿主](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/android-host/src/dui/host/Host.java#L58-L111)以 dp 保存首个 2 倍帧，1 倍尺寸不同时另存。每个 ID 只有一个位置。这两个字段都未按主题分别存储矩形。 |

## 合看裁剪图与比较记录

[`images.tsv`](../evidence/android/compose-observations/images.tsv) · [`originals.tsv`](../evidence/android/compose-observations/originals.tsv) · [`fonts.tsv`](../evidence/android/compose-observations/fonts.tsv) · [`comparisons.tsv`](../evidence/android/compose-observations/comparisons.tsv) · [Case.java](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/android-host/src/dui/host/Case.java#L79-L85) · [Compare](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/.github/pr-evidence/compose-style-controls/compare.mjs#L46-L81) · [Limits](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/adapters/render-gpui/scripts/compare-platform-pictures.mjs#L782-L784) · [Verdict](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/adapters/render-gpui/scripts/compare-platform-pictures.mjs#L645-L655)

浅色 Android PNG 共 78 张，都是控件裁剪图。1 倍时优先使用已有的 `frame1x`，其他情况用 `geometry.frame`。每边增加 8 dp 后乘以倍率，全部 78 张均与文件尺寸相符。用例 50 得到 102 × 68 与 206 × 136 像素。2 个共有 ID 的原始清单记录了 16 个哈希，这里有 4 个文件的名称和哈希匹配，其余 12 个缺少文件内容。列出的 3 个字体中，仅有 1 个能在这里比对字节。

每张裁剪图在 390 × 844 和 1440 × 920 下重复使用，只有 GPUI 变更视口。156 次比较中有 124 次差异计数为 0，24 次计数为 1–3 也判为 `equal`。计入差异的默认上限为 8，文字另有规则，判定还可能降低。其余 8 次为 `near`。保留的 12 张 GPUI 全视口图仅涉及用例 50、51、76。此次没有重新比对像素。

**跟踪用例 66。** 固定字体、起始侧背景扩展 7 dp 时，记录的高度在 1 倍下为 72 dp，在 2 倍下为 100 dp。图像表第 34、35 行是 182 × 88 和 364 × 232。比较表第 26、65、104、143 行在两种宽度下都记录 9 和 27 个差异。归因于间距前先核对换行。其余差异均在 2 倍下，设备字体起始侧 24 个，固定字体顶部 19 个。

## 从数值追踪到判定依据

[`opportunities.tsv`](../evidence/android/compose-observations/opportunities.tsv) · [`failures.tsv`](../evidence/android/compose-observations/failures.tsv) · [`replay.tsv`](../evidence/android/compose-observations/replay.tsv) · [`forms.tsv`](../evidence/android/compose-observations/forms.tsv) · [`clamp.tsv`](../evidence/android/compose-observations/clamp.tsv) · [`ledger.tsv`](../evidence/android/compose-observations/ledger.tsv) · [Series](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/.github/pr-evidence/compose-style-controls/controls.mjs#L141-L156) · [Replay](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/.github/pr-evidence/compose-style-controls/results/replay.json) · [GPUI](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/rules/render/gpui.json)

17 组各有原值、修改值与 0。每组仅移除表中参数后，编写的树完全相同。2 种尺寸与 2 个倍率共有 68 次尝试。原始报告记录了 48 个评分与 20 次组级失败。其中有 8 次接近、10 次自然行高不符、2 次未达可见性要求。另有 43 次单独表达形式的失败，其中 6 次涉及在其他系列完成的项。两种结果都要保留。

存储的 417 行涵盖 101 种形式，只有 92 种在同一系列具备全部 4 种组合。包括标记间距 32 种、直径 20 种和背景扩展的 4 个边各 10 种。扩展结果均来自 20 sp 单词与 5 dp 修改值。其余 9 种仅部分通过，5 种没有成功记录。`listMarkerSize` 的 `vw` 在第 154、235、334、370 行分属 2 个系列，缺少 390 × 844 的 1 倍记录。判断 `clamp` 分支前，另查 8 组共 48 次操作数互异的试验。

[判定记录](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/adapters/render-gpui/fixtures/platform-verdicts.json)中的 190 条深色记录指向 24 个常规用例。有 30 条直接记录、150 条等价记录和 10 条无可见变化。另有 92 条浅色等价记录。用 `fixture` 核对 GPUI 列的证据来源。`lineHeightMode` 的 `inherit` 和 `token` 指向 Android 布局。`fontSynthesisStyle` 与 `fontSynthesisWeight` 的 `auto` 在此次 Compose 比较中没有效果，但另有其他依据。保留 14 种未完成形式的原有判定。

## 待执行的界面对比

按 `cases.tsv` 的行号查找。先固定内容、宽度、方向和字体。再分别切换主题、改变字体缩放后重复。保留应用初始状态及到达每帧的操作。

| ID | 行 | 变更与独立核对 |
| --- | --- | --- |
| CO01 | 48–49 | [文字运动](https://developer.android.com/reference/kotlin/androidx/compose/ui/text/style/TextMotion) · 比较 2 倍下的宽度 68 与 67 dp。1 倍下静态宽度为 66。移动文字时核对字形前进宽度、基线及像素对齐。 |
| CO02 | 29–40 | 14 sp 下比较 4 种模式的裁剪与保留。`Tight` 的记录高度为 58 和 63 dp。23 sp 仅有保留间距的用例。逐行检查大字号片段前后。 |
| CO03 | 8–11 | 仅有正体时请求字重 900 的斜体。4 种合成设置在 2 倍下均记录 83.5 × 30 dp。检查实际字体与笔画后再判断粗细和倾斜。 |
| CO04 | 6 | [光标](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/StyleCases.kt#L164-L180) · 关闭闪烁并在启动时请求焦点。比较初始无焦点、点击、选中、失焦和恢复。用 `caretColor` 核对可见光标，另查无障碍焦点。 |
| CO05 | 7 | [FlowRow](https://developer.android.com/develop/ui/compose/layouts/flow) · 宽 120 dp、5 个子项且每行最多 2 个时预计 3 行。用子项位置核实。把宽度从 44 减至 43 dp，检查前两个子项的换行。 |
| CO06 | 41 | 90 × 40 dp 上的 30% 圆角按短边预计为 12 dp。交换宽高后对比轮廓、裁剪和命中区。 |
| CO07 | 2–3 | 两种模糊都记录为 96 × 76 dp。轴向与端点半径同时变化。先统一半径，再分别调整方向和裁剪。 |
| CO08 | 12–28 | 17 个光照帧均为 90 × 50 dp。固定点光源与表面后比较混合方式。再分别改变起伏与材质，单独测量高光与阴影。 |
| CO09 | 4–5, 50–61 | [项目符号](https://developer.android.com/reference/kotlin/androidx/compose/ui/text/Bullet) · 第 4 和 5 行同时改变间距与直径。用三组取值拆开检查。分别比较零间距、零直径与省略属性。 |
| CO10 | 42–47, 62–88 | 比较带边框的单行与折行文字。输入为 `left` 与 `right`，判定项用 `Start` 和 `End`。改变方向并核对绘制边后再推广该映射。 |

## 表格读法

文件与行引用把表头计为第 1 行。索引从 0 开始。`file` 是[宿主](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/scripts/platforms/compose-android-host/src/main/kotlin/ComposePage.kt)中的 Kotlin 文件名。`arguments` 保留嵌套单位。`textLength` 和 `valueLength` 为 Unicode 码点数。图像路径相对于[采集目录](https://github.com/de-novo/dui/blob/7b37090318ef917400ed11a9585b4f8324a834e1/.github/pr-evidence/compose-style-controls/README.md)。`replay.tsv` 中长度乘以 `basis` 得到逻辑像素。初始 `clamp` 表达式的各操作数相同，另一次试验则不同。短横线表示缺失或不适用。没有记录 1 倍差异不代表另有截图。

针对实际应用，独立取得[语义](https://developer.android.com/develop/ui/compose/testing/semantics)与[同步帧](https://developer.android.com/develop/ui/compose/testing/synchronization)。对照初始及变化后画面，检查所选状态、模型值、共享布局与两个查看器的输出。分开记录转换缺失与绘制限制。本次仅核对已有文件，应用执行、独立画面对比与回归仍未验证。
