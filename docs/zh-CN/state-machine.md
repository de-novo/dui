# 提取与回放应用状态

[English](../en/state-machine.md) | 简体中文 | [한국어](../ko/state-machine.md)

**设计决定于 2026-12-28。** 目标是建立支持层次结构和并行区域的跨平台扩展有限状态机（EFSM）。给定构建修订和受控输入，说明如何到达当前画面、接下来可执行哪些操作以及哪些信息仍然未知。本文定义目标契约。[Web 实现顺序](roadmap.md#web-implementation-order)和[发布门槛](roadmap.md#release-gate)仍然适用。

<a id="visual-milestones"></a>

## Rust 状态机里程碑

在 `dui-core` 中判断图的状态，在 `dui-app` 中协调探索与取消。这些逻辑、平台集成和验证均使用 Rust 2024。运行时对象保留在适配器中。仅当宿主无法直接加载 Rust 时才用 TypeScript 编写绑定。移除旧实现前比较结果、失败行为和资源限制。

- **v0.0.1 · Web。** 在可见控件上重放键盘、指针和触摸操作。保留导航历史、受控会话与响应差异，以及改变画面或下一步操作的定时事件（[#2219](https://github.com/de-novo/dui/issues/2219)–[#2224](https://github.com/de-novo/dui/issues/2224)）。区分候选、已观察、受阻和未访问的操作。即使画面相同，也保留不同的历史。
- **v0.0.1 · 验证。** 在两个 GPUI 查看器中恢复所选路径（[#2228](https://github.com/de-novo/dui/issues/2228)）。在 390×844 和 1440×920 下，将实际项目的操作、下一步选项和最终画面与独立记录对照（[#2229](https://github.com/de-novo/dui/issues/2229)）。连续保存和错误恢复后，将最新版本与全新运行结果比较，拒绝旧结果。报告未知项和遗漏的更新。
- **v0.0.2–v0.0.5。** 依次添加 Flutter、React Native、iOS 和 Android 适配器。在每个平台上使用共同模型独立验证一个真实转换及其下一步操作。
- **v0.1.0。** 稳定源码条件与效果（[#2225](https://github.com/de-novo/dui/issues/2225)）、嵌套和并行区域（[#2226](https://github.com/de-novo/dui/issues/2226)）及已证明等价的路径复用（[#2227](https://github.com/de-novo/dui/issues/2227)）。仅提前处理具体画面或下一步操作所需的部分。查看器明确标出缺失的证据。
- **v0.2.0。** 对桌面应用执行相同的重放验证。

## 1. 模型与语义

**控制状态**表示一种行为模式。**配置**记录某一步的活动状态、已知变量值和环境。有限个控制状态可以描述无界的配置集合。每次运行记录一张有限图并明确标出缺口。

- 原子状态没有子状态。复合状态在其区域中选择一个活动子状态。并行状态激活所有区域，各区域分别选择子状态。到达终态表示所在区域完成。明确记录未知的选择。嵌套、独立性和完成都需要证据。
- 转移规则通过事件、针对转移前配置的可选守卫条件和有序的变更效果连接源状态与目标状态。保留跨区域的事件顺序。明确标出未解决的冲突以及未知的条件或效果。未能确定条件时不能据此允许操作。
- 观测到的边引用起始配置、结果配置、操作、有序外部输入和证据。区分观测标识与控制状态标识。即使画面没有变化，也要记录已执行的操作。仅发现禁用的控件不能生成已执行的边。

例如，分别有 1 件和 2 件商品的购物车可以共享非空控制状态。各移除一件商品后，结果配置不同。仅凭这两次运行无法确定适用于所有数量的通用规则。

## 2. 提取与职责

遵循[引擎边界](architecture.md#engine-boundaries)。源码适配器提供候选值域、分支、依赖关系和位置。类型仅来自项目的官方编译器。无法执行时仍保留候选项。没有源码但可以运行构建产物时，保留观测并标注缺失的源码关联。

现有 Host 提供构建或服务器输入。平台适配器持有运行中的句柄、回调和队列。每次运行都记录可执行的操作和缺失的能力。同时保留操作的通用含义和平台事件细节。维持现有三个端口。

dui-core 中的 Rust 代码负责纯图判定和带版本的事实数据。dui-app 协调探索与取消。CLI 连接适配器。GPUI 读取模型。添加序列化字段前先与[源码模型](source-model.md)协调模式变更。仅在存在独立使用方或依赖边界时添加 crate。

## 3. 探索与回放

从[受控输入](https://github.com/de-novo/dui/issues/1753)和[有界 Web 操作](https://github.com/de-novo/dui/issues/2186)开始。恢复相同的修订、入口、环境、示例存储数据、时钟、种子和响应计划。尝试同一节点的另一操作前，按顺序回放到达该节点的输入。记录焦点、输入、计时器、响应和观测时点。证据中不得包含秘密信息。

按稳定的操作顺序优先探索最短路径。限制深度、步数、时间和内存。记录未访问分支及停止原因。将失败尝试与成功观测分开。不得仅凭像素、树或摘要相同而合并路径。等价性未知时保留两条历史。

## 4. 验证与交付

1. 首先[将记录的步骤转换为通用模型](https://github.com/de-novo/dui/issues/2192)。测试第一次点击画面不变、第二次点击结果不同的情形，以及禁用的操作和缺失的响应。保留两条历史、未访问分支和缺口。拒绝悬空引用和混合修订。
2. 在[首次 Web 回放](https://github.com/de-novo/dui/issues/2043)中，比较从头执行的结果，包括后续可用操作和输入顺序。分别记录回放验证、候选来源和观测。在两个查看器中以 390×844 和 1440×920 检查产品实际路径。
3. [保存后](https://github.com/de-novo/dui/issues/1931)拒绝过期结果。重新计算受影响的路径，依赖关系不确定时完整重跑。与从头运行的标识、证据、布局和绘制结果进行比较。报告输入规模、时间、峰值内存和重复工作量。
4. 使用有证据的案例检验层次结构和并行区域。独立验证每个新增平台。资格验证时穷举有限域，对开放域检查规则、边界和无效值。仅靠采样无法证明完整性。

## 5. 转换测试

运行 `cargo test --locked -p dui-core state_machine`。Rust 纯函数 `dui_core::state_machine::project` 借用同一修订的执行记录。每个成功步骤都创建以回放标识和访问序号为键的访问记录，即使复用了同一观测。缺口保留在当前访问位置。引用的观测不存在时，拒绝整个转换。测试使用合成记录，无法验证工作线程执行、序列化模式、查看器或支持矩阵结果。

## 6. 回放 Web 构建产物

在仓库根目录运行 `npm ci` 后执行以下命令。[客户端](../../fixtures/state-replay/client.ts)读取标明来源的示例会话。[输入](../../fixtures/state-replay/inputs.json)聚焦搜索框，替换文本，点击两次，并在收到 503 后重试。第一次点击不改变标记，第二次显示失败，重试后显示 `Recovered`。

```sh
cargo build --locked -p dui
app=$(mktemp -d)
cp fixtures/state-replay/index.html fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/client.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --inputs fixtures/state-replay/inputs.json --execute --width 390 --height 844 --out "$run/search.json"
jq '.executedDocument.replay.steps[] | [.kind, .targetId, .outcome]' "$run/search.json"
```

使用选定状态的 [execution.replay 计划](web-viewer.md#replay-example)。指定案例 `id` 和 1–16 个 `steps`。每一步都有 `kind` 和用文档 ID 或[树地址](#target-scope)标识元素的 `targetId`。仅 `input` 接受 `sampleId` 和不超过 512 个 UTF-16 代码单元的合成 `value`。它替换文本并派发 `input` 和 `change`。应用可能在页面或日志中显示输入，因此只使用合成数据。

每次操作后，在同一个受限工作进程中等待稳定，再查找下一个目标。[模型](source-model.md#action-replay)记录每条命令的结果。`disabled` 和 `readOnly` 只跳过当前命令。`missing`、`ambiguous` 和 `unsupported` 使剩余命令保持 `unvisited`。跳过的命令不产生转移边。仅凭 DOM 事件派发无法验证键盘、受信任的指针输入或命中测试行为。

运行 `cargo test --locked -p dui --test browserless_expand_cli --test exploration_deadlines exploration::`，在 390×844 和 1440×920 下检查访客与示例会话，并检查请求变体、失败及恢复。

## 7. 探索下一步操作

接着使用 §6 的构建。在收到故障响应后结束显式计划，从该屏幕尝试两个选项。

```sh
jq '.states.default.execution.replay.steps |= .[:4]' fixtures/state-replay/inputs.json > "$app/outage.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs "$app/outage.json" \
  --explore --explore-depth 1 --explore-runs 3 --out "$run/graph-replay.json"
jq '.replays[] | [.id, .forkedAt, .trace.replay.steps[-1].targetId, .trace.pages[-1].requests]' "$run/graph-replay.json"
```

第一条路径（`r0`）在收到 503 响应后的第 4 次访问结束。两条子路径均重复此前的步骤。`r1` 再次点击 Search，`r2` 点击 Retry 并收到 200。省略 `execution.replay` 可从初始页面开始探索。要以访客身份运行，请移除示例会话存储及其来源。

要随构建保存计划，在构建后的 `index.html` 和 `outage.json` 旁添加 `dui.json`，内容为 `{"sourceInputs":"outage.json"}`。重新运行 `dui map`，让 `--explore` 和 `--replay` 都使用新归档。两条命令均省略 `--inputs` 即可读取已保存的输入。修改已保存的样本会使记录的路径失效。

`--explore` 将版本 1 的图写入 `--out`。每条路径如有回放记录，会将核验结果保存在 `trace.replay` 中。`trace.pages` 从初始观测开始，每个已派发的操作增加一次观测。配置 ID 由回放路径和访问序号组成。步骤及页面引用均相对于该轨迹。相同标记不会导致访问合并。源码槽位和各分支保留为候选项，并附有指向原始模型的指针。每个配置的 `regions` 同时记录观测到的控件状态和焦点。例如，已启用的文本框可以是可编辑或只读的。如果已记录的控件均未获得焦点，焦点路径保持未知。图不会从 DOM 嵌套推断应用的守卫条件、效果、层次或并行性。

- 探索按树顺序记录最多 128 个按钮、文本控件、复选框、单选按钮、选择列表及带有[手势监听器](#pointer-replay)的区域，用字面 ID 或[树地址](#target-scope)标识。每次访问都保留遗漏及原因。
- 依次尝试激活按钮或选择选项、聚焦或编辑文本框、聚焦其他控件。每组按文档顺序进行。自动编辑使用合成文本 `sample`，图中只记录样本引用。每条同级路径都在新工作线程中开始，必须复现此前的全部观测。第二次执行也必须一致。最后一组在有焦点的表单控件上尝试[键盘操作](#keyboard-replay)。
- `--explore-depth` 默认为追加 4 步，最多 16 步。`--explore-runs` 默认为 12 次尝试，包括初始计划在内最多 64 次。每条路径共限 16 步，所有尝试连同前缀共限 256 个计划步骤，总时限 30 秒，保留的序列化轨迹限 8 MiB。工作线程原有的时间与内存限制仍生效。CLI 摘要分别报告耗时与工作线程测量值。
- 在离线构建探索中（包括跟随模式），每条路径的首次执行会在该次访问的文档中测量宿主对控件的每项检查。不会沿用其他路径的框。如果应用也读取几何信息，该路径会重新开始，并由第二次执行测量这些检查，同一探索中的后续路径也是如此。未获得布局的检查（例如地址改变之后）由使用最终框的第二次执行回答。独立执行必须复现结果。使用 `--replay` 恢复路径时采用相同的测量方式。由服务器提供的页面的测量方式与单次重放相同。
- `gaps` 记录受阻步骤和尚未执行的后续步骤。`unvisited` 列出因策略或限制跳过的选择。`unresolved` 列出待处理的响应和省略的控件。`failed` 列出失败的尝试以及重复执行的不一致。搜索时间耗尽时，中断的尝试归入 `failed`，队列中的选择归入 `unvisited`。两者的原因均为 `time-limit`。报告不包含原始请求 URL 或响应正文。仅在观测到时记录 `httpStatus`。记录索引仅在当次执行中有效。
- 替换报告前，检查模型、归档快照、所选输入和所有路径读取的文件。源模型改变时重新映射。按 §10 跟踪同一存档和构建的修改。查看器的发布由 [#1931](https://github.com/de-novo/dui/issues/1931) 跟踪。

要将路径转换为展开的屏幕，请传入路径 ID 和原始输入。

```sh
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs "$app/outage.json" \
  --replay "$run/graph-replay.json" --replay-id r2 --out "$run/recovered.json"
jq '.executedDocument.replay.steps[-1]' "$run/recovered.json"
```

CLI 重新执行构建，核对模型和输入摘要、选定路径读取的文件、环境及每一步后才替换输出。样本变化或构建脚本中仅有空白变化都会使路径失效。[#2767](https://github.com/de-novo/dui/issues/2767) 之前保存的图可能记录了已移动控件的错误位置，这样的路径也会被拒绝。出现 `replay-mismatch` 时，请使用 `--explore` 重新探索。图中包含输入摘要。即使只分享图，也应使用合成数据。

<a id="cached-replay"></a>

### 用缓存的样式表重放路径

即使 DOM 不变，链接的样式表也能移动控件。探索和恢复时，外壳会从已有的资源缓存中查找初始文档的外部样式表、导入的样式表和字体源。URL、MIME、请求模式、完整性检查和字节限制与离线执行一致。它不会发送请求来填充缓存。显式资源前缀沿用本地解析规则。

缓存命中、响应被拒和响应缺失是不同的输入。响应字节或标头发生变化，或先前缺失的导入变得可用时，保存的路径就会失效。图中保存合并后的摘要。实时会话在内部保留查找键以复查保存的路径。无法确定导入规则的位置时，层叠仍未解析。探测控件时无法确认几何信息，指针访问状态就保持未知。应用自身读取了未经证实的矩形时，模型还会记录 `layout-read-unknown`。

[CLI 回归测试](../../crates/dui/tests/browserless_expand_cli/exploration/cached.rs)为[构建入口](../../fixtures/state-replay/cached.html)准备隔离缓存。在 390×844 和 1440×920 下检查 128×48 的按钮，并将恢复的模型和布局框与全新执行结果对比。[#2309](https://github.com/de-novo/dui/issues/2309) 跟踪这一边界。

```sh
cargo test --locked -p dui --test browserless_expand_cli exploration::cached::
```

<a id="replay-cases"></a>

## 8. 回放案例和证据

[案例文件](../../fixtures/state-replay/cases.json)从[示例](../../fixtures/state-replay/inputs.json)中选取操作索引。[Rust 矩阵](../../rules/support-matrix.v1.json)的 `replayCases` 按 `web.catalog.<id>.<width>x<height>` 编排，包含夹具摘要、参考修订版和[回归测试](../../crates/dui/tests/browserless_expand_cli/exploration.rs)。运行 `npm run support:matrix -- --check` 和 §6 的测试。21 个案例在 390×844 和 1442×920 下共有 40 项预期结果。它们都不能证明 Web 已通过认证。

| ID | 会话 | 预期输出 |
| --- | --- | --- |
| `focus` | guest | `Ready`，搜索框已聚焦 |
| `cached` | guest | `Focused`，从缓存样式计算的控件尺寸 |
| `edit` | guest | `Ready`，值已改变 |
| `disabled` | guest | `disabled` → `focus query` |
| `armed` | sample | `Ready`，标记未变 |
| `guest` | guest | `Guest` |
| `loading` | sample | `Loading`，等待响应 |
| `empty` | sample | `Empty`，200 |
| `success` | sample | `Found`，200 |
| `failure` | sample | `Failed`，请求被拒 |
| `outage` | sample | `Failed`，503 |
| `retry` | sample | `Recovered`，200 |
| `live` | guest | `r1` → `Guest` |
| `refresh` | guest | `r1` → `Details` → `Blue` |
| `choices` | guest | `accept express plus green` |
| `keyboard` | guest | `invalid shortcut go cancelled send` |
| `targets` | guest | `first right shadow slot frame` |
| `pointer` | guest | `open close grab release grab cancel drop touch scroll resize done` |
| `history` | guest | `Cart` |
| `variants` | sample | `Ready` |
| `schedule` | sample | `tick tick timeout abort retry left right feed news offline feed restored socket update closed socket online` |
| `graph` | sample | `tick tick timeout abort retry left right` |

[构建后的样式表](../../fixtures/state-replay/catalog.built.css)涵盖不对称圆角、继承文本、裁剪和禁用控件。`caret-animation: manual` 保留在 `unmodeledStyle` 中。[样式矩阵](support-matrix.md)单独统计样式证据。根字号、按钮文本度量、受信任输入、完整交互覆盖和其他平台仍未验证。

## 9. 重放运行中服务器的页面

使用 §6 中的构建和归档。让已有的本地 HTTP 服务器提供 `$app` 中的文件，将下方 `origin` 设为其回环源。重复读取时应返回相同的文件。访客计划以画面不变的点击结束。路径 `r1` 再次点击 Search 并显示 `Guest`。

```sh
origin=http://127.0.0.1:5173
jq '.states.default.execution |= (del(.sessionStorage) | .replay.steps |= .[:3])' \
  fixtures/state-replay/inputs.json > "$run/guest.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --server "$origin" --width 390 --height 844 --inputs "$run/guest.json" \
  --explore --explore-depth 1 --explore-runs 2 --out "$run/live.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --server "$origin" --width 390 --height 844 --inputs "$run/guest.json" \
  --replay "$run/live.json" --replay-id r1 --out "$run/guest-model.json"
```

两条命令使用同一源和路由（默认为 `/`，可用 `--execute-route` 指定）。每条路径都由新的工作进程执行。图使用字节摘要标识观测到的页面、脚本、样式和其他响应，省略原始地址和响应正文。替换输出前，dui 会再次检查这些资源。响应被拒绝、探索时内容发生变化或重放不匹配时，原文件保持不变。即使只改动了已加载脚本中未执行的事件处理函数，路径也会失效。

单次执行时，首次读取文档和最终资源验证各有独立的 10 秒默认时限（`--execute-timeout-ms`，最长 30 秒）。每个 HTTP 响应（含标头）最多 32 MiB。对运行中的服务器分次取样无法保证请求间的原子快照。

## 10. 保存后刷新

按照 §6 构建 dui 后，在仓库根目录运行。[客户端](../../fixtures/state-replay/refresh.ts)仅在激活第一个按钮时加载[详情](../../fixtures/state-replay/details.ts)。要跟踪服务器上的构建，请让服务器提供同一输出目录的内容，并按照 §9 添加 `--server "$origin"`。

```sh
app=$(mktemp -d)
cp fixtures/state-replay/refresh.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/refresh.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
printf 'app=%s\n' "$app"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --explore --follow --explore-depth 1 --explore-runs 3 \
  --out "$run/following.json"
```

收到第一份报告后，将输出的 `app=…` 赋值语句复制到第二个终端，在那里执行以下修改。

```sh
sed 's/Details/Blue/' "$app/details.js" > "$app/details.new"
mv "$app/details.new" "$app/details.js"
```

第一行 `"status":"ok"` 显示执行了 3 条路径。下一行的 `refresh.executedPaths` 为 1，`refresh.reusedPaths` 为 2。入口和摘要路径仍然匹配。修改 `refresh.js` 会使全部 3 条路径失效。未访问的选项单独计数。按 §7 从最新图中恢复 `r1`。按 Ctrl+C 停止跟踪。

每轮结束后等待 1 秒再检查。检查模型、存档、所选输入、环境和各路径前缀读取的文件或服务器响应。复用仅限同一进程。缺少证据或依赖记录超过 8 MiB 时重新执行。失败的路径不会阻碍其他路径：图仍会发布，并像不带 `--follow` 的搜索一样，在 `failed` 中列出该路径及原因。下一轮会重新搜索所有路径，相同的图不会重复发布。使用 `--server` 时也是如此；但如果路径失败是因为服务器不再提供生成上一个图时用过的文件（例如构建正在写入时），则结果视为过期。只要页面仍请求一直缺失的文件，跟踪命令就会一直等待。不使用 `--follow` 时，如果在搜索期间保存了只有一条路径读取的文件，该路径可能会被列为失败一次；此时请重新搜索。结果过期、执行中断或超过时限时保留原文件，并通过 `waiting` 行报告问题。已知本地输入发生变化可以取消工作进程。替换文件前再次检查服务器响应。[回归测试](../../crates/dui/tests/browserless_expand_cli/exploration/live/refresh.rs)在 390×844 和 1440×920 下比较完整的图和恢复的模型。这里测量 CLI 输出。[#1931](https://github.com/de-novo/dui/issues/1931) 跟踪最终绘制的画面。

<a id="native-choices"></a>

## 11. 原生选择控件

完成 §6 后，构建[选择示例客户端](../../fixtures/state-replay/choices.ts)并使用[有序计划](../../fixtures/state-replay/choices.json)。

```sh
app=$(mktemp -d)
cp fixtures/state-replay/choices.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/choices.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/choices.json \
  --explore --explore-runs 1 --out "$run/choices-graph.json"
jq '.replays[0].trace.replay.steps[5], .transitions[5]' "$run/choices-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/choices.json \
  --replay "$run/choices-graph.json" --replay-id r0 --out "$run/choices-model.json"
```

先接受配送，再分别选择两次快速配送和 Plus，添加 Green，取消 Red，最后应用。结果为 `accept express plus green`。第六步改变选中状态，可用操作从 `select tags green` 变成 `deselect tags green`，标记保持不变。再次点击选中的单选按钮仍触发 `click`。重复选择且状态不变时，不触发 `input` 或 `change`。

对复选框和单选按钮使用 `click`。`select` 在单选或多选列表中选中一项。`deselect` 仅在多选列表中取消一项。提供列表的 `targetId` 和选项的 `optionId`。工作进程重新定位两者，核对所属关系和祖先的禁用状态。变化时依次触发 `input` 和 `change`。每页所有控件合计最多记录 128 个选项。ID 缺失或重复、位于 hidden 或 inert 子树中或超限的选项计入 `omitted`。禁用的选项仍保留在证据中。CSS 命中测试和受信任输入需单独检查。

[CLI 回归测试](../../crates/dui/tests/browserless_expand_cli/exploration/choices.rs)在两种尺寸下核对自动探索、路径恢复与[预期事件顺序](../../fixtures/state-replay/choices-expected.json)。在 Linux 上执行 `cargo test --locked -p dui --bin dui chromium::replay_reference::native_choices -- --ignored --nocapture` 可独立比较编译后的客户端。仅显式执行该参考测试时启动 Chromium。

<a id="keyboard-replay"></a>

## 12. 键盘与提交按钮

完成 §6 后，构建[键盘示例](../../fixtures/state-replay/keyboard.ts)并运行 [12 个命令](../../fixtures/state-replay/keyboard.json)。

```sh
app=$(mktemp -d)
cp fixtures/state-replay/keyboard.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/keyboard.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/keyboard.json \
  --explore --explore-runs 1 --out "$run/keyboard-graph.json"
jq '.replays[0].trace.replay.steps[1].keyboard, .replays[0].trace.replay.steps[11].keyboard' "$run/keyboard-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/keyboard.json \
  --replay "$run/keyboard-graph.json" --replay-id r0 --out "$run/keyboard-model.json"
```

必填字段为空时，Enter 触发 `invalid`。`Ctrl+k` 调用应用的快捷操作。填入样本后，Tab 跳过禁用控件，Shift+Tab 返回字段，Enter 选择 `go`。应用在 `cancel` 上取消空格键的默认行为。`send` 在空格键的 `keyup` 后激活。最终文本为 `invalid shortcut go cancelled send`。

对获得焦点的表单控件，探索会列出 Tab 和 Shift+Tab 并在适用时尝试激活。快捷键需写入计划。按键为合成输入。受信任的输入、输入法组合、超出文档的焦点移动和原生图片提交仍待验证。用 `input` 填入样本。参见[证据字段](source-model.md#action-replay)。

[CLI 回归测试](../../crates/dui/tests/browserless_expand_cli/exploration/keyboard.rs)在两种尺寸下检查[事件顺序](../../fixtures/state-replay/keyboard-expected.json)、焦点、可用操作和恢复的表单。运行 `cargo test --locked -p dui --bin dui chromium::replay_reference::native_keyboard -- --ignored --nocapture` 进行独立浏览器检查。

### 实时表单状态与焦点

[焦点示例](../../fixtures/state-replay/focus.ts)验证键盘和选择案例使用的时钟和表单字段。它移除仍有待执行焦点检查的框架，并禁用当前获得焦点的输入框。文档中的观测顺序为 `delivery@0 delivery@15 page@16`。每个文档保留首个待执行的检查。已销毁的文档不会收到检查。检查本身不会推进时钟或产生新的可选状态。

Rust 负责[时间管理](../../adapters/browserless-execute/rules/instants.rs)、[字段选择与来源](../../adapters/browserless-execute/rules/document/fields.rs)、[制表键顺序](../../adapters/browserless-execute/rules/document/traversal.rs)和[提交按钮选择](../../adapters/browserless-execute/rules/document/keyboard.rs)。Node 和 jsdom 宿主持有实时对象引用，读取属性、解析标记、比较字符串并派发事件。更新后的 `value` 属性与当前标记比较。示例中 `saved` 来自 `markup`，修改的选项状态来自 `property`，文件值不记录。

使用[输入](../../fixtures/state-replay/focus.json)在 390×844 和 1440×920 运行 [CLI 回归测试](../../crates/dui/tests/browserless_expand_cli/exploration/choices.rs)。测试验证现有观察结果，不增加发布判定。

```sh
cargo test --locked -p dui --test browserless_expand_cli deferred_focus_and_changed_markup
cargo test --locked -p dui-check --example worker-rules
```

<a id="target-scope"></a>

## 13. 跨 DOM 树的目标

完成 §6 后，构建[目标示例](../../fixtures/state-replay/targets.ts)并运行 [5 个命令](../../fixtures/state-replay/targets.json)。

```sh
app=$(mktemp -d)
cp fixtures/state-replay/targets.html "$app/index.html"
cp fixtures/state-replay/targets.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/targets.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/targets.json \
  --explore --explore-runs 1 --out "$run/targets-graph.json"
jq '.replays[0].trace.pages[0] | {controls,omissions}' "$run/targets-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/targets.json \
  --replay "$run/targets-graph.json" --replay-id r0 --out "$run/targets-model.json"
```

首个按钮会替换自己。地址从 `@1.2.1.1~1` 变为 `@1.2.1.1~2`。再次使用旧地址会返回 `missing`。计划选择两个 `clone` 按钮中的第二个，依次激活开放影子根内的按钮、分配给插槽的子元素和可访问子文档中的按钮，得到 `first right shadow slot frame`。文档监听器看到的影子按钮目标为 `panel`，浅层子元素目标为 `slotted`。

每次访问区分 `access.focus` 和 `access.pointer`。坐标检查使用测量框经视口和矩形溢出裁剪后的中心。兄弟元素覆盖该点时，控件仍可能获得焦点。`off` 按钮在 390×844 视口外，在 1440×920 视口内。未知的框、不支持的堆叠顺序或未测量的子树都保留为明确的缺口。`click` 请求 DOM 激活，独立于指针命中。

遍历上限为 4096 个元素、48 个地址段和 128 个控件。`omissions` 区分隐藏、惰性和未分配的内容、不可访问的框架、封闭根、不支持的控件、含糊的地址和超限。每个边界计一次，不枚举其内部。参见 [CLI 回归测试](../../crates/dui/tests/browserless_expand_cli/exploration/targets.rs)和[原生观察](../../fixtures/state-replay/targets-expected.json)。运行 `cargo test --locked -p dui --bin dui chromium::replay_reference::targets::native_targets -- --ignored --nocapture` 进行独立浏览器检查。移动焦点可能滚动裁剪祖先，因此先测命中。

<a id="pointer-replay"></a>

## 14. 指针捕获、拖放、触摸和视口变化

按第 6 节准备后构建[手势客户端](../../fixtures/state-replay/pointer.ts)。[11 个操作](../../fixtures/state-replay/pointer.json)依次打开并关闭选项、在另一元素上释放捕获的指针、取消第二次按下、放置项目、触摸控件并滚动列表。调整窗口大小后，最后一个按钮变为可用。

```sh
app=$(mktemp -d)
cp fixtures/state-replay/pointer.html "$app/index.html"
cp fixtures/state-replay/pointer.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/pointer.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/pointer.json \
  --explore --explore-runs 1 --out "$run/pointer-graph.json"
jq '.replays[0].trace.replay.steps[] | [.targetId,.gesture,.outcome,.motion]' "$run/pointer-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/pointer.json \
  --replay "$run/pointer-graph.json" --replay-id r0 --out "$run/pointer-model.json"
```

在 390×844 和 1440×920 下，列表均从 0 滚动到 48 CSS 像素。窗口变为 640×720 后显示 `open close grab release grab cancel drop touch scroll resize done`。[CLI 回归测试](../../crates/dui/tests/browserless_expand_cli/exploration/pointer.rs)在全新重放中检查六个坐标点、20 个应用事件和可用操作。运行 `cargo test --locked -p dui --bin dui chromium::replay_reference::pointer::native_pointer -- --ignored --nocapture` 对照[原生观测](../../fixtures/state-replay/pointer-expected.json)。

探索可根据直接监听器和活动指针提出 `hover`、`leave`、`press`、`release`、`cancel` 和 `touch`。拖动目的地、滚轮增量和窗口新尺寸来自输入计划。工作进程派发合成事件。此例只验证无数据的放置操作是否被接受。文件传输（#2152）、CSS 悬停绘制、设备连续运动、页面缩放和全部滚动位置的恢复（#315）仍未验证。窗口尺寸变化记录客户端及媒体查询可读取的大小，调整后的布局仍需验证。

<a id="history-replay"></a>

## 15. 同一文档内的历史记录

完成 §6 后，构建[路由示例](../../fixtures/state-replay/history.ts)，再重放 [11 个操作](../../fixtures/state-replay/history.json)。应用用 `pushState` 处理商品链接。详情链接跳转到片段。使用 `back` 和 `forward` 时，将 `targetId` 设为 `history`。

```sh
app=$(mktemp -d)
cp fixtures/state-replay/history.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/history.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/history.json \
  --explore --explore-runs 1 --out "$run/history-graph.json"
jq '.replays[0].trace.replay.steps[] | [.targetId,.kind,.outcome,(.navigation|map(.kind))]' "$run/history-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/history.json \
  --replay "$run/history-graph.json" --replay-id r0 --out "$run/history-model.json"
```

第 3 个操作替换查询参数并保留条目 3。第 4 个操作推入相同地址，生成条目 4。即使文字仍为 `Catalog`，后退和前进也会改变可用操作。从 `Details` 返回后，点击一次 `cart` 就会依次推入和替换条目，舍弃之前的前进条目，并显示 `Cart`。

[CLI 测试](../../crates/dui/tests/browserless_expand_cli/exploration/history.rs) 在两种尺寸下，对同一构建和显式指定的回环服务器分别比较恢复后的模型和全新执行结果。[独立对照](../../crates/dui/src/chromium/replay_reference/history.rs) 读取浏览器历史记录并核对[条目顺序和文字](../../fixtures/state-replay/history-expected.json)。按照 §11 配置浏览器后运行 `cargo test --locked -p dui --bin dui chromium::replay_reference::history:: -- --ignored --nocapture`。

只观测同一文档内的历史记录。目标被阻止、文档不可用或遍历超出已知范围时，路径停止，后续操作保持未访问。服务器不会为链接获取其他文档。参见[历史记录证据](source-model.md#action-replay)。

<a id="replay-departure"></a>

### 离开屏幕的步骤

一次重放属于地图中的一个屏幕。第一步之前的页面必须证明所请求的组件。首个页面缺少该组件时，后续步骤不能补证。每一步之后，[路由规则](../../crates/dui-expand/src/replay_route.rs)将页面经过的地址与地图比较。它只读取模型和普通地址，因此任何页面宿主都能使用。

| 步骤之后的页面 | 结果 |
| --- | --- |
| 另一屏幕的路由或路由模式 | 转移到该屏幕，即使共享布局仍保留源组件 |
| 同一屏幕，仅查询、片段或路径参数不同 | 同一屏幕的状态 |
| 没有匹配的屏幕，但页面仍能证明源组件 | 同一屏幕的状态，仅地址改变 |
| 没有匹配的屏幕，且页面不再能证明该组件 | 未解析的目标，`unmapped` |
| 匹配多个屏幕 | 未解析的目标，`ambiguous` |
| 其他源，或带有凭据的地址 | 未解析的目标，`external`。该地址保持阻止，不获取任何内容 |
| 地址相同但组件消失 | 同一屏幕的状态，附带诊断 `replay-left-component` |

重定向以最后的屏幕为终点。途经的地址保留在 `via` 中，地图中声明的重定向也会被跟随。指向应用中其他文档的链接以相同方式记录目标。运行时只持有一个文档，因此该步骤的结果仍为 `documentUnavailable`。

离开屏幕的步骤记录为 `departure`：

```json
{
  "step": 2,
  "route": "/orders/42",
  "to": { "kind": "screen", "screen": "route:/orders/:id" },
  "via": ["/old-orders"],
  "inputs": { "queryKeys": ["page"], "storage": [], "sessionStorage": ["token"], "cookies": [] }
}
```

`step` 是 `steps` 中从 0 开始的索引，用来指明操作。之后的步骤全部为 `unvisited`，它们属于目标屏幕的运行。源屏幕保留该步骤之前自己页面的模型。dui 会重新执行此前的步骤，如果结果不能重复则拒绝。图轨迹中该步骤没有页面，而是列为原因是 `departure` 的缺口。探索不会从这里继续。包含所有屏幕的归档将该步骤保存在 [`Screen.departures`](#saved-departures) 中，并通过诊断 `browserless-replay-departure` 说明目标。

`inputs` 只包含名称。若要用相同的值运行目标，请从 `initialState` 重放相同的步骤。`route` 和 `via` 是不含查询和片段的路径。外部 `route` 是源加路径，或者像 `mailto:` 那样只有地址的方案。路径本身可能含有私密值，因此在共享模型或图之前请先审查。覆盖率报告[只显示已审查的路径](web-viewer.md)，且不复制 `departure`。

<a id="saved-departures"></a>

**在包含所有屏幕的归档中。** `dui expand --all-screens` 将每个这样的步骤写入其屏幕的可选列表 `departures`：

```json
{
  "state": "signed-out", "replay": "open-orders", "step": 1, "action": "click",
  "element": "src/Login.tsx#Login/4",
  "route": "/orders",
  "to": { "kind": "screen", "screen": "route:/orders" },
  "inputs": { "queryKeys": [], "storage": [], "sessionStorage": [], "cookies": [] }
}
```

- `state` 是运行开始执行离开步骤时所处的状态，为 `default` 时也会写出。状态名称只在 `source-inputs.json` 中，不在模型中。因此模型检查只要求有名称，不声称该状态存在。状态改名后，旧名称会保留到下一次 `dui expand`。
- `element` 是该步骤在此屏幕上操作的元素。没有时由 `elementReason` 说明原因：`treeAddress`（步骤以页面中的位置指明目标）、`history`（后退或前进）、`missing` 或 `several`（没有元素或有多个元素具有该 ID）。
- `replay` 是你为回放起的名称，按原样写入。请勿在其中放入私密数据。
- 如果运行无法判断状态，则不写条目，诊断及其原因保留。

查看器只对卡片所显示的状态将链接标为已观测。在其他状态中看到的步骤不改变该链接，详细信息会给出那个状态的名称。如果同一元素通向不同位置，则全部列出。没有回放离开的屏幕没有此列表。旧归档只有诊断，其文字绝不会作为数据读取。

运行 `cargo test --locked -p dui --test browserless_expand_cli replay_navigation::`，在 390×844 和 1440×920 下检查这些案例。

<a id="input-variants"></a>

## 16. 响应和会话样例

完成 §6 后构建[目录](../../fixtures/state-replay/variants.ts)。[输入文件](../../fixtures/state-replay/variants.json) 提供一次 `load` 操作。先一起尝试等待、空列表和服务中断的样例。选择 `r3` 重新打开服务中断时的页面。

```sh
app=$(mktemp -d)
cp fixtures/state-replay/variants.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/variants.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
jq '.states.default.execution.variants |= .[0:3]' fixtures/state-replay/variants.json > "$run/samples.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs "$run/samples.json" \
  --explore --explore-depth 1 --explore-runs 4 --out "$run/variants-graph.json"
jq '{variants, next: [.configurations[] | {id,availableActions}]}' "$run/variants-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs "$run/samples.json" \
  --replay "$run/variants-graph.json" --replay-id r3 --out "$run/variants-model.json"
```

基准页面显示 `Ready` 并提供 `open`。等待时显示 `Loading`，没有按钮。空列表提供 `refresh`，HTTP 503 提供 `retry`。使用 `.[3:5]` 尝试 HTTP 403 和请求失败，使用 `.[5:8]` 尝试访客、缺少 Cookie 和编辑者路径。用 `.[2:3]` 和 `--explore-runs 5` 跟踪重试后到达 `Ready` 的路径。[CLI 回归测试](../../crates/dui/tests/browserless_expand_cli/exploration/variants.rs) 也会在无操作计划时发现 `load`。

基准路径实际请求同源且完全匹配的路径，或读取选定的全部存储键后，才能尝试相应样例。读取 Cookie 只能证明访问了整个 Cookie 集合。`waiting` 和 `failure` 选择现有的全局请求模式。`response` 替换一项声明的资源。`session` 用字符串提供键值，用 `null` 删除键。仅使用合成值。每个分支从相同操作前缀重新开始。带样例的跟踪会话重新执行搜索并抑制相同结果。

运行 `cargo test --locked -p dui --bin dui chromium::replay_reference::variants:: -- --ignored --nocapture`，对照[受控 HTTP 和浏览器存储](../../crates/dui/src/chromium/replay_reference/variants.rs)与[观测到的操作](../../fixtures/state-replay/variants-expected.json)。参见[证据和限制](source-model.md#action-replay)。

<a id="ordered-deliveries"></a>

## 17. 顺序、取消与重新连接

完成 §6 后构建[客户端](../../fixtures/state-replay/schedule.ts)，尝试[时间表](../../fixtures/state-replay/schedule.json)。应用启动自己的间隔计时器，在超时回调中取消过期请求。重试后，两个响应中最后到达的一个决定可以查看哪个结果。

```sh
app=$(mktemp -d)
cp fixtures/state-replay/schedule.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/schedule.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/schedule.json \
  --explore --explore-runs 1 --out "$run/schedule-graph.json"
jq '.replays[0].trace.pages[] | {timeMs, deliveries}' "$run/schedule-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/schedule.json \
  --replay "$run/schedule-graph.json" --replay-id r0 --out "$run/schedule-model.json"
```

在 12 ms 时应用取消请求。在 30 ms 时页面提供 `inspect-right` 和 `listen`。在输入副本中交换 `delayMs` 的 6 和 14，再次探索即可看到 `inspect-left`。`listen` 让 EventSource 重新连接，并在第一个 WebSocket 关闭后打开第二个。在 48 ms 时下一个操作是 `done`。记录区分首次间隔计时器取消的第三次触发与尚未打开的通道。[回归测试](../../crates/dui/tests/browserless_expand_cli/exploration/schedule.rs) 还会检查时间表不兼容时能否保留上次验证的页面。

在具备 Chromium 和 `openssl` 的环境中运行 `cargo test --locked -p dui --bin dui chromium::replay_reference::schedule:: -- --ignored --nocapture`。[显式启用的回环服务](../../crates/dui/src/chromium/replay_reference/schedule.rs) 在观测到第一个结果后才放行第二个响应。它独立检查[应用事件和后续操作](../../fixtures/state-replay/schedule-expected.json)，不依赖工作进程的虚拟时间戳。参见[证据和限制](source-model.md#action-replay)。

<a id="replay-visit"></a>

## 18. 重新打开一次访问

上节[执行两次操作的客户端](../../fixtures/state-replay/schedule.ts) 在 `r0` 上提供三次访问。完成 §6 后构建客户端，记录整条路径，并在记录的修订版本中重新打开访问 1。两条命令使用相同的视口。

```sh
app=$(mktemp -d)
cp fixtures/state-replay/schedule.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/schedule.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/schedule.json \
  --explore --explore-runs 1 --out "$run/schedule-graph.json"
revision=$(jq -r .revision "$run/schedule-graph.json")
jq '.transitions[] | {from, action, to, guard, effects}' "$run/schedule-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/schedule.json \
  --replay "$run/schedule-graph.json" --replay-id r0 \
  --replay-revision "$revision" --replay-visit 1 --out "$run/visit.json" | jq .visitResult
```

访问 0 提供 `start`。访问 1 显示 `tick tick timeout abort retry left right` 和 `inspect-right`、`listen`。访问 2 提供 `done`。[所选访问的预期结果](../../fixtures/state-replay/graph-expected.json) 指向 `index.html` 第 2 行第 1 列的输入组件。此链接标识组件。处理函数、守卫和推断的效果仍然未知。源路径相对于已记录工作树中所映射的应用目录解析。仓库根目录或其他工作树中的同名文件不能替代缺失的源文件。

CLI 验证记录的路径和构建，需要较短前缀时在全新页面中执行该前缀。仅允许路径上已观测到的依赖项。输入变化、未知访问、边被改写、构建过期或比较失败时，保留先前模型。省略两个选择选项即可像以前一样恢复完整路径。运行 `cargo test --locked -p dui --test browserless_expand_cli exploration::graph::` 执行[所选访问的回归测试](../../crates/dui/tests/browserless_expand_cli/exploration/graph.rs)。此测试检查[查看器输入](source-model.md#action-replay)。桌面和 WebAssembly 的显示、焦点、绘制需要各自进行比较。

<a id="replay-view"></a>

### 在两个查看器中检查访问记录

使用上面的构建产物和 `run`。将 `DUI_GPUI_WEB_DIR` 指向[已构建的查看器](web-viewer.md)，将 `DUI_DESKTOP_BIN` 指向同一修订版的原生构建产物。把原始运行记录和两个本地视图分开保存。关闭桌面窗口后再启动 WebAssembly 查看器。

```sh
views=$(mktemp -d)
export DUI_REPLAY_VIEWS="$views"
export DUI_BIN="$PWD/target/debug/dui"
for size in 390x844 1440x920; do
  record="$views/$size.json"
  "$DUI_BIN" --offline expand "$run/source-model.json" --component 'index.html#document' \
    --execute --width "${size%x*}" --height "${size#*x}" --inputs fixtures/state-replay/schedule.json \
    --explore --explore-runs 1 --out "$record"
  revision=$(jq -r .revision "$record")
  "$DUI_BIN" --offline expand "$run/source-model.json" --component 'index.html#document' \
    --execute --width "${size%x*}" --height "${size#*x}" --inputs fixtures/state-replay/schedule.json \
    --replay "$record" --replay-id r0 --replay-revision "$revision" --replay-visit 1 \
    --replay-view --replay-source --out "$views/$size/graph.json"
done
"$DUI_BIN" desktop --replay-view "$views/390x844" --width 390 --height 844
"$DUI_BIN" --offline serve "$views/1440x920" --viewer gpui --no-execute
```

CLI 会检查构建产物和所有已记录的路径，然后为每个预览重放到相应的访问位置。本地 `graph.json` 包含版本 1 的 `replayView` 及其校验和 `replaySha256`。校验和可以检测改动，无法认证发送方。每个归档最多包含 32 个预览，大小上限为 64 MiB。若超出任一限制，请减少运行次数或深度后重新记录。检查失败时保留原有的图。

查看器在记录时的视口中打开所选修订版、重放路径和访问序号对应的画面。访问序号从 0 开始。使用方向键在预览间移动，使用 Tab 和 Shift+Tab 在控件间切换。按 Enter 选择一次访问或展开、收起源码行。两个查看器使用相同的模型，切换访问记录时不会执行应用代码。检查器会区分观察到的状态和操作、源码候选项、受阻的操作、失败的路径和未访问的分支。缺少证据的转换条件和效果保持未知。

对于指定了调度顺序的重放，**Scheduled events** 显示所选访问的虚拟时间和最后一次投递。投递与取消次数从上次访问后开始统计。已排队的事件有预定时间。尚未发起请求或建立连接的事件单独统计。访问 1 中有 6 个事件已投递，2 个已取消，12 个尚未发起。Fetch 4 在 30 ms 时最后到达。交换两个延迟后，Fetch 3 最后到达，此时可执行 `inspect-left`。

`--replay-source` 会包含一行经过验证的本地源码。省略此选项即可避免将该行写入归档。检查器会标明位置缺失、过期或不受支持的情况。保存的摘录对应记录时的修订版，不会读取后续编辑。请将归档和截图作为本地项目数据处理。

分别运行[原生检查](../../apps/desktop/src/snapshot/replay_tests.rs)和 [WebAssembly 检查](../../crates/dui/src/chromium/replay_reference/viewer/visits.rs)。后者需要本地安装的 Chromium 进行验证。两个检查都会运行[测试样例](../../fixtures/state-replay/graph-expected.json)，并在 390×844 和 1440×920 下保存画面。

```sh
DUI_REPLAY_PICTURES=$(mktemp -d) cargo test --locked --manifest-path apps/desktop/Cargo.toml \
  -- navigate_verified_visits --ignored --test-threads=1
DUI_REPLAY_WEB_PICTURES=$(mktemp -d) cargo test --locked -p dui --bin dui \
  -- visit_tour --ignored --test-threads=1
```

<a id="project-replay"></a>

## 19. 用独立观测对比回放

[用例文件](../../fixtures/state-replay/projects.json)固定构建版本、锁文件、会话、操作顺序和预期结果，末屏控件矩形的每个分量允许 2 个 CSS 像素的误差。运行环境需要[查看器构建工具](web-viewer.md)、桌面 GPU 或支持的软件后端、Chrome 和 pnpm 10.34.10。如果 Chrome 不在常用路径中，请设置 `DUI_CHROMIUM`。只有 `--reference` 会启动浏览器。输出目录包含本地存档、构建文件和截图，请保持私有。

在[搜索示例](../../fixtures/state-replay/client.ts)上运行访客和失败恢复路径。仪表盘使用编译后的构建产物，本次检查不使用其源代码编译器提供的类型。两个引擎都使用同一份仅含注释的固定远程样式表。独立检查执行原生聚焦、输入和点击，读取无障碍树和控件几何信息。CLI 记录有界执行，从头回放并恢复每次访问。每次访问都比较显示的结果或选中的选项卡，以及控件的名称、角色、选中状态、可用性和焦点。即使文字不变，也检查完整的操作记录。再将最终布局与全新运行的结果比较，并拒绝过期的版本和修改过的边。

```sh
npm ci
root=$(mktemp -d)
git clone https://github.com/satnaing/shadcn-admin.git "$root/project"
git -C "$root/project" checkout --detach e16c87f213a5ba5e45964e9b67c792105ec74d26
(cd "$root/project" && pnpm install --frozen-lockfile && pnpm run build)
cargo build --locked --manifest-path apps/desktop/Cargo.toml
(cd adapters/render-gpui && trunk build --release --locked --cargo-profile release-wasm --public-url ./ --dist target/web)
export DUI_DESKTOP_BIN="$PWD/apps/desktop/target/debug/dui-desktop"
export DUI_GPUI_WEB_DIR="$PWD/adapters/render-gpui/target/web"
cargo run --locked -p dui-check -- replay-project --reference "$root/project" "$root/evidence"
cargo run --locked -p dui-check -- replay-project --check "$root/evidence"
cp -R "$root/evidence" "$root/wrong"
case_dir="$root/wrong/web.replay.project.guest.390x844"
cp "$case_dir/invalid-edge.json" "$case_dir/graph.json"
cargo run --locked -p dui-check -- replay-project --check "$root/wrong"
```

前两次检查应成功，最后一条命令应在修改过的副本上失败。`--check` 无需重新构建即可把保留的证据与 `project-replay.json` 再次比较。缺少观测、输入变化或报告不符都会导致失败。逐行检查文件哈希、尝试次数、搜索和恢复耗时、保留的图字节数及工作进程峰值 RSS。各查看器必须重现自身冷启动时绘制的画面。分别比较控件位置与问题数量。每种尺寸连续保存 5 次，统计到对应编号的 WebAssembly 画面绘制完成为止的中位数和最近秩 p95 耗时。遗漏更新会使检查失败。

查看问题总数时也要查看 `knownGaps`。搜索示例可能出现一项仅限 Web 的[系统字体替换](web-viewer.md#system-ui-line-break)。查看器在 `firstUnrenderable` 中记录首条较短的报告项。出现该差异时，属性、值和原因都必须与 `catalogWebFont` 完全一致。只有数量、替换方式不同或另有失败都会使比较失败。仪表盘没有此例外。

`web.replay.project` 在 390×844 和 1440×920 下记录 3 条路径。尝试操作禁用控件不会产生出边。画面不变的操作仍可能改变下一步选择。CLI 固定时钟和种子。独立观测仅覆盖指定步骤，可能的操作总数仍未知。这些结果无法认证 Web，也不能证明两个查看器的像素一致。
