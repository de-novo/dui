# 样式提取：编译后的 CSS，不写库专用解析器

[English](../en/style-extraction.md) | 简体中文 | [한국어](../ko/style-extraction.md)

> 本文是[英文原文](../en/style-extraction.md)的简体中文翻译。如有出入，以英文为准。

状态：2026-11-29 由维护者（준혁）锁定。跟踪：[#529](https://github.com/de-novo/dui/issues/529)。代码移除：[#530](https://github.com/de-novo/dui/issues/530)。本文取代 2026-11-27 把 Tailwind 类列为“简单，直接映射”的那一行。

## 规则

dui 在编译层读取样式，绝不为某个特定库或特定应用做解析。

- **Web 样式只来自应用编译后的 CSS**，即应用自身构建产出的样式表。dui 把这些声明映射到 v1 源模型 schema。
- **`className` 只是一组类名。** dui 在编译层从 TS/TSX AST 确定类名，与编译后 CSS 中的选择器匹配，并取匹配规则的声明。类名本身没有含义：`p-8` 或 `teal-600` 在编译后的规则给出定义之前不代表任何东西。
- **依赖某一个库的一切都是移除对象**：工具类解析器、内置调色板、源 CSS 指令改写、按导入名识别的类合并或 variant 辅助函数、图标包的形状，以及按应用或按界面的样式分支。

## 流水线

```mermaid
flowchart LR
  S[项目源码<br/>TS / TSX AST] --> X[编译层提取<br/>组件、槽位、类名]
  B[应用构建<br/>编译后的 CSS] --> M[类名与<br/>编译后选择器匹配 + 层叠]
  X --> M
  M --> J[源模型<br/>JSON schema v1]
  X --> J
  R[mock / catalog / item schema<br/>宿主状态] --> J
  J --> D[dui 渲染器<br/>默认画面]
  J -. 可选 .-> C[--capture<br/>仅用于像素验证]
```

仅在运行时存在的值（会话、查询、主题、视口）由 mock、catalog、item schema 或宿主状态提供。dui 不运行应用来获取它们。Chromium 和 `--capture` 只作为可选的像素验证，绝不是默认画面或回退路径。

## 允许与禁止

| 允许 | 禁止 |
|---|---|
| 通过通用静态求值从 AST 确定的类名（字符串、模板、数组、对象、条件，以及经模块解析追踪的任意辅助函数） | 按库名或导入名（`twMerge`、`clsx`、`classnames`、`cva` 等）识别辅助函数并套用该库的语义 |
| 对编译后样式表做选择器匹配和层叠 | 从类名文本推导属性 |
| 编译后样式表中的标准 CSS：`var()`、`calc()`、`clamp()`、`color-mix()`、`oklch()`、`:is()`、`@media`、`@layer`、自定义属性 | 读取库的源码指令（`@apply`、`@theme`、`@utility`、`@variant`、`@plugin`、`--alpha()`、`--spacing()`）或内置调色板 |
| 项目源码或编译产物中已有的 SVG `<use>` / `<symbol>` | 在打包 JS 中搜索某个图标库的描述符形状 |
| 静态条件求值、模块解析、mock / catalog 绑定 | 缺少编译后 CSS 时回退到工具类解析器 |
| 无法证明值时使用 `unresolved` 或占位 | 只针对某个应用、路由或界面的样式 `if` |

## 错误做法、正确做法、下一步

```mermaid
flowchart TB
  subgraph W[错误]
    W1[库专用解析 / 解析结果]
    W2[从类名推导工具类含义]
    W3[缺少编译后 CSS 时<br/>回退到工具类解析器]
    W4[按应用 / 按界面的样式 if]
    W5[把 PNG 或 --capture 当作成功]
  end
  subgraph G[正确]
    G1[编译层 TS 提取]
    G2[类名与<br/>编译后 CSS 选择器匹配]
    G3[编译后 CSS 声明<br/>映射到 schema]
    G4[通用模块解析，<br/>已证明的静态求值 + mock / catalog]
    G5[编译后样式表中的标准 CSS，<br/>源码或产物中的 SVG use / symbol]
    G6[与项目无关的映射表]
    G7[从源模型渲染]
  end
  subgraph N[下一步]
    N1[在仓库中锁定设计] --> N2[AGENTS.md 中的智能体规则]
    N2 --> N3[移除库专用代码<br/>#530]
    N3 --> N4[始终走编译后 CSS 路径]
    N4 --> N5[剩余绘制缺口只通过<br/>编译层 + 编译后 CSS 层叠修复]
    N5 --> N6[独立 DOM 验证，<br/>而不是智能体声明或 PNG]
  end
```

## 修复画不出来的内容

缺失或错误的卡片只在以下通用位置之一修复，绝不用库解析器或应用专用规则：

1. 对源码可证明的条件或表达式做**静态求值**。
2. 对导入做**模块解析**，包括辅助函数和 SVG sprite。
3. 通过 mock、catalog、item schema 或宿主状态对运行时值（会话、查询、主题、视口）做**mock 绑定**。
4. **编译后样式表的层叠**：选择器、优先级、层、媒体条件和标准值。

如果以上都无法证明某个值，它保持 `unresolved`。

## 研究映射表

与项目无关的样式映射表（16 种含义 × 平台，新增平台只加数据）先于按界面的一致性。它的 Web 输入是编译后的 CSS，而不是 Tailwind 或其他源码语法。原生平台把各自的编译或源码样式映射到同一个中立 schema，不使用按库的解析器。

## 验证

只有在有已挂载卡片的独立 DOM 证据时才声称视觉一致。智能体的总结、PNG 重新截图、`--capture` 运行或占位数量都不是成功的证据。
