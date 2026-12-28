[English](../en/flutter-registry-cases.md) | 简体中文 | [한국어](../ko/flutter-registry-cases.md)

# Flutter 登记路径对照场景

[登记输入](flutter-registry.md) · [数据表说明](flutter-registry-fields.md) · [读写](flutter-registry-access.md) · [字段路径](flutter-registry-storage.md) · [类型变化](flutter-registry-values.md) · [模型写入](flutter-registry-writes.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

这些是[登记输入](flutter-registry.md)的核对方案。固定项目、SDK、区域、字体字节、尺寸、像素比与时间，每步只改变一个输入。分别保存源码关联、宿主观测、模型事实、GPUI 输出和[独立对照](flutter-evidence.md)。本地 ID 补充[场景索引](flutter-scenario-index.md)。本页案例均未执行。

| ID | 输入与变化 | 对照标准 |
| --- | --- | --- |
| RGP01 | `caretWidth` · `fr0139` · `fr0207` · `fr1982` · `fr2267` · `fr2759` · `fr3203` | 对不同类型设置相同宽度，每次只移除一个类型的显式值。仅在有声明时检查 `dv121`。像素相同也须核对所属类型和参数位置。 |
| RGP02 | `fs04330` · `rx07673` · `rx07674` | 比较[构建](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L216)前和挂载后。聚焦、禁用、恢复，再单改宽度。分别保留输入、构建器捕获、实际光标、闪烁阶段和选区。 |
| RGP03 | `fr2593` · `fs05107` · `fs04727` · `fs04728` | 区分[公开工厂](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L1586)、选中的[移动目标](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_io.dart#L24)和被排除的实现。改变本地样例的比例。若观测归到另一文件则拒绝。 |
| RGP04 | `fr3519` · `fr3520` · `fr3674` | 对[`RichText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6544)比较默认缩放器、单传旧比例和单传非线性缩放器。用两个非默认值检查断言。采用单一比率前先分别比较字号 `12` 和 `24`。 |
| RGP05 | `sdk38812.55` · `rx10809` · `rx17509` | 切换[`Semantics.onTap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7871)。分开追踪 `sdk33553` 和 `u556:4278C29`。核对合并后的语义节点和显式辅助操作。区分指针点击与捕获后从未调用的回调。 |
| RGP06 | `fr2345` · `fr0946` | 把主题包装替换为等效数据，再改变一个边框。对照组件覆盖与继承值。不能仅按名称用 `InputDecoration` 代替 `InputDecorationThemeData`。 |
| RGP07 | `fr3489` · `fr3481` | 为滑块和轨道设置不同半径。保持轨道可见，拖动后释放。记录每个角的目标部位。标出仅比较合并边界的证据。 |
| RGP08 | `fr2273` · `ra185` · `ra186` | 使用合成文本将 `obscureText` 关闭、开启再关闭。核对遮蔽、辅助功能可读内容及生效遮蔽的清除。区分跳过写入与条件缺失。 |
| RGP09 | `fr2921` · `sdk31448.1` | 在[赋值](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2617)后修改传入矩阵，再重新赋值。分别观测复制、绘制与语义失效。命中变换未知时保留未验证。 |
| RGP10 | `fr2813` · `fr2914` | 保持尺寸替换图像字节，再与字节缺失比较。独立清空表格装饰。分别记录资源缺失和 `eachRow` 依赖。 |
