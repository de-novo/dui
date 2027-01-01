[English](../en/platform-inventory.md) | 简体中文 | [한국어](../ko/platform-inventory.md)

> ⚠️ 本译文可能已过时，请以[英文原文](../en/platform-inventory.md)为准。

# 平台清单

[Flutter 移动端分析](flutter-audit.md) · [React Native 移动端 UI](react-native-ui.md) · [iOS UI](ios-ui.md) · [Android UI](android-ui.md) · [移动端演示候选](mobile-demos.md) · [移动端首批对照](mobile-comparison.md)

在仓库根目录运行 `cargo run --locked -p dui-check --example flutter-words -- SDK`，核对 [Flutter 可见文本](../../rules/input/flutter-words.v1.json)。将 `SDK` 替换为 Flutter SDK 路径。追加 `--write` 可重新生成该文件。

[iOS 面板核对](ios-controls.md#panels)区分已有测量但仍有限制的 7 种类型和缺少基本外观的 5 种类型。

[参考输入](../../scripts/platforms/sources.json)定义采集范围，不依赖演示项目的使用情况。可选的快照步骤需要 Python 3.10 以上版本、Xcode SDK 26.5、Cargo 缓存中的 GPUI 0.3.0、JDK 17（`javap`）和 Gradle 缓存中的 `androidx.compose.material3:material3-android:1.5.0`。已有文件会跳过。更新时请使用新目录。SDK 数据保留在本地。

运行 `cargo run --locked -p dui-check -- icon-tables --check DIR` 比对 6 张[图标表](../../rules/icons)。省略 `--check` 可重新生成。两种模式都会将缺失的固定版本源文件下载至 `DIR`（默认为 `target/icon-sources`）。[缺少 6 条移动指令](flutter-animated-icons.md)的问题仍未解决。

在仓库根目录运行 `cargo run --locked -p dui-check --example motion-host -- samples compose flutter`，将两个框架的动画测量值写入 [samples.json](../../fixtures/native-motion/samples.json)。为 Compose 设置 `DUI_GRADLE` 和 `JAVA_HOME`，为 Flutter 设置 `DUI_FLUTTER`。仅指定其中一个框架时，另一个框架的原有测量值会保留。

设置 `JAVA_HOME`（JDK 21）和 `DUI_GRADLE` 后，运行 `cargo run --locked -p dui-native-map --example android-looks -- shapes --write` 重新记录 Compose 的 `material-shapes.v1.json` 和 `compose-polygons.json`。省略 `--write` 则只比较，不写入文件。

Node 平台工具使用 `dui-native-map` 的 WebAssembly 构建。只需安装一次 Rust 目标。首次使用前及每次修改转换器后，请在仓库根目录运行 `npm run build:native-map`。

```sh
rustup target add wasm32-unknown-unknown
npm run build:native-map
cargo run --locked -p dui-native-map --example native-input-coverage -- --write
npm run support:matrix -- --check
python3 scripts/platforms/snapshot.py target/sdk-inputs
python3 scripts/platforms/catalog.py target/sdk-inputs target/platforms
python3 -B scripts/platforms/test_catalog.py
cargo test -p dui-native-map --example native-map-tools
cargo test -p dui-core --test native_style_fixtures
```

第一条命令检查实测的 Cupertino 颜色。添加 `--write` 可更新表格。第二条命令根据 Flutter 宿主记录重新生成路由样本。第三条命令以同样方式生成滚动物理样本。省略 `TAKEN.json` 时使用 `DUI_FLUTTER` 采集。最后两条命令运行该宿主，并将控件和样式用例与记录比较。添加 `--write` 可重新记录。

```sh
cargo run --locked -p dui-native-map --example flutter-records -- cupertino
cargo run --locked -p dui-native-map --example flutter-records -- routes TAKEN.json
cargo run --locked -p dui-native-map --example flutter-records -- physics TAKEN.json
cargo run --locked -p dui-native-map --example flutter-records -- controls
cargo run --locked -p dui-native-map --example flutter-records -- controls --styles
```

Rust 选择规则文件并检查周围事实。`context-proof.mts` 绑定运行中的转换器和 Node 文件 API。Wasm 构建没有文件系统或模块加载器。只有完全匹配的 `--write` 参数才会启用周围事实样例更新。

Rust [GTK 外观工具](../../crates/dui-native-map/examples/look/gtk) 为两种 GTK 主题生成调色板、标记、窗口边框、标题栏、工具提示、菜单、弹出框、对话框、日历、颜色和字体选择器、键盘快捷键、列表、网格、表格和树。同一注册表还生成按钮、选择控件、文本框、窗格、滑块和进度指示器。工具按顺序对照已记录的场景检查绘制颜色和文本颜色。运行 `cargo run -p dui-native-map --example gtk-looks -- adwaita` 和 `cargo run -p dui-native-map --example gtk-looks -- gtk` 即可比较两张表，无需重新采集。

在配有兼容 GPU 的 Linux（WGPU）或 macOS（Metal）上运行 `cargo run --locked --quiet -p dui-check -- gpui-style --record` 可重新记录 GPUI Style 比较结果。新记录会替换旧记录，仅作为实际录制平台的证据。省略 `--record` 即可在没有 GPU 的环境下验证存档。[比较步骤](../en/platform-inventory.md#compare-gpui-style-with-native-gpui)

离线步骤合并 Webref、Chromium 和 SDK 快照，输出来源哈希、候选清单和[映射](../../rules/input/native.v1.json)报告。候选项包括方法、重载和非视觉 API。覆盖范围有限。Apple 的两个平台各采集 4 个模块，iOS 使用公开符号图，macOS 扫描声明。Compose 覆盖 9 个模块。Qt 和 WinUI 包含类型索引及部分基类成员。名称缺失不能判定为不支持。标记、注解及 SDK 变更均可能影响提取。

`unchecked` 表示尚未评估，`unmapped` 表示已测 CSS 缺少映射。原生映射仅接受指定形式的值。渲染器分数统计每个概念的[既有模型测试项](support-matrix.md)，空白表示没有测试记录。这些数据不能衡量应用执行情况或像素保真度。

`concepts.csv` 每行对应一个 dui 样式属性。输入列列出已记录的路径，包括 CSS 的间接影响。渲染器列显示支持的测试数与已登记测试数之比。空白表示没有记录。使用 `concept-inputs.csv` 追溯每条关联的声明。一个候选项可影响多个属性。候选 ID 由平台、种类、路径、声明标识及源文件的哈希生成，这些字段变化时需要复核。按共享模型概念组织实现议题。未判定候选项在有证据建立关联之前单独管理。

<a id="web-api"></a>

## Web API 清单与行为验证

从仓库根目录下载两份[固定版本的公共输入](../../scripts/platforms/reference/web-inputs.v1.json)，保存在本地。依赖已缓存时，[Rust 检查工具](../../tools/check/src/web_api/mod.rs) 可离线运行。文件发生变化或输出目录已存在时，检查会停止。工具不读取演示结果。

```sh
mkdir -p target
base=$(mktemp -d target/web-api.XXXXXX)
rev=d6710620eff8d1e783500c0592c596caefe93d44
curl -fsSL "https://codeload.github.com/w3c/webref/tar.gz/$rev" -o "$base/webref.tgz"
tar -xzf "$base/webref.tgz" -C "$base" --strip-components 1 "webref-$rev/ed"
curl -fsSL https://registry.npmjs.org/@mdn/browser-compat-data/-/browser-compat-data-8.1.14.tgz -o "$base/bcd.tgz"
tar -xzf "$base/bcd.tgz" -C "$base" package/data.json
cargo test --locked -p dui-check web_api
cargo run --locked -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/index"
```

`sources.json` 列出 Webref 文件的哈希值。`inventory.jsonl` 保留规范、测试路径、IDL 签名、CSS、元素、事件、定义、算法和兼容性记录的源文件路径与 JSON 指针。`window.json` 将各个 Window 属性关联到声明，包括重载、部分接口、混入、别名和[隐式集合方法](https://webidl.spec.whatwg.org/#es-iterable)。`cases.json` 将[行为用例 ID](../../fixtures/web-api/cases.json) 映射到 `window.json` 中从 0 开始的索引。`summary.json` 标出缺少抓取结果或测试路径的规范。这些计数相互重叠，不能相加作为覆盖率的分母。

`realms.jsonl` 记录每条声明经由部分定义和混入到宿主与[全局接口](https://webidl.spec.whatwg.org/#Global)的路径。逐条检查[暴露范围](https://webidl.spec.whatwg.org/#Exposed)、`SecureContext` 和 `CrossOriginIsolated`。全局接口为 null、接收对象缺失或条件冲突时，保留为待解决项。`summary.json` 的 `realms` 列出冲突和 `window.json` 中来源关联的核对结果。该夹具只在 Window 中采集运行时观测值。

在 `globals.jsonl` 中查看每个环境仍需进行的属性检查。每行标明全局环境、接收对象、属性所在位置和名称。沿 `paths` 回溯到 `realms.jsonl` 和原始记录，查看每项声明、重载及混入关系。分别保留各路径的暴露范围和上下文条件。`windowProbe` 指向 Window 中相同位置的现有索引。索引为 null 表示没有关联的 Window 观测结果。`summary.json` 中的 `realms.byGlobal` 按环境汇总计数，其中包括尚未解析的路径。

以上命令使用固定输入时，在 10 个环境中产生 31,065 个属性位置，其中 Window 有 11,167 个。Window 之外的 19,898 项检查中，有 607 项在 Window 上没有对应位置。跨全局环境去重后共有 388 个不同位置。即使接口在多个环境中都可用，也要逐一检查成员。例如，`FileSystemFileHandle.createSyncAccessHandle` 和 `MediaSource.handle` 需要在专用工作线程中检查。

查看实例行的 `derivedReceivers`，确认继承的[不可伪造属性](https://webidl.spec.whatwg.org/#LegacyUnforgeable)。这 206 项额外检查分别需要特定的实例，其中 100 项在 Window 之外，52 项要求安全上下文。`originWindowProbe` 仅标识声明所在位置。仍需单独获取派生实例并检查该实例自身的属性描述符。这些计数无法确定运行时行为或支持率的分母。

在固定输入生成的索引上运行以下命令，查找共享接口中的两个工作线程成员。最后一列是 `realms.jsonl` 中从 0 开始的行号。`FileSystemFileHandle` 对应第 8417 行，`MediaSource` 对应第 13245 行，两者均位于原型上。另请单独检查 `realms.constraints` 记录的 18 条冲突路径。

```sh
jq -r 'select(.global == "DedicatedWorkerGlobalScope" and .windowProbe == null and
  (.name == "createSyncAccessHandle" or .name == "handle")) |
  [.receiver, .name, .place, .paths[0].realmRow] | @tsv' "$base/index/globals.jsonl"
```

要将规范中的目录与 Web Platform Tests 对照，先下载[固定版本的清单](../../scripts/platforms/reference/web-platform-tests.v1.json)。离线命令校验解压后 JSON 的摘要，仅读取元数据。

```sh
wpt=ca6f678db45f6b493e1e3df506a1998c00ec84ea
curl -fsSL "https://github.com/web-platform-tests/wpt/releases/download/merge_pr_66729/MANIFEST-$wpt.json.gz" -o "$base/manifest.json.gz"
echo "2354b43b0295bcebd3a222b8d3133a76a66a9c3eff1584c208a469e5fb1c13ee  $base/manifest.json.gz" | shasum -a 256 -c -
gzip -dc "$base/manifest.json.gz" > "$base/manifest.json"
cargo run --locked -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/wpt" --wpt "$base/manifest.json"
```

`wpt-sources.jsonl` 保留源文件路径、Git 对象 ID、条目类型、有序 URL 和包含或排除该文件的规范 ID。按完整的目录名匹配，逐项应用各规范的排除规则，同时保留没有匹配项的文件。生成的变体和查询字符串分别计数。辅助文件和对比文件的引用不增加测试条目数。`wpt-summary.json` 记录各项计数、未关联条目、缺失路径和其他仓库。关联摘要的每条 UTF-8 记录由 `规范 ID`、类型、源路径和根相对 URL 组成，字段以 NUL 分隔，行末为 LF，去重排序后计算摘要。适用性与测试结果仍需独立验证。

要执行[已核对的 Window 测试](../../scripts/platforms/reference/web-window-tests.v1.json)，请沿用前面的 `base` 和 `wpt`。使用 `curl` 和 `jq` 将测试框架与 11 个 URL 参数测试下载到本地目录。[Rust 重放工具](../../tools/check/src/web_api/wpt/replay.rs)使用已缓存的依赖和 `PATH` 中的 Node 离线运行。它先核对文件与清单中的路径，再执行 `dui map`，并分别在 390×844 和 1440×920 下执行 `dui expand --execute`。请使用相同的 Cargo 目标和配置一起构建 `dui` 与 `dui-check`。检查器使用与自身可执行文件位于同一目录的 CLI。每次展开都禁用执行缓存和资源缓存。

```sh
plan=scripts/platforms/reference/web-window-tests.v1.json
for file in resources/testharness.js $(jq -r '.tests | keys[]' "$plan"); do
  curl -fsSL --create-dirs "https://raw.githubusercontent.com/web-platform-tests/wpt/$wpt/$file" -o "$base/wpt-input/$file" || exit 1
done
npm ci --no-audit --no-fund
cargo build --locked -p dui -p dui-check
cargo run --locked --offline -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/wpt-window" --wpt "$base/manifest.json" --run-window "$base/wpt-input"
```

在 `wpt-window.json` 中查看 CLI 版本和哈希值、输入、运行环境、视口和各子测试的结果。每个视口下测试框架都必须正常结束并报告预期的 98 个子测试。CLI 必须报告两次执行一致且没有验证警告。保存的执行报告、指标和 CLI 摘要必须一致。检查模型中的 URL、提供文件的目录和确定性输入是否相同。出现任何非预期执行诊断都会使本次结果无效。JSON 键重复的证据无效。执行树中的名称顺序、状态和诊断信息必须与生成的模型一致。任一子测试失败或运行结果无法确定时，工具以非零状态码退出。检查相应的产物目录，再使用新目录重试。元数据文件 `wpt-summary.json` 中的执行数仍为 0。仅凭 Window 结果无法认定 API 已受支持。

使用相同的固定输入单独运行 11 条[专用工作线程路径](https://github.com/de-novo/dui/issues/2078)。每个新页面启动一个本地经典工作线程，使用 `importScripts` 加载已验证的测试框架和测试脚本。页面等待 `fetch_tests_from_worker` 完成，并记录收到的消息。

```sh
cargo run --locked --offline -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/wpt-worker" --wpt "$base/manifest.json" --run-worker "$base/wpt-input"
```

在 `wpt-worker.json` 中检查每种视口尺寸预期的 98 个子测试。[Rust 验证器](../../tools/check/src/web_api/wpt/replay/worker.rs)核对暂存的应用、项目、脚本哈希和导入顺序。必须恰好有一个工作线程，且消息计数、按顺序记录的消息、执行树和生成的模型必须完全一致。如果消息缺失或延迟到达、路径未通过验证、测试失败或结果无法确定，退出码为非零。测试框架还会检查 `SharedWorker`。缺失时会在 `missingBrowserApis` 中保留记录。这组选定的测试只覆盖专用工作线程。请单独保存 Window 报告和其他全局环境的记录。

`params.pair-realm` 检查内部序列长度为 0、1、2、3 的输入。长度无效时，对照页面的 `TypeError` 检查异常名称、构造函数、原型和 `instanceof` 结果。单独验证长度有效的序列。`url.opaque-query` 分别在有片段和无片段时记录移除最后一个查询项前后的路径和最终 URL。依据 [URL 标准](https://url.spec.whatwg.org/#urlsearchparams) 分析引擎差异。多数表决无法确定合规性。

验证构建结果前，安装工具链和项目依赖。`--fixture` 将 [Rust 测试代码](../../fixtures/web-api/src/lib.rs) 编译为 WebAssembly 并生成宿主绑定。只有 `--capture` 会启动 Chromium。可用 `DUI_CHROMIUM` 指定可执行文件。工具对照同一份构建产物的独立采集结果与 `dui map`、`dui expand --execute` 的执行结果。静态回退不能提供观测证据。

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
npm ci
cargo build --locked -p dui
cargo run --locked -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/fixture" --fixture
cargo run --locked -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/chromium" --capture
```

要复核 WebKit 或 Gecko 等独立引擎的结果，在全新的浏览器上下文中拦截本地请求。只在 `https://dui.invalid/` 提供 `fixture/app` 文件，将 `/` 映射到 `index.html`。阻止其他所有请求。加载事件和后续微任务完成后，从 `DUI_00000_` 开始，按文档顺序收集所有 `body > div` 文本。更早的快照可能包含尚未完成的用例。将一个对象保存为 `$base/reference.json`。将 `version` 设为 `1`，`browser` 填入引擎名称与版本，`origin` 设为 `https://dui.invalid/`。核对文件哈希值后，把 `fixture/assets.json` 的内容复制到 `assets`。在 `cells` 数组中为每种宽度记录一个对象，包含 `width`、`height`、错误数组 `errors` 和原始文本片段数组 `fragments`。每次使用新输出目录。构建结果不一致、页面报错、缺失用例或视口不符都会使复核失败。

引擎名称须包含版本，例如 `WebKit 27.2`。任何层级的 JSON 对象只要有重复键，证据就无效，拼接片段后还原的内容也一样。检查前置条件时，如果返回无效的原始值，则同时记录该值。调度器缺失或抛出异常时，记录受影响的用例并保留其他独立观测值。输出不完整时，本次结果无效。

`comparison.json` 记录构建标识和差异，`comparison-<width>.json` 保留双方观测值。属性描述符对先列参考引擎，再列 dui。`F` 表示函数，`D` 表示数据，`G` 表示读取器，`B` 表示同时有读取器和设置器，`S` 表示只有设置器，`M` 表示缺少属性，`R` 表示缺少接收对象，`E` 表示检查错误。单独对照返回值、异常、事件顺序等行为。双方都缺少观测值时仍需调查。

重载的构造函数关联到同一个接口对象。已暴露的回调接口提供对象及静态常量。传入的回调所执行的操作没有对应的原型方法。Rust 夹具分别记录 `undefined`、`null` 和 `false`。缺失方法时将受影响的用例标记为 `unavailable`，同时保留其他独立观测值。

报告记录 dui 二进制文件的哈希值、引擎版本、操作系统、架构、PATH 中的 Node 和 V8 版本以及 Rust 和 wasm-bindgen 版本。两次运行观测到的源必须一致，包括本地捕获使用的端口。按环境分别保存结果。输入相同时，宿主的变化也可能改变 API 的暴露情况。`descriptorDifferences` 统计代码不同的条目。`descriptorInconclusiveEqual` 统计双方都因相同原因缺少对象或属性、只有设置器或无法读取的条目。

```sh
cargo run --locked -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/replay" --reference "$base/reference.json"
```

成功退出仅表示完成所请求的测量。[发布条件](roadmap.md#release-gate) 仍未满足。在 [#2047](https://github.com/de-novo/dui/issues/2047) 核对所有上下文、扩展、条件和适用的 [Web Platform Tests](https://web-platform-tests.org/) 之前，`supportDenominator` 保持为 `null`。仅观测 Window 时，工作线程、权限、设备行为、渲染等许多用例仍未验证。这项检查不能提高支持矩阵中任何一行的判定等级。

## 对照已发布的 SDK 和目录

[固定来源](../../scripts/platforms/reference/pins.json)记录了每项输入的版本、范围、文件名、来源和 SHA-256 摘要。这项可选检查不影响产品的运行流程。SDK 资料和生成的文件仅保存在本地。先收集目录快照，再把清单中新增的发行归档按指定名称放到 `target/sdk-releases`。GPUI 使用目录中的 `style.rs`。Android 的 XML 引用还需要相同版本的源码包。

用安装了两套 26.5 SDK 的 Xcode 生成符号图。使用 Flutter 3.50.4 和 Dart 3.14.4，将 `DART_PACKAGES` 指向另一个使用 `analyzer` 14.8.0 的 Dart 包的包配置文件。收集器使用 JDK 21 以及本地的 `kotlin-compiler-embeddable` 和 `kotlin-stdlib` 2.5.0 JAR。它只读取声明，不加载 SDK 类。每次运行时使用新的输出目录。

```sh
export PYTHONPATH=scripts/platforms
python3 -B -m reference.apple target/sdk-releases iOS
python3 -B -m reference.apple target/sdk-releases macOS
"$FLUTTER_ROOT/bin/cache/dart-sdk/bin/dart" --packages="$DART_PACKAGES" \
  scripts/platforms/reference/flutter.dart "$FLUTTER_ROOT" > target/sdk-releases/flutter-sdk.jsonl
python3 -B -m reference.collect target/sdk-inputs target/sdk-releases target/sdk-facts \
  --javap "$JAVA_HOME/bin/javap" --kotlin-compiler "$KOTLIN_COMPILER" --kotlin-stdlib "$KOTLIN_STDLIB"
cargo run --locked -p dui-check -- inventory target/sdk-facts target/sdk-audit
python3 -B -m unittest reference.test_readers
"$FLUTTER_ROOT/bin/cache/dart-sdk/bin/dart" --packages="$DART_PACKAGES" \
  scripts/platforms/reference/flutter_test.dart
cargo test --locked -p dui-check inventory
```

`declarations.jsonl` 保留原始声明主体、标识、发行版本、分类和原因。通过 `catalogIds` 查询 `candidates.jsonl`，通过输入键查询 `binding-details.json`，通过模型属性查询 `model.json`。反向索引保存在 `by-property.json`。`web-grammar.json` 记录值的引用、单位类别、未解析或存在歧义的术语。`android-xml-links.json` 保留文档中的引用关系，包括目标不明或缺失的引用。仅凭属性引用无法证明已完成转换。

Swift 记录区分参数类型、返回类型、泛型约束和可用性。Dart 记录显式类型和参数形式。GTK 记录 C 符号和访问器的双向关系。通过 `relatedDeclarations` 查看同一平台中没有歧义的引用，包括构造函数字段、属性标识符和声明所属的类型。链接不会传递转换或渲染证据。审核不会匹配重复的 Dart 签名和存在歧义的 QML 导出。

对于 Android 和 Compose，按归档文件和二进制名称查找声明 JVM 成员的类型。目录分别记录 JVM 的 `descriptor` 和 Kotlin 源码的 `signature`。嵌套类保留 `$` 分隔符。类型变量或有歧义的嵌套名称可能没有描述符。Compose 在 `declaringClass` 中记录类和文件外观类的元数据，在 `abiFlags` 中记录合成、桥接和枚举标记。仅凭 JVM 公开方法无法确认 Kotlin 源码可访问。源码比对要求 Kotlin 元数据表明声明公开，且源码声明形式匹配。

`summary.json` 区分未匹配的目录项、未分类的 SDK 声明和潜在样式输入。分别记录官方声明、模型值、源码转换、GPUI 渲染、与同平台原始结果直接匹配、回归测试六项证据。编译后的 CSS 值对检查源码路径。原生样本从已解析的事实开始。渲染器示例相符并不能证明某个 API 产生了该值。部分确认和未知均不计入已确认。审查完所有相关输入、值、单位、条件、继承和组合之前，`completeStyleCount` 保持为 null。`registered.json` 仅报告已登记的输入和模型示例。两份清单有重叠，应分别统计。

## SDK 声明与平台可用性

- Android SDK 37.1 的 [`TextView.setMinimumFontMetrics`](https://developer.android.com/reference/android/widget/TextView#setMinimumFontMetrics(android.graphics.Paint.FontMetrics)) 是接受 `Paint.FontMetrics` 的方法。目录将方法签名与 XML 属性分开记录。
- [Material 3 属性](https://developer.android.com/reference/kotlin/androidx/compose/material3/package-summary#LocalMinimumInteractiveComponentEnforcement) `LocalMinimumInteractiveComponentEnforcement` 未列入 `current.txt`。1.5.0 的 `InteractiveComponentSizeKt` 仍提供带弃用警告的公开 getter。快照检查 Kotlin 元数据，目录核对文档中的源文件和符号。该属性仍归入 `unconverted:surroundings`。
- 在 Flutter 3.50.4 中，`CircularProgressIndicator` 和 `LinearProgressIndicator` 从 `material.ProgressIndicator` 继承 `color` 和 `valueColor`。每个继承链接必须在索引中唯一匹配一个属性。保留按接收类型区分的 4 个输入名。
- macOS 使用 AppKit 和 SwiftUI 符号图补充声明扫描。符号图包含导入的 Objective-C 方法（`NSView.addConstraint(_:)` 和 `addConstraints(_:)`）及其他模块类型的扩展（`AppKit@Foundation` 中的 `NSAttributedString.Key.superscript` 和 `SwiftUI@SwiftUICore` 中的 `View.alternatingRowBackgrounds(_:)`）。

使用 SDK 26.5 时，Swift 6.3.3 类型检查会拒绝下列旧输入。绑定和已关联输入的统计均排除这些名称，只计入实际声明。渲染验证范围没有扩大。

| 不可用输入 | 原因 | 实际声明 |
|---|---|---|
| `iOS/SwiftUI.View.alternatingRowBackgrounds(_:)` | iOS 不可用，从 macOS 14 开始提供 | `macOS/SwiftUI.View.alternatingRowBackgrounds(_:)` |
| `iOS/UIKit.NSParagraphStyle.addTabStop(_:)` | 不可变类型没有添加方法 | `iOS/UIKit.NSMutableParagraphStyle.addTabStop(_:)` |
| `iOS/UIKit.NSParagraphStyle.removeTabStop(_:)` | 不可变类型没有移除方法 | `iOS/UIKit.NSMutableParagraphStyle.removeTabStop(_:)` |

## 离线转换

```sh
node scripts/platforms/android.mjs res/layout/main.xml < res/layout/main.xml
node adapters/native-map/offline-styles.mts < facts.json
```

使用 `node adapters/native-map/offline-styles.mts --motion` 转换运动数据。该命令从标准输入读取 `{"target": NODE, "facts": [...]}`。

Android 命令读取 UTF-8 布局 XML，保留层级、未匹配属性及原文范围。已注册字段的资源引用保持未解析状态。第二个命令按顺序接收单个元素的事实数组。每项包含平台、限定路径、值、可选单位和名为 `from` 的[样式来源](source-model.md)。长度使用已确认的模型单位，颜色使用 RGBA 4 字节。未知输入保留来源和原因。两个命令都依据架构验证声明片段。它们不在默认映射路径中运行，也不验证原生布局、级联、修饰符顺序或渲染。

Android 的 14 个部件颜色属性只写入对应部件的 `background`。[颜色测试](../../crates/dui-native-map/tests/android_colors.rs)列出了各属性及其作用部件。其中 13 个直接转换 RGBA，`focusedSearchResultHighlightColor` 在聚焦状态下使用 `searchResultHighlightColor`。[`textColorHighlight`](https://developer.android.com/reference/android/R.attr#textColorHighlight) 接受颜色或能解析为颜色的引用。转换器将 `selectedText` 的背景合入文本的 `when.highlight = "selection"` 样式并保留透明度。形状的纯色填充、图像、渐变、无效颜色或未解析的引用均不会写入选区颜色。视图背景和选择手柄仍接受可绘制资源。

模型将 CSS `word-spacing` 和 Flutter `painting.TextStyle.wordSpacing` 映射到 `wordSpacing`。Web 输入支持 `normal` 和带符号的长度，百分比保留为未解析值。Flutter 离线转换要求明确指定 `dp` 单位。GPUI 在处理空白后，测量行宽和定位字形时都对分词符应用间距。

矢量绘制输入同样只接受已解析的值。Android 矢量图和 Compose `VectorPath` 的描边宽度是不带单位的视口坐标，模型将其存为图形的用户单位。Flutter、Core Animation 和 SwiftUI 的描边宽度要求 `dp` 且必须为正数，因为在这些平台上 0 表示最细的线或平台默认值。`evenOdd`、`Round` 等常量以及布尔开关只按注册表条目中列出的值转换。`Shape.trim(from:to:)` 会设置两个属性，目前尚未转换。

[文字阴影模型](source-model.md#6-样式) 统一使用 `textShadow` 属性。下表的原生平台输入是提供给离线转换器的已解析值。颜色使用 RGBA 字节元组。必填字段缺失或不受支持时，整个列表保留为未解析值。

| 输入 | 值和单位 | 顺序和转换 |
| --- | --- | --- |
| [CSS `text-shadow`](https://www.w3.org/TR/css-text-decor-3/#text-shadow-property) | `none` 或逗号分隔的列表，每项包含偏移量，可选模糊半径和颜色 | 第一层在最上方，绘制时反转顺序。 |
| [`androidx.compose.ui.text.TextStyle.shadow`](https://developer.android.com/reference/kotlin/androidx/compose/ui/text/TextStyle), [`androidx.compose.ui.text.SpanStyle.shadow`](https://developer.android.com/reference/kotlin/androidx/compose/ui/text/SpanStyle) | `{offset: {x, y}, blurRadius, color}`, `px` | 单层 |
| [`painting.TextStyle.shadows`](https://api.flutter.dev/flutter/painting/TextStyle/shadows.html) | `[{offset: {dx, dy}, blurSigma, color}]`, `dp` | 按绘制顺序排列。将 `2 × blurSigma` 存为 `blur`。 |
| [`Gtk.text-shadow`](https://docs.gtk.org/gtk4/css-properties.html) | `[{x, y, blur, color}]`, `px` | `color` 可选。绘制时反转顺序。 |
| [Android `TextView`](https://developer.android.com/reference/android/widget/TextView#attr_android:shadowRadius) | `R.attr.shadowColor`、`shadowDx`、`shadowDy`、`shadowRadius` | XML 浮点数使用绘图像素。[半径为零](https://developer.android.com/reference/android/graphics/Paint#setShadowLayer(float,float,float,int)) 时清除阴影。 |
| [React Native `TextStyle`](https://reactnative.dev/docs/text-style-props#textshadowoffset) | `textShadowColor`、`textShadowOffset: {width, height}`、`textShadowRadius` | 单层。偏移量和半径都需要 `dp`。 |
| [`UIKit.NSAttributedString.Key.shadow`](https://developer.apple.com/documentation/uikit/nsshadow) | `{shadowOffset: {width, height}, shadowBlurRadius, shadowColor}`，`dp` | 使用逻辑坐标表示已解析的单层阴影。 |
| [`UIKit.UILabel`](https://developer.apple.com/documentation/uikit/uilabel/shadowcolor) | `shadowColor`、`shadowOffset: {width, height}` | 偏移量采用逻辑单位 `dp`，无模糊。显式 `null` 颜色清除阴影。 |

每条声明中的相关字段只提供一次，并使用相同的 `from`。XML 读取器仅合并同一元素内的属性，记录从第一个到最后一个相关属性的源码范围。重复或不完整的分组会在 `unresolvedStyle` 中保留各自的原始出处。颜色不带单位。转换器用 `dp` 表示已解析的 UIKit 逻辑点。模型中的 `pt` 表示排印长度。GPUI 近似绘制模糊效果，尚未确认与原生工具包逐像素一致。
