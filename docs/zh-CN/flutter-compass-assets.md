[English](../en/flutter-compass-assets.md) | 简体中文 | [한국어](../ko/flutter-compass-assets.md)

# Flutter Compass 资源与重复项身份

[Compass 导航](flutter-compass.md) · [构建输入](flutter-assets.md) · [选择](flutter-images.md) · [场景](flutter-resource-scenarios.md)

[官方案例](https://docs.flutter.dev/app-architecture/case-study) 提供了一个反例。在[本地配置](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/config/dependencies.dart#L99) 中，一个已选活动引用可能对应两个不同数据行。区分数据出现、元素键与选中引用。这是源码与数据核查结果，尚未观测可见行、回调及最终预订画面。

## 源码资源


版本 `a5bccd247163b1017d2eb9320cf3b94a95ccfb5e`。将[清单](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml#L43) 全部 4 条路径与 Git 树的路径、大小及对象标识核对。下方 SHA-256 标识构建前的原始字节，文件共 2,128,794 字节。[本地服务](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/local/local_data_service.dart#L49) 使用 `rootBundle` 读取 JSON 文本并提供头像路径。生产服务可能返回其他数据。

| 输入 | 字节 | 行 × 键或尺寸 | SHA-256 |
| --- | --- | --- | --- |
| [`assets/activities.json`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/activities.json) | 1,995,467 | 2,723 × 10 | `b602f109709f6e88ab5f99bc9dbd345694faa16a68df694b996330a23677f2bb` |
| [`assets/destinations.json`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/destinations.json) | 81,231 | 137 × 7 | `f09ffb50df91bd0ba3fcb04b536a4e89739ee6794b1e700ffa926f3720b77fbe` |
| [`assets/logo.svg`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/logo.svg) | 10,174 | 179 × 41 · `viewBox` | `b295a2b0ffe5c84915b7fdd91314f65f30a0b172884020eeb94a5f508b3364cf` |
| [`assets/user.jpg`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/user.jpg) | 41,922 | 400 × 400 · JPEG | `580f72e5217cfdde749b197a84004a32779a8c447f081dee8e6f71a2d41a2f65` |

| 集合 | 行 | 键 | 不同 `ref` | 不同 `name` | 不同 `imageUrl` | 缺少 URL |
| --- | --- | --- | --- | --- | --- | --- |
| `activities` | 2723 | 10 | 2578 | 2584 | 2721 | 0 |
| `destinations` | 137 | 7 | 137 | 136 | 137 | 0 |

每个集合各观测到一种键集合。全部 137 个目的地引用均出现在活动数据中，没有范围外引用。每个目的地有 18–20 条活动，每个目的地有 3 个标签。411 是出现次数。按原始字符串及从 0 开始的输入位置统计，保留大小写，避免从已观测极值推断模式规则。

| 字段 | 观测输入及解释 |
| --- | --- |
| `ref` · `name` · `imageUrl` | 两个文件中均为字符串。两个目的地共用显示名称。94 个活动引用重复，每个最多出现 8 次。 |
| `country` · `continent` · `knownFor` · `tags` | 目的地字符串及列表。源数据中有 7 个洲标签。本地化标签单独核对。 |
| `description` · `locationName` · `destinationRef` · `familyFriendly` | 活动字符串及布尔值。真 2,190 条，假 533 条。 |
| `price` · `duration` | 价格观测为整数 1–5。时长范围 1–152，1.5 有 54 条，2.5 有 6 条。[解码器](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/models/activity/activity.g.dart#L13) 使用 [`toInt`](https://api.dart.dev/dart-core/num/toInt.html)，结果分别为 1 和 2。保留原数字及类型转换值。时长直接显示仍未确认。 |
| `timeOfDay` | `any` 1,424 · `morning` 569 · `afternoon` 307 · `evening` 242 · `night` 181 |

## 单次选择可能对应两行


先[按目的地过滤](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/activity/activity_repository_local.dart#L19)，再做[白天与晚间分类](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/view_models/activities_viewmodel.dart#L70)。前三个时间标签共 2,300 条白天记录，另外两个共 423 条晚间记录。只有 `slovenia` 没有晚间活动。单独核对[空分组标题](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_title.dart#L28) 与加载错误。

下列目的地都显示为 `Okavango Delta`，源位置为 16 和 88。[结果页](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L160) 用目的地引用区分。2,721 个不同目的地与活动引用组合中有两组各出现两次。表中按源码顺序列出其输入位置及过滤后位置。每组内部价格与图片 URL 相同。

| `destinationRef` | `ref` | 输入 | 白天 | 晚间 | 白天位置 | 差异 |
| --- | --- | --- | --- | --- | --- | --- |
| `botswana` | `scenic-helicopter-flight` | `[320, 331]` | 17 | 3 | `[2, 11]` | `description`, `locationName` |
| `okavango-delta` | `wildlife-photography-workshop` | `[1762, 1767]` | 17 | 3 | `[12, 16]` | `description`, `locationName`, `duration`, `timeOfDay`, `familyFriendly` |

1. [行构建器](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L38) 给每个带键条目套独立的内边距父级。不同父级下相同局部键不足以证明同级键冲突。源码位置仅用于本次快照中的出现标识。
2. 从空选择开始选中任一重复项。[集合](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/view_models/activities_viewmodel.dart#L30) 增加一个引用，两次[行判断](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L43) 都可为真。逐行滚动至可见，对照[选中数与启用操作](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_screen.dart#L166) 及各[复选框](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activity_entry.dart#L60)。
3. 用有效目的地及日期保存。[保存列表](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/view_models/activities_viewmodel.dart#L144) 只有一个引用时，[预订过滤器](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_create_use_case.dart#L66) 仍可得两行。对照[预订条目](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_body.dart#L29)，取消选择后检查两处都清除。使用唯一引用重复对照。

## 外部资源与字体


活动的 2,721 个不同 URL 与目的地的 137 个 URL 无交集。加入 7 个[本地洲 URL](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/local/local_data_service.dart#L16) 和 3 个[登录 URL](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/tilted_cards.dart#L26) 后共有 2,868 个不同源字符串。此数无法确定在线可用性、缓存命中或实际访问路由。未请求这些图片 URL。

在示例的 111 个 Dart 文件中检查了下列直接调用拼写。分别追踪 SVG 包解码器、头像裁剪及尺寸、网络加载或错误和字体来源。字体族方法调用不能证明打包或选中字体。无授权本地样本时远程输入保持未知。

| 调用 | 位置 |
| --- | --- |
| `CachedNetworkImage` | [`ui/activities/widgets/activity_entry.dart#L32`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activity_entry.dart#L32) |
| `CachedNetworkImage` | [`ui/auth/login/widgets/tilted_cards.dart#L83`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/tilted_cards.dart#L83) |
| `CachedNetworkImage` | [`ui/booking/widgets/booking_body.dart#L60`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_body.dart#L60) |
| `CachedNetworkImage` | [`ui/booking/widgets/booking_header.dart#L148`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_header.dart#L148) |
| `CachedNetworkImage` | [`ui/results/widgets/result_card.dart#L26`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L26) |
| `CachedNetworkImage` | [`ui/search_form/widgets/search_form_continent.dart#L100`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_continent.dart#L100) |
| `GoogleFonts.openSans` | [`ui/core/ui/tag_chip.dart#L102`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/tag_chip.dart#L102) |
| `GoogleFonts.openSans` | [`ui/search_form/widgets/search_form_continent.dart#L120`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_continent.dart#L120) |
| `GoogleFonts.rubik` | [`ui/home/widgets/home_title.dart#L70`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/home/widgets/home_title.dart#L70) |
| `GoogleFonts.rubik` | [`ui/results/widgets/result_card.dart#L66`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L66) |
| `Image.asset` | [`ui/home/widgets/home_title.dart#L38`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/home/widgets/home_title.dart#L38) |
| `SvgPicture.asset` | [`ui/auth/login/widgets/tilted_cards.dart#L90`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/tilted_cards.dart#L90) |
| `rootBundle.loadString` | [`data/services/local/local_data_service.dart#L60`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/local/local_data_service.dart#L60) |
