[English](../en/android-view-host.md) | 简体中文 | [한국어](../ko/android-view-host.md)

# Android Views · Material 宿主输入

[宿主限制](android-host.md) · [既有库样本](android-libraries.md) · [调用顺序](android-view-calls.md) · [XML 使用方](android-attribute-owners.md) · [Compose 宿主输入](android-compose-host.md)

**比较控件前先检查 Material 归档。** 2026-12-29 对宿主为第 45 行选择的地址直接发送 GET，收到 HTTP 404。Google Maven 的 `material-1.14.0.aar` 与固定摘要相符。若无缓存文件，所查加载器遇此响应将停止。若命中相同字节的缓存则跳过请求。宿主准备、构建、执行和所有界面结果均未验证。

[dui `a750f2a0bd805cefe2f6dad3735af176dda9bc17`](https://github.com/de-novo/dui/commit/a750f2a0bd805cefe2f6dad3735af176dda9bc17) · [`material.txt`](https://github.com/de-novo/dui/blob/a750f2a0bd805cefe2f6dad3735af176dda9bc17/scripts/platforms/android-host/material.txt) · [`libraries.mjs`](https://github.com/de-novo/dui/blob/a750f2a0bd805cefe2f6dad3735af176dda9bc17/scripts/platforms/android-host/libraries.mjs#L18-L31) · [Google Maven](https://developer.android.com/build/remote-repositories) · [Material 1.14.0](https://github.com/material-components/material-components-android/releases/tag/1.14.0)

[`artifacts.tsv`](../evidence/android/view-host/artifacts.tsv) · [`archives.tsv`](../evidence/android/view-host/archives.tsv) · [`dui.tsv`](../evidence/android/view-host/dui.tsv)

对照 46 项清单的 `pinLine` 与 `sha256`。`receipt` 标识检查的归档，`hostUrl` 是下载逻辑选择的地址。`hostProbe=same` 表示地址相同。第 45 和 46 行地址不同。分别对各地址比较 `curl -sSL -o /dev/null -w "%{http_code}" URL` 的结果，成功下载后核对固定摘要。第 46 行协程归档返回 200，字节一致。HTTP 结果会变化。区分下载缺失与控件对照失败。

## 补充归档的影响

| 固定范围 | 类 | JVM 公开 | `View` | `LayoutParams` | `R.txt` | `attr` | `styleable` | 槽位 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [17](android-libraries.md) | 3378 | 1511 | 150 | 18 | 9767 | 1566 | 205 | 2325 |
| 29 | 1836 | 1241 | 0 | 0 | 136 | 12 | 5 | 33 |
| 46 | 5214 | 2752 | 150 | 18 | 9903 | 1578 | 210 | 2358 |

38 个 AAR 和 8 个 JAR 的摘要均一致。统计顶层 JAR 及每个 AAR 的 `classes.jar`。以完整二进制名搜索，并沿父类追至固定的 Android 37.2 SDK。此范围内没有重复类。全部 168 个公开视图或参数候选已列于[既有表](../evidence/android/libraries/views.tsv)。JVM 公开标志并不保证面向应用的 API。补充归档仍会影响测量、状态与运动。

[`recovered.tsv`](../evidence/android/view-host/recovered.tsv) · [`stdlib.tsv`](../evidence/android/view-host/stdlib.tsv) · [`nested.tsv`](../evidence/android/view-host/nested.tsv) · [`emoji.tsv`](../evidence/android/view-host/emoji.tsv)

复查[缺失父类](../evidence/android/libraries/open-bases.tsv)。固定版 10 行中八行通往 `constraintlayout-core` 1.1.1，一行通往 `versionedparcelable` 1.1.1，一行需要 [`kotlin-stdlib` 2.2.10](https://github.com/de-novo/dui/blob/a750f2a0bd805cefe2f6dad3735af176dda9bc17/scripts/platforms/android-host/setup.sh#L31)。全部 46 项中有 141 条公开继承路径指向清单之外的 10 个 Kotlin 类型。加入此标准库后这些父类链均可追溯。接口、方法依赖、类加载和项目版本选择仍需单独核对。

比较版 18 行仅采用相应发布物的依赖证据。POM 指向 [ConstraintLayout](https://developer.android.com/jetpack/androidx/releases/constraintlayout) 核心 1.1.2、Kotlin 2.2.20、VersionedParcelable 1.1.1 和 NavigationEvent 1.0.0。最后一个模块跟踪 Android 运行变体。全部目标均已找到。这些归档不计入宿主固定数。

[类路径列表](https://github.com/de-novo/dui/blob/a750f2a0bd805cefe2f6dad3735af176dda9bc17/scripts/platforms/android-controls.mjs#L69-L81) 使用直接 JAR 与 `classes.jar`。AAR 内还有 6 个 lint 归档及 `emoji2/libs/repackaged.jar`。后者含 49 个类文件。Emoji2 主归档中有四个类引用其中的 `MetadataList` 二进制名。列表构造未包含此嵌套路径。在归因于字体之前，核对其他类路径是否提供该类以及加载是否到达此处。尚未观察到缺类错误。

## 按名称追踪资源

[`loader-slots.tsv`](../evidence/android/view-host/loader-slots.tsv) · [`other-resources.tsv`](../evidence/android/view-host/other-resources.tsv) · [`slots.tsv`](../evidence/android/libraries/slots.tsv) · [`R.java`](https://github.com/de-novo/dui/blob/a750f2a0bd805cefe2f6dad3735af176dda9bc17/scripts/platforms/android-host/libraries.mjs#L66-L73)

补充归档增加 136 行符号。[Loader](https://developer.android.com/jetpack/androidx/releases/loader) 的非样式数组条目有 93 个重复且无本地值 XML。12 个属性名在原样本中已有，名称去重后仍为 1,451 个。其余 5 个条目为 4 个所有者或父级 ID 和启动字符串。区分 5 个数组声明与 33 个索引槽位。`priorRows` 指向原表从 1 起含表头的实际行。

按声明模块、组、命名空间及名称匹配。21 个框架槽位和 8 个库槽位与 Core 的本地索引一致。`FontFamily` 中 Loader 的 2–5 对应 Core 的 3–6，因为 Core 的 2 是 `fontProviderFallbackQuery`。分别核对获取策略、超时、包与查询。更改本地字体并允许回退，再对照实际构建资源表检查所选字体、行高和最终换行。仅凭数组偏移无法确认生效值。

## 下次构建的界面检查

[`sources.tsv`](../evidence/android/view-host/sources.tsv)

检查了 12 个补充模块的 15 个源文件中 23 个范围。其他依赖在屏幕需要之前仅保留为上下文。每行记录构建、初态、操作、还原与首个差异帧。分别用大字号与主题变化重试。在相同输入和时间下对照模型、两种渲染器与独立基准。

| 用例 | 分支与首个可观察差异 |
| --- | --- |
| `AH01` · [Core](https://developer.android.com/jetpack/androidx/releases/core) | 在三行的中间行依次设置 `isVisible=false`、`isInvisible=true`，对应 `GONE`、`INVISIBLE`。比较下方行的位置、焦点和动作。恢复可见性，用 `updateLayoutParams` 更改边距，核对父级是否接收到重新赋值。 |
| `AH02` · `ViewTree` | 先提供分离的父级标签，再挂接实际父级。Core 辅助方法把前者作为回退。固定版的状态查找沿视图父级遍历。记录重建前后的实际注册所有者、字段值与选区。仅有标签无法证明恢复。 |
| `AH03` · `CursorAdapter` | 绑定并复用，返回空结果再恢复数据。`swapCursor` 替换时返回原游标，`changeCursor` 关闭旧游标。复用同一游标可能返回 `null`。分别比较回调、已绑定行标识、焦点和空状态。 |
| `AH04` · `ConstraintWidget` | 固定两端锚点。在默认偏置 0.5 下比较展开、包裹、百分比与比例。移除一个锚点并反转方向。映射几何前比较实际求解边界。区分已求解的比例标志与请求模式。 |
| `AH05` · [SpringForce](https://developer.android.com/jetpack/androidx/releases/dynamicanimation) | 初始刚度为 1500，阻尼比为 0.5。刚度必须大于 0。阻尼比允许 0，拒绝负值。检查中点与中断。独立的查表插值器把 0 和 1 及其外侧的输入映射到端点。不要据此限制弹簧。 |
| `AH06` · [RoundedPolygon](https://developer.android.com/jetpack/androidx/releases/graphics) | 从 3 个顶点开始。分别测试奇数个坐标、少于 6 个坐标及圆角列表长度不符。对有效的形状对，在进度 0、0.5 和 1 双向比较三次曲线几何与裁剪。 |
| `AH07` · [Emoji2](https://developer.android.com/jetpack/androidx/releases/emoji2) | 在换行边界放入一个序列。比较默认上限 `Integer.MAX_VALUE` 与 0、1。负数上限会被拒绝。延迟初始化、移除过滤器或分离编辑框。实际替换后再比较由字体度量决定的区间宽度、选区与换行。 |
