# 变更日志 (Changelog)

[English](../../CHANGELOG.md) | [한국어](../ko/changelog.md) | 简体中文

本文件记录项目的所有重要变更。
格式基于 [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)，版本遵循 [Semantic Versioning](https://semver.org/spec/v2.0.0.html)。

## [Unreleased] — v0.0.1

- 当 `dialog` 内含另一个 `dialog`、两个 `dialog` 的画面名称相同，或样式表无法读取（`@import` 的文件不存在，或地址不是 HTTP、HTTPS）时，不再拒绝整个静态 HTML 站点。此类样式表会连同原因列为未读。`rel="STYLESHEET"` 现在与 `rel="stylesheet"` 的读取方式相同。
- 在每一帧都耗时较长的电脑上（例如没有显卡时），地图上最后几个屏幕只需更少的帧就能得到精确的画面。
- 路由中带参数的画面（如 `/orders/:id`）现在以该路由列出，不再使用组件名，`dui desktop` 也会绘制这些画面。以前保存的运行按同样方式读取，评论也会随之对应。如果同一运行中有两个画面同名，则保持原样。在浏览器查看器中为此类画面保存的值集不会出现在新路由下。
- 使用 `--server` 时，即使每隔几秒保存一次文件，或页面仍在打开，新画面也会持续出现。较早保存的画面会标为旧画面，直到最后一次保存的画面出现。
- 包含所有屏幕的已保存地图现在会记录回放从何处离开屏幕，并附上状态、步骤和元素。当卡片显示该状态时，两个查看器都将此链接标为已观测，否则在详细信息中给出状态名称。以前保存的地图按原样读取；如需补充，请重新运行 `dui expand`。
- 使用 `--server` 时，无论打开哪个画面，Next.js 应用的地图都会填满；无法编译的 Vue 文件会在最后一张正确的画面上显示其错误。
- 使用 `--server` 时，Next.js 页面会在其脚本启动之后绘制：图表会显示，点击也有效。以前，卡片会在脚本已启动和未启动的页面之间反复切换。

[Unreleased]: https://github.com/de-novo/dui/commits/main
