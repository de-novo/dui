[English](../en/android-sdk.md) | 简体中文 | [한국어](../ko/android-sdk.md)

# Android Views 与 XML · SDK 清单

[屏幕](android-ui.md) · [View 场景](android-views.md) · [模型输入](android-inputs.md) · [控件绑定](android-controls.md) · [属性使用方](android-attribute-owners.md) · [程序调用](android-view-calls.md)

在 [`1232aca5cf56483d1d358603b933c987cc89561f`](https://github.com/de-novo/dui/commit/1232aca5cf56483d1d358603b933c987cc89561f)，1,567 个公开 [`R.attr`](https://developer.android.com/reference/android/R.attr) 字段中，有 660 个精确匹配输入路径。其余 907 个中，438 个在其他规则中有线索。先确认实际屏幕上的所有者。即使同名，含义也可能因父级或资源而异。所有拟议的屏幕检查均未验证。

## 复核对照结果

审查日期为 2026-12-29。在[固定的 Google 归档](../evidence/android/entry/archives.tsv)中查找平台 `37.2-r2` 和源码 `37.2-r1`。逐一检查 SHA-256 后以 `unzip -p` 读取条目。行号从 1 开始。读取 `android.jar` 的公开声明、常量值和 JVM 描述符，不运行桩代码。具备 JDK 时可用 `javap -public -constants -s -classpath android.jar 'android.R$attr'` 独立复核。此次只读取了归档和类数据。

[`sources.tsv`](../evidence/android/sdk/sources.tsv) · [`references.tsv`](../evidence/android/sdk/references.tsv) · [`dui.tsv`](../evidence/android/sdk/dui.tsv)

表中可查到 8 个 SDK 文件、47 个 Java 源文件、59 条场景依据和 8 项 dui 输入。源码归档缺少 `ViewGroup.java`、`Configuration.java`、`WindowManager.java` 等文件。此时应核对公开 API、XML 及观测到的父级或窗口值。缺少文件不能推断类不存在。

## 判定公开名称

[`attributes.tsv`](../evidence/android/sdk/attributes.tsv) · [`owners.tsv`](../evidence/android/sdk/owners.tsv) · [`options.tsv`](../evidence/android/sdk/options.tsv) · [`groups.tsv`](../evidence/android/sdk/groups.tsv)

| 对照 | 结果 | 解读 |
| --- | --- | --- |
| `public-final.xml` | 1,601 | 仅计带有独立 ID 的 `type=attr` 显式 `public` 条目。保留原始十六进制。每项均在 XML 中出现。 |
| `android/R$attr` · `api-versions.xml` | 1,567 | 公开整数字段与版本记录集合相同。数值 ID 均与 XML 一致。6 个字符串仅前导零不同。83 个弃用项中，36 个有路径，47 个无路径。 |
| `xml-only` | 34 | 包含 `embeddedViewTheme` 等没有发布为公开字段的 XML 名称。排除在公开分母之外。 |
| `staging-final` · `staging` | 150 + 4 | 单独保留组起始 ID。已定稿组有 130 个不同名称。4 个暂存名称均未出现在本版公开字段中。不能将组内出现次数累加到显式 ID。 |
| `attrs.xml` · `attrs_manifest.xml` · `attrs_car.xml` | 1,911 + 608 + 0 | 先按显式名称关联。2,519 次出现中，重复的**名称**有 428 个，其中 425 个是公开字段。保留文件、行、外层 `declare-styleable` 和局部格式。短横线可表示引用或未指定字段。 |
| `enum` · `flag` | 829 + 363 | 按 `attr`、文件和属性行关联。169 个名称有选项，公开字段分别占 829 和 357 个选项。保留符号别名和重叠掩码。仅在使用方 API 允许时组合标志。 |

SDK 在 `37.0` 新增 9 个字段，在 `37.2` 新增 7 个。保留次版本号。相关界面出现时，核对输入子类型的 `shortLabel`、主题的 `actionModeLookUpDrawable` 和窗口或主题的 `backgroundDimColor`。此处仅最后一项有样式路径。`R.attr.state` 属于 `AndroidManifestMemoryBudget`。前台、可感知和后台的值分别为 100、200、300。不能据此判断开关是否选中。

## 按所有者核对规则

[`patterns.tsv`](../evidence/android/sdk/patterns.tsv) · [`probes.tsv`](../evidence/android/sdk/probes.tsv)

将 `path` 关联到 [661 个登记路径](../evidence/android/model/views/paths.tsv)。660 个属性路径中，427 个有模型目标，120 个为组合，105 个给出原因，8 个定义或别名没有目标。余下的 `android.widget.TextView.setMinimumFontMetrics` 是 API 35 引入且有目标的方法。合计 428 个路径有目标。

其余 907 个名称的全部线索保存在 `otherClues`，按下表顺序仅计首次命中。`screen` 至少有一个所有者关联到场景。`gated` 在本次审查中只有清单或设备元数据，实际屏幕依赖时再检查。这是本次审查的范围选择。

| `firstMatch` | `screen` | `gated` | 复核方法 |
| --- | --- | --- | --- |
| `literal` | 201 | 3 | 精确匹配 `content`、`content/android-parts` 或 `motion-inputs`。保留表及从零开始的行号。`value` 有多种候选处理方式。 |
| `token` | 115 | 0 | 在 `native-surroundings` 或 `native-values/android` 的 Android 部分查找精确 `R.attr` 标记。可能出现在主题内。 |
| `name` | 28 | 0 | 匹配共享或类参数、内容类型或种类键。核对完整类名。菜单项和复合按钮的 `checked` 可有不同所有者。 |
| `pattern` | 76 | 15 | 区分大小写，将条目中的 `*` 用于全名匹配。`state_*` 可命中 `state_checked`。按所有者解决重叠。 |
| `no-hint` | 250 | 219 | 此次对照未找到线索。先查 `labelFor` 和 `onClick` 等标签关系与操作目标。独立核实源码提取、运行时事件和语义。 |

246 条记录包括 222 个字面条目和 24 个模式。每条至少匹配一个公开名称。仅凭规则说明、通配符或同名设置方法不能确定值。1,330 个屏幕候选包含全部 660 个登记名称。其余 237 个公开名称按条件暂缓。同一名称可跨场景重复，勿将场景总数相加估计覆盖率。

## 类、继承与重载

[`classes.tsv`](../evidence/android/sdk/classes.tsv) · [`members.tsv`](../evidence/android/sdk/members.tsv)

| 范围 | 数量 | 边界 |
| --- | --- | --- |
| `data/widgets.txt` | 37 W · 28 L · 10 P | 所有条目均能定位。沿 6,536 个类文件中的直接父类关系核对，计入根类和公开子类型。 |
| `View` | 83 | 列表内 65 个，另有 18 个，其中 7 个是抽象类。76 个具体类中，13 个已弃用。分别确认构造、挂接和可见性。 |
| `ViewGroup.LayoutParams` | 16 | 列表内 10 个，另有 6 个。按实际父级解析子项布局参数。Activity 窗口可能提供不同的参数类。 |
| `binding` · `contentType` | 38 · 13 | 先精确匹配名称，再检查 `android.widget.` 前缀规则。45 个没有直接控件绑定的类型中，`ImageView` 和 `RadioGroup` 有内容类型。`nearestBoundParent` 仅作检索线索。不要用父类替代具体类。 |
| `members.tsv` | 3,778 | 99 个类型上的公开声明。保留 430 个字段、378 个构造器、926 个以 `set` 加大写字母开头的方法和 2,044 个其他方法。保留描述符。`int32` 只解码有符号整数常量。 |
| `metadata` | 3,077 + 701 | 在版本文件中按类和字段名或方法名加描述符匹配。本地条目省略引入版本时使用类版本。701 个上级匹配含 26 个合成桥接方法，暂不确定本地可用性，继续检查父类和接口。 |

去掉 `set` 并将下一个字母小写后，407 个候选匹配 295 个字段名称。其中没有登记路径的 105 个名称已计入名称清单。保留重载、单位、调用顺序和实际所有者。对照 `setTextSize` 显式指定单位和省略单位的调用。所选类以外的公开方法、自定义视图、AndroidX、Material 和 Compose 都需要各自的依赖依据。
