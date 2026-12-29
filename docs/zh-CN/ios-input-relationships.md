[English](../en/ios-input-relationships.md) | 简体中文 | [한국어](../ko/ios-input-relationships.md)

# iOS · 查找未直接出现的成员名

[Apple 清单](ios-apple.md) · [52 个输入](../evidence/ios/relationships/inputs.tsv) · [82 份 Apple 响应](../evidence/ios/relationships/topics.tsv) · [SwiftUI](ios-swiftui.md#is22) · [UIKit](ios-uikit.md#iu21)

**核对准确的参数标签。** [UIKit 索引](https://developer.apple.com/tutorials/data/index/uikit)还收录了第三个颜色初始化页面。[`init(ciColor:)`](https://developer.apple.com/documentation/uikit/uicolor/init%28cicolor:%29-2z057)与注册拼写一致，标明 iOS 5.0。[两种](https://developer.apple.com/documentation/uikit/uicolor/init%28cicolor:%29-2b5ik)[合成形式](https://developer.apple.com/documentation/uikit/uicolor/init%28cicolor:%29-5fqhu)的参数大小写不同，外部标识也不同。编译器提供选定声明前保留三项。

[dui `8a3bdee22`](https://github.com/de-novo/dui/tree/8a3bdee22ba95582162ea2996ecea05131c6ad55) · [Apple inputs](https://github.com/de-novo/dui/blob/8a3bdee22ba95582162ea2996ecea05131c6ad55/rules/input/native-inputs/apple.v1.json) · [#2033](https://github.com/de-novo/dui/issues/2033) · [#2242](https://github.com/de-novo/dui/issues/2242)

## 复核查询

在 [2,530 个位置](../evidence/ios/apple/availability.tsv)中选择 `iOSTopics=0`。保留[原结果](../evidence/ios/apple/review.tsv)，以完整输入键关联新证据。`rulePointer` 相对于已记录的 Apple 输入文件。52 个键在[模型清单](../evidence/ios/catalog/paths.tsv)中包含 17 个别名、2 个组合和 33 个原因记录。别名涉及 16 个形状路径和状态栏。这些标记描述注册状态。默认值、有效值和绘制结果分别需要证据。

| `proof` | 键 | 关系与限制 |
| --- | --- | --- |
| `conforms` | 44 | 所属类型列出协议，协议列出要求。38 个键的反向列表也包含所属类型。只查反向列表会漏掉 `CGFloat`、`Double`、`Float` 和 3 个表格运算。 |
| `associated` | 3 | [`AnimatableData`](https://developer.apple.com/documentation/swiftui/animatable/animatabledata-swift.associatedtype) 须符合 `VectorArithmetic`。从 `ConcentricRectangle`、[`Edge.Corner.Style`](https://developer.apple.com/documentation/swiftui/edge/corner/style) 或 `RoundedRectangularShapeCorners` 追踪[值属性](https://developer.apple.com/documentation/swiftui/animatable/animatabledata-6nydg)。外部类型和值的标识分开。 |
| `exact` · `alternate` | 1 + 1 | 颜色有准确标题。[应用属性](https://developer.apple.com/documentation/uikit/uiapplication/isstatusbarhidden)包含 `isStatusBarHidden` 和 `statusBarHidden` 两个 Swift 声明。记录 13.0 弃用，并检查目标语言模式和部署目标。 |
| `sample` · `unlocated` | 1 + 2 | [放大示例](https://developer.apple.com/documentation/swiftui/magnifygesture)读取 `value.magnification`，[旋转示例](https://developer.apple.com/documentation/swiftui/rotategesture)读取 `value.rotation`。两者均无法证明 `velocity` 的声明。[手势值](https://developer.apple.com/documentation/swiftui/gesture/value)页面只说明关联类型。两个速度字段保持未解析。 [Apple 手势记录](ios-owner-evidence.md)已确认存在速度信息。类型、单位与采样时刻未验证。 |

对照 `ownerIntro` 与 `memberIntro`。后者针对 `topic`，所以手势值的 13.0 属于协议，不能作为内部速度字段的引入日期。链接页没有 iOS 记录时，`defaultIntro` 留空。所属类型和要求可能早于具体的符合关系。不得仅由这两列推导最低部署版本。

## 逐个状态对照

| 案例 | 初始状态、改动与观测 |
| --- | --- |
| [`IS22`](ios-swiftui.md#is22) | iOS 17.0 的[缩放阈值](https://developer.apple.com/documentation/swiftui/magnifygesture/init%28minimumscaledelta:%29)默认为 0.01，[角度阈值](https://developer.apple.com/documentation/swiftui/rotategesture/init%28minimumangledelta:%29)默认为 1 度。测试略低、相等和略高的变化量。27.0 的[缩放](https://developer.apple.com/documentation/swiftui/magnifygesture/init%28minimumscaledelta:inputkinds:%29)和[旋转](https://developer.apple.com/documentation/swiftui/rotategesture/init%28minimumangledelta:inputkinds:%29)变体增加默认 `.all` 的 `inputKinds`。比较排除输入、取消和[正常结束](https://developer.apple.com/documentation/swiftui/gesture/onended%28_:%29)。记录实际识别器与变换结果。不得从越过阈值推断速度。 |
| [`IS23`](ios-swiftui.md#is23) | 在 80 × 40 和 40 × 80 矩形内比较[路径](https://developer.apple.com/documentation/swiftui/shape/path%28in:%29)。使用非对称形状和圆形对照。[方向默认值](https://developer.apple.com/documentation/swiftui/shape/layoutdirectionbehavior-5wfat)取决于部署目标，iOS 17.0 起镜像，较早目标固定。在相同运行环境中对照两个方向。对 26.0 起的[角](https://developer.apple.com/documentation/swiftui/roundedrectangularshape/corners%28in:%29)比较未知尺寸和最终尺寸，单独保留 nil 结果。 |
| [`IS24`](ios-swiftui.md#is24) | 对同一输入数据按 0、0.5、1 [缩放](https://developer.apple.com/documentation/swiftui/vectorarithmetic/scale%28by:%29)。比较固定时间和中断时的投影路径。链接的[默认实现](https://developer.apple.com/documentation/swiftui/vectorarithmetic/scale%28by:%29-1ojq4)仅列 visionOS，且要求 `Scalable3D`，无法证明这 9 项的 iOS 实现。 |
| [`IS25`](ios-swiftui.md#is25) | 替换一个子项，再仅修改文字缩放。[布局默认值](https://developer.apple.com/documentation/swiftui/layout/spacing%28subviews:cache:%29-1z0gt)合并各子项的间距偏好。区分合并偏好与实际项目间距。对照同一布局在类型擦除和缓存替换前后。 |
| [`IS26`](ios-swiftui.md#is26) | 将[重排](https://developer.apple.com/documentation/swiftui/tablecolumncustomizationbehavior/reorder)与[调整大小](https://developer.apple.com/documentation/swiftui/tablecolumncustomizationbehavior/resize)组成的集合和调整大小与[可见性](https://developer.apple.com/documentation/swiftui/tablecolumncustomizationbehavior/visibility)组成的集合对照。交集保留调整大小，对称差保留重排和可见性，并集保留三项。检查表格应用策略后的可用操作。仅凭[集合符合关系](https://developer.apple.com/documentation/swiftui/tablecolumncustomizationbehavior)不能选定[选项集实现](https://developer.apple.com/documentation/swift/setalgebra/union%28_:%29-7mfo6)。 |
| [`IU21`](ios-uikit.md#iu21) | 从一个可见场景开始。修改[控制器偏好](https://developer.apple.com/documentation/uikit/uiviewcontroller/prefersstatusbarhidden)，[请求更新](https://developer.apple.com/documentation/uikit/uiviewcontroller/setneedsstatusbarappearanceupdate%28%29)后观测[该场景管理器](https://developer.apple.com/documentation/uikit/uiwindowscene/statusbarmanager)、[可见性](https://developer.apple.com/documentation/uikit/uistatusbarmanager/isstatusbarhidden)、安全区和首行。缺少管理器时保持未解析。图层可见性别名无法表达场景或安全区。 |
| [`IU22`](ios-uikit.md#iu22) | 固定色彩空间，切换 0 和 1 的透明度，再仅改变源色彩空间。在两种背景下比较创建、实际通道及合成像素。缺少转换时记录资源缺口。 |
| [`IU23`](ios-uikit.md#iu23) | [配置要求](https://developer.apple.com/documentation/uikit/uicontentview-5fh3z/configuration)标明 14.0，内容不可用视图标明 17.0。16.0 起在所属类型可用时检查[兼容性](https://developer.apple.com/documentation/uikit/uicontentview-5fh3z/supports%28_:%29)。默认兼容性比较配置类型。修改内容、复用行，再提供不兼容类型。追踪替换、文本、图标、焦点和残留内容。 |

此环境没有原始 26.5 符号图。执行场景前使用项目工具链核实所属类型、类型约束、部署目标与选定实现。独立原应用、模型转换和各渲染器分别记录。本次未构建或进行设备观测。
