> 仅用于可选参考验证。默认查看器使用 GPUI。参见[运行约定](roadmap.md)。

[English](../en/render-android.md) | 简体中文 | [한국어](../ko/render-android.md)

> **过期翻译提示**：英文版已加入 Android shared-layout  rollout 细节；本节翻译尚未同步。请以[英文原文](../en/render-android.md)为准。

# Android 渲染适配器

`adapters/render-android/` 是平台 id `android` 的 适配器脚手架。它读取带版本的 source model，并用 Jetpack Compose 绘制。它不会从 Android 源代码提取模型。

## 状态

> 以下数字描述较早的 1,453 个单元运行记录。`68fb2fd41` 的[列对比](android-host.md#column)显示共有 1,648 个条目，支持的 217 个键不变。已存样例仍覆盖 1,453 项。应将此可选渲染器与 Android 应用执行区分开。

已在 Android emulator 上使用原生 Compose layout 运行官方渲染器证明。**1,453 个单元中有 217 个为 supported**：1,428 个 style 单元中的 211 个、全部 5 个 `when` 单元，以及唯一的 `node.layer` 单元。没有 role 或 motion 单元得到证明。其余 1,236 个因为尚未实现完整的原生 layout 语义探针而为 unsupported。

测得的渲染器环境为 `dui-compose-api37` AVD，模拟器设备 `emu64a16k`，型号 `sdk_gphone16k_arm64`，Android 17/API 37 `arm64-v8a`；物理面板为 1080x2400、density 420；捕获 viewport 为 density override 160（比例因子 1.0）下的 390x844 和 1440x920；font scale 为 1.0，`sp` 单元另用 1.3。捕获产物和 `proof-report.json` 生成在 `adapters/render-android/build/captures/`，不会提交。

## 组成

| 路径 | 用途 |
|---|---|
| `tools/cells.py` | 从 `schemas/source-model.v1.schema.json` 和模型验证器的回答（`adapters/render-web/model-validator/acceptance.py`）派生完整单元列表。该列表随模型增长；已提交的列有 1,648 个单元。 |
| `tools/generate_fixtures.py` | 写出 `fixtures/cells.json`（一个 schema-v1 模型，每个单元都有可独立寻址的组件）和 `fixtures/expectations.json`。 |
| `tools/generate_column.py` | 写出诚实的 bootstrap 列文件，并验证它与派生单元列表保持同步。 |
| `tools/model-validator/` | 通过 `dui_core::source_model::SourceModel::from_json` 验证 fixture 的小型 Rust 命令。它有自己的 workspace 表和 lock 文件。 |
| `app/` | Gradle Android 项目。`MainActivity` 从 intent extra 读取模型路径和组件 id；Compose 渲染器解析声明、token、条件、长度、flex/grid 类布局、绘制顺序、文本、transform 和确定性 motion 输入。这个实现是脚手架，不是支持证明。 |
| `tools/check.py` | 验证列文件和 fixture；当启动卷剩余空间少于 20 GiB 时拒绝重型证明。磁盘充足且有已启动模拟器时，它会构建并安装 APK 且运行捕获循环。语义探针实现在 harness 中显式表示；PNG 存在本身永远不是证明。 |
| `rules/render/android.json` | 平台列文件。平台差异只作为这里的数据存在，而不是 `dui-core` 中的分支。 |

## Schema v1 绘制追赶

Compose 渲染器直接消费新增的 schema-v1 绘制字段：

- 固有 `svg` 元素在未声明显式尺寸时保留其固有视口尺寸，将 `viewBox` 内容缩放到该视口，并绘制有界的 `path`、`circle`、`ellipse`、`line`、`polygon`、`polyline` 和 `rect` 几何；不支持的 SVG 绘制或几何保持不渲染，并带未解析属性标记；
- placeholder 节点优先使用新增的 `subject` 作为短标签，缺省回退为 `placeholder`；placeholder 的填充、边框、斜纹、符号和文字颜色依次跟随显式调用方方案、展开文档方案，然后回退到浅色；
- `fillLayers` 在 `drawBehind` 中按自底向上的图层顺序绘制。纯色、非重复线性渐变、有界圆形或居中 farthest-corner 椭圆径向渐变以及锥形渐变映射到 Compose shader。Compose 能表达时，应用精确 tile 尺寸、对齐位置、`repeat`/`noRepeat` 以及 border/padding/content origin 和 clip 盒。

Compose 没有适用于任意 shader paint 的精确通用重复或 space/round tile 模式，没有 cover/contain 尺寸所需的固有渐变比例，展开模型渲染器中也没有项目或 URL 图像引用的离线图像字节。这些输入不会被近似：图层保持不渲染，所属元素保留虚线未解析属性轮廓和计数徽标。

## 次级对齐（Secondary alignment）

`adapters/render-android` 在两种渲染模式下实现了 `justifyItems`、`justifySelf`、`alignSelf` 与 `alignContent`，且不伪造未支持的关键字：

- **Shared-layout 模式（`SharedLayout.kt`）**：直接按 `dui-layout` 预计算几何绘制 `justifyItems`（`start`、`center`、`end`、`stretch`）、`justifySelf`（`auto`、`start`、`center`、`end`、`stretch`）、`alignSelf`（`auto`、`start`、`center`、`end`、`stretch`）与 `alignContent`（`start`、`center`、`end`、`stretch`、`spaceBetween`、`spaceAround`、`spaceEvenly`）。
- **原生 Compose 模式（`Native.kt`、`SecondaryAlignment.kt`）**：将 `justifyItems` 与 `justifySelf` 映射到 `GridContent` 单元格 `Box` 对齐（以及 `block` `Column` 水平对齐），将 `alignSelf` 映射到 `RowScope`/`ColumnScope` `Modifier.align` 与 `DuiFlexLayout`/`GridContent` 逐子节点放置，将 `alignContent` 映射到 `DuiFlexLayout` 交叉轴多行分布（`start`、`center`、`end`、`stretch`、`spaceBetween`、`spaceAround`、`spaceEvenly`）。
- **显式不支持 / 回退标记**：四个属性的 `baseline`（`style.justifyItems=baseline`、`style.justifySelf=baseline`、`style.alignSelf=baseline`、`style.alignContent=baseline`）、未知关键字、非关键字值、原生非 flex 容器（如 `grid`）上的 `alignContent` 以及原生 `overlay` 容器上的 `justifyItems` 都会报告 `unrenderable` 问题（`rules/render/android.json` 中 `baseline` 记录为 `platform-lacks`）；`unresolved` 声明保持为 `unresolved`。
- **证明状态**：`fixtures/cells.json` 中的 fixture 与 `tools/check.py` 中的像素断言覆盖了每个已实现的次级对齐值；在 Android 模拟器捕获完成证明之前，这些单元在 `rules/render/android.json` 中保持 `no-official-renderer-proof`。

## 命令

```sh
python3 adapters/render-android/tools/cells.py
python3 adapters/render-android/tools/generate_fixtures.py --check
python3 adapters/render-android/tools/check.py --structure-only
python3 adapters/render-android/tools/check.py
```

完整命令是列文件中的 check 字符串。它先执行结构检查。磁盘下限不满足时以 `no-official-renderer-proof` 停止。

构建小型验证器后，用 dui-core 验证二进制：

```sh
cargo build --locked --manifest-path adapters/render-android/tools/model-validator/Cargo.toml
DUI_MODEL_VALIDATOR=adapters/render-android/tools/model-validator/target/debug/dui-render-android-model-validator \
  python3 adapters/render-android/tools/check.py --structure-only
```

## 证明后要记录的渲染器环境

通过的证明必须在 `rules/render/android.json` 和 pull request 中记录真实环境：Android OS 和 API level、SDK build-tools、Kotlin、Android Gradle Plugin、Compose BOM、模拟器镜像、设备定义、density、捕获 scale factor 和 font scale。`sp` 证明需要 font scale 1 和一个非 1 值的捕获。捕获使用 `adb exec-out screencap -p`；这是显式像素验证路径，绝不是默认路径 fallback。

## 已知 source-model 验证器边界

四个派生的公共规则单元目前无法放入可通过验证的 fixture：

- `style.gridTemplateColumns=inherit`
- `style.gridTemplateRows=inherit`
- `style.transform=inherit`
- `style.fillLayers=inherit`

设计规则说 `inherit` 对每个属性都允许。合并后的 `accepts` 实现对两个 grid track 属性、`transform` 和 `fillLayers` 提前返回，没有接受 `inherit` 关键字。由于本平台线程不得编辑 `crates/`，生成器把这四个目标声明留在 fixture 之外，这些单元保持 unsupported。这是需要在本 PR 之外解决的核心验证器不一致；适配器没有隐藏它。

## 证明纪律

只有下列条件全部成立，单元才能改为 `supported`：

1. fixture 通过 `dui-core` 验证为 dui source model v1；
2. 适配器在 Android 模拟器上的 Jetpack Compose 中绘制它；
3. 捕获用 `adb exec-out screencap -p` 来自该模拟器；
4. 从意义句子派生的自动断言通过；RGB 通道容差最多为 2，几何在捕获 scale 下必须精确；
5. 列文件记录 mapping、fixture 和准确的 check 命令。

代理声明、分析表、PNG 存在、placeholder 数量、JSON 树、`dui model` 退出状态和看起来相似的截图都不是证据。
