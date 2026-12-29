# 변경 이력 (Changelog)

[English](../../CHANGELOG.md) | 한국어 | [简体中文](../zh-CN/changelog.md)

이 프로젝트의 주요 변경 사항을 기록합니다.
형식은 [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)를 따르며, 버전은 [Semantic Versioning](https://semver.org/spec/v2.0.0.html)을 준수합니다.

## [Unreleased] — v0.0.1

- `dialog` 안에 다른 `dialog`가 있거나, 두 `dialog`의 화면 이름이 같아지거나, 읽을 수 없는 스타일시트(없는 파일의 `@import`, HTTP·HTTPS가 아닌 주소)가 있어도 정적 HTML 사이트를 더 이상 거부하지 않습니다. 그런 스타일시트는 이유와 함께 읽지 못한 것으로 표시합니다. `rel="STYLESHEET"`도 `rel="stylesheet"`와 똑같이 읽습니다.

[Unreleased]: https://github.com/de-novo/dui/commits/main
