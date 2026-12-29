# Changelog

English | [한국어](docs/ko/changelog.md) | [简体中文](docs/zh-CN/changelog.md)

All notable changes to this project will be documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased] — v0.0.1

- Static HTML sites are no longer refused when a `dialog` contains another `dialog`, when two dialogs would get the same screen name, or when a stylesheet cannot be read (a missing `@import`, an address that is not HTTP or HTTPS). Such stylesheets are listed as unread with their reason. `rel="STYLESHEET"` is now read like `rel="stylesheet"`.
- On a computer where each frame takes long, for example without a graphics card, the last screens of a map get their exact pictures after fewer frames.

[Unreleased]: https://github.com/de-novo/dui/commits/main
