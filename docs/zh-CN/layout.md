[English](../en/layout.md) | 简体中文 | [한국어](../ko/layout.md)

> ⚠️ 本译文可能已过时，请以[英文原文](../en/layout.md)为准。

# 共享布局引擎

[架构](architecture.md) · [源模型](source-model.md)

运行 `cargo run --locked -p dui-check --example layout-inputs -- markers` 生成 10 个列表标记输入。追加 `--check` 可只检查而不写入文件。生成器保留浏览器实测的参考值。运行 `cargo run --locked -p dui-check --example layout-inputs -- text --out cases.json oracle.json` 提取已渲染元素自身的文本。重复测量时按输入顺序保留全部来源标签。

共享引擎根据展开后的模型计算布局和尺寸。各渲染器提供平台文本测量值，并在计算出的位置绘制。

当网格或行内网格中只有文本时，在未指定轨道的轴上，`justify-content` 和 `align-content` 决定唯一的自动轨道的位置。在轨道拉伸的轴上，`justify-items` 或 `align-items` 决定文本在轨道内的位置。

在横向 Flex 布局中，如果可增长的项目基准尺寸为 0、宽高均为自动且指定了 `aspect-ratio`，但高度仍为 0，引擎可按分配后的宽度重算一次。子元素的百分比高度以应用最小和最大尺寸限制后的高度为准。交叉轴拉伸的项目不参与重算，宽度变化时丢弃重算结果。

使用 `cargo run --locked -p dui-check --example chrome-measure -- text --cases cases.json --out measurements.json` 代替原来的 `measure-text-chrome.mts` 命令测量文本。使用 `cargo run --locked -p dui-check --example chrome-measure -- shaping --cases crates/dui/tests/fixtures/font-shaping/cases.json --out reference.json` 测量合成字体。通过 `DUI_CHROMIUM` 指定浏览器。两条命令均为显式运行的验证工具。修改已提交的参考值前应先比较结果。
