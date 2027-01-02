[English](../en/web-viewer.md) | 简体中文 | [한국어](../ko/web-viewer.md)

> ⚠️ 本译文可能已过时，请以[英文原文](../en/web-viewer.md)为准。

# Web 查看器架构

## 1. 范围与入口

jsdom 宿主在执行报告中记录不支持的调用。例如，页面提交表单时，卡片可能显示 `Not supported here: HTMLFormElement.submit`。仅检查功能或滚动窗口、改变窗口焦点、移动窗口、调整窗口大小不会将固定视口卡片标为不完整。Rust DOM 尚未报告这些调用。

为每条路径提供一个刚执行的模型，运行 `cargo run -p dui-check --example browser-api-marks -- MODEL.json ...`。每条路径的同一操作只计一次。有任何标记时命令失败。

当有时间信息时，`dui expand` 会在 `execution.evidence.timing` 中记录。判断画面是否为最终状态时，比较 `selectedMs` 和 `settleMs`，并检查 `pendingRequests`、`scriptAnimations` 和 `drain`。如果所有计划任务在观测窗口内完成，8 个可选时间点会包含最后一个执行时间。数量限制仍可能导致中间状态缺失。没有响应的资源和未经验证的动画采样仍是待解决项。

如果保存的运行只有归档图，桌面查看器会恢复已记录的屏幕链接。模型卡片使用 390×844 和 1440×920 查看器预设。当使用同一请求的最后一张图片更换来源时，该请求不再计入待处理列表。除非选定状态提供了结果，否则未收到响应的请求仍保持待处理。脚本读取计算后的不透明度时，可以对明确指定起止值的线性替换动画采样。最后一个生效的替换动画决定结果。延迟动画在填充区间之外时，先前生效的值保持不变。六位有效数字以及关键帧边界的处理遵循 Chromium 的行为。引擎差异和未处理的效果保留 `script-animation-unverified`。

受限工作进程使用 [Rust 规则](../../adapters/browserless-execute/rules/lib.rs)计算不透明度、选择时间点和检查 Canvas 参数。Node 宿主通过 TypeScript 传递实时 CSSOM、时钟和对象标识信息。内嵌模块不需要额外的进程或运行时下载。修改规则时请安装指定版本的编译器并重新生成模块。CI 会将模块与 Rust 源码编译出的字节进行比较。

元素注册 `animationend` 监听器后，工作进程在注册时、属性变更后及派发前读取计算后的 CSS。[计时规则](../../adapters/browserless-execute/rules/css_animation.rs)将每个动画名称与时长、延迟和迭代次数配对。具有匹配关键帧且正在运行的有限动画可以在页面时钟的 10000 ms 范围内派发冒泡的 `animationend`。元素脱离文档、因 `display: none` 隐藏或无法读取计时信息时，不派发事件。工作进程仅通知动画结束，不对 CSS 关键帧进行插值。

[URL 参数规则](../../adapters/browserless-execute/rules/params.rs)决定 `new URLSearchParams(input)` 的 [Web IDL 转换](https://webidl.spec.whatwg.org/#create-sequence-from-iterable)步骤。在转换全部条目后才检查[每对参数的长度](https://url.spec.whatwg.org/#urlsearchparams-initialize)。[Window 绑定](../../adapters/browserless-execute/host/parameters.mts)将迭代器、访问器和异常对象保留在 JavaScript 中。每个 Window 使用自身的内建 `TypeError`。应用抛出的值会原样传递。

宿主只将转换后的字符串和有序键值对传给现有的 `whatwg-url` 绑定一次。即使访问器更换了 `window.String`，也不会改变已转换的值。Rust 规则先检查迭代结果的 `done`，再根据需要读取 `value`。在最后一次迭代的访问器测试中，WebKit 和 Firefox 遵循此顺序，Chromium 先读取了 `value`。

当特殊的 `newTarget` 的原型是原始值时，当前宿主和 Chromium 会使用其 Window 的 `Object.prototype`。[Web IDL](https://webidl.spec.whatwg.org/#internally-create-a-new-object-implementing-the-interface)、WebKit 和 Firefox 使用该 Window 的接口原型。此差异仍待解决。

运行[回归测试](../../crates/dui-render-browserless/tests/url_parameters.rs)，并独立比较 [`params.pair-realm`](platform-inventory.md#web-api)。绑定在转换参数前读取一次自定义构造函数的原型，与 Chromium 和 Firefox 的观测结果一致。WebKit 有时会更晚读取。各浏览器在迭代器方法为 null 以及转换失败后的清理行为上也有差异。Window 的结果不能证明专用工作线程或其他 API 的行为。

在每个 Window 中，HTML 元素的 [`hidden`](https://html.spec.whatwg.org/multipage/interaction.html#dom-hidden) 在属性缺失时返回 `false`。属性值按 ASCII 不区分大小写完整匹配关键字时返回 `"until-found"`，其余已设置的值（包括空属性）都返回 `true`。给该属性的 IDL 接口赋空字符串会移除属性。[`inert`](https://html.spec.whatwg.org/multipage/interaction.html#the-inert-attribute) 只反映元素自身的属性。例如，给 `inert` 赋值 `"false"` 会设置一个空属性，因为这个字符串非空。[Rust 规则](../../adapters/browserless-execute/rules/reflection.rs) 决定转换方式和属性变更。宿主检查接收者，并处理实际的异常、字符串转换和自定义元素反应。

比较 [`html.hidden-until-found` 和 `html.inert-reflection`](../../fixtures/web-api/cases.json) 并运行 [Window 测试](../../crates/dui-render-browserless/tests/html_reflection.rs)。这些观测无法证明继承的惰性、焦点、命中测试、无障碍、页内搜索、显示祖先元素或绘制行为。相关效果在 [#2047](https://github.com/de-novo/dui/issues/2047) 中单独跟踪。

使用 `--execute-site-prefix` 运行文档时，分别比较每个原始元素在执行前后的 `hidden`、`inert` 和 `aria-hidden` 状态。将 `hidden` 替换为 `inert` 会使[文档绑定](../../crates/dui/tests/browserless_expand_cli/served_documents.rs)失效，即使另一个标志一直处于设置状态。

对于没有来源或媒体提供者且已确认处于初始状态的音频和视频，每次读取 `buffered`、`played` 或 `seekable` 都会创建新的空 [TimeRanges](https://html.spec.whatwg.org/multipage/media.html#time-ranges) 快照。例如，`video.buffered.start(0)` 会抛出 `IndexSizeError`。[Rust 规则](../../adapters/browserless-execute/rules/media.rs)检查媒体状态，将数值索引转换为 unsigned long 并检查每个区间的边界。[Window 测试](../../crates/dui-render-browserless/tests/media_ranges.rs)涵盖参数转换和借用其他窗口的方法。页面中还有带四个代码的 `MediaError`，因为播放器可能在加载模块时读取它们。dui 不播放媒体，所以没有元素带有这种错误。

如果时间范围未知，请在 `missingBrowserApis` 中查看对应的 `HTMLMediaElement` 访问器。读取该快照的长度或端点会抛出 `NotSupportedError`。之前取得的空快照仍然为空。将 [`media.empty-buffered-start`](../../fixtures/web-api/cases.json) 与 [CLI 示例](../../crates/dui/tests/browserless_expand_cli/media_ranges.rs)进行比较。解码、播放和非空区间仍需运行时证据。

[IntersectionObserver 构造函数](https://w3c.github.io/IntersectionObserver/#initialize-new-intersection-observer)在注册目标之前校验选项。例如，`rootMargin: '1em'` 会抛出 `SyntaxError`，而 `'10% 2px'` 会展开成 `10% 2px 10% 2px`。[Rust 规则](../../adapters/browserless-execute/rules/intersection.rs)对阈值排序并保留重复值，以实测根区域的宽度为基准计算百分比。可滚动的根区域可以同时应用 `rootMargin` 和 `scrollMargin`。如果裁剪区域未经测量、缺少布局框，或请求了正数 `delay` 或 `trackVisibility`，对应的检查会保留为未知。[示例](../../crates/dui-render-browserless/tests/intersection_options.rs)覆盖转换、取消和跨越阈值。重复布局和可见性随时间的变化仍由 [#1203](https://github.com/de-novo/dui/issues/1203) 跟踪。

当 [DOM 节点](https://dom.spec.whatwg.org/#node)自定义 `nodeType` 时，页面仍然读取该属性。工作线程比较挂载后的文档、记录路径、测量内容和序列化树时，宿主将底层节点类型传给 [Rust](../../adapters/browserless-execute/rules/document.rs)。例如，访问器返回 `"panel"` 的元素仍然是元素。如果回调隐藏了构建产物中的内容，却没有证明发生了新的挂载，查看器将保留带标记的静态结果。[构建页面测试](../../crates/dui/tests/browserless_expand_cli/dom_node_identity.rs)分别对比运行中的文档、序列化节点和转换后的模型。[工作线程测试](../../crates/dui-render-browserless/tests/dom_node_identity.rs)覆盖克隆、影子树内容、测量和效果。直接访问表单的具名属性仍需单独验证。

原生测试和工作线程中的 WebAssembly 使用[同一套 Rust 规则](../../adapters/browserless-execute/rules/document)。它们检查原始节点的顺序，比较文本与可见性，计算同级节点序号和变更次数，并判断页面如何选择路由。例如，检查链接时使用已记录的地址，不会改变 `addressReads.pathname`。只有页面直接读取时才记录该项。[生成器](../../tools/check/examples/worker-rules.rs)同时生成模块和 TypeScript 类型声明。Node 和 jsdom 仍负责运行构建后的应用并管理运行中的对象。移除该依赖的工作见 [#2037](https://github.com/de-novo/dui/issues/2037)。

[Rust 图像规则](../../adapters/browserless-execute/rules/image.rs)根据观测到的视口、密度和 `sizes` 选择 `srcset` 候选项。宿主持有实时元素和响应字节。[CLI 示例](../../crates/dui/tests/browserless_expand_cli/image_selection.rs)检查所选 URL、加载和错误事件、展开后的资源及按密度校正的尺寸。无法确定源尺寸、框架内的宽度候选项或前面带 `srcset` 的 `picture` 源都会使状态保持为 `srcset-selection-unknown`。此时不会请求任何候选项。

`network.answered` 中的响应仍可能触发图像错误。Rust 读取 PNG、JPEG、GIF 和 WebP 文件头，并在有限范围内读取 SVG 根元素属性。损坏的光栅图像文件头会使 `decode()` 以 `EncodingError` 拒绝。可读取文件头无法证明像素解码成功。在[响应式图像](https://html.spec.whatwg.org/multipage/images.html#selecting-an-image-source)检查中，Chromium 有时选择了与 Firefox、WebKit 和 dui 不同的数据 URL。请分别检查 `currentSrc`、`naturalWidth` 和 `naturalHeight`。复制所选图像的字节时，模型保留测得的 CSS 尺寸。以 2 倍密度选择 37×23 的图像时，dui、Chromium 和 WebKit 报告了 18×11，Firefox 报告了 19×12。

对于 SVG 图像，dui 先根据候选图像的密度换算绝对长度，再按 `viewBox` 的宽高比推算缺失的边长。只有宽高比时，图像按比例适配 300×150 CSS 像素的区域。对于 `viewBox="0 0 48 32"`，dui、Chromium 和 WebKit 返回 225×150，Firefox 返回 300×200。字体大小未知时，`em` 长度保留 `loaded-dimensions-unknown` 状态。各引擎的舍入方式和 `preserveAspectRatio="none"` 处理仍有差异。

[月份输入框](https://html.spec.whatwg.org/multipage/input.html#month-state-(type=month))以 1970 年 1 月为零点。[Rust](../../adapters/browserless-execute/rules/month.rs)将带符号的月份偏移量转换为跨年份的月份。向 `valueAsNumber` 写入 `-1` 会选中 `1969-12`。后续步进和提交值应以该月为准。在 390×844 和 1440×920 下比较[窗口和框架测试](../../crates/dui-render-browserless/tests/month_value.rs)与[构建的表单](../../crates/dui/tests/browserless_expand_cli/month_value.rs)。分别检查小数偏移、年份上下限和整数偏移。

[HTML 邮件输入框](https://html.spec.whatwg.org/multipage/input.html#email-state-(type%3Demail))将 UTF-16 值传给 Rust，移除换行符、去除两端的 ASCII 空白并校验地址。开启 `multiple` 时，[Rust 规则](../../adapters/browserless-execute/rules/email_input.rs)保留末尾的逗号，并将缺失的地址标记为 `typeMismatch`。这与 Chromium、Firefox 和 WebKit 的观察结果一致。[Infra 的逗号拆分算法](https://infra.spec.whatwg.org/#split-on-commas)在该分隔符后结束，不会追加最后一个词元。整个值为空时，仍由 `required` 决定是否必填。

切换 `multiple` 时会重新清理当前值，同时保留控件的编辑状态。无论标记中 `type`、`value` 和 `multiple` 的顺序如何，之后写入 `defaultValue` 仍会更新未经编辑的控件及其未经编辑的副本。这符合 [HTML 输入框的属性变更步骤](https://html.spec.whatwg.org/multipage/input.html#the-input-element)和 Firefox 的观察结果。对于相同的六种顺序，Chromium 和 WebKit 都保留了之前的值。

在 390×844 和 1440×920 下比较 [`input.email-trailing-comma`](../../fixtures/web-api/cases.json)、[实时控件测试](../../crates/dui-render-browserless/tests/email_input.rs)和[执行后的表单](../../crates/dui/tests/browserless_expand_cli/email_input.rs)。检查已存储的值、同一个 `ValidityState` 对象、表单有效性和条目列表。可信编辑和导航需要单独验证。

在 `new FormData(form, submitter)` 中，[Rust 构造规则](../../adapters/browserless-execute/rules/form_data.rs)检查提交按钮，并防止同一表单在构造过程中重入。冒泡的 `formdata` 事件提供当前条目列表。返回的列表包含监听器的修改。返回后，任一列表的后续修改只影响自身。构造对象本身不会提交表单。[属性处理规则](../../adapters/browserless-execute/rules/document/handlers.rs)让原生处理器管理 `onformdata`。插入表单或派发合成事件时，应保留后续替换或移除处理器的结果。

比较 [`formdata.construct-event`](../../fixtures/web-api/cases.json)、[Window 和框架用例](../../crates/dui-render-browserless/tests/form_data.rs)和[执行的组件](../../crates/dui/tests/browserless_expand_cli/form_data.rs)。在 390×844 和 1440×920 下检查重复字段、所选按钮、条目顺序和网络报告。原生提交或导航需要单独验证。

[Rust 范围规则](../../adapters/browserless-execute/rules/range_input.rs)根据边界、步长和步长基准选择当前值。在 [`input.range-step`](../../fixtures/web-api/cases.json) 中，`min=0`、`max=10`、`step=2` 和 `value=3` 得到 `4`。距离相同时取较大的值。`value` 属性保留 `3`。脚本写入当前值后，后续约束更改以当前值为准，直至表单重置。

在 390×844 和 1440×920 下比较 [Window 用例](../../crates/dui-render-browserless/tests/range_input.rs)和[展开的模型](../../crates/dui/tests/browserless_expand_cli/range_input.rs)。对照 `valueAsNumber`、有效性和表单条目检查 `data-dui-control-value` 和 `data-dui-control-value-source`。设置 `step=any` 时，脚本调用 `stepUp()` 和 `stepDown()` 会抛出 `InvalidStateError`。可信方向键和指针输入需要单独验证。

[变更通知](https://dom.spec.whatwg.org/#queue-a-mutation-record) 遵循页面自身的注册。写入不满足任何目标或筛选条件时，下一个 Promise 回调的顺序不变。[Rust 规则](../../adapters/browserless-execute/rules/observers.rs) 匹配祖先，在移除子树后保留临时观察，合并对旧值的请求，并按创建顺序安排通知。宿主监视器单独记录执行过程。[CLI 示例](../../crates/dui/tests/browserless_expand_cli/observer_delivery.rs) 检查模型中的 `before/first/after/nested`。[运行时测试](../../crates/dui-render-browserless/tests/observer_order.rs) 涵盖框架、待发通知、插槽和通知期间的写入。[回调测试](../../crates/dui-render-browserless/tests/observer_order/realms.rs) 检查更改函数原型后由哪个窗口接收错误。跨窗口代理和原型被更改的不可构造回调仍有缺口。

运行 `cargo test --locked -p dui --test browserless_expand_cli request_recovery:: -- --nocapture`，在 390×844 和 1440×920 下重放[同一个构建后的页面](../../crates/dui/tests/browserless_expand_cli/request_recovery.rs)。`written-empty` 和 `default@empty` 都显示 `Empty`。在 `mockValues` 中，前者记录所提供的响应，后者记录[清空列表的规则](../../crates/dui-core/src/page_requests/empty.rs)和原始来源。同一个客户端还会显示加载中、请求失败、`503` 响应，以及自动重试后返回的 `Plum`。使用提供的 `fixture-user` 状态后，客户端会再次显示 `Guest`。运行 `cargo test --locked -p dui --test browserless_expand_cli session_samples::generated_session_and_empty_orders_keep_their_separate_origins` 可检查[自动生成的会话](../../crates/dui/tests/browserless_expand_cli/session_samples.rs)。在 `default@session@empty` 中，账户保留示例标记，订单保留 `catalog schema` 来源。响应自身的来源优先于 `provenance.execution.resources`。此用例检查执行后的文本和请求记录。点击重放和查看器绘制需要另行验证。

<a id="replay-example"></a>
**重放下一个操作**

运行 `cargo test --locked -p dui --test browserless_expand_cli action_replay:: -- --nocapture`，在 390×844 和 1440×920 下测试[构建后的重试页面](../../crates/dui/tests/browserless_expand_cli/action_replay.rs)。要让 `dui expand --execute` 重放这组操作，请在所选输入文件中把 `states.<name>.execution.replay` 设为以下对象。只使用虚构的样本。页面可能显示、保存该值，或通过请求发送它。

```json
{
  "id": "find-orders",
  "steps": [
    { "kind": "click", "targetId": "retry" },
    { "kind": "focus", "targetId": "query" },
    { "kind": "input", "targetId": "query", "sampleId": "fruit", "value": "pear" },
    { "kind": "click", "targetId": "retry" },
    { "kind": "click", "targetId": "retry" }
  ]
}
```

第一次点击时按钮处于禁用状态。聚焦查询框并替换文字后，可以重试。收到预设的 503 响应后，两种状态在下一次点击后仍显示 `Busy`。最后一次点击时，仅 `member` 会请求 `/items?retry=1` 并显示 `Plum`。`guest` 仍显示 `Busy`。对照执行报告的请求记录检查[按顺序记录的观察结果](source-model.md#action-replay)。即使标记相同也应保留两个状态。

每一步都按原样重新查找文档 ID，在同一个受限工作进程中等待页面稳定。替换文字时调用平台的 setter，再派发 `input` 和 `change`。示例使用 DOM 的 `focus()` 和 `click()`。指针命中测试、可信键盘事件、影子树、查看器绘制和保存后的效果需要单独验证。在[矩阵](support-matrix.md)生成相应的比较结果前，交互覆盖仍为未验证。

自动选择样本会话时，`initialState` 标识该会话，并保留明确指定的响应变体。先前操作的观察截止于可以执行下一次操作的时刻。最后一次操作按报告所选时间比较。例如，`--execute-time-ms settle` 可能仍显示 `Busy`，此时原定在 1000 ms 发出的请求还没有开始。跟踪服务器上的编辑时，必须重新执行该用例。即使消息没有带来可见变化，也要进行一次受限检查，因为单独修改事件处理函数即可改变结果。[服务器测试](../../crates/dui/tests/followed_page/action_replay.rs)读取运行目录中准备好的 `source-inputs.json`。

每次尝试均在当前虚拟时钟上重新计算静默期，即使目标不存在或已禁用。如果第一次点击在 1000 ms 后设置私有标志，第二次点击读取该标志，则第二次点击最早在 1500 ms 稳定。请求完整序列的 500 ms 时刻会返回 `time-before-settle`。要检查更早的步骤，请使用更短的计划。重复运行时，除了操作结果、URL 和文档树，还要比较记录的请求历史和所选时刻。

[Rust 字体规则](../../adapters/browserless-execute/rules/font.rs)按宽度、样式和字重为每个请求的字体族选择字体，再检查样本文本。`FontFaceSet.check()` 检查加载状态，不会发起请求。`load()` 返回实际对象。[CLI 示例](../../crates/dui/tests/browserless_expand_cli/font_selection.rs)在两次请求之间修改描述符并移除一个字体。宿主读取 CSS 语法并保留 DOM 对象身份。工作线程和布局共用[描述符匹配规则](../../crates/dui-core/src/font_matching.rs)和 [Unicode 范围解析器](../../crates/dui-core/src/font_unicode.rs)。省略 oblique 角度时使用 `14deg`。工作线程按[默认大小写折叠规则](https://drafts.csswg.org/css-fonts-4/#localized-name-matching)比较字体族名称，无需正规化。`Straße` 和 `STRASSE` 匹配。

Rust [字体加载规则](../../adapters/browserless-execute/rules/font/loading.rs)确定字体及集合的状态转换顺序，从隔离文件或已记录的响应中选择来源，并限制证据大小。[二进制读取器](../../adapters/browserless-execute/rules/font/binary.rs)检查 SFNT、WOFF 和 WOFF2 目录以及解码后的度量。宿主连接 CSS 语法、字节编解码器、实际对象、Promise 和事件。等待已记录的响应时不再尝试下一个来源。[工作线程测试](../../crates/dui-render-browserless/src/tests/fonts.rs)检查失败证据和压缩来源。

[弹出层规则](../../adapters/browserless-execute/rules/popover.rs) 维护每个文档的顶层，验证显示和隐藏请求，并决定焦点、选择器遍历和排队的切换状态。宿主解析实时节点句柄，使用当前执行环境的选择器匹配器检查普通条件，派发事件并在回调后重新检查文档。[打包后的工作线程测试](../../crates/dui-render-browserless/src/tests/popover.rs) 验证选择器和样式变化、序列化的可见性、嵌套提示、取消、焦点恢复和事件顺序。

[诊断示例](../../crates/dui-render-browserless/examples/execute-browserless/runner.rs) 替代独立实验脚本。运行 `cargo run --locked -p dui-render-browserless --example execute-browserless -- --html dist/index.html --root dist --out report.json`。它使用打包的工作线程及其进程限制。可选输入为 `--module`、`--state-json`、`--bootstrap-js`、`--base-url`、`--width`、`--height`、`--fixed-now` 和 `--seed`。示例从观测到的树生成 `elements`，保留给定的 `debugY`，并以 `workerSettled` 报告工作线程的稳定状态。模块失败时 `settled` 为假。请求包含解析后的 URL 和证据。[回归用例](../../crates/dui-render-browserless/tests/experimental_runner.rs) 检查输入、回调顺序、错误和缺少响应的情况。

[窗口规则](../../adapters/browserless-execute/rules/document/window.rs) 决定框架继承哪些全局值，以及何时释放或连接执行环境。映射的对话框需要匹配的源摘要、唯一的控件和目标，并且必须观测到模态打开。宿主派发事件并在回调后重新读取实时节点。[工作线程测试](../../crates/dui-render-browserless/src/tests/windows.rs) 检查框架隔离、取消、焦点恢复和过期绑定。完整的焦点遍历与合成仍未验证。

[渲染文本规则](../../adapters/browserless-execute/rules/document/rendered_text.rs) 拆分 `innerText` 和 `outerText` 的 UTF-16 输入，保留孤立的代理码元。每个 CR、LF 或 CRLF 产生一个换行。对于有子节点的元素，只有断开连接、文档没有窗口或测量结果为隐藏时，才能返回后代文本。[工作线程测试](../../crates/dui-render-browserless/src/tests/rendered_text.rs) 检查节点顺序与未解析的读取。

工作线程在观测缺失的写入之前[检查最近的实际属性描述符](../../adapters/browserless-execute/rules/document/accessors.rs)。已有的设置器或数据属性优先。[已记录响应规则](../../adapters/browserless-execute/rules/document/remote.rs) 区分缺少输入、不透明响应、拒绝和类型未证实的样式表。宿主解码已记录的字节并提供实时对象。[正文测试](../../crates/dui-render-browserless/src/tests/bodies.rs) 检查流式传输、多部分边界以及文档内的对象身份。

对于 `u+4?, U+0041`，页面读取 `U+40-4F, U+41`，执行报告保留输入写法。设置失败时保留原值。构造失败的字体不参与匹配。后续解码失败的字体仍留在集合中，对其覆盖的文本，`check()` 返回 `false`，`load()` 被拒绝。[字体匹配过程](https://drafts.csswg.org/css-font-loading/#find-the-matching-font-faces)受字体族顺序影响。请分别比较返回的对象和顺序。各参考引擎对重复字体族、倾斜样式、含非 ASCII 字符的字体族名称和构造失败的处理存在差异。WebKit 在重复运行时的顺序也有差异。这些差异仍待解决。

页面可以通过所选构建中的同源 JavaScript 文件启动[专用工作线程](https://html.spec.whatwg.org/multipage/workers.html#dedicated-workers-and-the-worker-interface)。经典脚本可以调用 `importScripts`。模块脚本使用独立的模块映射。每个工作线程都有自己的全局对象，没有文档。宿主在同一受限任务内使用固定时钟、带种子的随机数和虚拟任务队列来执行应用，无需实时请求、浏览器或额外进程。[Rust 生命周期规则](../../adapters/browserless-execute/rules/dedicated.rs)将每次任务的工作线程数限制在 32 个以内，暂存提前到达的消息，并区分 `close()` 和 `terminate()`。[消息规则](../../adapters/browserless-execute/rules/messages.rs)决定转换和传输检查。绑定层保留运行中的 VM、DOM 对象、回调和缓冲区。

在执行报告的 `network.workers` 中查看每个脚本的 URL、状态和消息投递次数。已就绪但未回复的脚本不能提供响应证据。脚本和导入文件的哈希标识实际加载的本地字节。文件缺失会报告加载错误。未提供的来源保持未解析状态。此处无法使用嵌套工作线程、`SharedWorker` 或不受限的网络访问。[CLI 回归测试](../../crates/dui/tests/browserless_expand_cli/dedicated_workers.rs)仅更改一个导入文件，并检查模型中的新值。请独立比较[工作线程测试](platform-inventory.md#web-api)。

[对象 URL](https://w3c.github.io/FileAPI/#url) 仅存在于一次受限执行中。[Rust 注册表](../../adapters/browserless-execute/rules/blob_urls.rs)检查创建者的存储键、字节预算和单个范围。宿主保留实际的 Blob 字节和 Request 句柄。在 `URL.revokeObjectURL()` 前已取得条目的请求可以完成，新的查找会失败。关闭框架或工作线程会移除它创建的有效名称。[CLI 示例](../../crates/dui/tests/browserless_expand_cli/blob_urls.rs)在模型和报告中检查字节、媒体类型和失败结果。[工作线程测试](../../crates/dui-render-browserless/tests/blob_urls/workers.rs)覆盖经典脚本和模块脚本。使用对象 URL 的文档脚本、图像、XMLHttpRequest 和完整性检查仍未解析。找不到条目时不会改用文件、预设响应或网络。

对于 `new Request(url, { method: "POST", body: form })` 和 `new Response(form)`，[Rust 多部分编码器](../../adapters/browserless-execute/rules/multipart.rs) 保留重复条目和文件字节，规范文本换行，并选取各部分均未出现的确定性边界。[请求测试](../../crates/dui-render-browserless/tests/blob_urls/requests.rs) 还检查相对来源网址、跨框架借用方法和克隆后不可变的响应头。构造带请求体的 Request 并不会允许通过 POST 读取对象 URL。

经典脚本加载或解析失败时，没有处理器可以接收排队的消息。脚本在注册处理器后抛出异常，仍可能发送回复。请结合 `status`、`errors`、`sent` 和页面输出进行检查。克隆失败时，待转移的缓冲区仍与原对象关联。移除框架会终止该框架及其所有后代框架的工作线程。[Promise 拒绝测试](../../crates/dui-render-browserless/tests/worker_rejections.rs)检查处理器的注册时机和微任务之间运行的监听器。即使消息顺序相同，异常文本、位置、事件的可取消性和可信性也可能因引擎而异，需分别比较。

```sh
cargo test --locked -p dui-render-browserless --test dedicated_workers --test worker_graph --test worker_rejections
cargo test --locked -p dui --test browserless_expand_cli dedicated_workers::
```

```sh
rustup toolchain install 1.100.1 --profile minimal --target wasm32-unknown-unknown
cargo run --locked -p dui-check --example worker-rules -- --write
cargo run --locked -p dui-check --example worker-rules
cargo test --locked -p dui-render-browserless --test url_parameters
cargo test --locked -p dui-render-browserless
```

对于含有 `viewportModels` 的 Web 项目，查看器在宽度小于 760 CSS 像素时先请求 390×844 模型，否则先请求 1440×920 模型。切换项目时保留所选视口。另一个模型按需加载，并在项目缓存期间复用。迟到的响应不会覆盖新的选择。

Web 项目的每个视口都可以声明包含 `state`、`screenId`、`expandedModel` 和 `sha256` 的 `stateModels` 条目。选择已声明的非默认状态时，查看器按需加载单屏模型，验证文件摘要、DOM 执行证据、屏幕 ID、路由和组件后仅更新对应卡片。返回默认状态时复用原始展开模型。切换视口会将这些卡片重置为默认状态。

桌面端和 WebAssembly 中的 [GPUI 查看器](../en/render-gpui.md#one-card-for-every-viewer) 按 `dui-layout` 计算的几何信息绘制带版本的模型。捕获的 PNG 用作可选验证证据。

<a id="github-pages-demo"></a>
### GitHub Pages 演示

站点是位于 `site/` 的 [Astro](https://astro.build) 项目。落地页位于 `site/src/`：文案在 `components/`，共用信息和元数据在 `site.ts`，滚动演出在 `landing/`，节奏由 `timeline.ts` 设定。其余页面是 `site/public/` 中的静态文件，地址保持不变。`npm run build:site` 生成 `site/dist/`，`npm run dev --prefix site` 可在编辑时预览页面。

静态落地页（`site/src/pages/index.astro`）展示真实 GPUI 截图，并通过 `./demo/` 链接到 [GPUI 演示](https://dui.sh/demo/)。演示运行单线程 GPUI WebAssembly 查看器（`adapters/render-gpui`），读取 `./archive/runs.json` 并默认打开 Workspace。可用 `?project=dispatch` 或既有的 `?run=dispatch` 链接按键选择项目。加上 `?view=compare`（例如 `?run=workspace&view=compare`）会在 Diff 标签页打开第一个界面。演示为只读模式，不发送任何 `/api` 请求，也不会轮询（[深层链接](render-gpui.md#deep-links-and-live-comments)）。项目列表较长时，项目栏会切换为 Previous 和 Next。按 `P` 切换项目，按 `/` 搜索，用方向键选择界面，按 `1`、`2` 或 `3` 查看界面、diff 或评论。

[Pages 构建](../../tools/check/examples/showcase/pages/build.rs)映射 TSX Workspace、HTML Dispatch、固定的 Web 展示仓库以及站点源码，并同时导出两份模型文件（`source-model.json` 和 `expanded-model.json`）与图数据。Workspace 还包含已声明的输入。两个示例使用经审查的 diff 与评论夹具。同时捕获浏览器证据的运行将其独立捕获 ID 保存在 `capture.json`，模型图保存在 `graph.json`。站点 diff 根据捕获结果计算。仅供对比的包（`comparisonOnly: true`）以及缺少 v1 源模型的仅捕获归档（`captureOnly: true`）会保留供静态画廊使用的归档文件，但会在 GPUI 项目切换器中跳过。非活动清单项目在选中时按需加载。没有匹配模型的界面会显示 `unverified · not-rendered`。捕获 PNG 永不用于填充 GPUI 卡片。参见[归档选择与构建命令](render-gpui.md#pages-and-local-archives)。

<a id="local-viewer"></a>
### 本地查看器

`dui open [RUN_DIR...]` 通过回环 HTTP 提供已保存的运行。省略路径时列出本地归档。使用 `--no-browser`（或 `--no-open`）或 `dui serve` 可只打印 URL 而不打开浏览器。服务器不启动任何渲染器，查看器在访问该 URL 的浏览器中运行。

使用 `--viewer gpui`。命令行参数优先于 `DUI_VIEWER`。选择 GPUI 时依次检查 `DUI_GPUI_WEB_DIR`、可执行文件旁的 `gpui-web`、检出目录 `target/<profile>` 下二进制对应的 `adapters/render-gpui/target/web`，以及内嵌的 GPUI 包。运行时包必须包含 `index.html` 和顶层 `.wasm` 文件。由于其中脚本可访问本地查看器 API，请只使用受信任的构建目录。服务器拒绝目录遍历及指向该目录外部的符号链接，并以 `Cache-Control: no-store` 提供 HTML、以 `application/wasm` 提供 WebAssembly。发行构建（`DUI_EMBED_GPUI_WASM=1`）嵌入 GPUI WebAssembly 查看器。`apps/canvas` 已删除，因此任何构建都不再嵌入 Canvas 查看器：`--viewer canvas` 会返回错误；没有内嵌或可发现的 GPUI 包的构建会报告没有可用的查看器资源，直到 `DUI_GPUI_WEB_DIR` 指向已构建的包。参见[GPUI 构建说明](render-gpui.md#serve-a-saved-run)。

在桌面端，`dui desktop`（`apps/desktop`）使用共享 `dui-layout` 多根几何与 GPUI 绘制器渲染 `expanded-model.json`，缺少展开模型时回退到 `source-model.json`。只构建窗口内的卡片。窗口在读取已保存的地图之前就会打开。地图在另一个线程中读取，随后卡片以短步骤逐个绘制，先绘制所选卡片，再按地图顺序绘制。在此之前，卡片为灰色，并说明正在读取保存的地图还是在等待绘制。许多卡片太小，放不下文字，因此窗口顶部有一行文字说明所有卡片的情况。`--snapshot-out` 会等待窗口内的所有卡片；如果某张卡片在两分钟内未绘制完成，则以包含该画面名称的错误结束。捕获 PNG 仅作为可选验证证据保留。

**打开本地 Web 构建。** 构建应用后运行 `dui map "$PROJECT"`。用 `dui serve "$RUN_DIR"` 或 `dui open "$RUN_DIR"` 打开保存的运行记录。要在桌面端打开同一条记录，请用 `dui desktop --run "$RUN_ID"`。查看器先显示保存的预览。使用 `--server` 时也一样：0.25 秒后仍显示该预览的卡片会标明“已保存的预览”，直到页面的第一个画面绘制完成。原本会空白的卡片会说明正在等待绘制。放不下这些文字的窄卡片会显示更短的说明。dui 已计为 `current` 的页面也是如此。如果记录仍与原本地 HTML 或 TypeScript 项目关联，查看器会按当前尺寸请求选中的屏幕。执行服务离线运行构建后的客户端，无需启动开发服务器。WebAssembly 查看器允许选择声明的状态，包括只提供执行输入的状态。桌面端请求保存的默认状态。GPUI 在共享布局给出的位置绘制结果模型。

本地清单为仍有关联的记录设置 `builtExecution`。`/api/live` 报告加载、失败、构建过期或带编号的结果。`/api/live/model` 检查结果是否仍属于当前代次，以及输入和构建文件是否保持不变。更换状态或视口，或重新打开缓存的项目时，从保存的预览开始。本地修改槽位或列表控件后会保留该预览。对于关联的 Git 工作树，dui 会读取生成该记录的工作树中的构建。执行失败、构建过期或工作目录断开连接时，两个查看器都会恢复保存的预览，显示原因并清除上一次执行编号。输入恢复有效后，查看器可以显示下一次执行结果。重新构建后请再次运行 `dui map`。脱离原项目的副本无法启动本地执行。三个查看器命令都可用 `--no-execute` 仅显示静态预览。与 `--server` 同时使用会返回退出码 2。

**连续保存。** 使用 `--server` 时，打开的页面按接收顺序处理服务器消息。若 dui 发布画面前已有新消息到达，就暂存该画面。下一次变更会替换它。如果同一页面的下一条消息没有改变画面，就可以确认暂存的画面。重新打开页面时会清除之前的确认记录。当保存的速度持续快于绘制速度时，dui 不会无限期地暂存画面。结果被暂存满 3 秒后，会显示已完成的最新画面，并保留“旧画面”标记。时间从第一个被暂存的结果开始计算，不会因新的保存而重新开始。画面 `times` 中的 `updates` 给出它所显示的最后一条服务器消息，以及此后到达的消息数。消息编号从页面打开时算起。dui 不接受生成该画面的输入，因此不会据此将任何内容标为最新。若页面有文件被服务器拒绝，则可能混合两次保存，因此不会这样显示。打开时计算超过两秒的页面，会在新的保存到达时结束。随后打开的页面会运行到底，这样每隔几秒保存一次也不会让每个页面都在绘制前结束。它的画面会标为旧画面显示，但仅限于其所有文件都可能来自同一次保存的情况：dui 会将页面加载的内容与打开前和绘制后服务器的回答进行比较。保存也可能发生在文件加载之后、页面开始监听之前，页面不会收到这次保存的通知。此时页面保持打开并标为旧画面，读到每个此类文件的另一版本后即为最新。仅所引用脚本和样式表的版本不同的文件或文档不算此类文件。如果两秒内没有任何消息，dui 会打开新的页面。更新失败时仍显示上一次成功的画面。只有当 GPUI 绘制当前运行和视口中选中的卡片时，桌面查看器才记录绘制时间。

**重复同样消息的服务器。** 为了弄清服务器的一条消息还改变了哪些画面，dui 会向服务器请求这些画面加载过的文件。许多服务器会把这样的请求告诉每个打开的页面：`next dev` 会列出它渲染过的文档，Vite 会再次发送无法编译的文件的错误。如果一条消息只包含同一个打开的页面先前收到过的值（组合和顺序可以不同），并且没有改变该页面，dui 就不会立即开始新的检查，也不会让其他画面等待。服务器也可能用同样的消息表示一次保存，因此 dui 会在大约 5 秒内再检查一次所有画面。包含页面第一次收到的值的消息会立即触发检查。无法连接的 WebSocket 是环境的状况，不是页面的错误。页面会收到连接失败的通知。如果它随后再次连接同一地址，dui 会先等待 1 秒，此后每失败一次等待时间加倍，最长 4 秒。之后才启动的后端也会在这段时间内被发现。在此期间，该连接视为仍在连接中。页面处于静止状态，其他屏幕继续加载。

**服务器最先发送的消息。** 页面可能要先等待服务器，框架才会启动。例如，`next dev` 通过用于更新的连接发送页面所需数据的最后一部分。因此，连接到服务器的页面会先处理最初的消息，然后 dui 才绘制页面或在其中点击。服务器连续 50 ms 没有发送任何内容时，这一步结束。有些服务器会不停地发送消息，所以总共最多等待 1 s，最多处理 8 批消息。之后到达的消息由打开的页面接收。没有连接的页面不会等待。页面自己发出的请求仍然得不到服务器的响应。

**服务器为每个请求重新写出的文档**，例如包含 id 或时间的文档。dui 会请求两次发生变化的文档。如果两个回答的结构相同，其中不同的词就属于请求，其余的词会与屏幕加载过的文档比较。保存之后，只要其中有一个词不同，未打开的屏幕就会重新绘制。如果同一次保存也改变了它的样式表，仅给旧文档套上新样式的画面不会让卡片变为 `current`。dui 会先重新加载该页面。如果两个回答的结构不同，或属于请求的位置上出现了另一类词，卡片会显示 `Maybe old: source is newer` 及原因，并且该屏幕会重新绘制一次。如果 dui 没有看到保存，可能是 git 忽略的文件发生了变化，也可能是页面中的时钟走动了。这时，dui 会在收到第一个回答一秒多之后再请求一次该文档。到那时不同的词也属于请求。如果仍有其他词不同，该屏幕会重新绘制一次。如果在 dui 看到下一次保存之前再次发生这种情况，画面保持不变，卡片显示 `Maybe old: source is newer`，原因是 dui 无法判断文件是否发生了变化。如果来自文件的文字处于服务器为每个请求重新写入的位置，或者各个回答的结构不同，就无法发现 git 忽略的文件的变化。如果内联脚本中与请求所属的词并列的数字变大了，并且在所有这类文档中名称和值都相同，那么它是服务器的计数，不算变化。`next dev` 就这样为保存计数。有两种情况无法发现：源码中的词恰好在服务器为每个请求写入自己的词的位置上，被换成了同一类的词；以及源码中变大的数字只出现在所有页面的内联脚本中，例如客户端组件在点击之后才显示的值。dui 通过项目 git 仓库中的文件得知保存，因此在没有仓库的项目中，每次保存都按 dui 没有看到的保存处理。

**收到服务器消息后检查已保存的点击。** dui 重放一次操作，检查输入、每一步的结果和最终页面。如果看起来只有连接 ID 发生了变化，dui 会再重放一次。如果在第一次或第二次重放开始前已有更新排队，dui 可以将检查推迟一次。即使又收到更新，下一次检查也会完成。每次请求的 ID 必须不同，在文档中只出现一次，并且与更新连接所用的 ID 一致。包含该 ID 的脚本必须始终隐藏，即使两次点击之间的地址没有变化。如果这些条件成立且其他证据一致，卡片保留原图并保持 `current`。如果点击处理程序改变了操作结果，或 dui 无法确认比较结果，dui 会重新打开页面。

回放结束后收到服务器消息时，dui 让页面处理消息，不再自动滚动视口遍历文档。页面仍可自行滚动。重新回放时，dui 会执行包括视口检查在内的完整流程。

如果只有一次点击且没有离开当前画面，dui 会在首张画面交给持续运行的页面时执行同样的检查。dui 保留原始响应以核对文档摘要。如果只有连接 ID 改变，必须确认操作记录一致，而且使用不同连接 ID 的三次加载在其他方面完全一致，才能保留首张画面。如果页面在报告前撤销了一次临时更改，输入与最终页面均一致时，dui 会重新执行该操作。查看器仍会收到超时和错误报告。

**页面打开期间文件发生变化。** 在 dui 发现文件变化之前，页面可能已经显示了新构建的字体。监视项目文件夹时，dui 可以等到页面打开后开始的下一次例行文件扫描结束，再核对其他画面。图片保持可见，扫描次数不会增加。新的请求可以优先处理。如果文件可能在核对期间或之后保存过，dui 会再次核对。仅凭较早的服务器消息无法排除后续保存。核对期间切换画面时，dui 会丢弃上一次核对中迟到的响应，并可在下一次核对时一并处理新页面的第一条消息。监视文件时，dui 最多等待 10 秒，让新页面开始监听或结束。其他正在加载的画面可以先处理。

**没有变化时。** 所有卡片都静止后，在服务器发来消息、源文件被保存或你选择“Try again”之前，dui 不向服务器发送任何请求。只有一个例外：如果打开的页面已经结束且无法保留，dui 会每秒询问服务器是否有其他版本。页面被服务器拒绝的卡片也遵守这条规则。每条消息或每次保存都会让这张卡片再试一次。服务器拒绝页面的连接不算消息。有些服务器会对每个请求重复同一条消息。在 git 仓库中，dui 自己能看到文件保存，因此在 dui 请求期间或之后一秒内到达的消息都算作回答。在第一个回答至少五秒之后，并且没有其他屏幕在等待画面时，dui 会为所有这些回答再查看一次各个画面。如果其他屏幕仍在等待，则在 30 秒后查看。git 忽略的文件（例如生成的文件）发生的更改可能被这样的回答掩盖。相应的卡片会一直带着旧画面显示 `current`，直到那次查看。那次查看也能发现服务器为每个请求重新写出的文档中的变化，但上文所说的无法发现变化的位置除外。在那种情况下，卡片会一直显示 `current`。如果每次查看都带来含有新内容的消息，之后的查看会越等越久：10 秒、20 秒，依此类推，最长约 10 分钟。打开的页面在没有消息的情况下重新绘制时也一样，例如带有时钟的页面：dui 会再次查看，每次都等得更久。例如，在地图填充期间，`next dev` 会说出每个首次打开的页面。文件保存后十秒内带有新内容的消息可能与该文件有关，因此 dui 会立即查看。在其他项目中，任何消息都可能是一次保存，dui 会再次查看各个画面。

**被服务器拒绝的打开页面。** 如果服务器对打开屏幕的文档返回错误，dui 只在有理由时才再次请求它。文件保存或服务器发来消息之后，dui 会立即请求，并在大约 10 秒内最多再请求三次，因为服务器可能仍在构建。之后它不再请求。为了发现重新启动的服务器，dui 会连接它的端口，然后不发请求就关闭连接，最多每 5 秒一次。如果端口曾经关闭并再次打开，dui 就会请求该页面。在两次查看之间完成的重启不会被发现。如果修复不涉及保存的文件，例如数据库重新运行，那么在屏幕详情中选择 `Try again` ，或打开另一个屏幕再返回之后才会显示。在 git 仓库之外，dui 看不到保存的文件。这时它会在 1、2、4、8 和 16 秒后请求，然后停止，卡片会说明这一点。`/api/live` 用 `refused` 标记这样的屏幕。

**编译错误修复后。** 样式表更新可能使错误提示消失，而打开的页面仍在运行旧脚本。接受下一张图片前，dui 会将错误中提到且页面已加载的脚本与服务器上的版本进行比较。如果确认遗漏了更改，dui 会重新打开页面，并将旧图片标为过期，直到新图片到达。

**只短暂保留更新的服务器。** `ng serve` 只在有人请求文档之前保留已保存组件的新模板，此后返回空内容。这样开发者的浏览器也会错过这次保存。因此，只要项目文件夹或其上级文件夹中有 `angular.json`，或者页面加载过 `/@ng/component` 地址，dui 就会等服务器安静一秒后才请求文档。从源文件保存到服务器的下一条消息之间，dui 也不请求文档，最多等待 10 秒，更长的构建不受保护。此时页面进程不会自己请求文档，而是使用 dui 刚读取的文档。在此期间其他画面显示 `loading`，之后再更新。如果服务器通知了一次保存，而打开的页面没有变化，更新可能已经丢失。此时画面显示 `loading`，dui 会再打开一次页面，以确认服务器现在的内容。

**超过时间限制的屏幕。**所跟随屏幕的页面最多可用 10 秒处理器时间。在较慢或繁忙的电脑上，页面可能需要更多时间；永不结束的脚本则总会超过限制。dui 无法区分这两种情况。此时卡片显示 `Over time limit: try again` 并列出这两种原因。最后一张图片或已保存的预览会保留，原因的第一行说明是哪一种：`Old picture, from an earlier run.` 或 `Saved preview, not the running page.`如果当时只有尚未包含全部尺寸的图片，这一行则是 `Not final: a part is missing.`如果是尺寸不一致的完整图片，则是 `Not final: sizes disagree.`屏幕详情中的 `Try again` 按钮会以相同的限制再打开一次页面。选择另一个达到限制的屏幕也会重新打开它。`/api/live` 用 `timeLimitMs` 给出失败屏幕达到的限制。查询中的 `tries=N` 比之前加一，即表示再试一次。没有保存时，dui 不会自行再次打开这样的页面，超过内存限制的页面也是如此。项目文件被保存，或者服务器上有页面所加载脚本或样式表的另一个版本时，dui 才会再次打开它。仅仅文档文字不同不算理由，因为许多开发服务器会在每个文档中写入新的内容。

**测得的尺寸不一致时。**完整的图片也可能来自尺寸始终不一致的几次运行，即页面脚本询问的尺寸与布局不符。它会取代之前的图片，但在尺寸一致的图片出现之前，卡片会显示 `Not final: sizes disagree` 并附上该原因。较窄的卡片只显示开头部分，因此原因以两行短句开头：`Its scripts read other sizes.` 和 `It stays until the next save.`。记录了错误、保持打开以等待修复的页面也是如此。此类图片的 `times` 包含 `partial: true`，状态不会是 `current`。

**无法保持打开的页面。** 打开的页面可能要求超过一条服务器消息所允许的布局次数，或绘制出与它得到的尺寸不符的内容。这时 dui 会重新打开页面。如果新页面因同样的原因结束，而服务器上的文件仍然相同，dui 不会打开第三个页面。卡片保留最后一张完整的画面，标为旧画面，并说明原因："the page cannot be kept open: …; it is opened again after a change"。服务器每次回答都不同的文本（例如带有新 id 的文档）不算另一个文件。此后 dui 不向服务器发送任何请求，因为有些服务器会把每次请求都通知给开发者打开的页面。只有服务器没有的页面例外：与其他缺少的页面一样，dui 会在约一分钟内以逐渐拉长的间隔再次请求它。项目中有文件被保存，或另一个窗口中打开的页面从服务器听到新消息时，会再次打开页面。dui 自己向服务器发送请求期间听到的消息，也可能是对 dui 的回应。这时 dui 会再次查看页面的文件，如果其中有文件改变，就打开页面。如果每次查看都让服务器发出新消息，下一次查看前的间隔会从 1 秒起逐次加倍，最长 16 秒。在 git 仓库之外，dui 看不到保存的文件，这时只请求页面的脚本和样式表，间隔逐渐变长，从不请求文档。在仓库之内，git 不显示的改变（例如被忽略的生成文件）只有在另一个窗口中打开的页面听到消息时，才会再次打开页面。

**地址中带参数的屏幕。**使用 `--server` 时，dui 按所选状态给出的地址打开这样的屏幕。如果没有给出地址，dui 会按地图顺序检查从同一服务器已加载的文档。它按文档顺序使用第一个匹配链接的路径，去掉查询和片段，并在检查面板中注明来源页面。如果多个末尾参数可为空的模式共享目录，只有地图中第一个模式可以使用目录本身的链接，其余模式需要带参数值的链接。每个模式保留一张卡片，不为查找链接发起请求。没有匹配链接时，用 `mock` 填充每个参数：`/tag/:tag` 会以 `/tag/mock` 打开。此时浏览器查看器的标题会显示 `mock data`，其 Inspect 标签页会列出该地址。在 `dui desktop` 中，卡片上的徽标会显示 `模拟数据`。如果地址末尾的段数不定且至少需要一段，dui 会填入一个 `mock` 段：`/docs` 下的 Next.js 页面 `[...slug]` 会以 `/docs/mock` 打开。如果这一部分可以为空，dui 会省略它，此时没有模拟数据；但如果这个较短的地址属于另一个屏幕，则仍填入 `mock`。

**服务器没有的页面。**当服务器以状态码 404 和一个 HTML 页面作答时，dui 会像浏览器一样绘制该页面。此时浏览器查看器的标题会显示 `not found`，`dui desktop` 的徽标会显示 `未找到`，两个查看器的检查器都会列出地址和状态码。对于应用自己的 `/404` 屏幕或 `/dashboard/*not-found` 这样的路由，这就是正确的页面。对于 `/tag/:tag` 这样的内容路由，它不是该路由的屏幕。显示该页面期间，dui 会在约一分钟内以逐渐拉长的间隔再次请求它，一旦服务器有了该页面，就打开真正的页面。此后只有在保存文件、服务器发来消息或重新选择该屏幕时才会再次请求。在 dui 请求该页面期间或之后一秒内收到的消息视为对 dui 的回答，不会让它再请求一分钟。没有 HTML 页面的 404 以及 500 等其他错误状态码仍然不会产生画面。服务器也可能以状态码 200 发送“未找到”页面。dui 无法将这种页面与其他页面区分开，因此卡片不会显示 `not found`。

**dui 无法跟随的服务器。**dui 需要知道项目中的哪些文件通向各个屏幕。如果在项目中找不到入口文件，或项目文件夹已不存在，两个查看器都会保留已保存的预览，在每张卡片上显示原因，并且不请求当前页面。与其他提示一样，太小而放不下文字的卡片在放大后才显示原因。在 `dui serve` 的运行列表中，这样的运行用 `cannotFollow` 给出原因，`liveAvailable` 为 `false`，且没有 `followsServer`。Angular 项目的地图包含路由，但没有入口文件。此时 dui 会在每次保存后重新读取路由，并在服务器上打开每个路由，因此新路由也会得到卡片。

**被跟踪页面自己发出的请求。** 应用自己的 `fetch` 和 `XMLHttpRequest` 请求不会发往正在运行的服务器，因为该服务器可能把它们转给真实的后端。只有页面在应用该服务器的更新时请求的内容才会发往服务器。对应用 `public` 文件夹中文件（例如翻译文件）的 `GET` 请求，由磁盘上的该文件应答。其他请求都会等待，因此屏幕显示的是等待后端时绘制的内容。名称不同的公共文件夹和位于基础路径之下的应用目前还无法识别，它们的请求同样会等待。

**时区。** 使用 `--server` 时，页面与其服务器和浏览器一样采用计算机的时区，结果会记录该时区。打开的页面保持启动时的时区。更改计算机的时区后，请重新启动 `dui`。不使用 `--server` 时，页面以 UTC 运行。

**时间。** 使用 `--server` 时，页面的时钟停在带来文档的响应的 `Date` 上，结果会记录该时间。因此页面与其服务器写出同一天。响应没有可读的 `Date` 时，采用 dui 收到响应的时刻。页面静止时时钟不会走动。计时器和动画从该时间开始。dui 显示的内容始终采用其自身文档的时间。服务器发来消息后，检查已显示画面是否仍然有效的那次运行采用该画面的时间，其结果不会显示。有一个例外：如果要保持打开的页面与画面的尺寸不同，dui 会以该画面的时间再打开一次页面。否则，测量含秒数文字的页面永远不会静止，因为它的每个文档时间都更晚。每幅画面只尝试一次。如果这次尺寸仍不同，或出现该画面没有的错误，则保留画面，并在卡片上给出原因。保存之后，页面重新采用其自身文档的时间。同一文档未经更改再次到来时保持最初的时间，因此页面不会仅因 dui 重新加载就成为另一幅画面。同一次搜索（`--explore`）的所有运行都采用其第一次运行的时间，保存后保留部分路径继续搜索时也是如此，因此服务器写出的文字可能比时钟晚几秒。重放已保存的路径时使用记录的时间，但会向服务器请求新文档。如果服务器把时间写入文档，日后重放时两者不一致（[#3362](https://github.com/de-novo/dui/issues/3362)）。不使用 `--server` 时，时钟停在 2025-01-01T00:00:00Z。

**没有构建的 Next.js。** 使用 `--server` 时，每个页面都只来自正在运行的服务器，因此应用不需要生产构建。只运行 `next dev` 的 Next.js 应用会显示其屏幕，带有旧构建的应用则显示服务器当前的内容。不使用 `--server` 时，dui 绘制 `next build` 的产物。

**在 `dui map` 之后才构建的字体。** 开发服务器可能在有人请求页面时才写出应用的字体文件，因此已保存的运行中没有这些文件的副本，其模型也可能没有列出这些字体。使用 `--server` 时，页面的字体来自该页面已加载的构建后样式表。dui 按 SHA-256 在构建文件夹中找到这些样式表，因此不会使用先前构建留下的文件。dui 按样式表所写的路径从项目中读取字体，并检查其大小和 SHA-256。dui 用它测量页面文字，并把文件提供给两个查看器。已保存的运行不会改变。如果字体不在项目的任何文件中，只有服务器才有，则不会读取。当 dui 保持打开的页面开始接收服务器的消息时，dui 会在磁盘上查看一次项目中该页面的字体是否已与图片所用的不同，如果不同就再次打开页面。这次查看不会向服务器发送请求。

两个查看器都为每个跟踪的屏幕记录 `paintSequence`。首次完整绘制的画面计为 1。此后每完整绘制一个不同编号的画面，计数就加 1，包括切回旧编号的情况。同一编号的画面移出窗口后重新绘制，计数不变。清除屏幕的实时记录时，计数归零。将计数与 `painted` 及对应编号的模型对照，即可发现两次采样之间显示过的其他画面。

跟踪运行时，`dui desktop --snapshot-out` 会在 `pictures` 的每一项中记录 `liveCard`，描述这一帧实际绘制的选中卡片。将其 `screen`、`number`、`condition` 和 `paintSequence` 与 `live` 中对应的行对照，并确认 `painted` 等于 `number`。更新失败时，旧卡片可能仍然可见。通过该卡片的 `viewport`、`model`、`report` 和 `unverified` 查看绘制结果。预览、卡片被隐藏或替换、缺少报告时，结果为 `liveCard: null`。这不能证明绘制没有问题。`summary.modelCards` 仍然统计已保存的模型。

离线验证时运行 `dui desktop --draw-cards LIST`。每行按 `MODEL<TAB>OUT.png<TAB>WIDTH<TAB>HEIGHT` 排列，使用实际制表符分隔。读取器先验证完整模型，再通过第一个引用首个组件的屏幕绘制该组件。若没有屏幕引用它，桌面端会使用临时查找条目绘制该组件，模型保持不变。即使命令执行成功，也要逐一检查 `OUT.png.json` 中是否有 `error`。成功绘制只验证了桌面卡片的绘制路径。还需分别验证已保存的运行和 WebAssembly 查看器。

<a id="plain-archive-memory"></a>

**普通归档的内存管理。** 查看器加载图片和字体后，会在计算归档布局前检查内存占用。占用超过 1 GiB 上限的一半时，查看器会逐个压缩每个视口中可用的组件，保留已验证的文档元数据、源码链接和控件。选中屏幕后，查看器只重新打开对应视口的组件，优先绘制所选屏幕。压缩失败时保留原组件，缺失的组件仍标为缺失。共享样式的归档沿用已有的压缩文档。

切换视口时，新画面绘制完成前可能仍显示旧画面。演示检查会等到 `selection.waiting` 为 `false` 才计入所选屏幕。[内存测试](../../adapters/render-gpui/tests/plain_memory.rs)将重新打开的各个布局与从头读取归档的结果进行比较。

本地查看器在读取正文前检查每个请求。`Host` 缺失或不匹配监听地址或同端口的 `localhost` 时，服务器返回 HTTP 403。原生客户端可以省略浏览器元数据。带有 `Sec-Fetch-Site: cross-site` 的请求也返回 HTTP 403，只有两种情况例外，即通过 `GET /` 打开顶层文档，或通过 GET 请求加载 `/archive/` 下以内容哈希命名的快照图片或字体。这些资源为沙箱快照保留 `Access-Control-Allow-Origin: *`。

GPUI 客户端读取 `/archive/runs.json` 数组。每个条目包含稳定的运行键、项目名、版本以及指向 `<key>/graph.json` 的相对 `archive` 路径。图中的 `expandedModel`、`sourceModel` 和可选 `sourceInputs` 在 `/archive/<key>/` 下解析。既有的 `?run=<key>` 与 `/archive/r/<key>/` 归档路由仍然可用。

一次运行把所有屏幕的展开模型保存在同一个 `expanded-model.json` 中。在 dui 服务器发送的图中，每个屏幕节点改为指向自己的模型 `screen-model-<n>.json`。服务器读取一次已保存的文件，找出每个组件的起始位置。收到请求时，它只读取该屏幕的组件，去掉样式表的规则和指向这些规则的引用，并且每条重复的样式声明只写一次。写在源码同一位置的其他页面的链接会保留。磁盘上的文件不变，`expanded-model.json` 也仍可整体获取。查看器先请求可见的屏幕，再请求附近的屏幕。在此之前，卡片显示 `Waiting for its saved page`。如果某个屏幕的模型无法读取，则尝试 `source-model.json`。有两种情况仍会读取整个文件：没有 dui 服务器的静态主机，以及指定了 `viewportModels` 的运行（[#3129](https://github.com/de-novo/dui/issues/3129)）。

为保持初始归档加载轻量化，`dui open` 会在所提供的 `graph.json` 的 `cells[]` 中省略体积较大的内联 `renderTree` 数组，将链接锚点几何信息（`href` 与 `rect`）以内联 `linkAnchors` 保留，并在包含渲染树的每个格子上记录 `renderTreePath`（`render-trees/<index>.json`）和 `renderTreeCount`。服务器通过 `/archive/<key>/render-trees/<index>.json`, `/archive/r/<key>/render-trees/<index>.json`, `/archive/render-trees/<index>.json` 提供每个格子的渲染树。显式指定运行键时可使用不可变缓存。默认运行可能改变，因此其别名使用 `Cache-Control: no-store`。GPUI 尚未获取这些渲染树，首张卡片的显示时间也尚未测量。当客户端在 `Accept-Encoding` 中声明支持 `gzip`（且未以 `q=0` 拒绝）时，查看器会对至少 512 字节的 JSON、HTML、JavaScript、CSS、WebAssembly 和 SVG 响应启用压缩，并返回 `Content-Encoding: gzip` 与 `Vary: Accept-Encoding`。仍保留内联 `renderTree` 的静态 Pages 归档继续保持兼容。

对于已保存的项目，清单中的 `comments` 成员解析为 `<key>/comments.json`。当按时间戳保存的多份报告属于同一项目时，`diffWith` 指向前一份报告的键。服务器将这些相对评审成员重定向到 `/api/comments?run=<key>` 和 `/api/diff?before=<before>&after=<key>&pixels=0`。检查器将两者作为可选证据读取。静态 Pages 直接读取导出的文件，不需要回环 API。相同条目带有 `"writableComments": true`。仅对这些运行，GPUI 的 Comments 标签页提供原生评论框，并通过 `POST /api/comments` 支持解决和重新打开。标签页可见时，查看器轮询 `/archive/runs.json` 和当前运行的评论，运行列表变化时提供 `Archive updated · Reload`。`?compare=<beforeKey>` 会请求 `/api/diff?before=<beforeKey>&after=<activeKey>&pixels=0` 并打开 Diff 标签页（[约定](render-gpui.md#deep-links-and-live-comments)）。

### 共享屏幕地图

**地图默认不启动浏览器（2026-11-27 决定，取代此前默认截图的决定；参见[禁止事项](../../AGENTS.md#never)）。** `dui map` 规划界面、状态和宽度但不截图：每个格子保持原因为 `not-rendered` 的 `unverified`，覆盖率不计为已捕获。报告给出 `planned`、`captured` 与 `verified` 数量。验证覆盖率以 `capturedRenderable`（已捕获且可渲染的格子）为分母；`renderable` 仍表示全部计划可渲染格子的兼容计数，`attempted` 仍是 `captured` 的兼容别名。CLI 摘要、审计输出和查看器都把该分母标为已捕获可渲染。查看器在卡片和格子状态中区分开 **未捕获** 与 **捕获后未验证**。链接发现对每个可达页面读取一次应用服务器发送的 HTML，不运行脚本。静态产物由 dui 的临时进程内回环文件服务器提供，`--url` 指向的应用必须已经在运行；默认地图不会启动应用命令或开发服务器。只由脚本添加的链接会缺失，`screenDiscovery.limitations` 会说明这一点。Vite 应用的界面来自其路由器。`--no-capture` 表示默认行为。`dui map . --capture` 为像素验证截取所有计划的格子，因此查看器用浏览者的浏览器绘制已保存的 PNG 和 HTML 快照，无需运行中的应用。只有在请求时才在运行中的应用里从源码渲染：没有截图的卡片提供 **从源码渲染**，宽度预览和响应式预览在打开期间渲染。渲染所有者进程在最后一个会话后保留 20 秒。`dui run` 和显式设置 `capture: true` 的 MCP map 调用截取所有计划的格子；截图缓存使未变化的格子没有开销。

运行 `dui map . --entry src/App.tsx` 从 TSX 源模型提取界面和导航关系。归档保存 `source-model.json`、查看器图、源码位置和未解析的导航。该路径无需服务器、构建产物或浏览器。没有 `dui.json` 时，自动选择 `src/App.tsx` 或 `App.tsx` 中唯一存在的入口。若均不存在，则选择项目根目录及 `src/` 直属目录中唯一的 TSX 模块。在可运行的应用上使用 `dui map . --capture` 获取像素证据。`source-model.json`、`source-inputs.json`、`graph.json` 和 `report.json` 使用紧凑 JSON；`dui show RUN_DIR FILE` 可以按易读形式打印其中任意文件。

依次运行 `npm ci --prefix fixtures/large-router` 和 `dui map fixtures/large-router` 可复现路由检查。检查 `screenDiscovery.routeExecution`、`source-model.json` 中的源码位置和 `source-inputs.json` 中的输入。缺少构建工具或构建中断时，保留静态结果并说明原因。仅凭构建成功无法获得像素证据。没有屏幕的地图会在查看器中显示这一原因。有地址但找不到组件的屏幕会在卡片上显示其原因。缺少生成文件 `routeTree.gen.ts` 的 TanStack Router 应用（例如刚克隆的仓库）没有屏幕：dui 从该文件读取路由，并且不向项目写入任何内容。请先运行一次项目的构建或开发服务器，然后重新生成地图。

Rust 规划入口和路由绑定。同一 Vite 实例的两次构建之间，同一个 `dui` 二进制文件启动的辅助进程读取首次构建的 `.js.map` 文件，最多深入 4 层子目录。它根据真实路径选择项目中位于 `node_modules` 之外的模块，并在多个模块共享组件标识时保留注册顺序。Rust WebAssembly 模块调用项目安装的 Vite，按宿主环境的区域设置对名称排序，并跟踪组件对象的标识、延迟加载器、注册、导航和失败。生成的 ECMAScript 模块传递导入的对象和 JavaScript 调用栈，使源位置仍指向项目。该构建路径仍依赖现有的 TypeScript 包解析器。隔离的工作进程只执行第二次构建完成的包。两次构建和扫描共用 120 秒 CPU 时间和 180 秒总时限。插件中有编译器时会用掉其中大部分：在 8 核服务器上，memos 的两次构建在两次运行中分别用了 74 秒和 84 秒 CPU 时间，总共耗时 37 秒和 40 秒；frigate 的两次构建用了 50 秒 CPU 时间，耗时 17 秒。只有一个空闲核心的计算机所需的时间与 CPU 时间一样长，因此总时限高于 CPU 时限。这两个时限只用于查找屏幕。单个屏幕的运行仍使用自己的时限：10 秒 CPU 时间，总共 60 秒。扫描限制为每个映射文件 32 MiB、总计 128 MiB、100,000 个目录项、100,000 个源条目和 8 MiB 注册列表。超出限制则丢弃整个计划。

路由探测、框架清单和 GraphQL 响应结构检查共用同一个有资源限制的进程执行器。它会读取两个输出管道，直到管道关闭或达到实际时间上限。标准输出超过 64 MiB 时，执行器会以 `output-size-cap-exceeded` 拒绝结果。标准错误超过 1 MiB 时，执行器保留开头和末尾各 512 KiB，在中间标记省略的内容，以便查看最后的构建错误。

路由探测与 `vite build` 一样在项目文件夹中构建，因为 Tailwind CSS 3 等插件会在工作目录中查找配置。构建不会在项目中留下任何内容：插件通过 `node:fs` 写入的文件（包括子 Node 进程或 worker 写入的文件）会进入探测的临时文件夹，之后读取同一路径时会得到该文件。导入仅由构建生成的源文件时，也能找到该文件。仍有一些限制：不涵盖插件启动的原生程序；`import.meta.glob` 找不到仅由构建生成的源文件；源代码的静态读取同样看不到它，因此项目中缺少生成的路由树时，地图没有路由。此时地图会指出该文件，并提示先运行一次项目自身的构建或开发服务器。Vite 自身会把打包后的配置放入 `node_modules/.vite-temp`，随后删除。

使用 Rust `1.100.1`、`wasm32-unknown-unknown` 目标、`wasm-bindgen-cli 0.2.130` 和 Node `26` 验证内嵌路由模块。运行 `cargo run --locked -p dui-check --example route-bridge` 逐字节比较生成的绑定和模块。追加 `-- --test` 可在独立的 Node 进程中逐一运行 Rust 用例。仅在改动模块后需要更新生成文件时使用 `-- --write`。

对静态 HTML 站点，`dui map .` 先跟踪文档中的字面链接。如果根目录的 `index.html` 通过 canonical 链接或 `og:url` 指明本站的公开根 URL，dui 还会检查未链接的目录索引。文档 head 直属的所有此类声明必须指向同一 HTTP(S) 来源，并匹配本地目录路径，末尾斜杠可选。只添加静态文档，不推断导航关系、实际部署或像素一致性。框架明确指定的入口列表保持原有范围。无浏览器执行时，若目录路由与其 `index.html` 唯一匹配，则保留末尾斜杠，以便在该目录内解析相对资源。

补充扫描跳过隐藏目录、依赖目录、符号链接，以及含 ASCII 字母、数字、点、连字符和下划线以外字符的路径段。超过 1 MiB 的候选文件也会跳过。如果目录条目超过 16,384 个或读取的候选 HTML 超过 16 MiB，dui 会保留原链接抓取结果并报告 `static-page-inventory-limit`。

同一次自动扫描可读取本地根目录下的 `sitemap.xml` URL 集合，最多 1 MiB、65,536 个 XML 节点。列表必须包含根路径，并与入口文档标明的来源同源。dui 不请求 URL，也不跟随站点地图索引。它禁用 DTD 处理，并排除路径不明确、规范 URL 冲突或使用刷新重定向的文档。列表中的 `/a/` 可对应 `a/index.html`，`/a.html` 可对应 `a.html`。仅当 `a` 处没有文件、目录或链接时，`/a` 才可对应 `a.html`。仅凭共享的根 `og:url` 无法识别页面。`static-sitemap-documents` 诊断会报告新增文档数。路由沿用本地文件路径，不增加公开 URL 别名或导航边。

隐含的 HTML 元素共用字节偏移量时，重复的节点标识符会获得确定性后缀。源码位置保留原始偏移量，链接指向相应的元素标识符。

构建后的客户端模块通过 `import.meta.url` 获得 Web URL。内联模块使用文档基准地址。动态导入同源代码块时可以使用构建根目录内的本地文件，不会发起网络请求。CSS 图片 URL 保留文件名的大小写。包括 `file:` URL 在内的不支持的图片引用仅在对应声明中保持未解析状态，不会导致整个屏幕模型失效。

使用 `--server` 时，服务器地址指定源。如果嵌套路由无法加载文档入口模块，dui 可以通过哈希路由重试并检查结果画面。仅缺少依赖模块不会触发此次重试。

如果上轮自动选择了哈希路由，更新资源输入后将从原请求路由重新执行。新输入可能改变结果。每轮资源检查分别记录 `automaticHashRoute` 和 `observedRoutingMode`。不能仅凭先前的观测验证最终到达的路由。显式指定的基准 URL 或声明的路由模式仍然优先。

SvelteKit 的服务清单可能省略已生成静态 HTML 的页面。对于 `prerendered_routes` 中的路径，隔离的工作进程还会读取同一目录下的 `manifest-full.js`。两份清单的客户端 `start` 和 `app` 入口必须一致。仅在唯一匹配的静态页面具有叶节点索引时补充清单。现有服务端页面优先。端点、歧义匹配和参数化路径保持未解析状态。`screenDiscovery.prerendered` 记录证据、新增路径和缺口。发现页面后仍需单独验证渲染。

对于恢复的静态路径，地图会归档构建指定页面目录中的唯一 HTML 文件。根路径使用 `index.html`，其他路径只能存在 `path.html` 或 `path/index.html` 中的一种。每份文档上限为 8 MiB，每张地图上限为 64 MiB。`documentSha256` 将路径绑定到归档字节。文档缺失、重复、超限、为符号链接或已变更时，执行保持未验证状态。默认回放不会用首页或服务端响应代替该路径。

除非显式指定入口，否则由归档 HTML 确定客户端脚本。共享清单或目录中唯一的 JavaScript 文件不能覆盖文档的选择。当通过摘要校验的文档使用内联经典脚本启动客户端时，观察从脚本执行前开始。原先只有脚本的容器中新添加的内容元素必须保留在同一父元素下。如果客户端使用路径历史记录、保持原 URL，且未观察到片段变更或散列路由历史调用，仅监听片段事件不会覆盖已确认的路径。实际重定向或组件标记冲突仍无法通过验证。在独立模块入口之前运行的内联准备脚本不能作为客户端挂载的证据。

同一工作进程中重叠的模块图按队列依次链接。模块求值在队列外进行，因此入口可以等待另一个导入完成。SVG 根元素可以创建独立的点和矩阵来计算 2D 坐标。这些操作不测量文档，也不验证像素位置。

对于初始内联 `@font-face`，执行时可通过未变更的文档和唯一的样式块确认其归属。文档摘要、规则的精确字节范围、描述符和按顺序排列的本地字体哈希必须一致。相对 URL 按未变更的文档 URL 解析，根相对 URL 按提供构建产物的目录解析。基准 URL 发生变化、文件缺失或路径超出该目录时均不提供证明。执行稳定后，样式表仍须适用于请求视口的屏幕介质。

使用 `--server` 且没有资源路径前缀时，初始响应中的 `<style>` 也可以指定一个相对于根目录的字体 URL。文本和字节范围必须仍与解析器的输入一致，文档的基准 URL 必须未变，且样式表必须适用于当前视口。dui 只检查应用 `public/` 目录下路径完全匹配的文件。它不会搜索 `src/`，也不会向服务器请求字体。链接和内联字体遵循已加载样式表的顺序。归档时共享文件只计一次，已替换的字体不计入 12 MiB 上限。这项检查无法确定开发服务器对重写后的 URL 会发送哪些字节。

执行后的屏幕可恢复映射中缺少的远程 `@font-face`。来源必须是可读且生效的链接，或生效样式表开头使用绝对 HTTPS URL 的无条件 `@import`。外壳会验证样式表摘要，依照最终样式表 URL 解析唯一的字体来源，并要求已记录的 HTTPS 响应允许匿名跨域访问，且支持的媒体类型与字体文件签名一致。提供本地资源前还会核验内容哈希。禁用的样式表、条件导入及来源不明确的列表不能提供该证据。此过程不增加网络请求。识别文件格式并不保证字形覆盖或文字度量准确。

每个截图还有一张缩略图 `thumb-IMAGE`：宽 200 px 的副本，在截图结束后写入，缺失时重新写入。地图卡片在屏幕上不超过 200 设备像素宽时绘制缩略图，更宽时绘制 PNG，因此缩小查看的数百个屏幕的地图不会加载每张原尺寸截图。卡片只在接近视口时加载图片。验证依据仍是 PNG。

使用 `dui map . --url http://localhost:4200/` 为运行中的本地 Web 应用生成地图。dui 从指定地址开始，沿服务器发送的 HTML 中的同源链接导航。使用 `--capture` 时，它在 Chromium 中渲染每个页面，沿渲染后页面的链接导航并执行布局检查。Angular 等 Web 框架共享此流程。在 Vite 项目中，dui 还会先读取路由器，因此没有链接可达的路由也会进入地图，`screenDiscovery.mode` 为 `router+links`。需要开发服务器的应用（例如 `configureServer` 中间件或 `server.proxy`）应使用此方式。内置主机把这类应用渲染为空白时，报告会在 `screenDiscovery.devServerHint` 中说明。从源码分析框架的路由、守卫、组件输入和状态需要适配项目编译器和路由器的规则。

构建静态部署产物后，运行 `dui map . --build-dir dist`。dui 在临时回环端口提供该目录，默认以 375 和 1280 px 为沿链接可到达的页面生成地图，使用 `--capture` 时截图。在 `dui.json` 中设置 `path` 可指定其他 HTML 入口。若使用通过 `index.html` 处理导航的 history 路由，设置 `spaFallback: true`。Vue Router、使用 adapter-static 的 SvelteKit、Astro 静态输出和使用 preact-iso 的 Preact 共用此流程。需要应用服务器的部署使用 `--url`。需要登录或没有可达链接的页面需要项目提供入口或会话数据。

对 React Navigation、Expo Router 或 Flutter 应用包运行 `dui map PATH`，可以在没有设备的情况下从路由声明生成地图。React Navigation 和 Expo Router 使用项目所安装的 TypeScript。Flutter 使用 Dart SDK，dui 在首次运行时将锁定版本的分析器安装到自己的缓存中。在 monorepo 中可指定应用包路径，或在 `dui.json` 中设置 `appRoot`。

使用 `dui open` 打开归档。源码卡片显示声明名称、文件和行号。按名称注册的屏幕可以使用导航键。条件路由保留条件表达式，参数路由保留路径模式。发现结果列出无法解析的声明。纯源码地图的计划格子数、已捕获格子数和截图尝试次数均为 0。原生界面外观、跳转和运行时覆盖率需要实际截图证据。

录制工具打开原生路由后，将 PNG 和下列格式的 JSON 保存在同一目录。从与录制版本对应的源码地图复制快照 ID 和声明 ID。录制工具提供实际到达的路径和逻辑视口宽度。`runtime` 接受 `android`、`ios`、`web` 和 `desktop`。

```json
{
  "sourceSnapshot": "<snapshot.id>",
  "captures": [{
    "screenId": "<graph.nodes[].id>",
    "runtime": "android",
    "observedPath": "/settings",
    "width": 393,
    "image": "settings.png"
  }]
}
```

对本地原始源码归档运行 `dui map attach SOURCE_RUN recordings.json`，再用 `dui open` 打开新结果。已关联的卡片显示录制图像并保留源码位置。归档记录 PNG 尺寸、运行环境和实际到达的路由。由于对应关系由录制工具提供，导入的图像标为 `unverified`。自动验证覆盖计数保持为零。每组声明、运行环境和宽度在一个记录文件中对应一张截图。

收集 iOS 证据时，将应用的模拟器构建安装到 iPhone 模拟器，确认路由的预期内容可见后截图。记录逻辑宽度、PNG 尺寸、实际路由和应用修订版本。模拟器测试使用公开样本数据。默认在运行器上验证图像。只有明确请求时才导出 PNG，保留一天。

### 跟随卡片中的链接

选中卡片中的链接会移动到地图上对应的屏幕。浏览器查看器和 `dui desktop` 共用[规则](../../adapters/render-gpui/src/viewer/links.rs)，各自实现操作（[浏览器](../../adapters/render-gpui/src/viewer/travel.rs)、[桌面](../../apps/desktop/src/view/travel.rs)）。

| 输入 | 结果 |
|---|---|
| 首次点击或轻触卡片 | 选中卡片 |
| 点击或轻触选中卡片中的链接 | 移动到该屏幕并选中它 |
| Alt+点击链接 | 检查链接 |
| 底栏的 **Click: go** 或 **Tap: go** | 切换为 **inspect**，点击或轻触即可检查。手机无需 Alt 键 |
| `L`、`Shift+L` | 选择下一个或上一个链接，并移入可见范围 |
| `Enter`、**Go** | 跟随所选链接 |
| `Backspace`、**Back** | 返回上一个屏幕，恢复其状态、所选元素和地图位置 |
| `Shift+Backspace`、**Forward** | 重做 Back 撤销的移动。新的移动会清除这些步骤 |

文本框获得焦点时，这些按键没有特殊作用。拖动仍会移动地图。历史保留 100 步，并跳过已消失的屏幕。点击由最前面的框接收，前后关系按页面的绘制顺序确定。模型尚不包含 `pointer-events`，因此在真实页面上让点击穿过的框在这里仍会接收点击。

选中卡片下方的底栏描述指针所指的链接（细轮廓）或所选链接（粗轮廓）：

| 文字 | 含义 |
|---|---|
| `<route> · Discovered` | 模型声明了该链接。地图连线为虚线 |
| `<route> · Observed` | 某次运行执行了该转换。连线为实线 |
| `Stays on this screen` | 地址是卡片自身的路由，包括仅查询或片段不同的地址 |
| `Unresolved, no screen · <address>` | 地图中没有该地址的屏幕 |
| `Unresolved, several screens match · <address>` | 某次回放到达该地址，有多个屏幕与之匹配 |
| `Unresolved · address computed at run time` | 模型中没有字面地址 |
| `External, not opened · <address>` | 查看器从不打开或请求该地址 |

地址必须与地图中的路由匹配。相对地址以卡片的路由为基准解析。查看器先比较完整地址，再去掉片段比较，最后去掉查询比较。忽略末尾斜杠，区分大小写。基路径保留在地址中，不读取 `<base href>`，所有绝对 URL 均视为外部地址。查看器不匹配路由模式：如果地图只有 `/orders/:id`，指向 `/orders/1` 的链接保持未解析。如果多个屏幕具有同一地址，则使用地图顺序中的第一个，底栏显示 `first of <N> screens`。如果模型的边与元素的地址不一致，以边为准，**Inspect** 同时显示两者。

**卡片上的提示。** 当图片已过时、仍在计算或缺失时，卡片上会显示说明以及最多八行原因。提示位于卡片顶部。如果顶部会遮挡内容，而底部同样大小的空间空闲，提示就放在底部，因此短页面仍然可见。在较小的卡片上，如果页面旁只放得下部分行，就只显示这些行。选中的链接始终可见。**Inspect** 选项卡和 `dui desktop` 的面板会完整显示全部原因。在窄窗口的 Web 查看器中，先轻触卡片，再轻触 **Inspect**，或按 Enter 和 `i`。`Current page not drawn` 表示没有服务器当前页面的图片，原因文本会说明为什么。 如果页面的脚本询问尚未确定的尺寸（例如图表），页面会在尺寸确定后再次运行。首次打开时，卡片先显示此前的页面，并标注 `Not final, still measuring`。最终图片会自动取代它。如果没有得到最终图片，提示会变为 `Not final: a part is missing` 并附上原因。卡片过窄、放不下这两种提示时，会用更小的字显示 `Not final`；连这也放不下时，只保留提示的彩色线条。保存之后，上一张完整图片会保留到下一张完整图片就绪。如果打开的页面重新绘制自己时没有得到某个尺寸的回答，它也会保留并标为旧图片，随后会打开一个新页面。此类图片的 `times` 带有 `partial: true`，状态绝不会是 `current`。无论页面还有什么其他提示（例如计算时间较长），卡片都会显示 `Not final`。`Incomplete: not all is drawn` 表示 dui 没有绘制某些元素的内容，原因中会列出这些元素的名称。如果 dui 无法绘制某个元素的影子树，提示会列出该元素。如果开放的影子树已完整记录，且只包含纯文本和包裹文本的无样式 `<span>` 元素，dui 就能绘制其中的内容，例如 `<relative-time>` 中的日期。该树不能有插槽或自己的样式表。页面运行后，提示还会列出 dui 无法绘制全部或部分内容的可见内联 SVG 图形（`<svg>`）。页面隐藏的图形不会列出。Astro 开发服务器在每个页面中加入的工具栏（`astro-dev-toolbar`）不属于应用，因此 dui 不绘制它，也不把它计入。`next dev` 的指示器（`nextjs-portal`）也是如此。Next.js 还会把错误消息放在这个元素中。如果页面抛出了错误，或者覆盖页面的文字可能是这样的消息，dui 会保留该元素并在原因中列出它，因此这样的页面绝不会是 `current`。页面的其余部分照常显示。此类图片的状态是 `incomplete`，绝不会是 `current`。过窄的卡片只显示 `Incomplete`；如果卡片上有其他提示，则在其末尾列出同样的元素。 当遮挡文本或图片的模糊或遮罩无法绘制时，卡片上也会显示同样的标题：`A blur or mask is not drawn: covered content is readable`。如果其下没有文本或图片，这行文字到 `not drawn` 为止。面板背后的模糊缺失时，只有该面板背后有文本或图片才会提示。查看器在绘制卡片时才得知这一点，因此服务器给出的状态保持不变。

回放中[离开屏幕的步骤](state-machine.md#replay-departure)优先于模型的边和元素的地址，在卡片所显示的状态中看到时标为已观测。查看器从该屏幕的已执行模型中读取它，或从包含所有屏幕的已保存地图的 [`departures`](state-machine.md#saved-departures) 中读取。在其他状态中看到的步骤不改变该链接，详细信息会给出那个状态的名称。在有此列表之前保存的地图只有诊断，因此其链接为 `Discovered`。目标为树地址（`scoped`）的步骤不关联任何元素。在较窄的 `dui desktop` 窗口中，检查器会遮住地图，直到选择或跟随某个链接。轻触卡片上链接以外的位置会重新打开检查器。屏幕阅读器不会读出底栏的文字。

### 只读查看器覆盖情况

使用已构建的项目，将以下内容保存到被检查项目以外的 `viewer.json`。将规范和报告放在仓库根目录并在那里运行以下命令，或调整路径。将 `DUI_BIN` 设为生成地图时使用的可执行文件（默认为 `target/debug/dui`）。仅在回放时执行构建好的客户端。每次执行都使用独立的临时主目录和 `DUI_OFFLINE=1`。源文件和归档保持不变。

```json
{
  "viewports": [[390, 844], [1440, 920]],
  "apps": [{
    "id": "products",
    "map": "products-map.json",
    "language": "en",
    "expect": {
      "/en/products/tea": {"locale": "en", "heading": "Green tea", "links": ["/ko/products/rice"]},
      "/ko/products/rice": {"locale": "ko", "heading": "이천 쌀", "links": ["/en/products/tea"]}
    }
  }]
}
```

```sh
dui map examples/locale-products > products-map.json
npm run --silent check:viewer-coverage -- viewer.json > coverage.json
npm run --silent check:viewer-coverage -- viewer.json --app=products --route=/ko/products/rice > one.json
npm run --silent check:viewer-coverage -- viewer.json --jobs=2 --reuse=coverage.json > next.json
npm run --silent check:viewer-coverage -- --summary coverage.json
```

请仅在内存充足时使用 `--jobs=2` 或 `--jobs=3`。默认一次运行一个任务。每个任务使用独立的模型副本和临时主目录离线执行，不继承应用凭据环境变量。应用可指定不含路径的 HTTP(S) `origin` 和相对于规范的本地 `inputs` 文件来重放选定的环境。请仅使用经过脱敏的可信输入。执行器附加映射路径，检查初始 URL 并记录设置的哈希值。

重复分析时可用 `--reuse=coverage.json` 指定可信的本地报告。匹配的已执行用例保留原有诊断和耗时。受阻的用例在条件允许时重新执行。筛选排除的用例不会用历史结果填充。匹配依据包括工具、构建、模型、归档资源、所选输入、路径清单和预期值。由其他构建版本的工具（包括早期的 TypeScript 工具）生成的报告不会被复用。校验和可以检测意外修改。发布验证或外部条件变化后请重新执行，不复用旧结果。请勿通过 shell 重定向覆盖输入报告。

`summary.projects` 区分路径和用例。`missingScreenChecks` 统计未执行标题、控件或链接检查的用例，包括仅检查源文件的情况。`matchedScreenChecks` 要求此类页面检查及全部已声明的预期值都匹配。请另行查看 `withBlockers`。`freshElapsedMs` 汇总新执行的耗时，并行任务的时间可能重叠。

被阻止的回放可包含 `executionCause`。摘要保留原始失败原因，并按 `execution:` 前缀分组，区分 HTML 解析不完整、脚本来源、文件可用性、执行顺序、导入映射、脚本执行、启动数据、文档变更和组件来源。仅当消息开头的第一条诊断可识别时才分类。分类中不包含脚本 URL 或路径，也不计为执行成功。

对于静态文档中被拒绝的经典脚本和导入映射，CLI 还通过 `scriptBlockers` 报告限定的类别集合。每个具有有效结构化证据的用例按排序后的类别组合在 `scriptGroups` 中计入一次。缺少集合表示组合未知。这些分组不改变首要原因或评分。

当回放因 `unproven-document-mutation` 被阻止时，`mutationPattern` 描述在选定快照及其变更历史中共同观察到的结构。`mutationGroups` 对每个案例的排序组合只计一次。就绪报告只统计与计划匹配的案例。标签区分脚本、样式、链接、控件、图形、后备标记、其他元素、克隆、片段插入、分离、移除、重新插入和影子宿主，不包含应用文本、URL、路径或自定义名称。分类不证明因果关系，也不改变执行结果。旧报告、不完整的树、计数不一致的案例和超过 250,000 个节点的树均不分组。此诊断上限不限制执行或渲染。

对于因 `script-execution` 受阻的用例，`rectangleGroups` 将非零的实时查询未命中类型排序，每个用例只统计一次组合。类型为 `layoutLimit`、`missingBox` 和 `noReply`。重复调用不会增加用例数。发布就绪报告仅计入匹配的计划用例。计数缺失、无效或全为 0 时不分组。快照与调用的区别见[实时布局证据](source-model.md)。

每次执行的 `timeEvidence` 记录稳定时刻、工作进程的上限（8 个状态，稳定后 10000 ms）和两个截断标志。`offeredTimes` 的首项必须等于稳定时刻，后续时刻必须在范围内严格递增。所选时刻必须在列表中。覆盖率和就绪度报告的 `timeGroups` 将每次受影响的执行仅计入 `count`、`horizon`、`count+horizon` 或 `missing` 中的一组。就绪度只统计与计划匹配的新执行。证据缺失或矛盾时，包括旧报告缺少标志的情况，添加 `time-evidence-missing`，该次回放不能通过验证。确认超限时仍添加 `truncated-states`。

本地加载器确认模块文件缺失时，`missing-module-entry` 表示客户端入口缺失，`missing-module-dependency` 表示导入的依赖缺失，包括动态导入。入口缺失时，请选择对应的编译输出目录。依赖缺失时，请检查是否已复制完整的构建产物。仅凭应用错误消息、无法访问的路径或没有加载器证据的旧报告，无法确定这两种原因。原有的失败状态和带标记的静态回退结果保持不变。

**没有标记的页面。** 正文中没有元素的页面，只要其中有脚本运行，就会被执行，`head` 中的脚本也算。既没有标记也没有脚本时，不会执行任何内容，卡片会显示 `execution-input-missing`。

**什么都不绘制的页面。** 页面运行后，如果正文中没有任何可见内容，卡片会显示 `execution-mount-unproven` 以及页面什么都不绘制的原因。构建产物的页面与运行中服务器的页面相同。卡片保留带标记的静态预览，其中可能显示已被脚本移除的文本。对构建产物执行 `dui expand --execute` 时，返回的是测量后的模型而不是图片，因此状态仍为 `executed`，并在 `execution.evidence.drawsNothing` 中记录同样的原因。框架内的空页面是外层图片的一部分。参见[什么算作没有内容](../en/source-model.md#shown-state)。

用 `heading` 指定一个必须存在的 `h1`，或用 `headings` 按文档顺序列出全部预期的 `h1` 文本，列表不能为空。列表保留重复标题，先拼接行内文本再归一化空白。标题缺失、多出或顺序改变都会导致检查失败。两种形式都使用相同的内容过滤器排除隐藏的子树。像素可见性仍需单独验证。

检查响应式控件时，可在路径的预期值中添加 `"controlsByViewport": {"390x844": ["contenteditable"], "1440x920": ["textarea"]}`。每个尺寸必须与覆盖率规格中的尺寸完全匹配。在所有选定时间点，同时要求该尺寸的控件和通用 `controls`。其他尺寸只使用通用检查。只有过滤后的非原生控件元素显式声明空值、`true` 或 `plaintext-only`，才计入 `contenteditable`。只有角色声明不算。该检查只确认标记，不验证编辑行为或实际可见性。

每个应用使用 `dui map` 的 JSON 输出。路径相对于规范文件。对于独立静态构建，请将 `root` 指向提供服务的目录。默认使用归档中的 `browserless-next`。报告记录模型和构建的 SHA-256 摘要。将 `build` 设为已记录的构建摘要即可要求匹配。添加 `times: [500]` 可在组合状态之外回放提供的时间点（毫秒）。已映射单元格的语言优先于 `language`。还可指定预期源文件（`source`）和必需的元素名称（`controls`）。

对于没有单元格的多语言归档，可在覆盖率配置的应用上设置 `routeLocales`，例如 `{"/ko/": "ko-KR"}`。它按本地路径精确选择输入语言，区分末尾的斜杠，不会添加路由。如果与映射语言冲突或已映射多种语言，回放会因 `ambiguous-locale` 而停止。既没有绑定也没有映射语言时使用 `language`。`expect` 中的 `locale` 仅用于核对观察到的文档语言。

报告分别记录屏幕和组件清单、局部槽位、稳定后的文本或控件、指向已映射路径的链接、语言、时间选择、缺失资源和布局读取。链接无法证明点击成功。像素、身份验证和交互仍为未测试。内容摘要可以标记可能重复的外壳，但无法证明可见性或渲染保真度。前序测量和非有限值写入只表示先后顺序。各阻碍因素计数可能重叠。筛选范围外可执行的用例保留为未测试。对已保存的报告使用 `--summary` 即可分析而不重新执行。报告包含项目路径和诊断证据，请保留在本地。

`layout.intersections` 保留所选时间点的观察统计，包括超出采样上限的检查。没有统计时保留 `null`。存在未确定的检查时，该案例会记录 `intersection-unknown`。若布局数量或尝试次数达到上限而无法回答，还会分别记录 `intersection-layout-limit` 和 `intersection-attempt-limit`。即使标题匹配，未送达的通知也可能使内容保持隐藏。这些阻塞项不会改变执行状态、预期匹配结果或数值布局诊断。

`layout.pendingResizeGroups` 按最后一轮中首个无法证实布局的原因统计待处理的注册次数，包括未解析的样式和尺寸包含。目标缺失、回调后测量快照失效或注册被替换（`delivery-invalidated`）、其他未证实的实时通知及截断记录分别统计。摘要中每个原因对每个案例只计一次。这些分组不能证明观察器导致了数值写入。

实时尺寸测量快照超出预算时，`pendingReason` 和 `layout.pendingResizeGroups` 会标明首先超出的限制。上限分别为 256 个排队的注册项（`delivery-registration-limit`）、16,384 个文档元素（`delivery-element-limit`）、524,288 个 HTML 代码单元（`delivery-html-limit`）和 UTF-8 HTML 和请求传输数据各 1 MiB，解压后请求 8 MiB（`delivery-byte-limit`）。摘要优先标明目标缺失。没有具体原因的未验证实时测量仍显示为 `delivery-unproven`。

在无浏览器布局测量中，按规范不影响布局的未建模声明不会单独阻止测量。净室效果表可以证明属性仅影响绘制、证明一条胜出的样式表声明与规范初始值字面量完全相同（长度字面量 0 跨长度单位相等，CSS 接受长度时也包括无单位 0），或证明属性的 display 适用范围排除了元素已证明的 display 类型。模型保留原始样式诊断。非初始值、`var()` 或替换文本、CSS-wide 关键字、多令牌值、重复或不确定的胜出声明、无法重建竞争关系的元素附属声明、未确定的 display 类型、其他布局不确定性，以及拥有元素后代的祖先上的继承非初始值，仍会阻止相关测量。

动画声明按其关键帧可能产生的效果划分作用范围（[layout](layout.md)）。仅绘制的动画从不阻止测量。transform 族动画不改变盒布局，因此元素未变换的度量以及兄弟和祖先的几何仍可证明，而元素变换后的视觉矩形和受影响的滚动尺寸保持未知；只有当 worker 仍然为该盒测量视觉矩形时（测量协议中的 `visualRectRequired`），桥接层才会应答该盒的未变换度量。在测量状态之前的静默窗口内已证明结束且没有保留填充的动画没有效果。影响布局或未知的关键帧、无限或暂停的动画、未解析的 `var()` 名称以及不明确的内联动画证据保留宽防护。

无浏览器测量时，展开把溢出被裁剪的垂直方向 `display: -webkit-box` 行数限制映射为 `maxLines`（见[源码模型](source-model.md)）后，由 `dui-layout` 给出结果。这既包括文本被截断的情况，也包括文本能放下的情况。行数计入行内对象和 `<br>` 等强制换行。行数受限盒子的滚动尺寸仍未知，因为 Chrome 会把被隐藏的行计入 `scrollHeight`，而规范不计入。跨块级子元素的限制、行内级限制、块轴溢出为 visible 的情况以及其他所有旧版盒子仍未验证。

### 只读查看器发布标准

在发现页面之前，独立检查原始项目并固定预期的路由、语言、状态和屏幕 ID。同一屏幕的各个变体共用一个 ID。在 390×844、768×1024 和 1440×920 下重新执行查看器覆盖检查，并将报告保存在本地。清单中记录相对于清单的报告路径、实际使用的 dui 二进制文件的 SHA-256、上游提交、构建和模型哈希。若使用了 `inputsHash` 和 `originHash`，也要提供。复用的行和缺少可执行文件标识的旧报告不能作为发布依据。

使用会话重试时，覆盖率行的 `sessionEvidence` 仅保留来源类别和模拟标记。`stateMatch` 为 `unverified`，并记录 `mocked-session` 或 `session-unverified`。重试成功仅证明使用样例输入可以执行，不能验证默认状态或真实身份验证。

覆盖率报告根据已响应的请求和所选样式表记录 `mockedResources`。使用预设响应（包括图片和样式表）时，会添加 `mocked-resource` 并将 `stateMatch` 保持为未验证。覆盖率报告不会从这些记录中复制响应正文、请求 URL 或请求头。旧报告等缺少证据时，`resource-evidence-missing` 会阻止将其计为无异常重放。发布评估需要重新采集覆盖率。

`dui expand --out` 摘要和已执行的覆盖率记录包含 `unknownSheetCount`，统计可能适用于所选屏幕但无法读取或导入不完整的样式表。已确认媒体条件为假的样式表不计入。正数会添加 `unreadable-stylesheet`，计数缺失或无效（包括旧报告）会添加 `stylesheet-evidence-missing`。两种情况均可执行成功，但不能计为无诊断回放。覆盖率记录不包含 URL 或 CSS 原文。

覆盖率报告默认使用 `inputEvidenceVersion: 1`。将 `inputsHash` 固定为显式指定的输入文件的 SHA-256。未指定时使用模型同目录的 `source-inputs.json`。对于引用文件的资源，将去重后的 `[relativeFile, sha256]` 对按文件名以 JavaScript 字符串顺序排序，计算其 JSON 编码的 SHA-256 并固定为 `inputAssetsHash`。使用 `npm run --silent digest:viewer -- inputs FILE` 从已审核的文件计算两项哈希。仅在对应输入不存在时省略哈希。旧报告无法区分无输入与自动选择，需要重新运行。

离线验证使用 `dui expand --execute --out FILE --omit-expansion-report --omit-static-fallback`。请为模型与执行报告使用不同的路径。最后一个选项不能与 `--cascade-report` 同时使用。执行失败时，JSON 摘要返回 `status: "execution-failed"`、`output: null` 和 `execution.fallback: "omitted"`。命令保留可用的执行诊断并跳过写入替代模型。读取已有输出文件前请检查状态。普通展开和查看器保留带标记的静态回退视图。

要离线回放远程资源，请将项目的 `stylesheetCache` 设为相对于覆盖率规范文件的专用目录。只使用 v1 远程缓存的 `entries/` 和 `blobs/`，至少包含一个条目，每个条目的元数据上限为 64 KiB。每个条目属于以下三类之一：

- **样式表：**`200` 的 `text/css` 响应；最多 32 个，每个 1 MiB。
- **字体：**带字体内容类型且签名匹配的 `200` 响应，来自未经重定向、以 `Access-Control-Allow-Origin: *` 应答的直接 HTTPS URL；最多 96 个，每个 4 MiB，合计 24 MiB。
- **运行时资源：**执行读取的其他所有 `2xx` 响应（图片、SVG、脚本读取），遵循 CLI 运行时加载器预算：最多 96 个，每个 8 MiB，合计 32 MiB。

即使多个 URL 共享一个 blob，每个 URL 也各自计入预算。每个 blob 必须与其哈希和记录的大小一致，且不得有未被引用的 blob。无关文件和符号链接会被拒绝。使用 `npm run --silent digest:viewer -- stylesheets FOLDER` 在独立清单中固定 `stylesheetCacheHash`。报告使用 `inputEvidenceVersion: 2` 并记录摘要。每个任务使用独立副本。字节发生变化后不能复用旧结果。省略此选项时缓存为空。缺失的字体和未测量的像素仍未验证。

同一缓存还可以在 CSS 之外包含最多 96 个字体响应。每个请求必须使用无凭据、无片段且无重定向的直接 HTTPS URL。响应状态必须是 200，并以 `Access-Control-Allow-Origin: *` 允许匿名跨域访问。字节数、SHA-256 和格式签名必须与记录的 `font/woff`、`font/woff2`、`font/ttf` 或 `font/otf` 响应一致。每个字体上限为 4 MiB，合计不超过 24 MiB，相同文件也按 URL 分别计算。快照摘要涵盖所有条目和文件内容。仅凭签名无法确认解码成功或字形实际被使用。

当构建的公开资源位于子目录时，选择构建根目录并运行 `dui expand --execute --execute-asset-prefix /site/v1/`。这会将 `/site/v1/assets/page.js` 映射到该根目录下的 `assets/page.js`，并保持页面 URL、路由和组件证明条件不变。请指定一个以斜杠结尾、由未转义的 ASCII 路径段组成的绝对目录。脚本必须由文档直接指定。若构建内存在同一前缀的另一个目录，或另行指定了入口模块，则会阻止执行。只有该前缀下的同源文件可用作本地模块、样式表和图片。此模式禁用远程读取。无法确定的映射保持未验证状态。静态发现保持不变。

在覆盖率项目中设置 `assetPrefix`，并在独立清单中将其准确 UTF-8 值的 SHA-256 固定为 `assetPrefixHash`。部署在根目录时省略这两个字段。覆盖率检查会核对执行器的前缀，并按前缀隔离缓存。映射不同或缺失时无法作为发布证据。

如果同一目录同时提供 HTML 和资源，请使用 `--execute-site-prefix /site/v1/`。查看器先根据部署后的页面 URL 解析相对脚本路径，再检查本地文件。页面必须有唯一的屏幕、路由和 HTML 摘要，且文件内容必须与映射的构建根目录一致。复制的根目录或指向同一文件的第二条路由无法证明绑定关系。

使用 `sitePrefix` 时，覆盖率工具从模型旁的 `snapshot.json` 读取 `projectRoot` 和 `app`。预检、复用或执行前后，所选构建的实际路径都必须与该应用目录一致。即使副本的字节完全一致，也需要在副本所在位置重新生成地图。仅用于资源的 `assetPrefix` 不要求绑定 HTML 目录。

由 `guide/index.html` 提供的静态路由 `/guide/` 在 `/site/v1/guide/` 运行。所选时刻的正文必须保留原始元素和文本节点的顺序、父节点、文本以及隐藏、惰性和无障碍隐藏状态。属性变化仍需通过常规变更和样式检查。对于 `/guide/page.html` 等客户端模块页面，水合成功后必须保留原始 `main` 元素、标题及其文本。如果有多个 `h1`，则嵌套的 `article` 元素之外必须恰好有一个标题。每个标题都必须保持原始元素身份、标题文本及顺序，文章内的标题还必须属于原来的 `article`。空标题或明确隐藏的标题不能作为证据。目录索引不能证明模块执行。仅注册片段监听器不会使绑定失效。片段变化、写入历史记录、替换正文或切换文档都会使绑定失效。组件、资源和布局检查仍然适用。覆盖率配置只使用 `sitePrefix`，并将其 SHA-256 固定为 `sitePrefixHash`。网站和资源绑定分别提供证据。

如果所选状态下同源路径或哈希发生变化，且执行已稳定，被阻止的覆盖率记录可包含 `observedNavigation`。它将目标地址与项目的 `expect` 键进行比较，报告 `exact`、`trailing-slash-difference` 或 `unlisted`，并在可用时记录文档语言。仅显示已审查的路径，省略带查询参数的目标地址。此观察仅适用于本次执行，不能证明路由注册、别名、无条件重定向、已认证会话或画面已验证。失败判定和独立清单保持不变。

收集报告前，可对独立编制的清单运行 `--preflight`。它不读取报告或测量结果。它列出缺少 `probes` 或 `dynamic` 的路径和语言区域，按时间和视口统计受影响的用例，并检查是否覆盖 30 个项目、2 种主要语言且每种交互至少有一个适用用例。显式的 `dynamic: []` 表示该屏幕没有适用的交互。退出码 1 表示存在缺项，0 表示检查范围完整。只有下方的单独评估才能判断是否可发布。

要在回放前检查本地实际输入，可在 `--preflight` 后为每个覆盖率规格添加一个 `--coverage=SPEC.json`，并通过 `DUI_BIN` 指定待检查的 CLI。此模式读取地图并计算产物的哈希值，无需启动应用或 CLI。它采用与最终评分相同的项目身份检查，并核对每个计划用例的路径、语言、状态和视口。若不匹配，则返回 `inputsMatch: false` 并以退出码 1 结束。产物无效或在检查中发生变化时可能报错。即使输入匹配，仍可能存在被阻止或缺失的画面。此检查不生成执行或发布证据。

```sh
npm run --silent check:viewer-readiness -- inventory.json --preflight > scope.json
```

使用 `--collect` 仅执行独立清单中计划的组合。将 `DUI_BIN` 指向已固定的 CLI。一次传入所有覆盖率规格，每个文件使用一个 `--coverage`。执行前以及结果报告中的输入和组合标识都必须匹配。发现屏幕和检查链接仍会使用所有映射的路径。计划外可执行的组合保持未测试，缺失的路径仍处于阻塞状态。将清单的 `reports` 指向合并报告，再单独评估。

```sh
npm run --silent check:viewer-readiness -- inventory.json --collect --coverage=spec.json --jobs=2 > coverage.json
```

```sh
npm run --silent check:viewer-readiness -- inventory.json > assessment.json
npm run --silent check:viewer-readiness -- inventory.json --proof=proof.json > decision.json
```

重复传入 `--proof` 即可合并独立测量结果，无需手工编辑。所有文件必须使用同一 `campaign`。每个文件中每个 `evidenceKey` 只能出现一次。对于同一个键，每个字段和每项交互在所有文件中只能报告一次。`probes` 和 `geometryErrorsPx` 必须位于同一文件。只有一个文件可提供基准测试，若包含负载记录，`workload.binaryHash` 必须与可执行文件匹配。未观测的项目仍为未测量。仅凭像素比较无法证明预期内容已显示。

```sh
npm run --silent check:viewer-readiness -- inventory.json --proof=load.json --proof=pixels.json --proof=observations.json > decision.json
```

第一条命令根据清单和报告生成 `campaign` 摘要。第二条命令读取同一次运行中独立收集的测量结果。退出码 1 表示存在未通过或未测量的标准。无效的证据会触发错误。只有全部通过才返回 0。请使用可信的本地测量结果。哈希可检测不匹配，不能验证提供者的身份。以下片段展示数据格式。

```json
{
  "version": 1,
  "binaryHash": "<sha256>",
  "reports": ["coverage.json"],
  "projects": [{
    "app": "shop",
    "repository": "owner/repository",
    "revision": "<commit>",
    "build": "<sha256>",
    "modelHash": "<sha256>",
    "screens": [{"id": "checkout", "route": "/en/checkout", "locale": "en", "times": [500], "probes": ["title", "toolbar", "total"], "dynamic": ["lazyLoad", "scroll", "stateChange"]}]
  }]
}
```

```json
{
  "version": 1,
  "campaign": "<assessment.campaign>",
  "cases": [{
    "evidenceKey": "<assessment.cases[i].evidenceKey>",
    "rendered": true,
    "ssim": 0.96,
    "probes": ["title", "toolbar", "total"],
    "geometryErrorsPx": [1, 3, null],
    "criticalMissing": 0,
    "falseVerified": 0,
    "localeMatched": true,
    "dynamic": {"lazyLoad": true, "scroll": true, "stateChange": true}
  }],
  "benchmark": {"machine": "<machine>", "platform": "<platform>"}
}
```

测量前在清单的每个屏幕中声明有序的 `probes` 和适用的 `dynamic` 检查。没有适用的交互时使用 `[]`。每项必需的交互都要在所有计划组合中无诊断问题地回放并观测到成功。未声明范围或没有适用用例的能力视为未测量。未预选的探针不计分。`null` 探针视为失败。两种必需语言各自的语言匹配率均须达到 99%。仅列入计划的语言不计分。 几何探针必须在双方视口中都至少部分可见。完全位于视口外的框视为缺失。

每个案例都需要独立检查渲染、语言、关键内容和验证结论。为每个预先选定的关键元素记录 x、y、宽度和高度的最大绝对误差。缺少的测量值使用 `null`。对齐参考图像和查看器图像后测量 SSIM。屏幕级标准要求所有必需的变体都通过。受阻的案例保留在分母中。仅执行成功和标题匹配无法证明内容可见。

如需离线计算像素和几何证据，请在评估前为清单中相应的屏幕添加有序列表，例如 `"probes": ["title", "toolbar"]`。在相同的路由、状态、语言、时间和视口下，按每个 CSS 像素对应一个像素独立截取两张图。将每张不超过 16 MiB 的不透明 8 位 RGB 或 RGBA PNG 放在配对文件所在目录内。以 CSS 像素记录相对于视口的矩形。

```sh
npm run --silent measure:viewer -- assessment.json pairs.json > pixels.json
```

```json
{
  "version": 1,
  "campaign": "<assessment.campaign>",
  "cases": [{
    "evidenceKey": "<assessment.cases[i].evidenceKey>",
    "reference": {
      "image": "reference.png", "sha256": "<reference SHA-256>",
      "boxes": [{"id": "title", "x": 32, "y": 20, "width": 240, "height": 48}]
    },
    "viewer": {
      "image": "viewer.png", "sha256": "<viewer SHA-256>",
      "boxes": [{"id": "title", "x": 33, "y": 22, "width": 240, "height": 48}]
    }
  }]
}
```

该工具检查图像哈希和尺寸，拒绝纯色图像，且不启动浏览器。它在有效的 11×11 高斯窗口中计算亮度 SSIM 的平均值（σ = 1.5，RGB 权重 0.299/0.587/0.114，总体矩，常数 2.55² 和 7.65²），并将结果限制在 [0, 1] 范围内。此方法无法检测所有色差。缺失、不唯一或无效的矩形按清单顺序记为 `null`。按 `evidenceKey` 将输出字段合并到对应的证据案例中。请单独提供 `rendered` 等独立观察结果。工具无法确认截图来源、状态或语义对应关系。

不设最低屏幕数量。`replay.screens` 报告去重后的屏幕数。所有计划中的屏幕仍计入质量指标。`replay.impact` 依次按受影响的仓库数、去重后的屏幕数和回放次数对问题排序。如果已知执行受阻的具体原因，排名中会显示该原因。原有的 `replay.causes` 计数保持不变。一次回放可能有多个问题。 通过 `replay.byProject` 查看各仓库的执行结果。`observations` 只统计独立测量。执行受阻可能导致无法发布，但本身不能证明图像或语言不匹配。

要求覆盖至少 30 个独立开源仓库和至少两种语言。发现率、渲染成功率和语言对应率均须达到 99%。98% 的几何测量误差须在 4 px 以内，95% 的屏幕须达到 SSIM ≥ 0.95。关键内容缺失和错误验证均须为 0，并且延迟加载、滚动和状态变化都须通过验证。

在 `benchmark` 中以毫秒数组记录首次地图、100 个屏幕分析、切换和重新加载耗时。`firstMapMs`、`hundredScreensMs` 和 `switchMs` 的最大值依次不超过 3,000、30,000 和 100。`reloadMs` 按最近秩计算的 p95 须 ≤ 500，且 `missedUpdates` 为 0。要求 `panZoomFps` ≥ 60，十进制单位下 `normalPeakBytes` ≤ 1 GB 且 `largePeakBytes` ≤ 3 GB。要求 `largeProjectScreens` ≥ 1,000、`elementsOnScreen` ≥ 10,000、`runs` ≥ 1,000。`crashes`、`sourceWrites`、`unauthorizedRequests`、`sensitiveDataLeaks` 和 `defaultBrowserLaunches` 均须为 0。只记录实际观测值，未测量的字段留空。

使用生成报告的同一可执行文件进行可选的 CLI 和服务器负载检查。该命令只输出本轮测试的部分证据，保留已审查项目的原始内容。它检查生成的 10 个 HTML 页面和复制的 TSX 示例的首次建图、100 和 1,000 个页面，以及单页中 10,000 个列表项的顺序。每次重新加载的计时从写入示例完成开始，直到服务器返回包含新文本的补丁，共 30 次。稳定性检查分别启动 1,000 个进程为两个页面建图，每次都在模型中核对不同的标题。遇到崩溃、遗漏更新、过期输出或可执行文件不匹配时停止收集。浏览器绘制、切换、帧率、内存峰值、安全监控和独立的用例观测仍未测量。请将已有测量结果保存在其他文件中。

```sh
npm run --silent measure:viewer-load -- inventory.json /path/to/dui > load.json
npm run --silent check:viewer-readiness -- inventory.json --proof=load.json > load-decision.json
```

负载检查开始前会核对报告与清单，不一致时中止。每次生成地图前后都会比较文件内容和元数据，重新加载时只允许对项目副本进行预期的测试文件修改。比较耗时不计入延迟，但可能预热文件系统缓存。`workload.checkedMaps` 记录已完成的地图比较次数。这种方法无法排除临时写入，因此 `sourceWrites` 仍未测量。

在可执行文件路径后添加 `--observe-inputs`，即可在批量生成地图和重新加载期间递归监视生成的输入目录。此选项在 Linux 上使用 inotify，在 macOS 上使用 kqueue。每段监视开始和结束时都必须检测到在同级目录中创建后立即删除的文件。监视出错、出现意外路径、遗漏探测文件或未检测到预期修改时会中止采集。仅在重复测量和重新加载各自的时段内允许测试程序修改指定页面和源文件，仍会比较文件快照。`workload.inputWatch` 记录 `observedWindows` 和 `transientProbes`。文件系统通知可能延迟、合并或丢失，也无法识别写入者。没有独立证据时，`sourceWrites` 仍未测量。

在可执行文件路径后添加 `--map-rss`，使用新输入额外生成四次地图。`workload.mapRssBytes` 以字节为单位记录 10、100、1,000 个页面以及含 10,000 个条目的单页的峰值常驻内存。macOS 使用 `/usr/bin/time`，Linux 使用 GNU time。读数缺失或无效时中止。峰值只覆盖单次地图生成命令，不包括已打开的查看器，因此不能用于判定 `normalPeakBytes` 或 `largePeakBytes`。

目前没有工具测量卡片切换、帧率或已打开查看器的内存。原有的 `--viewer-session` 选项操作的是 2026-12-21 移除的 React 查看器。在 GPUI 查看器检查提供这些值之前，请将 `switchMs`、`panZoomFps`、`normalPeakBytes` 和 `largePeakBytes` 留空。发布判定会将它们逐项报告为未测量。每次评估只使用一个基准测试文件。

### 按路径规划语言

在 Web 清单（`dui.json`）的顶层使用 `routeLocales` 为每个精确匹配的路径选择一种语言。它不会创建路径。查询字符串和片段不改变绑定。每个值必须是语言标签，且当 `locales` 列表非空时必须在其中。未绑定的路径保留原有语言选项。

```json
{
  "path": "/en/products/tea",
  "scenarios": [{ "path": "/ko/products/rice" }],
  "locales": ["en", "ko"],
  "routeLocales": { "/en/products/tea": "en", "/ko/products/rice": "ko" }
}
```

对于 Next.js App Router，自动发现会检查所选应用的 `.next/app-path-routes-manifest.json`、版本 4 的 `.next/prerender-manifest.json` 和 `.next/server/app` 下对应的非空 HTML。仅支持归属页面唯一、值为未转义 ASCII 且只占一个路径段的参数。每个清单上限为 8 MiB。自动展开最多接受 4,096 条经验证的路径，编码后的路径记录总计不超过 8 MiB。超出任一上限时保留模板，报告路由状态诊断，并且不发布不完整的列表。规划阶段各案例共享路径表和语言表。执行归档仍受原有字节上限约束。应用 `maxRoutes` 时静态路径优先。显式指定 `path` 或 `scenarios` 后，不再从动态模板自动添加路径。

当只有一个 `locale` 或 `lang` 参数，且其值匹配 `locales` 或应用的 `locales/`、`messages/` 目录下的目录文件名时，可将语言绑定到路径。`localesDir` 可指定其他目录。自动发现只读取不超过 2 MiB 的 JSON 对象。显式绑定优先。规划的语言无法验证翻译、Cookie 或服务器响应。请通过无浏览器执行结果检查所选文档。参见[候选状态](source-model.md)。

在本地运行[双语示例](../../examples/locale-products)可查看两条路由。每个预渲染屏幕的卡片标题显示具体路径。公开演示不包含此回归测试示例。

### HTML 卡片

预览源码模型时，查看器将所选组件根元素 `html` 上已解析的 `lang` 和 `dir` 应用于隔离文档或该卡片内的正文容器。子元素可以覆盖这些值。模型中 SVG 图形的直接子元素 `title` 和 `desc` 保留纯文本作为元数据。渲染器会略过其中不支持的标记并记录不确定性。仅凭这些属性无法验证翻译是否正确。

Web 截图会在 PNG 旁保存 `HASH-WIDTH.html`，并记录在 `observation.htmlSnapshot` 中：`file`、`bytes`、`fidelity`（以截图宽度重新渲染快照时不同像素的比例；在截图结束后于截图浏览器中测量，快照和 PNG 不变时复用）`omitted`（无法内嵌的资源，例如跨源图片或浏览器拒绝读取的画布）和 `assets`。至少 8 KiB 的字体或图片在每次运行中只以 `asset-SHA256.EXT` 在快照旁保存一次，快照按该名称引用它，因此共用同一字体的屏幕不会各带一份副本。`assets` 列出快照使用的名称。快照不含脚本。输入保留其值，打开的对话框保持打开，动画显示拍摄 PNG 时的状态。

当卡片在屏幕上宽度至少为 320 CSS px 且 `fidelity` 不超过 0.5 % 时，地图用快照绘制卡片，否则绘制 PNG。同时最多挂载 12 个快照框架，移出视口的卡片回到 PNG。框架是禁止脚本和同源访问的沙箱，查看器以只允许内联样式以及来自 `data:` 或查看器上该运行共享资源的图片、字体的内容安全策略提供快照。快照附带指向 `/archive/r/RUN/` 下的 `<base>`，因此资源名称在其所属运行内解析。验证依据仍是 PNG，检查器会说明卡片显示的是哪一种。


### 宽度预览

在检查器中，**宽度预览** 以 320 CSS px 以上的任意宽度显示所选界面。

项目可以运行时（与 **响应式预览** 条件相同），通过实时会话在运行中的应用里按该宽度从源码渲染界面，包含脚本。宽度改变时帧随之更新。它不记录为捕获，也不计入覆盖率。

否则（例如在项目之外打开的归档），改为按该宽度排版捕获的 HTML 快照，从最接近所选宽度的已捕获宽度开始。快照保留带媒体查询的样式表，但不包含其他宽度下由脚本选择的布局（例如在某个断点以下渲染另一种菜单的组件）。已捕获宽度标为已捕获，其他宽度标为未验证的 CSS 重排预览。若无法打开实时会话，对话框会说明原因并显示快照。

为说明快照在其他宽度下的可信程度，清单中设置了 `"htmlReflow": true` 的运行会把每个界面的快照按该界面的其他已捕获宽度（相同状态、场景和区域设置）渲染，并与该宽度拍摄的 PNG 比较。`report.json` 在 `htmlReflow.pairs` 中以 `path`、`from`、`to` 和 `mismatch` 记录每一对，并记录 `measured`、`reused` 和 `ms`。快照与 PNG 的名称是其内容的哈希，因此已用相同 dui 和 Chromium 构建测量过的对会从 `~/.dui/reflow` 读取而不再渲染；所有捕获都来自缓存的运行不做任何测量。快照预览列出这些结果；若该界面任一对差异超过 0.5 %，则提示脚本也会改变布局。

### Canvas 验证

用[本地资源包](render-gpui.md#serve-a-saved-run)运行 [GPUI 查看器检查](../../.github/workflows/gpui-viewer.yml)。

使用 npmgraph 归档确认了两个界面节点、一条附带来源与选择器依据的发现链接（标注未回放验证），以及 375 和 1280 像素的四张截图。Chrome 检查覆盖展开状态与宽度、从所选界面打开实时会话、在双控件夹具中编辑 `boolean` 与 `enum` 值并保存已验证修订、返回总览时保留所选界面、键盘焦点恢复、刷新和后退。已安装的 CLI 仍打开独立图库。

新地图中，若已捕获页面的 DOM 含有指向另一已捕获页面地址的同源链接，则绘制有向边。重复链接合并为一条边，仅在观测到该链接的宽度显示。它说明页面提供此导航选项；验证实际跳转还需回放。

链接边从卡片截图中通往目标的链接元素开始，而不是从卡片边框开始。查看器从截图记录的元素树中读取该元素：`href` 解析为目标路径且矩形非空的 `a` 元素。若多个元素通往同一界面，边从文档顺序中的第一个开始；选择卡片时也会为其余元素描边。边从卡片上下边框中较近的一侧直线穿出，同一卡片发出的边错开高度，互不交叉。起点按截图自身的坐标放置，因此在 PNG 和 HTML 快照上相同。在所显示宽度下没有这种元素的边，例如对话框边或折叠菜单内的链接，从卡片边框开始。跨行换行的链接记录为包住各片段的一个矩形，因此其边从该矩形的上边或下边中点开始，而不是从文字上开始。如需对比，可在 **Map options** › **连接起点** 中选择 **卡片边框**（URL 键 `edges=card`），所有边将像以前一样从卡片边框开始；选择 **链接元素** 则恢复从链接元素开始。

预览可接收一个或多个运行目录。省略参数时从 `~/.dui/projects` 查找已保存的界面地图。在 **Select workspace** 中选择项目、已记录的分支和版本。侧边栏依次提供工作区选择、主题和折叠。**Map options** 提供界面查找、连接模式、连接起点和捕获宽度。选择卡片可查看该界面的状态、宽度、验证结果、缺失截图原因、已观测链接依据及 **Open live session** 操作。返回总览时会保留所选界面。卡片分别统计已有状态和宽度中的未捕获格子、捕获后未验证格子与无法渲染格子数。带有归档输入状态的源码模型卡片提供可搜索的 **State** 控件，界面详情中也显示同一控件。它先列出声明的默认值，再列出其他声明状态，并按该界面可达输入分组列出类型派生的 mock 状态。URL `state` 参数仍是深链接；选中 mock 状态时，卡片显示紧凑的 `mock` 标记，并提供类型与源码位置来源。在 **Map options → All map cards** 中使用 **隐藏未解析标记** 可进行可逆的无标记对比。它会隐藏源码模型卡片上的未解析计数标记，同时保持卡片和模型几何不变；底层未解析事实仍保留在归档中。

原生桌面应用的概览为每组相连的屏幕绘制一棵生成树。选中屏幕后，高亮显示所有已记录的传入和传出连接，包括树之外的连接。箭头保留记录的方向与证据类型。未选择屏幕时，可将指针悬停在屏幕上预览这些连接。

同一项目 ID 在所有分支、工作树和版本中共用一个显示名称。首次保存截图时记录主项目的 `package.json` 名称，缺失时使用根目录名。`dui history` 为已有本地归档登记名称。

使用**查找屏幕**或 `Cmd+K` / `Ctrl+K` 筛选已捕获的路由。使用方向键在结果间移动，按 Enter 打开所选屏幕。原生桌面地图也支持按路由和显示名称搜索。按 Esc 可将键盘焦点返回查找屏幕按钮。 桌面地图控件还可切换缩略地图。如果 `/` 成功返回的文档在挂载期间转到同源路由，详情面板会显示请求路径和观测到的目标路径。

新的 Chromium 捕获在 CLI 和 MCP 的 `inspect` 以及网页和桌面检查器中提供 `screenEvidence`。捕获状态记录捕获检查的结果。页面验证还要求文档响应成功、到达请求的路由（或允许的入口重定向）、页面稳定，并存在匹配项目 `readySelector` 的可见元素。使用默认就绪条件时，页面身份保持未验证。若页面有唯一的同源 canonical 链接，检查器自动比较声明的地址与实际到达的路由。检查器显示观测到的标题。在 `mock`、`hybrid` 和 `live` 模式下，被追踪的运行时 API 请求还会记录 `observation.apiResponses` 条目，包含 `status`、`provenance`，以及在可读取精确响应体字节时记录可选的 `sha256`（精确响应体字节的小写十六进制 SHA-256）和 `bytes`（字节长度）；响应体不可用时省略 `sha256` 和 `bytes`，且永不持久化原始响应体。旧归档保留原有证据。

在网页查看器的**元素检查器**中开启**元素边框**可查看捕获中记录的元素边界。开启**对齐参考线**可查看所选元素的边线或两个控件之间的对齐偏移量。两个开关分别控制，默认关闭。查看器将同一屏幕、场景、状态和语言中可识别的同级控件与相邻的较窄和较宽捕获进行比较。如果两侧参考宽度下的边缘或中心线均在 1 个 CSS 像素内对齐，而所选宽度下这些对齐关系均已消失，检查器会显示控件对、偏移量和参考宽度。有意的响应式布局变化也可能出现。比较证据不足时，仍可手动检查记录的元素边界。 Chromium 捕获整页时，dui 会保留垂直滚动条占用的空间。较早的归档可能保存了浏览器为截图调整布局之前的坐标。如果 PNG 与元素边框不一致，请重新捕获页面。

在**地图选项 → 全部地图卡片**中，可以分别开启或关闭**元素边框**和**对齐参考线**。每张卡片使用当前显示图像的记录坐标。参考线标记该卡片上测得的最大响应式对齐变化。如果没有这样的变化，则标记捕获中最多互不重叠的同级控件共用的行和列。捕获缺失或无法唯一匹配时不显示叠加层。

在项目目录运行 `dui recheck RUN`，可复验捕获结果为未验证、不可渲染或已有页面验证未通过的单元格。复验使用当前项目，按归档中的路径、状态输入、宽度和语言区域重新渲染。使用自定义清单时，运行 `dui recheck RUN PROJECT MANIFEST`。MCP 工具 `recheck` 接受 `run`、`project` 和可选的 `manifest`。新归档仅含选中的单元格，`recheck.source` 指向原归档，`selected`、`skipped`、`resolved` 和 `remaining` 分别记录选中、跳过、已解决和待解决的数量。仍有项目缺少证据时，CLI 退出码为 `5`。原归档中的单元格全部通过时，退出码为 `0`，无需启动渲染器或创建归档。

评审 PR 时先捕获两个分支，再运行 `dui diff --base main --regressions-only --markdown`。比较使用各分支上该应用的最新捕获，跳过选择性复验和实时编辑记录。要指定确切的运行目录，使用 `dui diff BEFORE AFTER --regressions-only`。工具按路由、场景、状态、宽度和语言区域匹配单元格，分别比较捕获验证与页面验证。只有基准分支已通过、变更分支有明确未通过记录的检查才计为回归。JSON 在 `verification.regressions` 中列出受影响的单元格，同时报告已比较的检查数和未匹配的单元格数。缺少证据的检查保持未知。比较完成时，确认有回归的 CLI 退出码为 `5`，无回归为 `0`。没有任何可比较的检查时，判定为 `inconclusive`，仅回归模式的 CLI 退出码为 `2`。向 MCP `diff` 传入 `regressionsOnly: true` 可获得相同的判定数据。

GitHub 的 **Compare base and head captures** 检查在 PR 打开或更新时运行。它检出事件中的两个提交 SHA，使用基准提交构建的同一 dui 二进制文件，为双方共有的每个网页项目分别生成新归档。工具通过 Git 跟踪的 `index.html` 或与 `package.json` 同目录的 `dui.json` 发现项目。嵌套静态页面归入上层项目，npm 应用按锁文件安装依赖。如果所选配置指定了本地命令且没有 URL，两个检出目录会在发现路由前分别运行各自的 npm 构建脚本（如有）。构建失败时比较结果为不确定。当可运行捕获宿主不同于默认源码地图发现时，项目可以提供可选的 `dui.capture.json`。如果项目的捕获宿主无法启动，比较结果为不确定；检查不会改用其他宿主。路由、状态输入、宽度、语言区域和就绪条件来自各提交的项目配置和 dui 自动发现。作业摘要显示两个 SHA、未匹配的项目或单元格以及每项新增失败的观测证据。确认回归或无法判定时检查失败，推送修复提交后会重新捕获。编辑 PR（包括更改目标基准分支）也会重新运行该检查；为避免不必要的重启，请参阅[工作流程 §7](workflow.md#7-拉取请求pr)中的安全编辑方式。

地图先根据捕获数据估算画框尺寸。渲染后，使用包含标题的卡片实测高度计算行位置和连线间距。图片加载或卡片尺寸变化时，地图会重新布局。

在 `chrome-oracle geometry` 的报告中，渲染器定位未验证的每个模型元素在 `positioningSources` 中按节点 ID 存储一次。每条记录包含 `reason`、`approximation`、`properties` 和 `parentSourceNodeId`。从 `positioningExclusions` 或 `rows[].positionUncertainty` 中的 `sourceNodeId` 开始，沿 `parentSourceNodeId` 查找到 `null`，即可按由近到远的顺序列出定位不确定的元素。如果受影响的元素自身定位不确定，就从它开始。没有匹配 Chrome 元素的祖先也会列出。`relativeRows` 和 `relativeExclusions` 中的 `rootNodeId` 指向同一个最近来源。

按最近来源分组统计得到的是指向该来源的行数。如果路径上还有其他来源，仅消除最近来源的不确定性后，该行仍会被排除在页面坐标测量之外。即使消除了最后一个来源的不确定性，也不能证明框的几何信息正确。请重新运行比较进行测量。

无法读取样式表时，任何元素的 `display` 都可能保持未解析。此时，对于 `head`、`style`、`script`、`title`、`template` 等由 HTML 隐藏的元素，布局采用 [HTML 标准 §15.3.1](https://html.spec.whatwg.org/multipage/rendering.html#hidden-elements) 的默认值，因此不会绘制其源文本。这并不是证明：该值仍为未解析，样式表仍会被报告，源文本也保留在模型中。如果有已证明的 `display`，例如 `style { display: block }`，元素仍会显示。HTML 不隐藏的元素保留其盒子。

### 参考比较的来源证据

将 `chrome-oracle audit` 或 `chrome-oracle geometry` 的结果用作回归证据前，先检查报告中的 `provenance`。两个工具接受相同的可选证据，不改变评分或排除规则。使用以下命令运行样式审计：

```sh
cargo run --locked -p dui-check --example chrome-oracle -- audit \
  --model expanded.json --component COMPONENT --chrome chrome.json \
  --out report.json --fail-on-wrong
```

使用以下命令将盒子与同一参考数据进行比较。`--boxes` 为必填项。

```sh
cargo run --locked -p dui-check --example chrome-oracle -- geometry \
  --model expanded.json --component COMPONENT --chrome chrome.json \
  --boxes boxes.json --out geometry.json
```

`dui layout-boxes` 无需浏览器即可生成这些盒子。请传入参考数据的视口和 `scroll` 位置：

```sh
dui layout-boxes expanded.json --component COMPONENT --width PX --height PX \
  --scroll-x PX --scroll-y PX --tree-out tree.json --out boxes.json
```

指定 `--scroll-x` 或 `--scroll-y` 时，`--out` 中的盒子位于滚动后页面显示它们的位置，并已应用变换，与 `getBoundingClientRect()` 的结果一致。不指定时，盒子保持布局坐标。固定盒子留在原处，粘性盒子保持在视口内，滚动位置止于内容末尾。这些选项仅用于此比较。查看器自行移动页面。

这些盒子缺少的信息从模型读取：不确定的位置、适用性未知的字体和占位符。只有当模型中有已解析的纯色时才比较背景。图像、渐变、未解析的值以及浏览器为控件提供的背景，在报告中均列为不可比较并注明原因。仍有以下限制：

- 行内级盒子中的滚动容器所隐藏的内容仍计入页面长度。
- 单独布局的行内级盒子中的固定盒子或粘性盒子随该盒子移动。
- 视口的滚动条不占空间，从右到左的页面不会滚动到负位置。
- 变换未解析的盒子没有位置。报告将其保留为未验证。
- 对于页面未自带的字体（例如 `system-ui`），文本按 dui 查看器的绘制方式使用查看器的字体测量，而 Chrome 使用本机字体。这些行仍参与比较，报告在 `machineFonts` 中列出字体，因为这种差异可能来自字体而不是布局。

使用以下命令显式采集参考数据。对于本地构建，将 `--url URL` 替换为 `--html dist/index.html --root dist`。入口文件及其资源须位于服务根目录中。工具将运行中的浏览器版本与 UA 基准资料版本分别输出到标准错误流。未显式指定两个最小字号时使用基准资料。运行 `npm run test:oracle-alignment`，在 `en-US` 和 `ko-KR` 下比较工作进程和 Chrome。跳过浏览器检查时，一致性仍未验证。

```sh
cargo run --locked -p dui-check --example capture-chrome-reference -- --capture \
  --url "http://127.0.0.1:PORT/route" \
  --width 1440 --height 920 \
  --locale en-US --timezone UTC \
  --out reference.json
```

1. 冻结展开所用的完整生产构建产物和采集参考时服务器提供的完整产物。采集时记录各自不可变归档的 SHA-256，通过 `--model-build-sha256 HEX --chrome-build-sha256 HEX` 传入两个摘要。工具信任这些记录。未知的摘要请省略。源码修订号、样式表哈希或相同的目录名都无法确定两个构建的身份。
2. 通过 `--model-width PX --model-height PX` 传入已记录的展开尺寸。确认 `--boxes` 中的框来自同一次展开和同一视口。Chrome 转储提供 `viewport` 和最终 `url`。对照 `executedDocument.url` 或组件唯一的屏幕路由检查最终路由。查询参数和片段的差异也计入比较。
3. 比较相同阶段。对于 `settle.settled: true` 的参考，通过 `dui expand --execute --execute-time-ms settle` 选择已稳定的状态，并检查 `executedDocument.time.selection`。初始 HTML 文档尚未反映脚本效果。合并执行结果无法证明确切阶段。

只有 `matched` 表示上述字段一致。将行变化归因于回归前，先检查参考的有效性及现有验证排除项。对于 `inconsistent` 或 `insufficient`，原始行仅供探索。查看 `conflicts` 和 `missing`，再重新采集兼容的证据。缺少 `provenance` 的旧报告也仅供探索。

显式采集 Chrome 几何数据时，请在页面稳定后、测量前让 CSS 动画停止。结束正在运行的有限 CSS 动画和过渡，将无限 CSS 动画固定在时间 0，保留滚动时间线和脚本动画。在 `dump.settle.styleAnimations` 中记录 `mode` `finish-finite-hold-infinite-at-zero` 以及 `finishedTransitions`、`finishedAnimations`、`heldAtStart`、`failed` 和 `running` 的数量。参考模式不会为所属元素添加属性。

两份报告均在 `provenance.chrome.styleAnimations` 中保留模式与计数。检查 `failed` 和 `running` 是否均为 0。固定的循环动画没有稳定的结束状态。缩放为 0 时可能没有可见框，因此除了误差数量还需检查比较总数。旧数据缺少此证据。动画时间信息不改变来源判定、排除或计分规则。

### 查看器设计系统

查看器在首次绘制前应用已保存的主题。选择系统主题时，即使归档仍在加载，也会跟随设备的外观变化。

使用[共享调色板](../../apps/desktop/src/tokens.rs)和 GPUI 控件。为图标按钮提供无障碍名称，关闭详情时恢复键盘焦点。在 390×844 和 1440×920 下检查两种主题的导航和界面间连线，确保标签清晰，控件无遮挡。

<a id="document-preview-scheme"></a>

### 重新打开屏幕时的文档颜色

每张卡片打开时都会使用 `documentStyle.colorScheme` 中保存的[文档配色方案](source-model.md)。如果配色方案未经证实，卡片使用浅色并将 `colorScheme` 报告为未确定。查看器的初始主题不能证明文档的配色方案。在 WebAssembly 查看器中选择主题会覆盖预览设置，直至关闭查看器。重新选择浅色也会保留该显式选择。保存的模型保持不变。

执行 `npm ci` 后，将 `DUI_GPUI_WEB_DIR` 指向构建好的查看器。在[搜索示例](state-machine.md)中加入一条不指定配色方案的[已编译规则](../../fixtures/state-replay/scheme.built.css)。

```sh
cargo build --locked -p dui
app=$(mktemp -d)
cp fixtures/state-replay/index.html "$app/"
cat fixtures/state-replay/catalog.built.css fixtures/state-replay/scheme.built.css > "$app/catalog.built.css"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/client.ts
home=$(mktemp -d)
run=$(HOME="$home" target/debug/dui --offline map "$app" | jq -r .output)
HOME="$home" target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --inputs fixtures/state-replay/inputs.json --execute --width 390 --height 844 --out "$run/expanded-model.json"
jq '.documentStyle | {rootFontSize, colorScheme}' "$run/expanded-model.json"
cp "$run/expanded-model.json" "$home/before.json"
HOME="$home" target/debug/dui --offline serve "$run" --port 0 --viewer gpui --no-execute
```

在输出的地址后加 `?reports=all` 并打开。在 390×844 下检查，然后在 1440×920 下重复。两个查看器都能从编译后的目录示例中确认 `rootFontSize` 为 16px。只有 `colorScheme` 尚未确定。聚焦 Web 查看器的主题按钮，按 Enter，再点击该按钮。两次选择后，未确定项均为 0。停止服务器后，运行 `cmp "$home/before.json" "$run/expanded-model.json"`，确认模型未变。

作为对照，仅使用 `catalog.built.css`。该文件指定浅色，因此两个查看器的初始报告均有 0 个未确定项。较早的记录可能缺少根元素字号。比较[两个查看器的报告](https://github.com/de-novo/dui/issues/2320)时，请将 `colorScheme` 与其他缺失的证据分开。

上面的 0 只统计 `unresolved` 项。在此目录示例中，GPUI Web 还会将 `system-ui` 的替换情况单独记录到 `unrenderable` 中。检查[换行位置](#system-ui-line-break)时一并核对这项记录。

<a id="system-ui-line-break"></a>

### 检查系统字体的换行位置

使用[上面的目录示例](#document-preview-scheme)。编译客户端后，在映射前将样式表替换为[窄版示例](../../fixtures/state-replay/narrow.built.css)。分别以 390×844 和 1440×920 映射并展开。在两个查看器中打开各自保存的模型，对照同一台机器上浏览器运行的同一构建，比较 **Search** 和 **Retry** 所在的行。

```sh
f=fixtures/state-replay
cat "$f/catalog.built.css" "$f/narrow.built.css" > "$app/catalog.built.css"
cargo test --locked --manifest-path adapters/render-gpui/Cargo.toml --lib shared::system_ui::
```

为按钮指定[页面字体](../../fixtures/state-replay/page-face.built.css)后重复检查。使用查看器已锁定版本的常规字重字体文件。

```sh
manifest=$(cargo metadata --locked --manifest-path adapters/render-gpui/Cargo.toml --format-version 1 |
  jq -r '.packages[] | select(.name == "damascene-fonts-roboto") | .manifest_path')
cp "$(dirname "$manifest")/fonts/Roboto-Regular.ttf" "$app/control.ttf"
cat "$f/page-face.built.css" >> "$app/catalog.built.css"
```

在 [macOS 对照测试](https://github.com/de-novo/dui/issues/2371)中，宽度为 167px 时，使用 `system-ui` 会让 **Retry** 换行。使用页面字体时，两个按钮在同一行。其他系统上的字体度量可能不同。

当不带引号的 `system-ui` 选中内置的 Roboto 时，GPUI Web 对能确认字形边界的普通文本段使用宿主测得的宽度。由页面字体提供的字形仍使用该字体。由于轮廓和垂直度量仍来自 Roboto，Web 报告会将 `fontFamily` 标记为 `unrenderable`。如果宿主无法测量某个文本段，或样式明确指定了可变字体轴，报告也会说明查看器需要保留内置字体的宽度。即使两个按钮都使用页面字体，标题或输入框仍可能使用通用字体。macOS 系统字体在每个字号下的字距都不同。因此在缩放的卡片上，两个查看器都按页面字号确定字形位置，再缩放这些位置，使文本在卡片中所占的比例保持不变。桌面查看器保留原有的字体选择方式。此对照测试不改变[支持矩阵](support-matrix.md)的判定。

在测量的文本段内，查看器按字形簇调整位置以适应测得的宽度。附加符号随基字符一起移动。无法确定安全边界时，保留内置字体的宽度。

<a id="portable-source-map"></a>

### 在地图中查看组件源码预览

在可信本地项目的 `dui.json` 中声明可独立编译的 SwiftUI 或 Compose 源文件及入口。路径相对于该文件。

```json
{
  "sourcePreviews": [
    { "source": "ios/Settings.swift", "entry": "Settings" },
    { "source": "android/Settings.kt", "entry": "example.Settings" }
  ]
}
```

依次运行 `dui map .` 和 `dui open`。卡片显示源码声明并保持未验证。`dui map` 编译组件，并将布局元素和观测到的状态转换连同源文件 SHA-256 一起保存。查看器目前还不显示该预览及其开关（[#2781](https://github.com/de-novo/dui/issues/2781)）。生成地图需要 Swift 6 或 Kotlin 2/JDK。打开已保存的地图只需要查看器。保存的预览并非真实的 iOS 或 Android 界面。要在卡片上显示真实界面，请用 `dui map attach` 关联模拟器或设备录制。

卡片标识由项目、源文件和限定入口名决定。缺少源文件或遇到不支持的调用时，归档会保存原因，查看器目前同样不显示该原因。从相应的本地项目打开归档时还会检查当前声明和源文件摘要。更改后再次运行 `dui map .`。源码预览的原生捕获尝试数和验证数均为零。通过 `dui map attach` 关联原生录制时须指定匹配的快照 ID 和屏幕 ID。所选宽度下没有截图的原生源码卡片会按录制本身的宽度显示该录制。仓库中的示例即是如此。**Source preview native captures** 工作流不加修改地用 SwiftUI 构建 `fixtures/source-preview/Settings.swift`，用 Jetpack Compose 构建 `Settings.kt`，并在 iPhone 模拟器和 Android 模拟器上截图。每张图片连同源文件、宿主与图片 SHA-256、设备、操作系统和工作流运行记录保存在 `fixtures/source-preview-native/recordings/`。Pages 演示会关联这些截图；若截图后源文件发生变化则构建失败。

## 2. 模块与依赖

网页查看器加载 GPUI WebAssembly 包，桌面端使用原生 GPUI 入口。两者均使用 `dui-layout` 计算的模型坐标。分别验证两个入口。参见[运行约定](roadmap.md)。

## 3. 数据与导航

以 `packages/schemas` 中的公开 JSON Schema 作为传输契约。按契约检查 Rust 输出，并生成 TypeScript 传输类型。外部 JSON 在统一入口解码为查看器模型。允许新增字段。用旧格式解码器读取当前无版本的归档，新归档记录模式版本。版本不受支持或必填字段无效时，只对该次运行显示数据错误，其他记录仍可打开。

已保存的运行记录不可变。标识和 Git 信息来自 `snapshot.json`，格子的证据来自 `report.json`，连接结构来自 `graph.json`。在所选运行内查询不透明 ID。分支与工作树用于筛选历史。路由为 `/projects/$project/runs/$run`，校验查询键 `screen`、`state`、`width` 和 `view`。省略可选键可打开总览。列表、地图和详情共用同一选择项。后退、刷新或通过键盘返回后恢复选择。缺失的格子显示为不可用。

Rust 监听回环地址。在 `/api/runs/$project/$run` 提供已完成的运行，通过该运行内的引用查找图像。查看器导航返回静态入口页。缺失的 API 记录或资源分别返回对应错误。实时修改权限限于所属本地会话。导航 URL 不包含控制凭据或文件系统路径。

### 查看捕获的状态

从该次运行的 `report.json` 中选择一个单元格的 `state` 和 `width`。

```sh
dui inspect RUN_DIRECTORY '{"state":"STATE_ID","width":768}'
```

MCP 工具 `inspect` 接受 `directory` 和相同的 `selection` 对象。每项记录包含源码位置、所属函数、实例、编译器类型及已观测的值。实例 ID 仅在该单元格内有效。添加 `slot` 和 `instance` 可选择一项。添加 `value` 可验证候选布尔值或枚举值，不修改状态。`editable` 表示捕获时具有 setter 且类型受支持。缺少实例记录的旧归档返回 `instance-evidence-unavailable`。

## 4. 实时编辑与失败处理

遇到未知状态、无效归档输入或排队期间的输入变化时，保留静态视图。CLI 和查看器以相同方式解析命名状态。除选择项和修订版本外，查看器还按还原后的输入和系统语言区分任务。成功时，`execution.origin` 区分磁盘缓存命中（`cache`）与新执行（`run`）。`execution.mocked` 表示模型是否含有模拟值。

地图和卡片列表绘制预览时不再额外生成工作台文档。大量固定尺寸的新预览每帧最多挂载 16 个。移动地图或选择卡片时，每帧绘制一个排队的预览。停止输入 100 ms 后恢复正常批次。大型地图的适应视图可缩小到 0.25%。在手机上，即使归档中没有已捕获的单元格，模型预览也会显示其逻辑宽度。选中的卡片、已挂载内容的更新、导航锚点和记录的滚动位置会立即处理。等待中的预览显示省略号。总览缩略图不播放聚焦过渡动画。

查看器从归档模型的修订版本 0 开始订阅更改。补丁仅应用于其声明的基础版本。错过更新时，查看器会同时替换完整的模型和图。

每个查看器标签页中的地图和移动卡片组最多共享 4 个活动请求名额。后台卡片最多占用 3 个，为选中的卡片保留 1 个。轮询间隔内仍占用名额。选中等待中的卡片会立即唤醒队列。若服务器已收到该任务，下次前台轮询会提高其优先级，无需重启。后台请求发送的 `background=1` 不改变执行标识或结果。每个服务器会话最多同时执行 2 个任务，其中后台任务最多 1 个。这样能降低工作进程的内存峰值，但可能延长所有预览完成所需的时间。等待中的卡片保留静态内容。已取消的请求会退出队列，传输失败时先释放名额再重试。

桌面端和移动端卡片分别标明磁盘缓存和模拟数据，并保留验证警告。仅当当前模型修订版本的响应仍在等待时才继续轮询。如果响应已过期或修订版本不匹配，则保留静态卡片，直至选择或当前修订版本发生变化。

文件监视包括 JavaScript 分块和生产构建产物的变化。受监视的源文件修改后，查看器要求执行使用的构建产物中至少有一个晚于该修改。这能检测过期产物，但无法证明构建所用的源代码。磁盘缓存在执行前后比较已知依赖的哈希值，并检查后来发现的依赖的修改时间。选定的静态文档存在开放或封闭的影子树时，普通 DOM 会遗漏其内容，因此保留静态回退视图。

检测到变化后，监视器在更新模型前每隔 20 毫秒重新检查文件大小和修改时间。连续两次结果相同或完成三次额外扫描后即停止。这样可以将短暂的截断和重写合并为一次更新，并限制持续构建时的等待时间。写入期间的较长停顿仍可能产生多次更新。

**画面先于分析。** dui 跟随正在运行的本地服务器时，保存改变了什么由该服务器最先告知，因此源代码分析让位于画面。文件每秒查看一次。没有画面正在生成且距最后一次保存已过两秒时，才分析保存的内容；最迟在第一次保存后六秒开始；服务器消失或某个屏幕开始没有画面时则立即分析。在此之前，`/api/source-model` 的 `watch.status` 为 `stale`，原因为 `saved-sources-not-analysed-yet`。`/api/live` 按最新的分析给出每个屏幕在源代码中的位置 `place`：`file:line:column`；若该文件在分析之后又被保存，则只给出文件名。启动时的第一次分析不等待。

**同步实时地图。** 使用 `dui open --server` 时，GPUI Web 查看器跟随最近一次可用的路由分析。添加或删除文件后，系统会在 2 秒内安排分析。分析期间可以腾出一个后台加载名额供新路由使用。即使分析失败，原地图也会恢复加载。每条路由都执行自己的页面。后台加载可共享内容完全相同、完整可读且没有导入的样式表的解析规则。相对 `@import` 会根据页面或样式表的 URL 和当前记录的响应重新解析。新屏幕占用第一个空位或排在末尾。链接同时出现，绘制新画面的优先级高于等待中的卡片。首次加载期间可以继续保存其他文件。从未有过画面的屏幕也是如此：保存不会中断其首次加载，它会与因保存而变化的屏幕轮流加载。如果所选屏幕的保存连续 10 秒没有间歇，会同时加载一个尚无画面的屏幕。当窗口改变尺寸且没有其他窗口使用原尺寸时，dui 会暂停原尺寸的后台加载，并按原有时限保留画面。若加载过程中服务器的响应发生变化，查看器会保留加载标记，直到确认输入或获得新画面。删除屏幕后原位留空。如果该屏幕已选中，则保留其位置直到关闭选择。卡片显示删除提示，下方保留原路由。其他卡片保持原来的行和列。手动调整后的视图保持缩放比例和平移位置。点击适应（Fit）会填补空位。出现新的解析错误或无法解析的导入时，保留上一张地图。只有运行中的路由器知道的屏幕也会保留。`/api/live` 在 `map` 中发送当前的 `nodes` 和 `edges`，`gone` 仅列出初始源码分析中存在、现在已消失的屏幕。后来添加的屏幕离开当前快照后即会消失。删除路由时，dui 取消所有尺寸下该页面的执行，包括已暂停的尺寸。重新使用同一地址会打开新页面。迟到的模型不会覆盖删除提示。最后一个可见屏幕消失后，查看器仍会继续监听。

**只有路由器知道的路由。** 如果 `dui map` 运行过项目的路由器，打开该记录时会保留路由器找到的页面。仅分析源码可能会遗漏这些页面。保存页面文件后，其画面立即更新。查看器无法证明路由器的构建读取了哪些文件，因此会在打开记录后以及每次可能影响路由的变更后在后台重新运行路由器，使用与 `dui map` 相同的代码和限制，不启动浏览器。运行成功后，如果保存只改变了 JSX 标签之间的文字、`className` 中的字符串或样式表的规则，则不会启动运行。更改 `@import` 等指向文件的规则仍会启动运行；CSS 模块、提到路由器的文件、新增或删除的文件，以及运行期间的任何保存也是如此。表达式中的文字（如 `t("orders")`）同样会启动运行，因为字符串可能是路径；保存语言文件也会启动运行。距最后一次保存满半秒且没有正在生成的画面时开始运行。即使保存不断，也会在第一次保存后 10 秒开始。在 Linux 上，其进程使用最低优先级。只有运行成功后，页面列表才会改变。在此之前，展开的侧栏会针对整张地图提示一次：路由来自已保存的地图，或者可能已过期。运行失败时保留已知页面，并在侧栏显示原因。下一次运行随下一次任意保存进行。因达到限制而结束的运行则不同：同一个路由器在每次保存后只会再次达到限制。只有在含有路由器的文件、应用自身模块和样式表之外的文件（如 `package.json`、锁文件、Vite 配置或 `.env`）、新增或删除的文件发生变更，或者重新打开查看器时，才会再次运行。侧栏会说明这一点。`/api/live` 在 `routes` 中以 `status`（`unconfirmed`、`old`、`failed` 或 `limited`）和 `reason` 报告相同信息。使用 `--no-execute` 时不运行路由器，已保存的路由保留标记。`dui desktop` 列出已保存记录中的页面，不显示此标记。

保存与加载重叠时，服务器的部分响应无法确认新发现的输入。不同的查询参数保持独立。如果脚本只有一个数值型版本参数 `t` 或 `v`，页面已加载两个版本，并且同一次服务器检查确认旧地址现在也返回新版本的字节，dui 可以停止跟踪旧地址。此规则也适用于最初没有版本参数的地址。

启用 `?reports=all` 后，GPUI 报告在 `mapPlaces` 中记录卡片位置及边界，在 `mapLinks` 中记录连接两端，在 `mapFrames` 中记录实际布局尺寸，在 `times.viewport` 中记录请求模型时指定的尺寸，在 `selectedLines` 中记录所选画面最多 2048 个字符的文本。

无浏览器工作进程对各轮执行中读取的 HTML、脚本、延迟加载模块、本地响应、链接样式和资源的实际字节计算哈希。如果读取结果冲突、文件变化或路径无效，则保留静态回退视图。即使文件大小和修改时间不变，磁盘缓存和查看器缓存也会重新核对哈希。本地文件标识仅供内部使用，执行摘要只提供 `evidence.buildEvidence.runtimeFiles` 和 `producerBound`。

配合的构建工具可在归档的 `snapshot.json` 中加入 `buildProof`。版本 `1` 要求两个非空的 `{path, sha256}` 记录数组。`sources` 必须与模型中相对于项目根目录的全部文件及其当前字节一致。`artifacts` 的路径相对于所选构建根目录，必须涵盖工作进程使用的全部本地文件。使用唯一且无符号链接的相对路径，以斜杠分隔，SHA-256 使用小写十六进制。合计上限为 8,192 条和 256 MiB。存在源输入时，提供 `inputsSha256`，对应 dui 将文件引用替换为实际值后按对象键排序并紧凑序列化的 UTF-8 JSON。没有输入时省略该字段。

构建工具必须在同一次构建中将源文件与产物关联。此检查验证声明的一致性，无法证明工具的可信度或缺失的响应。声明无效时不计入执行成功。没有声明时 `producerBound` 为假，仍应用实时修改时间检查。构建匹配不代表像素验证或发布审核通过。

[2026-12-12 · #1036](https://github.com/de-novo/dui/issues/1036) 实时会话的 `set` 和 `reset` 修改会话状态。两条 `save` 路径都发布带有图片和报告的运行记录，项目源码保持不变。

在 Unix 上，`dui source-edit REQUEST_JSON` 和 MCP 工具 `source_edit` 接受相同的请求。预览在项目相对路径指定的 TSX 入口文件中精确匹配唯一的 JSX 文本节点。它必须是元素的唯一子节点，且源码模型中相同字节范围内的字面量必须与之相符。支持字母、数字、中间的空格、常用标点以及除 `<`、`>`、`&`、`{` 和 `}` 以外的 ASCII 标点。原始源码和拟议修改都必须能解析，且所选位置的整段文本是唯一子节点。不支持表达式、实体、批量修改或任意补丁。

若文本重复，运行 `dui map . --entry src/App.tsx`，在归档的 `source-model.json` 中选择文本节点。确认 `location.file` 与 `entry` 相同。在两个请求中都加入可选的 `target` 对象。从对应的 `files[]` 记录中复制 `sha256`，从节点的 `location` 复制 `start` 和 `end`（以 UTF-8 字节计，不含结束位置）。哈希过期或范围不准确时会直接失败，不会寻找其他匹配项。未指定目标时，文本必须在入口文件中唯一。修改会影响渲染该字面量的所有实例。

预览在映射后再次检查源码。所有者、组或权限更改会使令牌失效。应用时也会拒绝可能更改这些属性的文件替换。

修改前后的文件都不能超过 2 MiB。使用以下命令在临时项目中复现检查 `cargo test -p dui --test source_edit --locked -- --nocapture`。预览和应用都会拒绝只读文件。在 macOS 和 Linux 上，为避免替换文件时丢失元数据，两者也会拒绝带有扩展属性的文件。唯一的例外是由 macOS 管理的来源属性。

`{"op":"preview","project":".","entry":"src/App.tsx","before":"Ready","after":"Complete"}`

预览返回新旧文本、UTF-8 左闭右开字节范围和 `token`，不写入文件。核对后将操作改为 `"op":"apply"` 并附上返回的 `token`，再次提交。文件过期、请求改变、匹配有歧义或路径含链接时，在替换前拒绝。应用时锁定文件，再次检查并原子替换。锁为建议锁，请暂停其他编辑器的写入。从磁盘重新生成的无浏览器源码模型必须确认文件哈希、范围和新字面量。替换后若验证失败会返回 `written: true`。重试前先检查文件。单独运行 `dui map . --entry src/App.tsx` 检查新归档和未改变的对照项。

一个本地 dui 进程持有实时会话的宿主与渲染器。CLI 和 MCP 通过会话 ID 访问该进程。查看器通过回环地址读取同一会话的修订号和最近观测的画面。已保存的图像标为归档。实时详情展示运行中目标的最近观测帧和编辑状态。修订号变化时刷新，丢弃迟到的旧响应。

使用核心的 Decider（命令 → 事件与效果），外层负责释放资源。操作为 `open → inspect → set/reset → save → close`，其中查询、编辑、保存可重复。查询返回所有者、实例、源码位置、类型、当前值和可编辑性。每次编辑带上会话、格子、实例、预期修订号和请求 ID。同一会话的编辑串行处理。类型无效、实例不明确或修订号过期时，在写入前拒绝。同一请求重试时返回已记录的结果，同一 ID 携带不同内容时拒绝。

写入后回读值，并核对 DOM 或无障碍树的可见结果。写入后验证失败时返回观测值和原因，递增修订号并标记未验证。渲染器断开时使会话失效，可从归档格子重开。保存时原子地发布新的本地运行记录。关闭时释放持有的渲染器与宿主。切换格子不会改变正在执行的编辑的目标。

首个客户端启动同一二进制的后台实例。在 `~/.dui` 中使用用户私有锁协调启动，绑定成功后写入回环地址。后续客户端复用该实例。会话 ID 失效后需重新打开格子。查看器通过同源请求读取 JSON，CLI 和 MCP 发送经过认证的本地命令。详情打开时轮询会话修订号，关闭后停止。

```text
open(project, run, cell, requestId) -> session, revision
inspect(session, cell) -> revision, controls[], observation
set(session, cell, instance, slot, value, expectedRevision, requestId) -> editResult
reset(session, cell, instance, slot, expectedRevision, requestId) -> editResult
save(session, cell, expectedRevision, requestId) -> project, run, cell
close(session) -> closed
editResult = {session, cell, instance, slot, revision, observedValue, status, reason?, evidence}
```

重置将所选控件恢复到会话打开时的值。保存时记录最近观测的修订号及验证结果。先检查请求 ID，再检查预期修订号，因此响应丢失后重试仍返回首次结果。请求结果保留至会话关闭，所属进程重启后旧会话失效。若目标应用的版本与归档不同，则单独显示实时运行的来源。

### 通过 CLI 或 MCP 使用实时会话

将 JSON 对象传给 `dui live '{…}'`，或作为 MCP 工具 `live` 的参数。选择归档目录和报告中的单元格，将下列占位符替换为返回的会话、实时实例和槽位 ID。 对于 `dui map` 生成的归档，可省略 `manifest` 以重新发现项目。

```jsonl
{"op":"open","project":"PROJECT","manifest":"MANIFEST","run":"RUN_DIRECTORY","cell":{"state":"STATE_ID","width":768},"requestId":"open-1"}
{"op":"inspect","session":"SESSION","cell":{"state":"STATE_ID","width":768}}
{"op":"set","session":"SESSION","cell":{"state":"STATE_ID","width":768},"instance":"INSTANCE","slot":"SLOT","value":true,"expectedRevision":0,"requestId":"edit-1","expect":{"selector":"#menu-toggle","text":"Close"}}
{"op":"reset","session":"SESSION","cell":{"state":"STATE_ID","width":768},"instance":"INSTANCE","slot":"SLOT","expectedRevision":1,"requestId":"reset-1","expect":{"selector":"#menu-toggle","text":"Open"}}
{"op":"save","session":"SESSION","cell":{"state":"STATE_ID","width":768},"expectedRevision":2,"requestId":"save-1"}
{"op":"close","session":"SESSION"}
```

每次编辑使用唯一请求 ID，丢失响应后可重发相同请求。对于 set 和 reset，`expect.selector` 必须匹配一个可见的 HTML 元素，去除首尾空白后的文本必须等于 `expect.text`。写入后断言失败仍会推进修订号，并返回 `unverified`、观测值和文本。reset 恢复打开时的值，close 释放浏览器和主机。空闲会话在 30 分钟后过期。save 返回 `~/.dui` 下新归档的路径。运行 `dui open`（或 `dui open RUN_DIRECTORY`）打开内置查看器，或向 `dui inspect` 传入保存的目录和单元格。归档包含 PNG、SHA-256 摘要、观测值和文本断言、编辑序列及 Git 来源。再次实时编辑时打开原始单元格。

### 热编辑延迟基线

在固定版本的 React inspect 夹具上交替编辑 30 次，从所有者进程接受请求到验证状态值及可见文本，**p50 为 111.4 ms**，**p95 为 112.9 ms**。在 Apple M1 Pro、Darwin 25.5.0、Node 26.13.0、TypeScript 7.0.2 和 Chrome 157.0.8103.79 上，打开新会话耗时 **1.72 s**。冷启动构建一次主机并启动一次浏览器，热编辑期间两项均为零。依次运行 `npm ci`、`npm ci --prefix fixtures/replay` 和 `npm run check:inspect` 可复现。每次运行均输出环境和夹具哈希。

### 调整已挂载网页的尺寸

在已安装依赖的本地 Vite 项目中运行 `dui map .`，然后在同一目录运行 `dui open`。选择地图卡片并打开 **响应式预览**。用 CSS 像素设置宽度或高度后点击 **应用**。选择 CSS 查询容器可单独调整其尺寸约束。显示的文本输入框和单选下拉菜单可编辑已挂载页面的值。每一帧都来自 Chromium 完成布局后的画面。关闭对话框即结束会话。相同项目、运行和源码状态的会话共享一个已构建的主机和浏览器，各自使用独立的浏览器上下文，因此只有第一个会话需要构建并启动浏览器；该共享进程在最后一个会话关闭后保留两分钟，源码变化时会启动新的进程。仅有归档的卡片保留原始尺寸和来源。原生适配器不提供此网页功能。

CLI 与 MCP 实时会话使用相同的测量方式。向已打开的会话发送带原始单元格的 `layout` 可读取视口尺寸、滚动范围、容器 ID 和观测到的元素树。`resize` 接受一个或两个轴，以及可选的 `container` ID。`sample` 接受 `axis`、整数 `min` 和 `max`（1–4096 CSS 像素），以及 2–32 次观测的 `budget`。修改请求使用当前 `expectedRevision` 和新的 `requestId`。采样会恢复原有尺寸约束，返回实测坐标、元素可见性、文本行数或兄弟元素对齐的变化以及未采样区间。证据范围限于采样帧和渲染器返回的元素。源归档及已验证覆盖率保持不变。

## 5. 模式与验收

| 模式 | 验收结果 |
|---|---|
| 边界解码与纯函数投影 | 读取新旧归档，地图与列表解析到相同格子。未知状态显示数据错误。三种判定及原因均由 Rust 提供。 |
| 功能内临时状态与共享选择 | 仅用键盘进入详情并返回。后退恢复焦点和选择，刷新保留已选宽度。 |
| 组合无障碍控件 | 检查已验证、未验证和不可渲染格子。在 375 和 1280 像素下均可读到状态与原因，加载占位图保留记录的判定。 |
| 单会话串行命令 | 用 CLI 和 MCP 编辑布尔值和枚举。检查独立控件、重复请求、过期编辑、断线和重置，同时核对回读值与可见证据。 |
| 内嵌客户端与不可变归档 | 从干净的检出安装。在目标应用停止时直接打开详情链接。缺失图像显示错误。保存实时状态后，新旧记录均可重新打开。 |
| 多语言捕获与查看器 i18n（[#12](https://github.com/de-novo/dui/issues/12)） | 根据清单 `locales` 或自动检测的消息文件（`locales/*.json` / `messages/*.json`）按 `screen × state × width × locale` 捕获。按语言区域汇总（`report.locales`）并报告缺失翻译键、文本溢出选择器与 RTL 不匹配。可在工作区侧栏将查看器界面语言切换为 `en`、`zh-CN`、`ko`，并按语言区域筛选归档格子（`npm run check:i18n`）。 |
| 捕获差异与像素差异叠加层（[#11](https://github.com/de-novo/dui/issues/11)） | 通过 `dui diff BEFORE AFTER [--overlay-dir DIR]`、MCP `diff` 与查看器的 `?view=diff` 视图（`/api/diff`）对比两次捕获。隐藏内容哈希一致的未变更格子，按界面、状态和宽度分组列出新增/移除/变更格子与变更源文件。已验证格子展示变更前后图像与像素差异叠加层，未验证或不可渲染格子仅展示状态变化而非像素差异（`npm run check:diff`）。 |
| 地图绘制 | `npm run check:viewer-renders` 映射一个带对话框的 24 页网站和一个嵌套 50 层元素的页面，分别在 GPUI 查看器中打开，出现页面错误或空白画布时失败。 |
| 查看器与网站的自我验证 | `npm run verify:pages-demo` 映射并审计静态 HTML 页面，检查本地链接、图像解码和响应式布局。它在 1440×920 和 390×844 下于 Chromium 中驱动 GPUI 演示，采样工具栏下方已渲染的地图，检查无跨源隔离下的非共享 WASM 内存，并验证搜索、选择、检查器标签页、主题和项目切换。浏览器错误、缺失模型、PNG 请求或水平溢出均会导致验证失败。[`demo.yml`](../../.github/workflows/demo.yml) 使用全部展示项目运行该验证，仅在手动启动时运行。[`pages.yml`](../../.github/workflows/pages.yml) 将页面变更与最近一次通过的演示一起部署，并使用 `--pages-only` 检查页面。 |
| Rust 查看器审计 | `npm run verify:pages-demo` 在每个已暂存的 HTML 页面上运行 [Rust 检查器](../../tools/check/examples/viewer-check/main.rs)。如需检查已保存的捕获结果，先运行 `cargo run --locked -p dui-check --example viewer-check -- --stage NEW_DIR` 准备原生插件及其[规则](../../scripts/lib/audit/rules.json)，再运行 `dui audit RUN_DIR --design NEW_DIR/dui.json`。`dui map` 和 `dui audit` 每次运行的时限为 120 秒，每个输出流的上限为 64 MiB。退出码 5 会提供诊断信息并使检查失败。缺少键盘或关闭操作的证据时，相应项目仍为未验证。 |
| GPUI WebAssembly 查看器 CI 套件 | [`.github/workflows/gpui-viewer.yml`](../../.github/workflows/gpui-viewer.yml) 构建 GPUI WebAssembly 包和 `dui`，随后在 pull request 和 `main` 推送上以 `DUI_VIEWER=gpui` 和 `DUI_GPUI_WEB_DIR` 运行 5 个验证脚本套件（`check:viewer`、`check:viewer-renders`、`check:audit`、`check:hot-reload`、`cli-cases -- project-hot-reload`）。 |

实施顺序为归档和模式夹具 → 路由与可键盘操作的列表 → 地图 → 实时查询与编辑 → 打包和测量。使用 npmgraph 的两个真实界面，以及包含两个独立控件的可再分发夹具。测量 30 次热编辑，期间宿主重建和浏览器重启均为零。分别报告冷启动时间与热编辑的 p50、p95。[shadcn/ui](../../.agents/skills/shadcn/SKILL.md)

在工作区配置中通过 `appRoot` 选择 Next.js 应用。无浏览器路由发现从该成员解析 URL，源文件、上层布局和热更新入口均相对于工作区记录。其他应用的路由不纳入此映射。

## 已发布的画面对比

打开 `demo/?run=preact-www&view=compare`，以 390×844 或 1440×920 对比一条已保存的路由。每对画面的版本、构建摘要、初始 HTML、路由、视口、语言、配色和减少动态效果设置一致。浏览器在本地运行原应用。dui 独立映射和展开源码，仅将模型输出为 PNG。项目地图中没有匹配的路由时，可使用实际提供的入口 HTML。项目整体统计单独列出。静态结果和无法重建的情况有明确的状态，缺失部分不会用浏览器像素填充。

百分比统计任一 RGB 通道在 255 级中差值超过 12 的像素。即使重复捕获同一应用，时钟、动画、字体和缺失的网络响应也会改变结果，因此无法据此证明准确率或运行时等价性。通过元数据链接可查看哈希、未知布局读取、未解析节点和占位符。多路由画布单独捕获。

添加项目时，先审查上游构建命令和 MIT 声明，然后在[目录](../../scripts/showcase-projects.json)中登记完整提交、许可证哈希、生产构建、本地路由和唯一端口。仅在支持多路由捕获时添加 `archive`。使用不含凭据的干净隔离检出目录。先构建发布版 CLI。下面的命令还会构建负责绘制图片的 [`draw-models`](../../adapters/render-gpui/tools/draw-models/src/main.rs)。安装 Node 26、Chromium 和项目包管理器后，替换下面的键即可更新单个项目。

```sh
cargo build --locked --release --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
work=$(mktemp -d)
key=preact-www
cargo run --locked -p dui-check --example showcase -- prepare --root "$work/projects" --build "$key"
cargo run --locked -p dui-check --example showcase -- reference --capture --projects "$work/projects" --out "$work/reference" --only "$key"
cargo run --locked -p dui-check --example showcase -- reconstruct --capture --projects "$work/projects" --reference "$work/reference" --out "$work/reconstructed" --only "$key"
cargo run --locked -p dui-check --example showcase -- pack --projects "$work/projects" --input "$work" --out fixtures/showcase --only "$key"
cargo run --locked -p dui-check --example showcase -- site
cargo test --locked -p dui-check --example showcase
cargo run --locked -p dui-check --example showcase -- site --check
```

比较条目中的 `chartCount` 指定必须存在的 1–8 个 Canvas 2D 画布。原始捕获会等待指定数量，必要时滚动到第一个图表。重建依赖默认的 Canvas 2D 帧记录并启用 `--execute-virtual-clock`，缺少已记录的图表或第一个图表未完整显示在屏幕内时拒绝重建。图库中仅展示图表的示例按原始尺寸比较两张画布位图。它不验证周围页面，也不替代全屏捕获检查。

发布前检查两种尺寸是否存在私人数据、内容缺失和许可证限制。若受跟踪的文件发生变化，需要审查具体差异并通过 `--accept-tracked-diff` 批准其哈希才能打包。工作目录应放在仓库外。Pages 仅复制获批的对比 PNG、元数据和许可证。在干净的检出目录运行 `npm run build:pages-demo` 和 `npm run verify:pages-demo`。验证过程检查已保存的配对和两种尺寸，无需重新构建仅供对比的应用。

### 已保存的应用画布

[Excalidraw](https://github.com/excalidraw/excalidraw) 和 [Hoppscotch](https://github.com/hoppscotch/hoppscotch) 展示浏览器在 390 或 1440 px 宽度下捕获的构建入口页面。可以在画布上检查元素。这里不提供实时会话、源码重建或准确度评分。两个应用均不列入对比目录。手机链接会优先打开较窄的截图。

对于以 `/` 为入口的静态应用，在干净的环境中按上述步骤准备固定版本。指定新的输出目录并运行以下命令。

```sh
cargo run --locked -p dui-check --example showcase -- canvas --capture --projects "$work/projects" --out "$work/canvases" --only "$key"
```

检查两张 PNG、图数据和许可证声明后，将审查过的目录复制到 `fixtures/showcase/$key`。将输出的图哈希填入 `canvasSha256`，省略 `archive`，再用 `cargo run --locked -p dui-check --example showcase -- site` 重新生成图库。图数据记录构建摘要和图片哈希。Pages 在安装文件和生成概览前验证固定版本、哈希、声明、路径、尺寸和元素树，无需重新构建上游应用。

### 无需源码编译器检查构建入口

映射包含部署用 `index.html` 的目录。对于已映射的 HTML 文档，`dui expand --execute` 会在工作区内搜索 `snapshot.app` 指定的应用目录。目录不存在或越界时停止自动发现。显式指定的构建路径和已记录的路由外壳保留原有优先级。构建后的文档可以独立于源码编译器运行。运行结果无法证明源码兼容性或可编辑的源码位置。

```sh
dui map "$build"
dui expand "$run/source-model.json" --component 'index.html#document' --execute --execute-route / --width 390 --height 844 --out expanded.json --execution-report execution.json
```

使用映射结果中的 `output` 作为 `$run`。用 `--execute-base-url` 提供观测到的源，用 `--inputs` 提供已确认的资源响应。没有响应的请求会继续等待。仅当选定状态已确认请求失败时才声明 `failed`。检查报告中的 `missingBrowserApis` 和 `measurementReads`。旧版文档编辑命令没有执行后端。元素的 `scroll`、`scrollTo` 和 `scrollBy` 使用测得的滚动区域和可视区域尺寸。位置变化时，将该元素的滚动事件加入队列。平滑滚动、不支持的情形和缺少几何数据都会使完成信号保持待定。与 `scrollIntoView` 一样，每个无法确定结果的请求都会使 `unresolvedScrolls` 递增。实际移动时会设置 `elementScrollMoved`。两种情况都会将屏幕标记为 `layout-read-unknown`。页面即使已挂载也可能仍未验证。
