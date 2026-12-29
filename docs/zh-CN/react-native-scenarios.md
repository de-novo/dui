[English](../en/react-native-scenarios.md) | 简体中文 | [한국어](../ko/react-native-scenarios.md)

# React Native 画面场景

[UI 地图](react-native-ui.md) · [查找组件](react-native-views.md#cases) · [首个画面](react-native-screen.md) · [证据规则](react-native-ui.md#layers)

首次实际画面对照使用 [RNTester 开关](react-native-switch.md#ownership)。各系统保持同一画面和数据。每次只改变一项，随后回到起始状态。服务缺失、结果过期或超时则在最后确认的阶段停止判定。

1. [识别构建](react-native-builds.md#join)并[核对画面发现](react-native-screen.md#probe)。用 [RN104](react-native-screen-cases.md#series) 确定两个初始值。
2. [点按一个控件](react-native-screen-cases.md#rn105)，核对两个标签和值。单独检查[拒绝变更](react-native-screen-cases.md#rn106)。
3. 分别比较[主题](react-native-screen-cases.md#rn110)和[字号](react-native-screen-cases.md#rn111)。包含[失败](react-native-screen-cases.md#rn113)及[独立回归检查](react-native-screen-cases.md#rn114)。

<a id="topics"></a>

## 按主题查找案例

以下 170 个链接指向 [RN 0.89.1 基准](react-native-entry.md#inputs)下的原始案例。最后一列为先核对的事实。已有测量保留其各自范围。[#2241](https://github.com/de-novo/dui/issues/2241) 的应用端到端验证仍为 `unverified`。

| 范围 | 主题 |
| --- | --- |
| RN01–RN10 | [输入、覆盖与命中](#public) |
| RN11–RN22 | [操作、列表和事件数据](#events) |
| RN23–RN30 | [变换、绘制和尺寸](#paint) |
| RN31–RN48 | [视图结构、滚动与布局](#layout) |
| RN49–RN54 | [构建标识和宿主限制](#host) |
| RN55–RN67 | [外观、窗口、文字及无障碍](#environment) |
| RN68–RN85 | [手势、动画及系统界面](#gestures) |
| RN86–RN103 | [官方示例及基准图片](#references) |
| RN104–RN114 | [首个应用画面与回归检查](#first) |
| RN115–RN120 | [共用模型及信息丢失](#model) |
| RN121–RN139 | [起始画面、菜单、标签和嵌套根节点](#app) |
| RN140–RN146 | [宿主视图配置](#config) |
| RN147–RN153 | [Android 视图更新](#android) |
| RN154–RN162 | [iOS 视图更新及复用](#ios) |
| RN163–RN170 | [Fabric 默认值与重置](#fabric) |

<a id="public"></a>

## 输入、覆盖与命中

| 案例 | 待测变化 | 先核对 |
| --- | --- | --- |
| [RN01](react-native-entry.md#button) | 按钮标题、颜色及禁用状态 | 标签、着色图层和实际按压 |
| [RN02](react-native-prop-cases.md#press) | 一个操作和两处声明 | 处理函数收到的事件类型 |
| [RN03](react-native-prop-cases.md#progress) | 进度与可见性 | 进度模式与可见轨道 |
| [RN04](react-native-prop-cases.md#presence) | 省略、空值与显式值 | 数据省略、null 与空列表显示 |
| [RN05](react-native-prop-cases.md#image) | 子项和引用 | 允许的子节点及挂载目标 |
| [RN06](react-native-style-cases.md#order) | 添加、覆盖再移除一个值 | 移除后的最终不透明度 |
| [RN07](react-native-style-cases.md#touch) | 父子触摸目标 | 两点的触摸接收者 |
| [RN08](react-native-style-cases.md#selection) | 选择与悬停 | 选区及光标 |
| [RN09](react-native-style-cases.md#values) | 写法相近但结果不同的值 | 准入值、类型与单位 |
| [RN10](react-native-style-cases.md#rtl) | 逻辑边与物理边 | 解析后的左右内边距 |

[主题列表](#topics)

<a id="events"></a>

## 操作、列表和事件数据

| 案例 | 待测变化 | 先核对 |
| --- | --- | --- |
| [RN11](react-native-value-cases.md#modal) | 打开与关闭弹窗 | 窗口生命周期和关闭请求 |
| [RN12](react-native-value-cases.md#press) | 长按、移动与释放 | 移动前后的事件顺序 |
| [RN13](react-native-value-cases.md#list) | 插入一行并接近末尾 | 插入后的行标识 |
| [RN14](react-native-value-cases.md#sticky) | 吸顶与下拉刷新 | 首个裁剪行和刷新状态 |
| [RN15](react-native-value-cases.md#keyboard) | 编辑并提交 | 焦点和提交文字 |
| [RN16](react-native-value-cases.md#spin) | 停止与重启进度指示器 | 停止动画后保留的空间 |
| [RN17](react-native-event-cases.md#switch) | 切换、接受、拒绝与复原 | 回调顺序与提交值 |
| [RN18](react-native-event-cases.md#edit) | 编辑、选择与迟到的响应 | 选区两端及事件计数 |
| [RN19](react-native-event-cases.md#layout) | 改变标签宽度与字号 | 实测边界和各行末端 |
| [RN20](react-native-event-cases.md#range) | 读取范围并调用无障碍操作 | 朗读值与触发操作 |
| [RN21](react-native-event-cases.md#window) | 滚动显示一行 | 行与视口各自的可见比例 |
| [RN22](react-native-event-cases.md#pointer) | 在滚动后的子项上移动两个触点 | 触点标识及坐标系 |

[主题列表](#topics)

<a id="paint"></a>

## 变换、绘制和尺寸

| 案例 | 待测变化 | 先核对 |
| --- | --- | --- |
| [RN23](react-native-transform-cases.md#order) | 交换两项操作顺序 | 各顺序下的标记位置 |
| [RN24](react-native-transform-cases.md#matrix) | 改变矩阵形式 | 平移量与被拒的矩阵形状 |
| [RN25](react-native-transform-cases.md#axes) | 同时核对单位、原点与拒绝条件 | 旋转中心与长度基准 |
| [RN26](react-native-paint-cases.md#color) | 比较像素前解析颜色 | 两种背景上的合成像素 |
| [RN27](react-native-paint-cases.md#shadow) | 对照四种阴影路径 | 轮廓、模糊及裁剪范围 |
| [RN28](react-native-paint-cases.md#filters) | 应用与移除滤镜链 | 滤镜次序和子节点溢出 |
| [RN29](react-native-paint-cases.md#layers) | 组合渐变图层 | 可见色标及图层顺序 |
| [RN30](react-native-paint-cases.md#type) | 解析宽高比并更换字体 | 计算高度及字形度量 |

[主题列表](#topics)

<a id="layout"></a>

## 视图结构、滚动与布局

| 案例 | 待测变化 | 先核对 |
| --- | --- | --- |
| [RN31](react-native-view-cases.md#view) | 标签外围有几个框 | 源码节点、挂载视图和布局框 |
| [RN32](react-native-view-cases.md#text) | 句中的链接词 | 行内范围及点按目标 |
| [RN33](react-native-view-cases.md#touch) | 用四种方式按压同一子节点 | 按压反馈层及子节点归属 |
| [RN34](react-native-view-cases.md#drawer) | 打开导航抽屉 | 抽屉位置及可用导航区域 |
| [RN35](react-native-window-cases.md#keyboard) | 保持末尾输入框可见 | 输入框底部相对键盘顶部的位置 |
| [RN36](react-native-window-cases.md#inset) | 连接输入辅助视图并旋转 | 附加视图标识及安全内边距 |
| [RN37](react-native-window-cases.md#bar) | 两个画面共享状态栏 | 生效的窗口效果及恢复情况 |
| [RN38](react-native-window-cases.md#scroll) | 刷新、移动与缩放 | 偏移、缩放及刷新状态 |
| [RN39](react-native-collection-cases.md#section) | 空分组仍占用序列位置 | 页眉、行和页脚索引 |
| [RN40](react-native-collection-cases.md#rules) | 百分比采用哪一个宽度 | 包含块与计算宽度 |
| [RN41](react-native-collection-cases.md#virtual) | 隐藏项目保留的空间 | 保留的边界及子节点可见性 |
| [RN42](react-native-collection-cases.md#collection) | 估计余下的行或列 | 预估尺寸与实测单元格的差异 |
| [RN43](react-native-collection-cases.md#image) | 选择资源并保留说明文字 | 资源摘要、裁剪及叠加标签 |
| [RN44](react-native-layout-evidence.md#pixels) | 一个外边距与两项独立检查 | 布局坐标与独立基准像素 |
| [RN45](react-native-layout-cases.md#ratio) | 拉伸有宽高比的项目 | 移除比例后的尺寸变化 |
| [RN46](react-native-layout-cases.md#absolute) | 带内边距的块内百分比 | 绝对位置与内边距基准 |
| [RN47](react-native-layout-cases.md#reverse) | 反向轴上移动一个子节点 | 位移子项与未动的同级项 |
| [RN48](react-native-layout-cases.md#minimum) | 哪一项先停止收缩 | 最小宽度与重新分配的空间 |

[主题列表](#topics)

<a id="host"></a>

## 构建标识和宿主限制

| 案例 | 待测变化 | 先核对 |
| --- | --- | --- |
| [RN49](react-native-builds.md#join) | 替换构建的源码映射 | 构建与源码映射是否配套 |
| [RN50](react-native-host-cases.md#rn50) | 发现、记录和状态标识 | 路由、实例与已记录状态的标识 |
| [RN51](react-native-host-cases.md#rn51) | 几何与字体倍率 | 实测边界与字体环境 |
| [RN52](react-native-host-cases.md#rn52) | 受控变化与回退 | 发出的变更及恢复的控件 |
| [RN53](react-native-host-cases.md#rn53) | 平台与资源对照 | 缺失资源及平台默认尺寸 |
| [RN54](react-native-host-cases.md#rn54) | 滚动、时间和过期结果 | 条目键与结果版本 |

[主题列表](#topics)

<a id="environment"></a>

## 外观、窗口、文字及无障碍

| 案例 | 待测变化 | 先核对 |
| --- | --- | --- |
| [RN55](react-native-appearance.md#scheme) | 覆盖与重置 | 清除覆盖后的系统外观 |
| [RN56](react-native-appearance.md#color) | 命名颜色、未命中与透明 | 颜色名称解析及最终透明度 |
| [RN57](react-native-appearance.md#rn57) | 同一主题切换高对比度 | 固定明暗模式时的对比度变体 |
| [RN58](react-native-appearance.md#resume) | 前台、焦点与过期状态 | 前台及焦点事件顺序 |
| [RN59](react-native-metrics.md#window) | 哪个窗口发生变化 | 窗口、屏幕及根节点尺寸 |
| [RN60](react-native-metrics.md#rn60) | 实际画面的高度阈值 | 阈值两侧的布局 |
| [RN61](react-native-metrics.md#scale) | 小数尺寸与密度 | 取整后的物理边界及密度 |
| [RN62](react-native-metrics.md#rn62) | 字体缩放、继承与上限 | 实际生效的上限与继承倍率 |
| [RN63](react-native-metrics.md#direction) | 书写方向与系统边缘 | 逻辑边和系统内边距 |
| [RN64](react-native-accessibility.md#rn64) | 查询、订阅与变更 | 首次查询及后续事件 |
| [RN65](react-native-accessibility.md#rn65) | 两个标签可能不一致 | 订阅前后的标签 |
| [RN66](react-native-accessibility.md#rn66) | 焦点与播报 | 挂载的焦点目标及朗读结果 |
| [RN67](react-native-accessibility.md#rn67) | 即将消失的操作 | 请求时长与实际可操作时段 |

[主题列表](#topics)

<a id="gestures"></a>

## 手势、动画及系统界面

| 案例 | 待测变化 | 先核对 |
| --- | --- | --- |
| [RN68](react-native-gesture.md#rn68) | 按下、保持和释放 | 按压回调顺序与时刻 |
| [RN69](react-native-gesture.md#rn69) | 首次命中与保留区域边界 | 初始命中、取消及重新进入 |
| [RN70](react-native-gesture.md#rn70) | 拖动失去响应权 | 最后接收者及最终位移 |
| [RN71](react-native-gesture.md#rn71) | 键盘显示时调整尺寸 | 键盘边界与末尾输入框可见性 |
| [RN72](react-native-gesture.md#rn72) | 返回、模态与所有者拒绝 | 返回处理函数及保留界面 |
| [RN73](react-native-motion.md#rn73) | 确定实际驱动 | 实际驱动与首个变化帧 |
| [RN74](react-native-motion.md#rn74) | 有直接示例的属性 | 获准的样式键及可用示例 |
| [RN75](react-native-motion.md#rn75) | 改变或替换值 | 值的标识及替换后状态 |
| [RN76](react-native-motion.md#rn76) | 时间、速度与稳定 | 采样位置和最终回调 |
| [RN77](react-native-motion.md#rn77) | 范围和缓动边界 | 边界值及外推结果 |
| [RN78](react-native-motion.md#rn78) | 事件与组合 | 事件目标与组合运动 |
| [RN79](react-native-motion.md#rn79) | 布局完成通知可能早于末帧 | 完成信号与最终可见帧 |
| [RN80](react-native-system.md#rn80) | 警告框按钮次序与关闭 | 可见按钮顺序与取消路径 |
| [RN81](react-native-system.md#rn81) | 提示框内输入 | 输入模式及传递值 |
| [RN82](react-native-system.md#rn82) | 锚定操作表与禁用选项 | 锚点、禁用索引及所选项 |
| [RN83](react-native-system.md#rn83) | 分享表与完成 | 显示的分享面板及完成结果 |
| [RN84](react-native-system.md#rn84) | 说明、授权请求及所属 UI | 应用说明与系统决定 |
| [RN85](react-native-system.md#rn85) | 临时文本 | 消息位置及消失时刻 |

[主题列表](#topics)

<a id="references"></a>

## 官方示例及基准图片

| 案例 | 待测变化 | 先核对 |
| --- | --- | --- |
| [RN86](react-native-catalog-cases.md#rn86) | 正确配对模块 | 标签页、模块键及所选示例 |
| [RN87](react-native-catalog-cases.md#rn87) | 无直接 URL 的项目 | 经应用菜单可到达的路径 |
| [RN88](react-native-catalog-cases.md#rn88) | 隐藏行与平台限制 | 隐藏项和平台专属项 |
| [RN89](react-native-catalog-cases.md#rn89) | 模块存在但示例有条件 | 当前功能开关下的可用性 |
| [RN90](react-native-catalog-cases.md#rn90) | 返回上一界面 | 保留的模块及所选路由 |
| [RN91](react-native-visual-tests.md#rn91) | 找出套件目录漏项 | 套件清单与单个流程文件 |
| [RN92](react-native-visual-tests.md#rn92) | 穿过包装组件追踪目标 | 选择器及解析到的原生目标 |
| [RN93](react-native-visual-tests.md#rn93) | 滚动及反转吸附标题 | 固定边及当前滚动偏移 |
| [RN94](react-native-visual-tests.md#rn94) | 按住与释放后结果 | 截图与松手时刻的差值 |
| [RN95](react-native-visual-tests.md#rn95) | 检查裁剪边界和容差 | 原始帧、裁剪区及容差 |
| [RN96](react-native-visual-tests.md#rn96) | 单独保留功能检查基准 | 各份基准的用途及来源 |
| [RN97](react-native-reference-text.md#rn97) | 测量可见变化 | 行宽与周边留白 |
| [RN98](react-native-reference-text.md#rn98) | 核对原生判定 | 原生路径选择的宽度模式 |
| [RN99](react-native-reference-text.md#rn99) | 跟踪共享模型 | 转换宽度与实测布局 |
| [RN100](react-native-reference-images.md#rn100) | 分离预取与模糊结果 | 预取、加载与模糊完成次序 |
| [RN101](react-native-reference-images.md#rn101) | 透明源与不透明合成 | 资源透明度及最终背景 |
| [RN102](react-native-reference-images.md#rn102) | 加载后颜色区别仍可能消失 | 原始颜色及合成像素 |
| [RN103](react-native-reference-images.md#rn103) | 数据缺失与迟到的完成 | 当前请求与迟到帧的归属 |

[主题列表](#topics)

<a id="first"></a>

## 首个应用画面与回归检查

| 案例 | 待测变化 | 先核对 |
| --- | --- | --- |
| [RN104](react-native-screen-cases.md#series) | 确认实例 | 准确路由及两个开关标识 |
| [RN105](react-native-screen-cases.md#rn105) | 跟踪全部四种组合 | 两个值及各自相邻标签 |
| [RN106](react-native-screen-cases.md#rn106) | 拒绝变化 | 短暂移动及受控值回退 |
| [RN107](react-native-screen-cases.md#rn107) | 禁用控件 | 触摸及无障碍操作尝试 |
| [RN108](react-native-screen-cases.md#rn108) | 同级节点共享状态 | 实际联动的同级项 |
| [RN109](react-native-screen-cases.md#rn109) | 轨道、滑块及外围像素 | 分别观察滑块、轨道和背景 |
| [RN110](react-native-screen-cases.md#rn110) | 挂载中切换外观 | 切换并恢复主题后的状态保留 |
| [RN111](react-native-screen-cases.md#rn111) | 放大文字 | 文字放大、裁剪及命中范围 |
| [RN112](react-native-screen-cases.md#rn112) | 窗口阈值和外围控件 | 窗口高度与周边控件 |
| [RN113](react-native-screen-cases.md#rn113) | 服务缺失与过期结果 | 最后有效结果与缺失的宿主服务 |
| [RN114](react-native-screen-cases.md#rn114) | 验收与回归 | 各平台观测与查看器差异 |

[主题列表](#topics)

<a id="model"></a>

## 共用模型及信息丢失

| 案例 | 待测变化 | 先核对 |
| --- | --- | --- |
| [RN115](react-native-model-cases.md#rn115) | 圆角图像外围填充 | 图片圆角外的颜色 |
| [RN116](react-native-model-cases.md#rn116) | 着色、适配与重复 | 着色、透明孔及重复边缘 |
| [RN117](react-native-model-cases.md#rn117) | 段落留白和基线 | 字体内边距及基线移动 |
| [RN118](react-native-model-cases.md#rn118) | 高度和光源耦合 | 阴影范围及同级堆叠次序 |
| [RN119](react-native-model-cases.md#rn119) | 组合文字修饰与字重 | 两种装饰及实际选用的字重 |
| [RN120](react-native-model-cases.md#rn120) | 逐阶段保留损失 | 开关路径最早缺失的事实 |

[主题列表](#topics)

<a id="app"></a>

## 起始画面、菜单、标签和嵌套根节点

| 案例 | 待测变化 | 先核对 |
| --- | --- | --- |
| [RN121](react-native-starter.md#rn121) | 核对宽度边界 | 窗口宽度及卡片宽度上限 |
| [RN122](react-native-starter.md#rn122) | 随主题切换图像 | 所选图片及资源标识 |
| [RN123](react-native-starter.md#rn123) | 嵌套滚动与大字 | 滚动接收者及末项可达性 |
| [RN124](react-native-starter.md#rn124) | 按下、取消与操作隔离 | 按压反馈及选中的目的地 |
| [RN125](react-native-popup.md#rn125) | 首尾项目 | 菜单索引、高亮及回调 |
| [RN126](react-native-popup.md#rn126) | 取消与重新定位 | 保留的选择及新锚点位置 |
| [RN127](react-native-popup.md#rn127) | 锚点脱离或列表变化 | 锚点生命周期与当前条目标识 |
| [RN128](react-native-popup.md#rn128) | 非 Android 导入与宿主缺失 | 后备界面或缺失的原生提供方 |
| [RN129](react-native-app-views.md#rn129) | 选择与重复选择标签 | 选中标签与保留的画面状态 |
| [RN130](react-native-app-views.md#rn130) | iOS 窗口与标签栏的边界 | 标签栏、安全区与深层链接状态 |
| [RN131](react-native-app-views.md#rn131) | Android 选中状态与首次布局 | 首次布局及 Android 选中标签 |
| [RN132](react-native-app-controls.md#rn132) | 首次颜色与事件反馈 | 初始颜色及事件触发的更新 |
| [RN133](react-native-app-controls.md#rn133) | 显示的不透明度与原生透明通道 | 显示数值及生效的透明度 |
| [RN134](react-native-app-controls.md#rn134) | 叠层边缘、裁剪与移除 | 移除前后的浮层数量 |
| [RN135](react-native-app-controls.md#rn135) | 坐标与延迟回调 | 坐标原点及回调对应的时刻 |
| [RN136](react-native-app-controls.md#rn136) | 事件计数与大字标签 | 送达事件及放大后的标签边界 |
| [RN137](react-native-app-roots.md#rn137) | 将插入结果与普通视图比较 | 子节点顺序与父级边界 |
| [RN138](react-native-app-roots.md#rn138) | 原生按钮改变内部背景 | 嵌套根节点及变化的背景 |
| [RN139](react-native-app-roots.md#rn139) | 固有尺寸回传 | 上报高度及外部布局响应 |

[主题列表](#topics)

<a id="config"></a>

## 宿主视图配置

| 案例 | 待测变化 | 先核对 |
| --- | --- | --- |
| [RN140](react-native-input-cases.md#rn140) | 一次编辑与两个公开回调 | 每次编辑的事件数及回调次序 |
| [RN141](react-native-input-cases.md#rn141) | iOS 输入框中的链接 | 检测到的链接及可用操作 |
| [RN142](react-native-input-cases.md#rn142) | 图片子项与加载提示 | 接受的子节点与加载状态 |
| [RN143](react-native-input-cases.md#rn143) | 局部事件列表为空的水平滚动 | 所选宿主及继承事件 |
| [RN144](react-native-input-cases.md#rn144) | 段落与嵌套文本 | 段落归属、行内区间和选区 |
| [RN145](react-native-input-cases.md#rn145) | 名为 `on` 的状态 | 状态值及事件注册 |
| [RN146](react-native-input-cases.md#rn146) | 进度与被忽略的输入 | 显示进度与被忽略的输入 |

[主题列表](#topics)

<a id="android"></a>

## Android 视图更新

| 案例 | 待测变化 | 先核对 |
| --- | --- | --- |
| [RN147](react-native-android-cases.md#rn147) | 背面、阴影与层叠顺序 | 最前触摸目标与实际阴影 |
| [RN148](react-native-android-cases.md#rn148) | 边框换边 | 各物理角的颜色与半径 |
| [RN149](react-native-android-cases.md#rn149) | 移除状态和键盘焦点 | 移除的语义状态及键盘焦点 |
| [RN150](react-native-android-cases.md#rn150) | 延迟编辑和字体变化 | 输入组合区间及保留字形 |
| [RN151](react-native-android-cases.md#rn151) | 可选择段落和预排段落 | 所选宿主、行内图片与链接 |
| [RN152](react-native-android-cases.md#rn152) | 保持同一行可见 | 焦点行键与可见偏移 |
| [RN153](react-native-android-cases.md#rn153) | 请求关闭后仍在显示 | 关闭请求及实际窗口移除 |

[主题列表](#topics)

<a id="ios"></a>

## iOS 视图更新及复用

| 案例 | 待测变化 | 先核对 |
| --- | --- | --- |
| [RN154](react-native-ios-cases.md#rn154) | 移动、缩放再改变外观 | 边界、圆角路径及解析颜色 |
| [RN155](react-native-ios-cases.md#rn155) | 朗读范围和焦点顺序 | 朗读替代值及焦点次序 |
| [RN156](react-native-ios-cases.md#rn156) | 乱序到达的文本 | 最后接受的编辑和选区 |
| [RN157](react-native-ios-cases.md#rn157) | 字符相同但段落变化 | 行尾、附件及命中范围 |
| [RN158](react-native-ios-cases.md#rn158) | 键盘显示时旋转 | 调整后的内边距及可见插入点 |
| [RN159](react-native-ios-cases.md#rn159) | 首次刷新和开关初值 | 原生初始值及首次动画 |
| [RN160](react-native-ios-cases.md#rn160) | 模糊处理时更换图片 | 延迟模糊完成后的当前图片 |
| [RN161](react-native-ios-cases.md#rn161) | 关闭已挂接的面板 | 窗口附着、关闭及焦点恢复 |
| [RN162](react-native-ios-cases.md#rn162) | 查询隐藏行也会改变状态 | 检查行前后的状态 |

[主题列表](#topics)

<a id="fabric"></a>

## Fabric 默认值与重置

| 案例 | 待测变化 | 先核对 |
| --- | --- | --- |
| [RN163](react-native-fabric-cases.md#rn163) | 开关值和颜色 | 平台键、标签及滑块最终位置 |
| [RN164](react-native-fabric-cases.md#rn164) | 开关上方的模态框 | 被遮挡控件及下一次生效点按 |
| [RN165](react-native-fabric-cases.md#rn165) | Android 内边距与文字历史 | 先前值、重置字段及基线 |
| [RN166](react-native-fabric-cases.md#rn166) | 换行、编辑与放大 | 缩放后的行数与选区 |
| [RN167](react-native-fabric-cases.md#rn167) | 滚动行中的边优先级 | 生效边与下一个可达行 |
| [RN168](react-native-fabric-cases.md#rn168) | 主题切换中的背景别名 | 通过过滤的背景输入 |
| [RN169](react-native-fabric-cases.md#rn169) | iOS 倍率与复用 | 复用后的图层倍率及像素 |
| [RN170](react-native-fabric-cases.md#rn170) | 角色、焦点与动作 | 推导的无障碍特征及实际操作分发 |

[主题列表](#topics)
