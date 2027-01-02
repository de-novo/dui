# dui

English | [简体中文](README.zh-CN.md) | [한국어](README.ko.md)

dui maps UI states from a build or a running local server. The web path executes built JavaScript without a browser and reads compiled CSS. A labelled static preview can appear first. GPUI draws the model. Optional captures provide separate pixel evidence.

[Roadmap](docs/en/roadmap.md) · [Supported workflows](docs/en/supported-frameworks.md) · [Changelog](CHANGELOG.md)

## Install

The [installer](scripts/install) uses curl to fetch the latest published stable release on macOS (Apple silicon or Intel) and Linux (x86_64 with glibc 2.39 or newer). It verifies the archive’s SHA-256 checksum before installing. If no release installer is available or the target is unsupported, it builds from the latest stable tag or `main` using Git and a C toolchain. The source build can download temporary Rust and Node.js 26 tools. Set `DUI_INSTALL_DIR` to override `~/.local/bin`.

```sh
curl -fsSL https://dui.sh/install | sh
```

Keep Node.js 26 on `PATH` for `dui map .` on web projects. The installer removes its temporary toolchains when it finishes.

The installer embeds the GPUI WebAssembly viewer for `dui open --no-open`. For source builds, it can add the `wasm32-unknown-unknown` target to the active Rust toolchain with rustup and build a temporary copy of Trunk 0.22.2. To reuse an existing bundle, point `DUI_GPUI_WEB_DIR` at a [local build](docs/en/render-gpui.md#serve-a-saved-run). For a viewer without source editing, run `DUI_VIEWER_ONLY=1 sh scripts/install` from a checkout.

<a id="first-run"></a>

## Map a project

Start in a Vite project with dependencies installed, such as the [toggle fixture](fixtures/toggle). Build the client first so dui can read compiled CSS and execute the app. Run these commands from the project root.

<!-- quickstart:first-run -->
```sh
dui --version
dui map .
dui open --no-open
```

`dui map` saves a screen map without launching a browser. The viewer command prints a local URL. Open it to inspect the map and press Ctrl+C in the terminal to stop the server. For an existing static build, specify the output directory.

<!-- quickstart:static -->
```sh
dui map . --build-dir dist
```

Use `dui check-ts .` to check the project compiler and `dui scan .` to inspect compiler facts. To follow a running development server, see [local viewer](docs/en/web-viewer.md#local-viewer).

<a id="first-capture"></a>

## Optional pixel verification

Install Chrome or Chromium for capture. In `dui.json`, set a readiness selector that matches your screen when loaded.

<!-- quickstart:manifest -->
```json
{ "readySelector": "main h1" }
```

Run `dui map . --capture` to capture planned screens or `dui run . dui.json` for an explicit scenario. If capture exits with code 5, inspect `report.json` in the returned output directory.

[Capture settings and CLI/MCP reference](docs/reference.md) · [npmgraph example](examples/npmgraph/README.md) · [Architecture](docs/en/architecture.md) · [Contributing](CONTRIBUTING.md)

## License

Open-Core:

- Core (`ee/` excluded): [Apache License 2.0](LICENSE) — CLI, MCP server, local SQLite storage, web viewer, and local GPUI desktop viewer.
- Enterprise (`ee/`): [dui Enterprise License](ee/LICENSE) — commercial team and enterprise features (audit logs, SSO/RBAC, remote team sync). See [ee/README.md](ee/README.md).
