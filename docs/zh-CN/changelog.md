# 变更日志 (Changelog)

[English](../../CHANGELOG.md) | [한국어](../ko/changelog.md) | 简体中文

本文件记录项目的所有重要变更。
格式基于 [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)，版本遵循 [Semantic Versioning](https://semver.org/spec/v2.0.0.html)。

## [Unreleased] — v0.0.1

- 当 `dialog` 内含另一个 `dialog`、两个 `dialog` 的画面名称相同，或样式表无法读取（`@import` 的文件不存在，或地址不是 HTTP、HTTPS）时，不再拒绝整个静态 HTML 站点。此类样式表会连同原因列为未读。`rel="STYLESHEET"` 现在与 `rel="stylesheet"` 的读取方式相同。
- 在每一帧都耗时较长的电脑上（例如没有显卡时），地图上最后几个屏幕只需更少的帧就能得到精确的画面。

[Unreleased]: https://github.com/de-novo/dui/commits/main
