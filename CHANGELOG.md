# Changelog

English | [한국어](docs/ko/changelog.md) | [简体中文](docs/zh-CN/changelog.md)

All notable changes to this project will be documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased] — v0.0.1

- Static HTML sites are no longer refused when a `dialog` contains another `dialog`, when two dialogs would get the same screen name, or when a stylesheet cannot be read (a missing `@import`, an address that is not HTTP or HTTPS). Such stylesheets are listed as unread with their reason. `rel="STYLESHEET"` is now read like `rel="stylesheet"`.
- With `--server`, a run that dui cannot follow no longer stays silent. When dui finds no entry file in the project, or the project folder is gone, every card gives that reason, and the run list promises no current page.
- On a computer where each frame takes long, for example without a graphics card, the last screens of a map get their exact pictures after fewer frames.
- Screens with a parameter in their route, such as `/orders/:id`, are now listed under that route instead of their component name, and `dui desktop` draws them. Runs stored earlier are read the same way, and their comments follow. If two screens of a run share the name, it stays as it was. Value sets saved for such a screen in the browser viewer are not listed under the new route.
- With `--server`, new pictures keep coming while a file is saved every few seconds, also while the page is still opening. A picture of an older save is marked as old until the last one is there.
- A saved map of all screens now keeps where a replay left a screen, with the state, the step and the element. Both viewers show such a link as observed when the card shows that state, and otherwise name the state in the details. Maps saved earlier are read as before; run `dui expand` again to add it.
- With `--server`, the map of a Next.js app fills while any screen is open, and a Vue file that does not compile is named over the last good picture.
- With `--server`, a Next.js page is drawn after its scripts have started: its charts are there and a click works. Before, the card changed again and again between the page with and without them.
- With a running server, a page whose scripts wait for a size, such as one with a chart, now shows on its first opening as soon as it ran once, labelled as not final. The complete picture takes its place, or the label names the reason why there is none.

[Unreleased]: https://github.com/de-novo/dui/commits/main
