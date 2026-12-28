[English](../en/flutter-package-scenarios.md) | 简体中文 | [한국어](../ko/flutter-package-scenarios.md)

# Flutter 包验证场景

[固定版本](flutter-package-deltas.md) · [传递规则](flutter-compatibility.md) · [变体](flutter-expressive.md) · [控件路径](flutter-package-effects.md) · [使用方](flutter-package-consumers.md)

固定 SDK 及依赖版本、逐节点库 URI、宿主、构建模式、约束、字体、区域、方向、文字缩放、主题、输入顺序和帧时间。仅对两边都有的 API 比较内置与包路径。新增参数在包中比较省略与显式值。混合导入记录包装层两侧。区分 API 缺失、构建拒绝、断言、分支未解析、跳帧与实测不符。

所链测试为相关路径的源码依据。建议的变体可能扩展其范围。解析 Material 220 个与 Cupertino 71 个测试文件，找到无接收者的 `testWidgets` 调用 6,695 和 1,537 处，`test` 调用 259 和 12 处。无解析错误。循环、条件、生成器与包装会影响注册数量。执行与通过数量未验证。

## 依赖与主题变化

| ID | 输入与变化 | 独立对照 | 源码 |
| --- | --- | --- | --- |
| PK01 | 切换工具包时保持区域不变，再改变地区与方向。 | 按键比较资源类型、选用委托、占位符和实际字符串。用空提示和变化的占位符重试。 | [Z](flutter-locale-scenarios.md) <a id="case-pk01"></a> |
| PK02 | 包装内置 Material 子项。切换明暗、固定色角色和文字大小。 | 观测内外的 `primary` 和 `primaryFixed`。区分角色回退、文字样式传递和控件覆盖。 | [M13](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/migration_utility_test.dart#L13) · [M116](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/migration_utility_test.dart#L116) · [M242](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/migration_utility_test.dart#L242) <a id="case-pk02"></a> |
| PK03 | 嵌入内置 Cupertino 子项。将委托从空值改为 `[]` 再改为自定义列表。 | 在两侧记录继承列表、各资源类型的首次加载、动态颜色和文字度量。 | [C14](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/migration_utility_test.dart#L14) · [C49](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/migration_utility_test.dart#L49) · [C135](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/migration_utility_test.dart#L135) <a id="case-pk03"></a> |
| PK04 | 用 `contrastLevel = 0.25` 检查有种子、无种子、仅显式配色。 | 有种子时该值通过调试检查。另查其余两种断言，再在两种亮度下比较 `0 0.5 1`。 | [M130](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/theme_data_test.dart#L130) · [M154](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/theme_data_test.dart#L154) · [M164](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/theme_data_test.dart#L164) <a id="case-pk04"></a> |
| PK05 | 改变局部和主题中的 `sizeVariant`、`iconButtonWidth` 及 `shapeVariant`。 | 检查样式合并与 `0.5` 时的切换，分测最小值、实际框与命中边界。 | [M23](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/icon_button_theme_test.dart#L23) <a id="case-pk05"></a> |
| PK06 | 切换 `material3` 和 `material3Expressive`，按下、选中、禁用、放大文字。 | 比较 4 种按钮、15 对尺寸宽度、解析出的圆角、颜色角色、浮层和约束。 | [M35](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/icon_button_theme_test.dart#L35) <a id="case-pk06"></a> |

## 输入和路由

| ID | 输入与变化 | 独立对照 | 源码 |
| --- | --- | --- | --- |
| PK07 | 给可排序和固定列不同的局部及主题构建器，反转顺序并翻页。 | 分开比较构建器调用、参数、返回的图标树、语义及实际顺序。 | [M435](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/data_table_test.dart#L435) <a id="case-pk07"></a> |
| PK08 | 固定今天。设不同年份前景色，依次使用不透明、透明、未指定边框。 | 比较当年与相邻年份的启用与禁用情况。记录绘制前的边框。 | [M2116](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/calendar_date_picker_test.dart#L2116) · [M2163](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/calendar_date_picker_test.dart#L2163) <a id="case-pk08"></a> |
| PK09 | 在单日期和范围两端键入并粘贴本地数字。 | 比较无过滤与有过滤的委托、编辑值、解析结果和反序端点。 | [M2799](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/date_picker_test.dart#L2799) · [M2818](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/date_picker_test.dart#L2818) <a id="case-pk09"></a> |
| PK10 | 在 Material 与两种 Cupertino 形式上应用 `newline` 及 `maxLines = 1, 2, null`。 | 对省略、文本、多行键盘类型记录调试检查和实际输入法请求。 | [M](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/text_field.dart#L368) · [C](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/lib/src/text_field.dart#L483) <a id="case-pk10"></a> |
| PK11 | 在从左至右的输入上方放从右至左的标签，再替换为自定义标签。 | 分开检查字形顺序、截断和光标方向。复制后及紧凑装饰下重试。 | [M](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/lib/src/input_decorator.dart#L2392) <a id="case-pk11"></a> |
| PK12 | 两库分别用路由和页面进入，切换 `includeRouteSemantics`。 | 比较局部作用域节点和显式子项。包装层缺失时也记录弹出顺序。 | [M1200](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/page_test.dart#L1200) · [M1218](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/page_test.dart#L1218) · [C2343](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/route_test.dart#L2343) · [C2361](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/route_test.dart#L2361) <a id="case-pk12"></a> |
| PK13 | 分别关闭和开启 `hasPlatformViews`，显示并覆盖面板。 | 比较过渡中、静止、返回时的独立图层记录。无宿主时原生内容保持未验证。 | [C2355](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/sheet_test.dart#L2355) · [C2375](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/sheet_test.dart#L2375) <a id="case-pk13"></a> |
| PK14 | 对 `0 1 2` 个标签试首项、末项和越界索引。 | 在点按和回调前记录调试通过情况。将单项与内置构造器比较。 | [C25](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/bottom_tab_bar_test.dart#L25) · [C38](https://github.com/flutter/packages/blob/9ff2eed0f24d17e4dbde27701ecc7d09a4b50e06/packages/cupertino_ui/test/bottom_tab_bar_test.dart#L38) <a id="case-pk14"></a> |

## 交互和浮层

| ID | 输入与变化 | 独立对照 | 源码 |
| --- | --- | --- | --- |
| PK15 | 用方向键移动建议，一次提交，一次取消。 | 分查高亮索引、选中语义、颜色、回调次数和提交值。 | [M878](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/autocomplete_test.dart#L878) <a id="case-pk15"></a> |
| PK16 | 依次启动 `A`、`B`，先完成 `B` 再完成 `A`。另一次在完成前关闭，全屏调整尺寸。 | 旧响应不应覆盖最新结果。逐次记录挂载状态和约束。 | [M2214](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/search_anchor_test.dart#L2214) · [M2264](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/search_anchor_test.dart#L2264) <a id="case-pk16"></a> |
| PK17 | 打开抽屉，快速关闭两次，关闭中拖动，再弹出。 | 比较标题语义、本地历史数量、关闭时刻和下一路由。检查反向过程中的销毁。 | [M1534](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/drawer_test.dart#L1534) · [M1599](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/drawer_test.dart#L1599) <a id="case-pk17"></a> |
| PK18 | 打开带标签子菜单，放大文字，焦点在其中时关闭。 | 定位语义容器、裁剪前后边界和允许指针与焦点的最后一帧。 | [M7051](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/menu_anchor_test.dart#L7051) <a id="case-pk18"></a> |
| PK19 | 将图标换为自定义子项，两种点击尺寸下分别启用、展开、禁用。 | 检查各按钮节点、操作、展开标记和实测命中矩形。 | [M1387](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/popup_menu_test.dart#L1387) <a id="case-pk19"></a> |
| PK20 | 切换普通和富文本提示。控件和主题取相反值，越过 `0.5`。 | 记录悬停、长按、退出的指针传递和时刻。复制主题并改退出延迟后重试。 | [M1649](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/tooltip_test.dart#L1649) · [M1733](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/tooltip_test.dart#L1733) <a id="case-pk20"></a> |

## 几何与渲染

| ID | 输入与变化 | 独立对照 | 源码 |
| --- | --- | --- | --- |
| PK21 | 分别聚焦两滑块，两种导航模式和方向中依次左键、Enter、左键、失焦。先用 `divisions = 3` 再置空。 | 记录编辑状态、焦点滑块、舍入候选、间隔检查、离散映射、回调和父级值。比较触摸与键盘高亮。 | [M2787](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/range_slider_test.dart#L2787) · [M2846](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/range_slider_test.dart#L2846) · [M2904](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/range_slider_test.dart#L2904) · [M2937](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/range_slider_test.dart#L2937) · [M4209](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/range_slider_test.dart#L4209) · [M4260](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/range_slider_test.dart#L4260) <a id="case-pk21"></a> |
| PK22 | 在指示器屏宽 `0 1 63 64 65` 及无界布局下使用长标签。 | 若上述宽度到达绘制器，输入上限依次为 `∞ 0 0 0 1` 和 `∞`。上游拒绝和实际截断另记。 | [M3688](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/slider_test.dart#L3688) <a id="case-pk22"></a> |
| PK23 | 加权轮播滚至末项，调整大小，再用无限源重试。 | 比较末项分支、末端偏移及两种估计，再读滚动范围。 | [M206](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/carousel_test.dart#L206) · [M300](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/carousel_test.dart#L300) <a id="case-pk23"></a> |
| PK24 | 传入局部装饰，再试继承装饰，无效选择后重置下拉表单。 | 先查构造绑定。比较选值、校验消息和下划线。局部改名无法单独得出视觉结论。 | [M4912](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/dropdown_test.dart#L4912) <a id="case-pk24"></a> |
| PK25 | 在包资源存在和缺失时触发 `InkSparkle`。 | 核对实际包中的各键、首次请求、程序完成或出错和首个绘制帧。保留证据缺失状态。 | [M15](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/ink_sparkle_test.dart#L15) · [M39](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/ink_sparkle_test.dart#L39) <a id="case-pk25"></a> |
| PK26 | 两种基础调色板下比较全部卡片变体、面板拖柄与表面色调。 | 核对源码移动后默认求值是否相同。覆盖主色并复查色调依赖。 | [M9](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/card_test.dart#L9) · [M37](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/card_test.dart#L37) · [M62](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/test/card_test.dart#L62) <a id="case-pk26"></a> |

## 逐项判定

记录配对位置和环境，追踪独立宿主响应。核对模型及未支持或缺失的概念，再分别判断几何、语义和像素。仅源码证据无法标为已验证。[宿主限制](flutter-host.md)始终适用。
