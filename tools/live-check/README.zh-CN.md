[English](README.md) | 简体中文 | [한국어](README.ko.md)

# 添加预期检查

18 项预期在 `src/seen/` 下各有一个文件。例如，实现第 6 项时，替换 `line_06.rs` 中的占位实现。该项的辅助函数和测试也放在同一文件中。全部 18 个文件均已注册，无需修改列表或共享模块。

1. 在 `check` 中通过 `check.plan` 获取应用信息，用 `check.baseline(&screens)?` 获取已精确绘制的起始帧。用 `Saved` 在退出时还原文件。只向临时应用副本写入。
2. 写入前用 `Trace::new(&frame, now()?)` 开始记录。用 `check.read(&mut trace)?` 观察每次绘制，用 `check.changed` 检查精确绘制的画面是否与保存的内容相符。仅凭服务器编号或耗时无法判定。
3. 将不符合预期的条件写入 `check.verdict.wrong`，未验证的条件写入 `missing`，证据写入 `details`。无法获取证据时返回错误。对低于计划负载上限的五个发布版样本使用 `times`。测试一个必须失败的情况。
4. 构建发布版 CLI 和查看器后，从仓库根目录运行选定的检查。将 `DUI_CHROMIUM` 设为无头浏览器路径，`DUI_GPUI_WEB_DIR` 设为查看器构建目录的绝对路径。

```sh
cargo test --locked -p dui-live-check
cargo run --locked --release -p dui-live-check -- tools/live-check/plans/shadcn-admin.json --dui target/release/dui --app "$APP" --seen 6
```

省略编号则运行全部 18 项。退出码 1 包括未完成的检查。省略 `--seen` 时仅检查服务器的发送结果。
