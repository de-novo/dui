[English](../en/flutter-replay-results.md) | 简体中文 | [한국어](../ko/flutter-replay-results.md)

# Flutter · Compass · 记录、绘制的行与选择

[首次重放](flutter-screen-replay.md) · [顺序](flutter-replay-order.md) · [操作](flutter-replay-actions.md) · [几何](flutter-replay-geometry.md) · [源码保存](flutter-replay-saves.md) · [验证](flutter-replay-evidence.md)

[dui `bfec6f747`](https://github.com/de-novo/dui/tree/bfec6f747b0f6bcc02243b9a5976b4b2f43bcc8e) · [Compass `a5bccd247`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml) · [Flutter `3.50.4`](flutter-builds.md) · [`material_ui 1.5.0`](https://github.com/flutter/packages/blob/9a6ac32143338b383e64ba8b77a4111b466ba08a/packages/material_ui/pubspec.yaml) · [`go_router 16.3.0`](https://github.com/flutter/packages/blob/9ec29b6d23e79e8cb83a29ad29311c903d7cd07d/packages/go_router/pubspec.yaml)

先按目的地关联[目的地](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/destinations.json)与[活动](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/activities.json)。保留原数组位置并严格匹配[地区名称](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/local/local_data_service.dart#L16)。[筛选](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/view_models/results_viewmodel.dart#L70)保留顺序并区分 `Australia` 和 `Oceania`。[本地活动读取](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/activity/activity_repository_local.dart#L19)先于[日间、晚间拆分](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/view_models/activities_viewmodel.dart#L70)。下列数量由固定数据直接复算，前提是读取成功。

| 区域 | 卡片 | 首项 | 末项 | 行 | 活动 | 日间 | 晚间 | 区内不同引用 | 无晚间 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Europe | 39 | D002 | D131 | 20 | 778 | 659 | 119 | 762 | 1 |
| Asia | 29 | D005 | D132 | 15 | 574 | 474 | 100 | 570 | 0 |
| South America | 12 | D003 | D106 | 6 | 238 | 202 | 36 | 230 | 0 |
| Africa | 11 | D017 | D137 | 6 | 219 | 191 | 28 | 210 | 0 |
| North America | 36 | D001 | D136 | 18 | 714 | 604 | 110 | 674 | 0 |
| Oceania | 8 | D016 | D122 | 4 | 160 | 135 | 25 | 159 | 0 |
| Australia | 2 | D042 | D133 | 1 | 40 | 35 | 5 | 40 | 0 |

[`continents`](../evidence/flutter/3.50.4/replay/continents.tsv) · [`destinations`](../evidence/flutter/3.50.4/replay/destinations.tsv) · [`repeated`](../evidence/flutter/3.50.4/replay/repeated.tsv)

137 个目的地的引用各异。2,723 条活动中 `any` 1,424 条、`morning` 569 条、`afternoon` 307 条、`evening` 242 条、`night` 181 条。日间应为 2,300 条，晚间为 423 条。全局活动引用有 2,578 个不同值。按目的地与引用分组得到 2,721 个键。保留每次出现。

## 重复值的不同影响

| 来源与组 | 按位置选择 | 比较 |
| --- | --- | --- |
| <a id="k02"></a> [`K02`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/activities.json#L242) | `D002` 的 `A0021` 与 `D043` 的 `A0854` 共享 `scenic-boat-tour`。 | 目的地筛选将其隔开。核对[选择卡片](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/view_models/results_viewmodel.dart#L105)时的复位。选择不应跨行程沿用。 |
| <a id="k34"></a> [`K34`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/activities.json#L3842) | `D017` · `botswana` · 日间 2 和 11 · `A0321` 与 [`A0332`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/activities.json#L3974)。 | 打开较早一行，滚到后一行再关闭。比较惰性重建前后各次出现。 |
| <a id="k69"></a> [`K69`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/activities.json#L21146) | `D089` · `okavango-delta` · 日间 12 和 16 · `A1763` 与 [`A1768`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/activities.json#L21206)。 | 仅选此引用并确认。预期选中 1 个引用，同一目的地内匹配 2 行。分别核查两条预订明细。 |

[`D017`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/destinations.json#L146) 和 [`D089`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/destinations.json#L794) 都在 `Africa` 显示 `Okavango Delta`。仅按名称选择可能测试另一组重复项。重复组有 94 个，涵盖 239 条记录。只有后 2 个样例在同一目的地内重复成对。[有键条目](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L41)各自包在单独的内边距组件中，[复选框键](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activity_entry.dart#L61)也位于各自行内。仅键复用无法证实同级键错误。用版本、目的地、分组、来源位置和序号标识记录，再绑定实例、键和帧。选择使用[集合](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/view_models/activities_viewmodel.dart#L112)。两个匹配的[行投影](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L43)读取相同值。[预订筛选](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_create_use_case.dart#L66)按来源顺序保留全部匹配。

## 跨页面状态

| 来源 | 设置 | 预期区别 |
| --- | --- | --- |
| <a id="rb01"></a> [`RB01`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/destinations.json#L1055) | `D118` · `slovenia` · 晚间为空。 | 预期[空标题](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_title.dart#L28)。[带边距列表](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L28)仍有声明。即使 0 行也按[分片几何](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_padding.dart#L174)测量末端 24 + 24。 |
| <a id="rb02"></a> [`RB02`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_create_use_case.dart#L53) | 在日期和目的地有效时注入一个未匹配的旧引用。 | 非空输入通过后仍可能[筛选](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_create_use_case.dart#L66)为 0。核查实际预订主体。缺少与未知目的地的[查询](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_create_use_case.dart#L101)路径有别。 |
| <a id="rb03"></a> [`RB03`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/booking/booking_repository_local.dart#L45) | 全新顺序加载后恰好成功创建一次。 | 初始取 `D001` 及前 4 项活动，ID 为 0。[存储副本](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/booking/booking_repository_local.dart#L28)获得 1。[返回对象](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_create_use_case.dart#L94)仍可缺少 [ID](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/models/booking/booking.dart#L18)。另记摘要读取。 |
| <a id="rb04"></a> [`RB04`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_screen.dart#L51) | 在加载中、创建成功、创建失败与查询失败时检查 `share-button` 可用性。 | 它随预订是否存在而变。主体错误分为[重试创建](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_screen.dart#L76)与[关闭回首页](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_screen.dart#L86)。分享前停止。 |
