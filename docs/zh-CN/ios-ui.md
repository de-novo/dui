[English](../en/ios-ui.md) | 简体中文 | [한국어](../ko/ios-ui.md)

# iOS 界面分析

[清单](platform-inventory.md) · [构建与宿主](ios-host.md) · [模型输入](ios-inputs.md) · [控件缺口](ios-controls.md) · [Apple API 核对](ios-apple.md) · [SwiftUI](ios-swiftui.md) · [UIKit](ios-uikit.md) · [真实屏幕试验](ios-projects.md) · [演示候选](ios-demos.md) · [成员依据](ios-screen-members.md)

对 [#2242](https://github.com/de-novo/dui/issues/2242)，先确认**实际可见的控制器或场景实例**。进入索引的界面可能从未出现。同一声明能在不同窗口、导航路径或保存值下多次出现。直到比较[两个查看器](roadmap.md#visual-priority)时仍需分别记录 SwiftUI 和 UIKit。拟议的应用对照均未验证。

## 命令找到了哪个界面？

2026-12-29 核对了 [`e459c3639101df18b54a97f4bad30e7fda2a26e2`](https://github.com/de-novo/dui/commit/e459c3639101df18b54a97f4bad30e7fda2a26e2)。以下文件由[源文件摘要](../evidence/ios/entry/dui.tsv)固定。记录的是源码与测试预期。本次未运行 Apple 构建或捕获。

| 步骤 | 核对内容 | 界面缺失时 |
| --- | --- | --- |
| [`dui map PATH`](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/crates/dui/src/native_map.rs#L26-L74) | 字符串 `host`、`path` 或 `surface` 会绕过此原生选择器。在 `appRoot` 内先匹配 JavaScript 包和 `pubspec.yaml`，再判断 Swift。 | 混合项目先记录选中的根目录和适配器，再查 Swift 路径。 |
| [Xcode](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/crates/dui/src/native_map/swift.rs#L25-L160) | 按排序取首个 `.xcworkspace`，否则取首个 `.xcodeproj`，最后检查 `Package.swift`。采用 `dui.json` 的 `scheme` 或唯一列出的方案。 | 缺少 macOS、Xcode 或索引，或方案不明确时，声明可能为空并附带限制。保留构建错误。 |
| [SwiftUI](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/adapters/native-map/swift/Sources/DuiSwiftDiscover/Discover.swift#L86-L117) | 匹配索引符号和 Swift 参数标签。[10 条规则](../evidence/ios/entry/rules.tsv)涵盖根、标签页、目标、呈现与托管内容。这里将 `NavigationSplitView` 作为透明外层。 | [条件目标](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/adapters/native-map/swift/Sources/DuiSwiftDiscover/Discover.swift#L180-L355)保留分支表达式。可追踪项目声明。栈根可能省略诊断。即使没有警告也需检查遗漏。 |
| [UIKit](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/adapters/native-map/swift/Sources/DuiSwiftDiscover/Discover.swift#L368-L420) | 单独的索引步骤加入与 `UIViewController` 有关的项目定义。两个端点齐全才能生成已解析的边。可由 `UIHostingController(rootView:)` 识别托管界面。 | 分别检查选中的场景、故事板标识、包含关系和当前呈现的控制器。源码边无法确定可达性、关闭或焦点。 |

## 小型回归检查

[样例断言](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/scripts/check-swift-map.mts#L53-L132)预期有 [14 个声明](../evidence/ios/entry/declarations.tsv)、[10 条已解析与 2 条未解析关系](../evidence/ios/entry/relations.tsv)、2 项限制和 0 次捕获。`assertionLine` 对应测试位置。`file` 和 `line` 指向 [SwiftUIMapFixture](../../fixtures/swiftui-map/Sources/SwiftUIMapFixture)。`-` 表示没有该字段。

| 用例 | 候选 | 缺少的观测 |
| --- | --- | --- |
| `IS01` | `HomeView` → `WelcomeView` / `LoginView`, `signedIn` / `!(signedIn)` | 记录操作打开的分支及关闭后可见的界面。 |
| `IS02` | `HomeView.swift:23` → `AnyView`, `:51` → `FactoryView.make` | 区分 `type-erased-destination` 和 `opaque-destination`。两者的目标均未解析。 |
| `IU01` | `LegacyViewController` → `HostedView` | 在真实交互中寻找 `showHosted()` 调用。示例中的方法声明无法证明执行过调用。 |

真实项目的[现有工作流](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/.github/workflows/swift-map.yml#L44-L89)固定 `home-assistant/iOS` 的 `5c5ad97555a58f818bbd557021b8d18d8225950e` 和 `App-Debug`。另行执行[模拟器测试](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/fixtures/home-assistant-ios-capture/HomeAssistantUITests.swift#L8-L29)前要求声明至少 200 个，含 `OnboardingWelcomeView`，捕获尝试为 0。历史 Xcode 26 预期与新版 SDK 调查分开。
