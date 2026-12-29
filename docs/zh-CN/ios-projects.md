[English](../en/ios-projects.md) | 简体中文 | [한국어](../ko/ios-projects.md)

# iOS 首批真实屏幕对比

[屏幕](ios-ui.md) · [构建与宿主](ios-host.md) · [SwiftUI](ios-swiftui.md) · [UIKit](ios-uikit.md) · [单独演示](ios-demos.md)

**两项均未验证。** 公开源码仅用于定位待检分支。本次没有运行 Xcode 构建、启动、点击、捕获或查看器对比。保留 [#2242](https://github.com/de-novo/dui/issues/2242)。[项目与版本](../evidence/ios/projects/projects.tsv) · [Git 对象、行数与 SHA-256](../evidence/ios/projects/sources.tsv)

## 先复现候选屏幕发现

按链接的提交准备独立的本地副本。执行前检查上游准备步骤。离线准备锁定的依赖项，记录本地差异，排除签名材料。仅在本地保留 `dui.json`。下列命令以[此版本的 CLI](https://github.com/de-novo/dui/blob/31215835d5d16ea1dec769892f618357339c0402/crates/dui/src/native_map/swift.rs#L25-L160) 和 [Xcode 27.3 (27C47)](https://developer.apple.com/news/releases/release-20261214h) 为准。记录实际 SDK、Swift、部署目标、依赖版本及索引错误。有发布版二进制后重新核对。

| 案例与根目录 | 本地配置与 CLI | 待验证的构建选择 |
| --- | --- | --- |
| `IR01` [`home-assistant/iOS`](https://github.com/home-assistant/iOS/tree/5c5ad97555a58f818bbd557021b8d18d8225950e) | `{"scheme":"App-Debug"}` · `dui map ./ha-ios` | [HomeAssistant.xcodeproj](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/README.md#L11-L35) · [`App-Debug`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/HomeAssistant.xcodeproj/xcshareddata/xcschemes/App-Debug.xcscheme) → `App` → `Home Assistant.app` |
| `IR02` [`wikimedia/wikipedia-ios`](https://github.com/wikimedia/wikipedia-ios/tree/d66122b86613ad694b1f0677ce4885c323b5efef) | `{"scheme":"Wikipedia"}` · `dui map ./wiki-ios` | [Wikipedia.xcodeproj](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/README.md#L12-L24) · [`Wikipedia`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia.xcodeproj/xcshareddata/xcschemes/Wikipedia.xcscheme) → `Wikipedia` → `Wikipedia.app` |

从父目录执行命令。两个启动方案都指定 `Debug`。核对实际构建日志。索引用的通用 Simulator SDK 目标本身不会启动模拟器。保存映射 JSON、`screenDiscovery.limitations` 及相应输出中的 `graph.json`。不完整索引仍可能产生声明。[现有工作流](https://github.com/de-novo/dui/blob/31215835d5d16ea1dec769892f618357339c0402/.github/workflows/swift-map.yml#L44-L89) 的发现阈值仅用于 `IR01`。单独选择运行的 [XCTest](https://github.com/de-novo/dui/blob/31215835d5d16ea1dec769892f618357339c0402/fixtures/home-assistant-ios-capture/HomeAssistantUITests.swift#L8-L39) 只到手动输入页面为止。

两项都从清空的本地配置、竖屏、`en_US`、浅色和 `large` 内容尺寸开始。记录设备、系统构建、点尺寸、像素比例、安全区域、实际对比度、键盘、动效、字体文件和时间。固定输入、时钟和种子，禁用网络并限制内存和时间。所需宿主无法满足时保留静态标识及阻塞原因。仅在明确选用的验证环境中独立捕获应用。

<a id="ir01"></a>

## IR01 · SwiftUI · Home Assistant

使用包括 `-FASTLANE_SNAPSHOT YES` 的[启动参数](https://github.com/de-novo/dui/blob/31215835d5d16ea1dec769892f618357339c0402/fixtures/home-assistant-ios-capture/HomeAssistantUITests.swift#L8-L39)。检查[配置](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/Shared/Environment/Environment.swift#L541-L570)是否解析为 `fastlaneSnapshot`。[发现流程](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Steps/Servers/OnboardingServersListViewModel.swift#L40-L75)仍会启动。调试分支可能每隔 1,500 ms 添加一行。记录实际列表和时钟。固定等待或模拟行不能证明服务器已响应。

| 步骤与来源 | 输入与操作 | 比较与失败条件 |
| --- | --- | --- |
| `A` [`OnboardingStateObservable`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Container/OnboardingStateObservable.swift#L167-L180) · [`ContainerView`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Container/ContainerView.swift#L9-L22) | 清空服务器，排除待恢复、重新认证、邀请、预填和自动连接。从[必经入口](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Container/OnboardingNavigationView.swift#L17-L25)追踪至[欢迎页](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Container/OnboardingNavigationView.swift#L76-L91)。 | 核对标志标签、标题换行、主次按钮、边界和阅读顺序。已有恢复的服务器或 `secondary` 入口可能跳过此页。 |
| `B` [`OnboardingWelcomeView`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Steps/Welcome/OnboardingWelcomeView.swift#L40-L80) · [`AccessibilityIdentifier`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Accessibility/AccessibilityIdentifier.swift#L9-L11) | 点击 `onboarding.welcome.continue`。确定入栈列表及底部[手动按钮](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Steps/Servers/OnboardingServersListView.swift#L62-L67)。 | 核对栈深、实际行、安全区域边距、可点击性和焦点。切换邀请或自动连接条件时排查残留按钮。 |
| `C` [`OnboardingServersListView`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Steps/Servers/OnboardingServersListView.swift#L398-L413) · [`ManualURLEntryView`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Steps/Servers/ManualURLEntry/ManualURLEntryView.swift#L28-L72) | 在 iPhone 上点击 `onboarding.servers.manualEntry`。定位[表单](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Steps/Servers/OnboardingServersListView.swift#L108-L138)和 `onboarding.manualEntry.connect`。 | 比较空值、请求和实际获得的焦点、键盘遮挡与关闭控件。分开记录 Catalyst 的入栈路径。空白检查本身无法确定禁用样式。 |
| `D` [`URLScheme`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Steps/Servers/ManualURLEntry/ManualURLEntryView.swift#L19-L26) · [`httpOrHttpsSection`](https://github.com/home-assistant/iOS/blob/5c5ad97555a58f818bbd557021b8d18d8225950e/Sources/App/Onboarding/Steps/Servers/ManualURLEntry/ManualURLEntryView.swift#L88-L115) | 依次替换为空白、`abcdef`、`example`、`HTTPS://example.invalid`、`example.invalid`。在最后一项选择 `https://` 建议。禁止提交。 | 去空白、转小写后检查 6 → 7 个字符的边界。预计仅第 3 和第 5 项输入显示 2 个建议。选择后在原字符串前添加前缀。验证 `https://example.invalid`、建议消失、无障碍顺序与编辑焦点，关闭后检查列表。 |

<a id="ir02"></a>

## IR02 · UIKit · Wikipedia

从隔离的测试配置开始。采用[主页初始条件](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/WikipediaUITests/HomeFeedUITests.swift#L61-L74) `phase2`、`completed`、`empty` 和 `oneInterest`。确认当前用户和系统主题。此方案组合了多处上游源码的候选步骤，未验证是否已有一项上游测试覆盖完整路径。

| 步骤与来源 | 输入与操作 | 比较与失败条件 |
| --- | --- | --- |
| `A` [`HomeRobot`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/WikipediaUITests/Robots/HomeRobot.swift#L169-L171) · [`ProfileRobot`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/WikipediaUITests/Robots/ProfileRobot.swift#L52-L54) · [`SettingsRobot`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/WikipediaUITests/Robots/SettingsRobot.swift#L24-L26) | 依次进入主页、个人资料和设置。查找本地化的[阅读偏好行](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/WMFComponents/Sources/WMFComponents/Components/Settings/WMFSettingsViewModel.swift#L372-L389)及当前主题标签。 | [入口控制器](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/WMFComponents/Sources/WMFComponents/Components/Settings/WMFSettingsViewController.swift#L5-L16)托管 [SwiftUI 列表](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/WMFComponents/Sources/WMFComponents/Components/Settings/WMFSettingsView.swift#L99-L117)。设置标记本身无法确定下一行或框架。逐步记录实际点击、当前控制器及下一个焦点。 |
| `B` [`SettingsCoordinator`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/SettingsCoordinator.swift#L158-L167) · [`showReadingPreferences`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/SettingsCoordinator.swift#L746-L754) · [`AppearanceSettingsViewController`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/AppearanceSettingsViewController.swift#L87-L147) | 点击阅读偏好。确认导航控制器及入栈的 UIKit 表。通过标签和[开关连接](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/WMFSettingsTableViewCell.xib#L52-L106)定位表格自动展开选项。记录初始 `isOn` 为 `b`。 | 可选图标分区会改变行号。核对表头、页脚换行、勾选标记、启用的开关、边界和无障碍值。点击开关以外的位置，核对[行选择条件](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/AppearanceSettingsViewController.swift#L294-L300)。 |
| `C` [`valueChanged`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/AppearanceSettingsViewController.swift#L214-L230) · [`handleAutomaticTableOpenSwitchValueChange`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/AppearanceSettingsViewController.swift#L330-L344) | 点击一次开关。分别保存到达 `!b` 和选择器执行后的帧。重新进入偏好设置后比较。重置后再验证反向操作。 | 保存会延迟 `CATransaction.animationDuration()`。验证实际回调、存储值与重载单元格。分别测试快速再次切换和相邻的图片变暗操作。两个处理程序都可能取消同一目标的待处理请求。 |
| `D` [`didEndDisplaying`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/AppearanceSettingsViewController.swift#L249-L262) · [`didSelectRowAt`](https://github.com/wikimedia/wikipedia-ios/blob/d66122b86613ad694b1f0677ce4885c323b5efef/Wikipedia/Code/AppearanceSettingsViewController.swift#L281-L291) | 将两个开关行滚出屏幕再滚回。切换成棕褐色阅读主题，再恢复。重新识别复用后的行。 | 清理分支要求自定义视图项。核对实际事件接收者、单次预期变化、行色调、背景、选中标记和焦点。不能只根据源码断定重复回调。 |

## 每项对比的顺序

先贯通 `IR01` 的最短完整路径。再显式记录托管边界并重复 `IR02`。缺少前提时标记受影响的步骤为阻塞，保留前面每步的证据。

| 顺序 | 分别记录的内容 | 失败信号 |
| --- | --- | --- |
| 1 | 为各声明关联项目、方案、构建 UUID、版本和源位置。独立记录运行窗口、实际操作目标、操作前后帧、焦点、对比度、文本片段、采样颜色和无障碍树。 | 仅有排队的操作、合成数据或未关联状态的图像无法确立已观测的转场。 |
| 2 | 按实例核对[模型输入](ios-inputs.md)。比较只读文本与带选区文本、请求焦点与实际键盘焦点、开关值与存储偏好、无障碍特征与可见标签。 | 按字段追踪转换损失。无法表达的最终样式保存在 `unmodeledStyle` 中。分开记录状态、操作和无障碍缺口。 |
| 3 | 对比共享布局框、换行、基线、裁剪、层叠顺序和字形位置。用同一模型和独立的应用基准分别比较桌面 GPUI 和 WebAssembly GPUI。 | 要求标识、文本、操作、值、可达控件和阅读顺序一致。保留舍入前的点和像素差异。缺少容差或基准时该项保持未验证。 |
| 4 | 从同一快照分别只改深色、只改 [`accessibilityExtraExtraExtraLarge`](https://developer.apple.com/documentation/uikit/uicontentsizecategory/accessibilityextraextraextralarge)，再同时改变。检查表单可达性、建议列表、单元格复用、页脚裁剪、系统和应用主题及基线恢复。 | 记录实际尺寸类别、缩放字体度量和特征覆盖。固定倍数无法证明文本重排。 |
| 5 | 后续在获准的测试副本中更改一条可见本地化字符串。同状态下比较保存版本、增量回放和全新运行。还原再重复，最后使一次构建失败。 | 拒绝过期捕获、静默字体替换及无标记的回退。将首个偏差保留为回归用例，扩展范围前重新核验整条短路径。 |

先确定哪种受限宿主能报告实际 iPhone 应用实例、哪一组独立捕获的设备和系统可作为基准、哪些偏差需要记录容差。实测前分开处理 Catalyst、独立视图与 iOS 观测。
