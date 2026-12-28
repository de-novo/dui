[English](../en/flutter-resource-scenarios.md) | 简体中文 | [한국어](../ko/flutter-resource-scenarios.md)

# Flutter 资源场景

为 [#2038](https://github.com/de-novo/dui/issues/2038) 和 [#2048](https://github.com/de-novo/dui/issues/2048) 提议的观测。遵守[宿主限制](flutter-host.md)和[帧记录](flutter-observations.md)。除指定变化外，固定构建、目标、样例、资源包标识、字节哈希、密度、区域设置、主题与时钟。对照声明、解析后的选择、模型、绘制及独立结果。新执行和像素比较均为 `unverified`。只使用获准的本地输入，无需实时网络。

## [包含和查找](flutter-assets.md)

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| R01 | `assets/` · `2.0x/` · `nested/` | 比较直属文件、密度变体和普通子目录文件。单独声明子目录后再去掉主文件，记录清单及实际键。 <a id="case-r01"></a> |
| R02 | `platforms: [ios]` · `flavors: [red]` | 在 Android、iOS 和 `tester` 上依次选择 `red`、`blue`。测试目标可能包含 Android 排除的文件，风味限制仍适用。 <a id="case-r02"></a> |
| R03 | `dependencies` ↔ `dev_dependencies` | 依次使用仅开发依赖和共享依赖。读取测试缓存和应用资源包前比较纳入条件。 <a id="case-r03"></a> |
| R04 | 相同键的风味冲突或与着色器重叠 | 核对筛选前的校验。区分失败与旧资源包，旧图不可计作本次成功。 <a id="case-r04"></a> |
| R05 | 转换器顺序 `A → B` ↔ `B → A` | 固定源名称，比较依赖、输出摘要、相等性及失效。加入第二次转换失败。 <a id="case-r05"></a> |
| R06 | `DefaultAssetBundle` ↔ `rootBundle` | 同键提供不同字节，仅替换继承的资源包。对照上下文读取和直接根包读取，单独清理缓存。 <a id="case-r06"></a> |
| R07 | 51,199 · 51,200 · 51,201 字节 | 先使用有效多字节文本再使用异常输入。比较 51,200 以下的同步解码与达到或超过该值的调度解码。绕过和清除缓存后重复。 <a id="case-r07"></a> |
| R08 | 缺键 · 延迟条目 · 空数据 | 分别检查二进制索引、已交付文件和加载异常。列出键不能单独证明可用。 <a id="case-r08"></a> |

## [图片](flutter-images.md)

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| R09 | `1x, 3x` · DPR `1.99 → 2 → 2.01` | 按低密度规则与平局取下限，预期 `3x → 1x → 3x`。分别记录逻辑及物理尺寸。 <a id="case-r09"></a> |
| R10 | `Image.asset` · `scale: 1.0` ↔ `null` | 当主键缺失而变体存在时，对照精确键失败与自动变体选择。 <a id="case-r10"></a> |
| R11 | 两个包中路径相同 | 依次只改包、资源包、比例。比较缓存键、文件摘要和模型引用。同路径可能隐藏不同图片。 <a id="case-r11"></a> |
| R12 | `400 × 200` → `600 × 100` | 禁用放大，对照 `exact` 的 `400 × 100` 与 `fit` 的 `200 × 100`。单独检查最终裁剪和盒子。 <a id="case-r12"></a> |
| R13 | `400 × 200` · 宽 41 · DPR 2.5 | 开启逻辑缓存尺寸，将推导的 `103 × 51` 与实际解码尺寸对照。缓存宽度为零另作断言案例。 <a id="case-r13"></a> |
| R14 | `pending` · `live` · `keepAlive` | 移除监听器、清除后重新添加。使用超出保留预算的条目重复，比较存活复用和键成员关系。 <a id="case-r14"></a> |
| R15 | `gaplessPlayback` · `errorBuilder` | 从已解码图片切至延迟失败，对照切换前后的旧像素、占位、首帧、错误子树与语义。 <a id="case-r15"></a> |
| R16 | `repetitionCount: -1` | 按帧上限与时钟限制观测。记录帧索引、时长、监听器移除与恢复。不要等待所有活动停止。 <a id="case-r16"></a> |

## [字体](flutter-fonts.md)及[图标](flutter-icons.md)

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| R17 | `weight: 450` · `FontWeight(450)` | 对照清单校验和运行时样式范围。保持字节不变只改字体声明。记录实际匹配样式或标未知。 <a id="case-r17"></a> |
| R18 | `fontWeight: 450` · `wght: 600 → 700` | 按序提供两个轴条目。在可变与静态字体上比较请求样式 450、最终坐标 700 及测得的前进宽度。 <a id="case-r18"></a> |
| R19 | `package: 'p'` · `fontFamily: null` | 检查 `packages/p/null` 与回退前缀。使用已限定族名、重复条目及韩文、拉丁文和表情混排重复。 <a id="case-r19"></a> |
| R20 | `FontLoader` · 部分失败 | 首个文件成功，下一个异步结果失败后尝试再次添加和加载。核对注册、`StateError`、通知、换行、基线、光标和选区。 <a id="case-r20"></a> |
| R21 | `FlutterTest` · `Ahem` · 未知字体族 | 禁用资源字体自动加载，对照显式和未知请求。归因前确认请求是否到达测试管理器。单独对照设备结果。 <a id="case-r21"></a> |
| R22 | `Icons.adaptive.share` · `Icons.adaptive.more_rounded` | 先改目标，再仅改主题平台。比较 `share` 与 `ios_share`、`more_vert_rounded` 与 `more_horiz_rounded`。未知目标保留未知。 <a id="case-r22"></a> |
| R23 | `share` · `share_up` · `square_arrow_up` | 在完整 Cupertino 字体中比较 3 个名称、2 个码位、1 个字形。用交付的子集重复。再查超过 `U+FFFF` 的 Material 标量。 <a id="case-r23"></a> |
| R24 | `Icon(null)` · `applyTextScaling` · RTL | 对照有标签的空框与实际字形。切换缩放、大字和深色主题。检查盒子、颜色、镜像标志及内部文字语义排除。 <a id="case-r24"></a> |
| R25 | `recorded_uses.json` · `IconData` | 比较记录缺失、非常量使用、无使用及已知使用码位。区分工具失败、字体族缺失日志、保留的占位点和实际覆盖。 <a id="case-r25"></a> |

## [动画图标](flutter-animated-icons.md)与[着色器](flutter-shaders.md)

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| R26 | `add_event` · `event_add` · `ellipsis_search` · `search_ellipsis` | 对照受影响端点与相反端点。要求与原始子路径数一致。独立于解析状态检查各 `Z` 后的操作与内部轮廓。 <a id="case-r26"></a> |
| R27 | `list_view` · `arrow_menu` · RTL | 使用进度 `0, 0.5, 1` 和未知输入。对照非对称部位的旋转与水平反射。缺失进度与零分开。 <a id="case-r27"></a> |
| R28 | `impellerc` · 重试 | 比较所有请求阶段与排除 SkSL 的重试。检查所选设备与宿主是否各有当前阶段。 <a id="case-r28"></a> |
| R29 | `FragmentProgram.fromAsset` | 完成前后再次请求含空格的键。保留不同实例，只修改一个实例的浮点值。比较两次绘制并释放该实例。 <a id="case-r29"></a> |
| R30 | `Paint.shader` ↔ `ImageFilter.shader` | 首个采样器仅由引擎提供。比较画笔断言、滤镜输入所有者、后端拒绝及附加采样器缺失。 <a id="case-r30"></a> |
| R31 | `getUniformVec2Array` · 重载 | 给元素 0 和 1 不同值。统一变量重排时保留两个句柄。对照旧、新句柄和全新启动的索引与输出。 <a id="case-r31"></a> |
| R32 | `InkSparkle` · 240 ms | 比较加载前后的首次使用。输出比例 1 和 2 使用种子 1337。跨后端保持按压、裁剪、时间和输入分辨率不变。 <a id="case-r32"></a> |
| R33 | `StretchEffect` · `-1, 0, 1e-10, 0.5, 1` | 改变轴及支持能力。比较阈值、程序就绪、恒等、方向符号、有效比例、裁剪和滤镜输入。 <a id="case-r33"></a> |

## [Compass 示例](flutter-compass-assets.md)

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| R34 | `botswana` · `320, 331` ↔ `okavango-delta` · `1762, 1767` | 选择一项重复记录并保存。对照 1 个选中引用和 2 条匹配输入。滚动查看两行，检查两个标签和预订列表后清除。 <a id="case-r34"></a> |
| R35 | `slovenia` · `duration: 1.5, 2.5` | 检查空的晚间分组，不能补行。另在输入实际出现处比较原始时长、类型转换值 1 和 2 及显示标签。 <a id="case-r35"></a> |
| R36 | `assets/logo.svg` · `assets/user.jpg` · `CachedNetworkImage` | 保持本地文件，将提供的外部响应从有变为无。核对 SVG 解码器、JPEG 裁剪、缓存、失败、主题和文字缩放。网址数量不能证明像素已解码。 <a id="case-r36"></a> |
