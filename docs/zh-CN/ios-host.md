[English](../en/ios-host.md) | 简体中文 | [한국어](../ko/ios-host.md)

# iOS 构建及观测边界

[界面发现](ios-ui.md) · [Apple 依据](../evidence/ios/entry/apple.tsv) · [仓库依据](../evidence/ios/entry/dui.tsv)

**默认结果保持静态。** 记录候选来源。具体实例需要最新构建标识、窗口、环境、输入、操作顺序与帧。仅凭应用包或离屏图无法确定用户能点击什么。

## 确认版本

2026-12-29 核对了[已发布的 Xcode 27.3 构建 27C47](https://developer.apple.com/news/releases/release-20261214h)所附的 [Swift 6.4 和 iOS SDK 27.3](https://developer.apple.com/documentation/xcode-release-notes/xcode-27_3-release-notes)。仓库[基准](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/scripts/platforms/reference/pins.json)是面向 `arm64-apple-ios26.5-simulator` 的 8 份 iOS SDK 26.5 公开符号图，排除合成成员。[发现工具](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/adapters/native-map/swift/Package.swift)使用 `swift-syntax` 603.0.2 和来自 Swift 6.3.3 的 `indexstore-db`。需结合项目编译器复核工具和符号标识。此处缺少 26.5 图。不能将计数或可用性沿用到 27.3。

33 份 Apple 输入记录了 2026-12-29 响应的 SHA-256。`iOSIntro` 和 `iOSDeprecated` 来自可用的 DocC 元数据。`-` 表示响应缺少该字段。单独修改文档也可能改变摘要。

| 输入 | 保留信息 | 失败检查 |
| --- | --- | --- |
| [`xcodebuild`](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/crates/dui/src/native_map/swift.rs#L25-L160) | 保留方案、配置、目标、SDK、编译器、标志、依赖锁、源码版本及[构建设置](https://developer.apple.com/documentation/xcode/build-settings-reference)。映射请求 `generic/platform=iOS Simulator`，关闭签名并启用索引。该构建不会启动模拟器。 | 构建失败可能留下部分索引。派生目录按应用路径区分。更换方案或删除路径后，与全新索引比较再接受保存结果。 |
| [`.app`](https://developer.apple.com/library/archive/documentation/CoreFoundation/Conceptual/CFBundles/BundleTypes/BundleTypes.html) | 核对包标识、可执行切片和 UUID、处理后的 `Info.plist`、嵌入框架、[资源目录](https://developer.apple.com/documentation/xcode/managing-assets-with-asset-catalogs)、本地化、编译的故事板和 nib。若有归档及匹配的 `dSYM`，保留其标识。 | 设备、模拟器和 Catalyst 产物可能选中不同资源和分支。导出的 `.ipa` 可能没有项目索引。保留未知源码关系。 |
| [SwiftUI](https://developer.apple.com/documentation/swiftui/windowgroup) | 从 `App.body` 和选中的场景、窗口、文档或恢复路径开始。追踪实例标识、依赖、绑定值、活动标签页、呈现层及更新后的内容。 | 新开窗口并选择另一项。未共享状态时，操作应只改变目标实例。 |
| [UIKit](https://developer.apple.com/documentation/uikit/specifying-the-scenes-your-app-supports) | 检查实际会话配置、连接窗口、[故事板入口](https://developer.apple.com/documentation/uikit/uistoryboard/instantiateinitialviewcontroller%28%29)或代码[根控制器](https://developer.apple.com/documentation/uikit/uiwindow/rootviewcontroller)、可见子项、覆盖层及键窗口。适用时也检查旧式窗口初始化。 | 在标签页上恢复已呈现的控制器。确认被遮挡页不会得到焦点或接收点击。 |

## 无模拟器时能观测什么？

| 路径 | 证据边界 |
| --- | --- |
| [`sourcePreviews`](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/adapters/source-preview/swift/SwiftUI.swift) | 可用替代基元运行选中组件。开关只描述预览状态。原始应用窗口、SDK 控件及生命周期仍需观测。 |
| [`ImageRenderer`](https://developer.apple.com/documentation/swiftui/imagerenderer) | 对兼容 SwiftUI 目标固定提议尺寸、比例、环境与字体。输出能反映部分 SwiftUI 绘制。图层合成的控件、媒体或嵌入视图可能只有占位。单独比较[托管视图](https://developer.apple.com/documentation/swiftui/uihostingcontroller)。 |
| [Mac Catalyst](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/scripts/platforms/uikit-host/main.swift#L1-L25) | iPad 模式的参考应用在明暗及活跃与非活跃条件下离屏绘制指定用例。[捕获](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/scripts/platforms/uikit-host/Capture.swift#L38-L86)使用未连接场景的窗口。可在兼容目标检查布局后的公开几何、实际特征和样式。无场景窗口无法证明手机焦点、键盘或状态栏行为。 |
| `targetEnvironment(simulator)` | [另一种构建](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/scripts/platforms/uikit-host/main.swift#L1-L25)即使不启动设备仍使用模拟器运行时。手机特征覆盖、比例及图层绘制与 Catalyst 分开。[开关着色对照](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/.github/pr-evidence/uikit-switch-tint/README.md)只涉及一种特定外观。 |
| [`dui map attach`](supported-frameworks.md) | 导入图像仍为未验证。[XCUI 规范化](https://github.com/de-novo/dui/blob/e459c3639101df18b54a97f4bad30e7fda2a26e2/crates/dui-core/src/ios.rs#L69-L226)读取给定的无障碍数据。将[快照](https://developer.apple.com/documentation/xcuiautomation/xcuielementsnapshot)、截图与实际操作记录配对。任一项都无法给出完整布局或状态图。 |
| [`render-ios`](render-ios.md) | 可选模拟器验证从模型开始。`rules/render/ios.json` 的 1,614 个单元中有 24 个支持、1,590 个不支持。此方向与读取应用界面不同。 |

## 替换预览前的条件

对整个进程树应用 [#1495](https://github.com/de-novo/dui/issues/1495)。固定时钟和种子重放两次，再单独改变一个输入。验证所有网络访问均被阻断。测试内存耗尽、超时、取消、上次编辑的迟到帧及重新构建失败。保留标明原因的回退结果。各项条件及运行视图到源码的对应仍未验证。

[Flutter 测试器](flutter-host.md)推进指定测试入口的帧。[React Native](react-native-host.md)有内部测试环境。两者均无法证明 Apple 存在等价宿主。打包 SDK 组件前分别核对本地使用及再分发条件。
