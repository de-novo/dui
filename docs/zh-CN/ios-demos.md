[English](../en/ios-demos.md) | 简体中文 | [한국어](../ko/ios-demos.md)

# iOS 演示候选

[屏幕分析](ios-ui.md) · [首批对比](ios-projects.md) · [演示规则](roadmap.md#framework-demos) · [#2247](https://github.com/de-novo/dui/issues/2247)

**4 项演示中已完成 0 项。** 仅在视觉支持完成后考虑这些候选。本次未选定、构建、运行、获准复用或发布任何候选。均排除在支持矩阵、验证统计和发布决策之外。

[项目表](../evidence/ios/projects/projects.tsv)固定提交、目标和产物。[来源表](../evidence/ios/projects/sources.tsv)记录文件哈希。2026-12-29 的[仓库元数据](https://docs.github.com/en/rest/repos/repos#get-a-repository)以星标粗略反映关注度。数字覆盖整个仓库。许可证标识也仅供初查。须分别核对对应版本的原文、文件头、第三方声明、数据、素材、字体和商标。

## 候选与准备条件

在隔离副本中核对上游准备说明，包括签名、钩子和依赖更改。打开列出的项目或工作区，选择相应方案、iOS 和 `Debug`。记录 Xcode、目的地、本地差异、输入快照及观测结果。仅有方案文件无法保证构建成功。

| 案例与项目 | 星标 | 署名与条款 | 待检查的上游构建 |
| --- | --- | --- | --- |
| `ID01` SwiftUI · [`Dimillian/IceCubesApp`](https://github.com/Dimillian/IceCubesApp/tree/98098b9c4b5928f89f338203193c2bf40ab7f38c) | 7,142 | IceCubesApp / Dimillian · [AGPL-3.0](https://github.com/Dimillian/IceCubesApp/blob/98098b9c4b5928f89f338203193c2bf40ab7f38c/LICENSE) | [`IceCubesApp.xcodeproj`](https://github.com/Dimillian/IceCubesApp/blob/98098b9c4b5928f89f338203193c2bf40ab7f38c/README.md#L148-L162) · [`IceCubesApp`](https://github.com/Dimillian/IceCubesApp/blob/98098b9c4b5928f89f338203193c2bf40ab7f38c/IceCubesApp.xcodeproj/xcshareddata/xcschemes/IceCubesApp.xcscheme) · `IceCubesApp.xcconfig.template` → `IceCubesApp.xcconfig` · `DEVELOPMENT_TEAM` · `BUNDLE_ID_PREFIX` |
| `ID02` SwiftUI · [`apple/sample-food-truck`](https://github.com/apple/sample-food-truck/tree/3954a769e99f3cc53297d94f2b960ceb2665b3d6) | 1,851 | Apple Inc. (2023) · [MIT](https://github.com/apple/sample-food-truck/blob/3954a769e99f3cc53297d94f2b960ceb2665b3d6/LICENSE.txt) | [`Food Truck.xcodeproj`](https://github.com/apple/sample-food-truck/blob/3954a769e99f3cc53297d94f2b960ceb2665b3d6/README.md#L13-L27) · [`Food Truck`](https://github.com/apple/sample-food-truck/blob/3954a769e99f3cc53297d94f2b960ceb2665b3d6/Food%20Truck.xcodeproj/xcshareddata/xcschemes/Food%20Truck.xcscheme) · iPhone · `Debug` |
| `ID03` UIKit · [`signalapp/Signal-iOS`](https://github.com/signalapp/Signal-iOS/tree/8bbac7867195482f5f91d51aa5f2d93d323adeda) | 12,390 | Signal Messenger, LLC · [AGPL-3.0](https://github.com/signalapp/Signal-iOS/blob/8bbac7867195482f5f91d51aa5f2d93d323adeda/LICENSE) · [`AGPL-3.0-only`](https://github.com/signalapp/Signal-iOS/blob/8bbac7867195482f5f91d51aa5f2d93d323adeda/Signal/src/ViewControllers/AppSettings/Appearance/ThemeSettingsTableViewController.swift#L1-L4) | [`Signal.xcworkspace`](https://github.com/signalapp/Signal-iOS/blob/8bbac7867195482f5f91d51aa5f2d93d323adeda/BUILDING.md#L25-L43) · [`Signal`](https://github.com/signalapp/Signal-iOS/blob/8bbac7867195482f5f91d51aa5f2d93d323adeda/Signal.xcodeproj/xcshareddata/xcschemes/Signal.xcscheme) · `SIGNAL_BUNDLEID_PREFIX` · App Groups |
| `ID04` UIKit · [`mozilla-mobile/firefox-ios`](https://github.com/mozilla-mobile/firefox-ios/tree/430fe0db041264897e400e306b3a610509faf4fe) | 13,092 | Mozilla / Firefox for iOS · [MPL-2.0](https://github.com/mozilla-mobile/firefox-ios/blob/430fe0db041264897e400e306b3a610509faf4fe/LICENSE) | [`firefox-ios/Client.xcodeproj`](https://github.com/mozilla-mobile/firefox-ios/blob/430fe0db041264897e400e306b3a610509faf4fe/firefox-ios/README.md#L23-L36) · [`Fennec`](https://github.com/mozilla-mobile/firefox-ios/blob/430fe0db041264897e400e306b3a610509faf4fe/firefox-ios/Client.xcodeproj/xcshareddata/xcschemes/Fennec.xcscheme) · `sh ./bootstrap.sh` |

## 拟演示的可见变化

| 案例与路径 | 样本和操作 | 在两个查看器中检查并披露 |
| --- | --- | --- |
| `ID01` · [`DisplaySettingsView`](https://github.com/Dimillian/IceCubesApp/blob/98098b9c4b5928f89f338203193c2bf40ab7f38c/IceCubesApp/App/Tabs/Settings/DisplaySettingsView.swift#L103-L122) | 用本地示例内容打开显示设置。将 `followSystemColorScheme` 从关切到开，再关闭。 | 核对颜色选择器组的启用状态和不透明度 1 → 0.5 → 1。要求有无需实时动态的本地入口。 |
| `ID02` · [`OrdersView`](https://github.com/apple/sample-food-truck/blob/3954a769e99f3cc53297d94f2b960ceb2665b3d6/App/Orders/OrdersView.swift#L49-L105) · [`OrderDetailView`](https://github.com/apple/sample-food-truck/blob/3954a769e99f3cc53297d94f2b960ceb2665b3d6/App/Orders/OrderDetailView.swift#L55-L78) · [`Order`](https://github.com/apple/sample-food-truck/blob/3954a769e99f3cc53297d94f2b960ceb2665b3d6/FoodTruckKit/Sources/Order/Order.swift#L75-L87) | 使用简单目标的本地 `placed` 样本订单。打开后推进一步。 | 核对 `preparing` 标题、图标和下一操作。排除外部活动界面。需要其他权限或目标时重新评估。 |
| `ID03` · [`AppearanceSettingsTableViewController`](https://github.com/signalapp/Signal-iOS/blob/8bbac7867195482f5f91d51aa5f2d93d323adeda/Signal/src/ViewControllers/AppSettings/Appearance/AppearanceSettingsTableViewController.swift#L26-L42) · [`ThemeSettingsTableViewController`](https://github.com/signalapp/Signal-iOS/blob/8bbac7867195482f5f91d51aa5f2d93d323adeda/Signal/src/ViewControllers/AppSettings/Appearance/ThemeSettingsTableViewController.swift#L22-L54) | 使用获准的空会话离线样本。进入外观和主题，把 `light` 改为 `dark`。 | 分开观察勾选变化和 0.5 秒窗口转场。待具备免账户入口和已配置的测试目标后再进行。 |
| `ID04` · [`AutoplaySettingsViewController`](https://github.com/mozilla-mobile/firefox-ios/blob/430fe0db041264897e400e306b3a610509faf4fe/firefox-ios/Client/Frontend/Settings/AutoplaySettingsViewController.swift#L9-L85) | 在干净的本地配置中打开自动播放设置，选择不同的可用项，如 `blockAudioAndVideo`，再重新进入。 | 核对勾选移动、页脚和持久化值。关闭网络。本例排除播放、浏览和遥测上传。 |

入选后注明项目与贡献者、链接确切版本、保留适用声明，并记录对应分发方式的权利审查。禁止使用私密凭据、真实账户和生产数据。第三方软件不纳入产品。缺少安全样本、无服务入口或权限审查时，该名额保持空缺。发布须另行批准。
