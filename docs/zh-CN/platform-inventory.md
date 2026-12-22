[English](../en/platform-inventory.md) | 简体中文 | [한국어](../ko/platform-inventory.md)

# 平台清单

[参考输入](../../scripts/platforms/sources.json)定义采集范围，不依赖演示项目的使用情况。可选的快照步骤需要 Python 3.10 以上版本、Xcode SDK 26.5 和 Cargo 缓存中的 GPUI 0.3.0。已有文件会跳过。更新时请使用新目录。SDK 数据保留在本地。

```sh
python3 scripts/platforms/snapshot.py target/sdk-inputs
python3 scripts/platforms/catalog.py target/sdk-inputs target/platforms
python3 -B scripts/platforms/test_catalog.py
node --test scripts/platforms/convert.test.mjs scripts/support-matrix.test.mts
```

离线步骤合并 Webref、Chromium 和 SDK 快照，输出来源哈希、候选清单和[映射](../../rules/input/native.v1.json)报告。候选项包括方法、重载和非视觉 API。覆盖范围有限。Apple 的两个平台各采集 4 个模块，iOS 使用公开符号图，macOS 扫描声明。Compose 覆盖 9 个模块。Qt 和 WinUI 包含类型索引及部分基类成员。名称缺失不能判定为不支持。标记、注解及 SDK 变更均可能影响提取。

`unchecked` 表示尚未评估，`unmapped` 表示已测 CSS 缺少映射。原生映射仅接受指定形式的值。渲染器分数统计每个概念的[既有模型测试项](support-matrix.md)，空白表示没有测试记录。这些数据不能衡量应用执行情况或像素保真度。

`concepts.csv` 每行对应一个 dui 样式属性。输入列列出已记录的路径，包括 CSS 的间接影响。渲染器列显示支持的测试数与已登记测试数之比。空白表示没有记录。使用 `concept-inputs.csv` 追溯每条关联的声明。一个候选项可影响多个属性。候选 ID 由平台、种类、路径、声明标识及源文件的哈希生成，这些字段变化时需要复核。按共享模型概念组织实现议题。未判定候选项在有证据建立关联之前单独管理。

## 离线转换

```sh
node scripts/platforms/android.mjs res/layout/main.xml < res/layout/main.xml
node scripts/platforms/convert.mjs < facts.json
```

Android 命令读取 UTF-8 布局 XML，保留层级、未匹配属性及原文范围。已注册字段的资源引用保持未解析状态。第二个命令按顺序接收单个元素的事实数组。每项包含平台、限定路径、值、可选单位和名为 `from` 的[样式来源](source-model.md)。长度使用已确认的模型单位，颜色使用 RGBA 4 字节。未知输入保留来源和原因。两个命令都依据架构验证声明片段。它们不在默认映射路径中运行，也不验证原生布局、级联、修饰符顺序或渲染。

模型将 CSS `word-spacing` 和 Flutter `painting.TextStyle.wordSpacing` 映射到 `wordSpacing`。Web 输入支持 `normal` 和带符号的长度，百分比保留为未解析值。Flutter 离线转换要求明确指定 `dp` 单位。GPUI 在处理空白后，测量行宽和定位字形时都对分词符应用间距。
