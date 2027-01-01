# dui 工作流程

[English](../en/workflow.md) | 简体中文 | [한국어](../ko/workflow.md)

> 本文是[英文原文](../en/workflow.md)的简体中文翻译。如有出入，以英文为准。

> 状态：2026-11-20 决定 · `de-novo/dui` 中工作如何经由 GitHub 流转的权威来源。代码结构：[架构](architecture.md)。产品设计：[运行约定](roadmap.md)。

本文规定 dui 如何使用 GitHub Discussions、Issues、Labels、Milestones、Projects 看板和拉取请求（PR）。每个工具只负责一类信息。其他地方只链接，不复制。

## 1. 信息归属

| 信息 | 权威来源 | 其他地方 |
|---|---|---|
| 产品定义、规格、原则 | 文档：[运行约定](roadmap.md)、[架构](architecture.md)、[支持的框架](supported-frameworks.md) | 只链接 |
| 术语和翻译 | [术语表](../i18n.md) | 使用术语，不重新定义 |
| 决定 | 记录该决定的英文文档章节，标注 "decided YYYY-MM-DD" | 只链接 |
| 未决问题和提议 | Discussions | 从文档或 issue 链接；结束后关闭 |
| 一项工作及其完成标准 | Issue | PR 正文写 `Closes #N` |
| 版本范围和目标 | Milestone（1~3 行目标 + 目标文档章节链接） | 只用 issue 的 milestone 字段 |
| 进度状态 | Projects 看板的 `Status` 字段 | 不写在标签或 issue 正文中 |
| 分类 | Labels | 不抄写到正文 |
| 改了什么及证据 | PR 正文 | issue 只链接 PR |
| 发布历史 | CHANGELOG 和 GitHub Releases | 不改写 |

聊天消息和机器人笔记不是权威来源。重要内容须在 24 小时内移到文档、Discussion 或 issue。在聊天中批准的决定，在 PR 正文中引用批准原文和日期。

## 2. 生命周期

```mermaid
flowchart LR
  I([Idea]) --> D[Discussion<br/>Ideas or RFC]
  D -->|needs a decision| R[RFC conclusion<br/>written into the English doc]
  D -->|work is clear| IS[Issue<br/>one task + done criteria]
  R --> IS
  IS --> M[Milestone + board<br/>Status: Todo]
  M --> B[Branch + commits<br/>signed off]
  B --> PR[PR<br/>Closes #N + evidence]
  PR -->|checks pass, no conflicts,<br/>no review blockers| MG([Merge<br/>issue closes, Status: Done])
```

1. **想法或问题。** 在 `Ideas` 中开一个 Discussion。
2. **需要决定。** 移到 `RFC`，或直接开 RFC。RFC 列出选项和推荐方案。
3. **已决定。** 把结论写进负责该主题的英文文档（同一 PR 中也更新 zh-CN 和 ko 文件，见 §7）。在 Discussion 中链接该 PR 并关闭。
4. **工作明确。** 开一个带完成标准的 issue。链接 Discussion 和文档章节。不要把规格复制到 issue 中。
5. **计划。** 给 issue 打标签（§4）、设置 milestone（§5），并加入看板（§6）。
6. **实现。** 一个分支、一个 PR、一个目的。PR 关闭该 issue。
7. **合并。** issue 关闭；看板移到 `Done`。

不需要决定的小改动跳过 Discussions：issue → PR。

## 3. Discussions

只用两个分类。不使用 GitHub 默认分类（Announcements、General、Q&A、Show and tell、Polls）。

| 分类 | 用途 | 何时结束 |
|---|---|---|
| `Ideas` | 尚未定为工作的提议、未决问题、关于使用 dui 的问题 | 工作明确 → 开 issue，双向链接，关闭。需要决定 → 移到 `RFC` |
| `RFC` | 需要决定的主题：设计、架构、支持的技术栈、政策 | 用 PR 把结论写进负责的文档，链接该 PR，关闭 |

| 模板 | 字段 | 必填 |
|---|---|---|
| `Ideas` | 一行摘要 | 是 |
| | 想做什么 | 是 |
| | 相关文档链接 | 如有 |
| `RFC` | 背景 | 是 |
| | 选项（每个一行优缺点） | 是 |
| | 推荐方案和理由 | 是 |
| | 相关文档链接 | 如有 |

- RFC 模板没有“结论”字段。结论只写在文档中。不要把 Discussion 正文改写成结论。
- Discussions 不用于进度跟踪、任务列表、规格正文或公告。
- Discussions 可以用英文、简体中文或韩文撰写。结论先用英文写。

## 4. Issues 和标签

### 4.1 Issues

一个 issue = 一项任务 + 完成标准。

| 规则 | 说明 |
|---|---|
| 正文 | 以清单形式写完成标准，并链接所实现的文档章节 |
| 不是 issue 的内容 | 想法和未决问题（→ Discussions）、状态笔记（→ 看板）、没有完成标准的 QA、元或史诗 issue |
| 必需 | type、priority、area、platform 标签各 1 个；milestone；加入看板 |
| 父 / 子 issue | 仅当一项任务需要多个 PR 时使用。父 issue 有自己的完成标准。只有一层。父和子在同一个 milestone 内关闭 |
| 语言 | 英文，让每位贡献者都能读懂 |
| 关闭 | 用 GitHub 关闭原因（completed、not planned、duplicate）代替 `duplicate` / `wontfix` 标签。"Not planned" 要留下理由或链接 |
| 受阻 | 不要猜。加 `needs-decision`，在 issue 中写下问题和推荐方案 |

通过[任务模板](../../.github/ISSUE_TEMPLATE/task.md)记录基线、前置任务、负责文件、用例 ID 和验收命令。开始前检查项目看板。共享模式或生成器由一名负责人协调。使用 [PR 模板](../../.github/pull_request_template.md)交接证据与剩余问题。

### 4.2 标签

标签只用于分类。状态和发布从不用标签表示。

| 组 | 值 | 每个 issue |
|---|---|---|
| type | `bug` `feature` `refactor` `chore` `docs` | 1 |
| priority | `P0` `P1` `P2` | 1 |
| area | 下列 8 个 | 1 |
| platform | `platform:web` `platform:flutter` `platform:react-native` `platform:ios` `platform:android` `platform:desktop` `platform:shared` | 1 |
| 辅助 | `needs-decision` `blocked` | 0~1，解决后移除 |

每个 issue 和 PR 使用一个平台标签。桌面应用输入使用 `platform:desktop`，共享引擎、查看器和工具使用 `platform:shared`。版本范围由里程碑表示。

**type** — 同时符合多个时，按此顺序取靠前的：

| 标签 | 含义 |
|---|---|
| `bug` | 行为与文档不一致 |
| `feature` | 新增或改变用户（人或 AI 代理）可见的行为，包括 CLI / MCP 输出、默认值和文案 |
| `refactor` | 行为不变；结构或名称改变 |
| `chore` | 产品代码之外：构建、CI、依赖、发布、仓库维护、仅添加测试 |
| `docs` | 仅文档。同时改代码和文档的 PR 取代码一方的 type |

**priority**

| 标签 | 含义 |
|---|---|
| `P0` | 停下其他工作：`main` 损坏、安全或密钥泄露、当前 milestone 受阻。只由维护者设置；其他人可以建议 |
| `P1` | 当前 milestone 的完成标准需要 |
| `P2` | 其他一切 |

规模和难度不是优先级。

**area** — 每个 issue 一个，对应[架构 §5](../en/architecture.md#5-workspace)中的单元。最多 8 个。新增或修改 area 是一项决定（RFC）。

| 标签 | 范围 |
|---|---|
| `area:core` | `dui-core`：model、pipeline、规则引擎、session（Decider）、哈希 |
| `area:ports` | `dui-ports`：`TypeOracle`、`Host`、`Renderer` 契约 |
| `area:adapters` | `crates/adapters/*` 和 `packages/ts-sidecar`：语言、宿主和渲染器适配器 |
| `area:app` | `dui-app` 和 `dui`：effect 解释器、缓存、CLI、MCP 服务器、画布服务器 |
| `area:rules` | `rules/` 规则包和 schema、`stacks.toml`、`fixtures/` |
| `area:canvas` | GPUI 查看器（`adapters/render-gpui`、`apps/desktop`）和 `packages/schemas` |
| `area:docs` | `docs/`、README、`CONTRIBUTING.md`、`AGENTS.md` |
| `area:tooling` | `tools/check`、CI 工作流、许可证和依赖检查、Renovate 配置 |

不使用其他标签，包括 `documentation`、`enhancement`、`question`、`duplicate`、`wontfix`、`invalid` 等 GitHub 默认标签。删除旧标签不可撤销，需要维护者批准（§8）。

### 4.3 保持 issue 最新

2026-12-30 决定。dui 是开源项目，工作以 issue 为依据。

- 没有 issue 不开始工作，小改动和代理任务也不例外。每个 PR 都用 `Closes #N` 或 `Refs #N` 注明对应的 issue。
- issue 是公开记录。计划、决定及理由、测量结果和剩余问题都写在 issue 中。贡献者看不到聊天和代理线程。
- 不要在 issue 中写入私有路径、机器名称、费用或账户信息。

没有读过其他内容的人，也应能仅凭 issue 继续工作。发生以下情况时，由引起该变化的人立即更新 issue，不要拖到当天结束。

| 何时 | 更新内容 |
|---|---|
| 开始工作或更换负责人 | 看板状态，以及负责人，或说明已有人接手的评论。确认基线和完成标准在当前 `main` 上仍然成立 |
| 范围、顺序或方法改变 | 修改 issue 正文，只保留当前有效的内容。用带日期的评论说明改了什么、为什么；若由维护者决定，引用其原话 |
| 某项决定取代了另一个 issue 的计划 | 两个 issue 互相链接。写明理由，搁置或关闭被取代的 issue |
| 打开 PR | 完成整个任务用 `Closes #N`，完成一部分用 `Refs #N`。看板状态保持 `In progress` |
| PR 合并 | 勾选该 PR 已证明的完成标准，并附 PR 链接。全部满足则关闭，否则写明下一步 |
| 发现任务之外的问题 | 另开一个带复现方法的 issue。不要扩大当前 issue 的范围 |
| 优先级改变 | 同时修改 priority 标签和 milestone |

- **置顶 issue**：最多 3 个。用于当前计划和正在进行的最大工作。关闭后由 lead 取消置顶。
- **定期检查**：每次预定的状态报告之前，lead 将上次报告以来打开的 PR、合并的 PR 和维护者的决定与 issue、milestone、看板对照，并修正差异。报告中写明未能修正的内容。
- **长期规则**仍写入负责该主题的文档（§1）。issue 只链接到它们。

## 5. Milestones 与版本

[模块边界与版本](modules.md)

一个 milestone = 一个版本。名称只用 `vX.Y.Z`。描述写 1~3 行目标，并链接文档中的目标章节。

| 规则 | 说明 |
|---|---|
| 开放的 milestone | 最多 2 个：当前和下一个 |
| 截止日期 | 仅在维护者设定时使用。超过截止日期时，把剩余 issue 移到下一个 milestone 并关闭 |
| 版本号 | 只开放当前和下一个里程碑。更晚的工作以 P2 暂存于下一里程碑，直至对应版本开放。按[平台顺序](roadmap.md#visual-priority)分配。复用版本号时，在已关闭的里程碑名称前加归档标记以保留记录。 |
| 渠道 | nightly `vX.Y.Z-nightly.YYYYMMDD.N` → 候选版 `vX.Y.Z-rc.N` → 正式版 `vX.Y.Z` |
| 标签（tag） | 依据[平台验收条件](roadmap.md#release-gate)暂停所有产品发布。原有批准要求仍适用。 |
| 发布说明 | 由该 milestone 中合并的 PR 生成。过去的 CHANGELOG 条目和 Releases 从不修改 |

网站和源码安装程序选择公开的最高稳定标签，无稳定标签时使用 `main`。发行标签必须与该提交的 Cargo 工作区版本一致。无标签检出的版本为 `X.Y.Z-dev+<commit>`，其 `tag` 为 null；源码归档的版本为 `X.Y.Z-dev`。开发构建可以更新到同版本的稳定标签。三个语言版本的变更日志都将待发布内容记录在 `## [Unreleased] — vX.Y.Z` 下。发布经批准的标签后，将这些条目移到带日期的版本标题下并更新 Unreleased 比较链接。

`.github/workflows/release.yml` 仅手动验证包，不能发布文件或更新 Homebrew。

## 6. Projects 看板

仓库只有一个看板。进度状态只放在它的 `Status` 字段中。

```mermaid
stateDiagram-v2
  [*] --> Todo: issue planned
  Todo --> InProgress: work starts
  InProgress --> Done: PR merged, criteria met
  Done --> [*]
```

| 规则 | 说明 |
|---|---|
| Status 值 | `Todo`、`In progress`、`Done`。已打开 PR 的 issue 保持 `In progress`，评审状态见所链接的 PR。受阻用 `blocked` 标签，不是状态 |
| 视图 | 按 milestone、按 area、`needs-decision`。视图可以增加，看板不增加 |
| 额外字段 | 无 |
| Issues | 所有开放 issue 都在看板上。issue 正文不写状态 |

## 7. 拉取请求（PR）

```mermaid
flowchart LR
  A[Branch from main] --> B[Commits with<br/>Signed-off-by]
  B --> C[PR: Closes #N<br/>checks + evidence]
  C --> D{Checks pass?<br/>No conflicts?<br/>No review blockers?}
  D -->|yes| E([Merge])
  D -->|no| B
```

**分支和提交**

| 规则 | 说明 |
|---|---|
| 分支 | `feat/`、`fix/`、`refactor/`、`chore/`、`docs/` + 简短名称。目标为 `main` |
| 提交 | Conventional Commits（`feat:`、`fix:`、`docs:` …），每个都用 `git commit -s` 签署（[DCO](../../CONTRIBUTING.md#1-sign-off-every-commit-dco)）。未签署的提交不能合并 |
| 合并方式 | merge commit（不用 squash），让每个原始提交保留签署 |

**PR 正文**

| 字段 | 内容 |
|---|---|
| 摘要 | 改了什么、为什么，1~3 行 |
| 链接 | `Closes #N`；所依据的文档章节或 RFC |
| 检查 | 适用的检查（见下）及结果 |
| 证据 | 行为变化附渲染图像或 CLI / MCP 输出 |
| 文档 | 修改的文档，或“无文档变更”及理由 |
| 批准 | 有不可撤销步骤时，引用维护者的批准原文和日期 |

**适用的检查** — [架构 §6.2](../en/architecture.md#62-automated-checks-ci-fails-on-any-violation) 中的 CI 检查：工作区 lint、核心纯度、`npm run check:deps`、`npm run check:licenses`、`npm run support:matrix -- --check` 是否最新、fixture。crate 源码、Cargo 清单或 Rust 构建和测试读取的其他输入变化时，`Rust workspace tests` 工作流会运行 `cargo test --locked --workspace`；它覆盖被修改 crate 的测试和 `insta` 快照，包括 `dui` 的每个集成测试目标。仅文档的 PR 不需要 CI；作者确认链接有效、三种语言结构一致（见下）。检查失败时修代码，绝不放宽检查。

**草稿 PR 只运行部分检查**。草稿状态下，`Source style` 只运行 `style-source`，`Rust workspace tests` 只测试改动的 crate，且不含 `browserless_expand_cli`。取消草稿后会在同一提交上运行全部检查，因此准备好接受完整检查时应立即取消草稿。草稿没有名为 `cargo test --locked --workspace`、`style`、`render-web` 或 `pictures` 的检查。推送与取消草稿相隔仅几秒时，GitHub 可能会丢失该事件。如果这些名称没有出现，请将 PR 转为草稿后再取消草稿。

**在本地比较 PR 捕获结果**。在干净的基准检出目录中构建 `dui`。在待比较的检出目录运行 `cargo run --locked -p dui-check --example pr-captures -- DUI BASE_DIR HEAD_DIR BASE_SHA HEAD_SHA`。依次传入基准可执行文件、两个检出目录的路径以及两个完整的提交 ID。显式执行此项验证时请设置 `DUI_CHROMIUM`。Rust 工具使用同一个可执行文件捕获两个版本，从 Git 索引中的文件构建 Workspace，并在各自独立的新主目录中核对归档。退出码 `0` 表示没有新增回归，`2` 表示无法判断，`5` 表示存在回归。仅在一侧存在的项目单独列出。使用 `cargo test --locked -p dui-check --example pr-captures` 运行离线用例。

**PR 验证编辑（2026-12-12 决定，[#1041](https://github.com/de-novo/dui/issues/1041)）** — `.github/workflows/pr-verification.yml` 保留触发类型中的 `pull_request` `edited`、`permissions: contents: read` 以及单个不跳过的 `Compare base and head captures` 作业。GitHub 没有单独的基准分支变更触发器，且允许作者同时修改 `title`、`body` 和 `base`；移除 `edited` 会丢失基准分支变更覆盖，工作流级并发控制在作业条件之前生效，条件跳过的 `skipped` 作业会被视为通过并可能掩盖先前的失败，而且在 `contents: read` 权限下没有原子且无提权的方式能在并发运行、重试、基准分支前移和 fork PR 场景中证明并复用 `(PR, base ref, base SHA, head SHA, verifier)` 的权威结论。

为在不削弱门禁的前提下避免不必要的重启：

1. 打开 PR 时，在初始 PR 正文中放入已有的 CLI 输出、检查结果和证据。
2. 当 **Compare base and head captures** 正在排队或运行时，使用普通 PR 评论补充阶段性更新。
3. 待比较完成后，将所有必需的最终 PR 正文修改合并为一次编辑，然后等待该次运行结束并在合并前核对其报告的 base 与 head SHA。

未来任何跨仅元数据编辑复用结果的改动都必须保持只读权限，并满足以下验收矩阵（由 `tools/check/examples/pr-captures/policy.rs` 校验）：

| 事件或状态 | 必需结果 |
|---|---|
| 打开、重新打开、synchronize（含强制推送） | 对事件中的提交对运行一次新的比较 |
| 更改目标基准分支（含相同 SHA 或同时修改标题/正文） | 运行一次新的比较 |
| 成功后仅改标题、仅改正文或两者同改 | 仅在没有更新尝试的前提下，复用同一 PR、基准分支与 SHA、head SHA 及验证器已证明的当前证据 |
| 同一基准分支前移后或 head 变化后的编辑 | 即使事件仅列出元数据变更，也对新的提交对运行比较 |
| 排队或运行中的编辑、重复编辑、与推送或改基准分支竞态的延迟编辑 | 保留排队和运行中的比较及其真实结论，不得用替代通过代替 |
| 回归（5）、不确定（2）、环境设置失败、超时、取消或重试后的编辑 | 不得跳过或生成伪成功，只有真正通过的比较才能建立通过状态 |
| 缺失、未知或混合变更、信息受限的 fork、不可用或过期证据 | 输入已知时运行比较，否则在取得证据前阻塞，绝不提升权限 |
| 未触发运行（含合并冲突） | 不得推断成功，合并前须获得已解决提交对的证据 |

**三语文档规则** — 所有文档变更都遵循[翻译规则](../i18n.md#rules)：

- 先改英文文件。在同一 PR 中更新 `zh-CN` 和 `ko`，或给未更新的文件加 "outdated" 横幅。
- 数字、链接、代码、表格和图保持一致。三个文件保持相同的标题、表格和代码块。
- 改变规格或术语的代码与文档变更一起提交：在同一 PR 中，或在文档 PR 合并之后。

**合并条件** — 三条都满足时合并 PR：

1. 所有必需检查通过。
2. 与 `main` 没有合并冲突。
3. 没有未解决的评审阻碍。

就第一条而言，`cargo test --locked --workspace`、`style`、`render-web` 和 `pictures` 必须在确切的 head 提交上各自为绿色。缺失、跳过或取消的检查不算通过，须重新运行。只有当 PR 没有改动任何会启动 `Rust workspace tests` 的文件时，`cargo test --locked --workspace` 才可以缺失。

此时负责人（维护者或负责该仓库的代理）可以无需额外批准直接合并。一个 PR 一个目的。

对这些条件设置临时例外，需要维护者决定。在置顶的计划 issue 中写明范围、结束时间和替代检查。DCO、冲突和评审阻碍不得例外。

## 8. 批准

可撤销的工作直接做，汇总报告。不可撤销的工作等待维护者。

| 直接做，然后报告 | 需要维护者明确批准 |
|---|---|
| 添加或修改标签、分配 milestone 和看板 | 公开仓库或任何产物 |
| 重写 issue、关闭已完成或重复的 issue | 推送候选版和正式版 tag、发布包 |
| 合并满足 §7 的 PR | force-push、改写 `main` 历史、跳过检查（`--no-verify`） |
| 文档清理、分支清理 | 删除标签、milestone、Discussion 或其他 GitHub 对象 |
| 本地打包验证 | 花钱、添加付费服务 |

代理的同意不是批准。多个不可撤销事项一次性打包询问。维护者 24 小时内未答复时，只执行推荐方案中可撤销的部分，其余继续等待。

不要把密钥、令牌、一次性验证码或私人数据写进仓库、issue、PR 或 Discussions。
