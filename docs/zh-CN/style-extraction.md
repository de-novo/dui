# Web 样式提取

[English](../en/style-extraction.md) | 简体中文 | [한국어](../ko/style-extraction.md)

> 状态：2026-11-30 锁定，并随 [#762](https://github.com/de-novo/dui/issues/762) 的执行决定重新划定范围，为 [#529](https://github.com/de-novo/dui/issues/529) 编写。相关：[路线图 compile level](roadmap.md#compile-level) ·[source model](source-model.md)。

Web 样式只能来自应用程序 compile 或 build 输出的 CSS。dui 绝不通过解析样式库源码来重建含义。class 列表以及其他只有应用代码才能计算的值，来自在 dui 的无浏览器确定性运行时中执行应用构建后的 client JS（[#762](https://github.com/de-novo/dui/issues/762)）；不再用语法规则重新实现它们。

## Compile level

Compile level 是全面的。它覆盖应用的 TypeScript/bundler compile、生产 Web build、CSS compilation，以及输出的 JS、CSS、HTML 和 SVG artifact。重新构建 `dui` 二进制文件不属于这个 compile level。

样式表输入是 build 实际输出的 CSS，或是显式指向该 artifact 的 `--built-css`。`src/styles.css`、`globals.css`、`@import "tailwindcss"`、`@theme`、`@apply` 和 `@utility` 等源 CSS 不是 compiled CSS，不得当作构建后的样式表。

## 错误输入与正确输入

```mermaid
flowchart LR
  subgraph wrong [Wrong]
    L[Library source or class-token meaning] --> P[Library-specific parser]
    S[Source CSS as if it were built CSS] --> P
    P --> G[Guessed style]
  end
  subgraph right [Right]
    B[App build / compile] --> C[Emitted compiled CSS]
    B --> J[Built client JS]
    J --> R[Browserless execution under a selected state]
    C --> M[Source-model style declarations]
    R --> N[Class lists and runtime values]
    N --> M
  end
  G -. forbidden .-> M
```

| 输入 | 状态 |
| --- | --- |
| 应用 build 输出的 compiled CSS，或指向该 artifact 的 `--built-css` | 允许 |
| 该样式表中的标准 CSS：custom properties、`var()`、`calc()`、`clamp()`、`color-mix()`、`oklch()`、`lab()`、`lch()`、`:is()`、`@media`、`@layer` | 在共享 CSS 模型范围内允许 |
| 将由源码证据或无浏览器执行证明的 class 名称匹配到 compiled CSS selector | 允许 |
| 按 #762 对应用构建后 JS 进行通用模块解析和执行 | 允许 |
| 从 `p-8`、`teal-600` 等 class token 推断含义 | 禁止 |
| Tailwind、tailwind-merge、cva、clsx/classnames、lucide、shadcn 或任何其他库专用 parser、palette、resolver、rewrite 或 special case | 禁止作为样式提取输入；移除由 [#530](https://github.com/de-novo/dui/issues/530) 跟踪 |
| 把源 CSS 当作 compiled sheet | 禁止 |
| 用新 parser 或浏览器回退填补缺失或未证明的值 | 禁止 |

当 compiled CSS 或执行无法证明某个样式或值时，它保持 unresolved 或 placeholder。代理不得开发不必要的 parser 来填补它。

对于编译后的 CSS，级联从元素自身沿已证实的祖先链查找最近的显式 HTML `lang` 声明，判断 [`:lang()`](https://www.w3.org/TR/selectors-4/#the-lang-pseudo)。请求的界面语言和路由不能证明内容语言。未转义的 ASCII 范围、列表和引号内的通配符按不区分大小写的子标签匹配，并遵守[扩展边界](https://www.rfc-editor.org/rfc/rfc4647#section-3.3.2)。显式空值会终止继承。语言证据缺失、属性未确定、XML 或 SVG 存在歧义以及不支持的标记均保持未确定。此范围不包括注册表别名转换。

旧属性名以标准属性的身份参与 cascade。`crates/dui-css/src/legacy.rs` 中的表只包含 Chromium 161 会解析或计算为该标准属性的名称。旧语法含义不同的值会改写为标准值：`-webkit-border-radius: 1px 2px` 设置水平和垂直半径，因此变为 `1px / 2px`。没有标准对应值或依赖 `var()` 的旧值保持未解析。源文本保留作者的写法。

## 来自其他地址的文件

页面可以使用其他公开地址的样式表、字体和图片。`dui map`、`dui expand` 和使用 `--server` 的地图用 `GET` 请求读取它们，并保存在 `~/.dui/cache/remote-resources/v1` 或 `$DUI_REMOTE_CACHE` 中。使用 `--offline` 或 `DUI_OFFLINE=1` 时，dui 不向任何地址发出请求，只使用已保存的文件。

| 文件 | dui 作为 `User-Agent` 发送的名称 | 原因 |
|---|---|---|
| 图片：`<img>`、图标、SVG 中的 `<image>` 和 `<use>`、独立运行的渲染器读取的 CSS 图片 | `dui/<version> (+https://github.com/de-novo/dui)` | 服务器可以知道是谁在请求（[#3378](https://github.com/de-novo/dui/issues/3378)） |
| 样式表和字体 | 桌面版 Chrome 的名称 | 字体服务根据这个名称选择样式表和字体格式 |
| 页面脚本用 `fetch` 或 `XMLHttpRequest` 请求的内容 | 桌面版 Chrome 的名称 | 没有变化 |

任何请求都不包含用户、电脑或项目的信息。dui 不发送 `Referer`，也不发送 cookie。字体请求带有 `Origin: https://dui.local`，这个值对所有人都相同。

如果服务器拒绝向 dui 提供图片，该图片就会缺失，并给出原因，例如 `HTTP 403`。dui 不会再用浏览器的名称请求一次。

以上只涉及 dui 自己读取的文件。使用 `--capture` 和 `dui run` 时，由真正的 Chrome 以它自己的名称加载页面。

## 开发流程

1. 使用应用自己的 toolchain build 或 compile 应用。
2. 使用输出的 stylesheet 和 built client JS 作为证据。
3. 只有当所选状态需要运行时计算值时，才在 dui 的 bounded browserless runtime 中执行 built JS。
4. 将已证明的 class 名称匹配到 compiled selector，并把标准 CSS declaration 映射到 source-model schema。
5. 无法证明的内容保持 unresolved；不要添加 library-specific 分支。
