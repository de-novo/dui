English | [简体中文](../zh-CN/supported-frameworks.md) | [한국어](../ko/supported-frameworks.md)

# What dui can analyze and render

These entries describe individual workflows. A framework demo illustrates a workflow and carries no weight in [Web qualification](roadmap.md#web-qualification). All public Web APIs and features require independent [behavior evidence](platform-inventory.md#web-api). No platform has qualified for release.

This table describes `main`. For a default installation, use the [tested first capture](../../README.md#first-run) and check its reported version before choosing a development command.

Start with the result you need. For types, dui queries the project's official compiler. For a screen map, it can also observe a running app through its platform renderer. A project can use either path or both. [Architecture](architecture.md) · [Screen map contract](web-viewer.md)

| Task | Input and result | Evidence |
|---|---|---|
| Extract typed UI state | `dui scan` reads the project's TypeScript program. Rules match specific symbols and use compiler types to describe state slots, route parameters and other facts. | [Fact extractor](../../crates/dui/src/typescript/extract.rs) · [Rule checks](../../tools/check/examples/cli-cases/rules.rs) |
| Map reachable web pages | Give `dui map` a local URL (`--url`) or a static build (`--build-dir`). dui follows same-origin links in the served HTML without a browser; with `--capture`, Chromium follows the links on each rendered page and records it at the requested widths. An Angular app can use the URL path. Built Vue Router, SvelteKit, Astro and Preact fixtures exercise the static path. | [URL check](../../tools/check/examples/cli-cases/map_url.rs) · [Built app checks](../../tools/check/examples/cli-cases/frameworks.rs) |
| Inventory framework routes | In the default browserless map, SvelteKit projects evaluate the generated build route manifest and Angular projects execute their lazy router configuration, both inside dui's confined browserless worker after the project build toolchain emits the artifact. If an Angular project has `@angular/compiler`, it loads before the routes, because route files with injected guards import packages that npm ships partially compiled. `source-model.json` records exact and parameterized routes, provable source components and layout chains. Unresolvable components stay explicit, declared redirects are redirect edges shown on their target card, wildcard routes are diagnostics, and template expansion remains a placeholder until the language adapters exist. | [Route inventory adapter](../../crates/dui/src/route_inventory.rs) · [Regression tests](../../crates/dui/tests/framework_route_inventory/main.rs) |
| Find native screen declarations | `dui map` reads React Navigation and Expo Router declarations with the project's TypeScript tooling, and Flutter routes with the Dart analyzer. On macOS with Xcode it reads SwiftUI screens from the app's index store and swift-syntax ([rules](roadmap.md#swiftui-screen-discovery), experimental). Each card points to its source. This works without a device and starts with zero attempted captures. | [Discovery adapters](../../adapters/native-map) · [Upstream app checks](../../tools/check/examples/cli-cases/native.rs) |
| Preview a native component from source | `dui map` compiles a SwiftUI or Compose component with `swiftc` or `kotlinc` against a limited set of UI primitives. It stores the observed states and switches, or the reason when a call is unsupported. The viewer does not show them yet ([#2781](https://github.com/de-novo/dui/issues/2781)). A separate exporter writes a standalone HTML page. | [State recorder](../../crates/dui/src/native_map/previews/scene.rs) · [State checks](../../tools/check/examples/cli-cases/components.rs) · [HTML exporter](../../scripts/source-preview.mts) · [HTML checks](../../scripts/check-source-preview.mts) · [Map workflow](web-viewer.md#portable-source-map) |
| Capture native mobile UI | Android uses an attached device or emulator. iOS uses an installed simulator build on macOS. To show a recorded PNG on a source card, use `dui map attach`. The imported cell stays `unverified` and adds no verified coverage. If capture requires an unavailable runtime, the affected cell is reported as `unrenderable` with a reason. | [Compose emulator check](../../tools/check/examples/cli-cases/compose.rs) · [iOS simulator check](../../.github/workflows/ios-simulator.yml) · [Recording checks](../../tools/check/examples/cli-cases/native.rs) |
| Capture desktop or terminal UI | The GPUI fixture renders declared states and reports its element tree. The Electron host captures web renderer content in Chromium with optional IPC mocks. A terminal command running in a pseudoterminal produces a cell grid and PNG. | [GPUI](../../tools/check/examples/gpui-kit/capture.rs) · [Electron](../../tools/check/examples/cli-cases/electron.rs) · [Terminal](../../tools/check/examples/cli-cases/terminal.rs) |

## What library rules contribute

For example, the TypeScript rules recognize Zustand's `create` as a store and Zod's `object` as a schema. The compiler supplies types for those calls. Installing a package alone supplies no evidence that a screen uses a particular state. Inspect the rule list for exact package and symbol names. A project can add its own rules with `rulePacks`. [Built-in rules](../../rules/web.json) · [Manifest reference](../reference.md)

The experimental `@ui-sdk/core` rule pack reads `definePrimitive` state object shapes and slot `present` predicates through the project's TypeScript compiler. It plans outcomes only for a state key controlled by a compiler-resolved React state slot through `usePrimitive` options. The resolved predicate subset is a state key, its negation, or strict equality/inequality with a string, number, boolean or null literal. Other expressions stay in the facts with a stated limitation instead of a guessed state. A definition whose controlled state is not linked this way, including the `createParts` JSX shorthand today, also reports that planning limitation. The current scan reads `definePrimitive` object literals in project source, not implementation bodies inside installed UI SDK packages. UI SDK has no stable major, so its `stacks.toml` entry is experimental. [UI SDK rules](../../rules/ui-sdk.json) · [Primitive check](../../tools/check/examples/cli-cases/primitives.rs)

Web capture has a different boundary. A page can appear on the map as soon as Chromium reaches it, even when dui has no rules for its template language. Enumerating hidden routes, reading component inputs or planning typed states needs source evidence for each operation. A page behind authentication or without an incoming link may need a session or an explicit entry point. [Screen map contract](web-viewer.md)

## Compiler and host requirements

The design targets official TypeScript 7. The current CLI also accepts official stable 6.x projects through a compatibility path. Run `dui check-ts PROJECT` for the project's compiler. Every path that locates the project's compiler shares one discovery implementation. A direct `typescript` installation at a stable 7.x version is preferred. When the project keeps TypeScript 6 as the `typescript` package, dui still finds the official TypeScript 7 compiler installed under an npm alias: dependencies declared in the project's own `dependencies`, `devDependencies` or `optionalDependencies` with an `npm:typescript@…` spec are the candidates, and a candidate is accepted only when its installed package manifest declares `"name": "typescript"` at a stable 7.x version. Identity comes from the installed package, never from the alias name. More than one valid 7.x candidate fails closed with an ambiguity diagnostic, and every rejection names the candidate and the reason. Compiler provenance records the resolved package directory, so facts from an aliased install name the aliased directory. The TypeScript scan checks stable React and React DOM 18+ and Vite 7+ when installed, and Next.js 16+ for the Next host when installed. Versions of libraries used by rules can produce a diagnostic note while the scan continues. [Compiler check](../../crates/dui/src/cli.rs) · [Scan version checks](../../crates/dui/src/typescript/versions.rs)

What dui runs with the project's `node` needs Node 22.20 or newer, or 24.4 or newer: the browserless execution of a page, the router build of `dui map` and the type facts. The page worker reads `moduleRequests` of a `vm` module, which 22.20 and 24.4 added. Node 23 lacks it. The tools of the project can need more: Vite 8 names 22.12, and jsdom 31, which the page worker contains, names 22.22.2 and 24.15. With an older version the reason names the needed and the found one. [Version rule](../../crates/dui-render-browserless/src/node.rs)

For `dui check-ts PROJECT`, Rust reads installed manifests and selects the compiler without launching Node for discovery. It runs the selected package’s own `tsc --version` and checks the result against that installation. The compiler launcher may require Node. The TypeScript 6 wrapper still uses Node to verify the underlying API version. The facts, semantic, Vite and native adapters still use their Node discovery module. A missing installation returns `unsupported` without downloading a compiler. [Resolver](../../crates/dui-lang-typescript/src/discovery.rs) · [CLI tests](../../crates/dui/tests/check_ts_cli.rs)

`dui toolchains` reports installed versions of `tsc`, `rustc`, `go`, `swiftc`, `kotlinc` and `dart`. A successful probe establishes tool availability. The table above links the separate checks for extracting facts, discovering screens and rendering. Future work is tracked in the roadmap. [Toolchain probe](../../crates/dui-app/src/compiler_oracle.rs) · [Roadmap](roadmap.md)


## Language adapters (default pipeline)

Follow the [runtime contract](roadmap.md). Each platform must prove which inputs its build or running host exposes and which facts remain static.

An adapter maps:

- Layout elements onto the model's layout types
- Declared state and data slots
- Navigation (routers, links, destinations)
- Style syntax onto the model's style properties, keeping token names in a token layer. Properties are defined by on-screen meaning and cover every supported platform's style concepts, not only those all platforms share ([#1491](https://github.com/de-novo/dui/issues/1491))

See the generated [style support matrix](support-matrix.md) for current style input and renderer coverage.

Style difficulty:

- Proven source facts, inline styles, and standard CSS declarations map directly.
- On the web, CSS evidence comes only from compiled or built CSS artifacts. Source CSS is not the built sheet.
- Runtime class lists and other runtime-computed values come from executing the app's built client JS under #762. No styling library receives a parser, palette, or special case; unproven values stay unresolved.

The default adapter path must not launch a browser or emulator, and must not use a heavy renderer as a fallback that fills cards. See [Never](../en/architecture.md#never-default-path).
