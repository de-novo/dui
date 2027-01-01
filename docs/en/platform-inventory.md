English | [简体中文](../zh-CN/platform-inventory.md) | [한국어](../ko/platform-inventory.md)

# Platform inventory

[Flutter mobile audit](flutter-audit.md) · [React Native mobile UI](react-native-ui.md) · [iOS UI](ios-ui.md) · [Android UI](android-ui.md) · [Mobile demo candidates](mobile-demos.md) · [First mobile comparisons](mobile-comparison.md)

The [iOS panel review](ios-controls.md#panels) distinguishes 7 measured kinds with remaining gaps from 5 kinds without a base appearance.

[Reference inputs](../../scripts/platforms/sources.json) define the collection scope independently of demo usage. The optional snapshot step needs Python 3.10+, Xcode SDK 26.5, GPUI 0.3.0 in the Cargo cache, JDK 17 (`javap`) and `androidx.compose.material3:material3-android:1.5.0` in the Gradle cache. It skips existing inputs. Use a fresh directory to refresh moving references. Keep SDK data local.

The Node platform tools use the WebAssembly build of `dui-native-map`. Install the Rust target once and run `npm run build:native-map` from the repository root before first use and after changing the converters.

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

Run the first command to check measured Cupertino colors. Add `--write` to update the table. The second command regenerates route samples from a Flutter host recording. The third does the same for scroll physics. Omit `TAKEN.json` to collect it using `DUI_FLUTTER`. The last two run that host and compare its controls and style cases with their records. Add `--write` to record them.

```sh
cargo run --locked -p dui-native-map --example flutter-records -- cupertino
cargo run --locked -p dui-native-map --example flutter-records -- routes TAKEN.json
cargo run --locked -p dui-native-map --example flutter-records -- physics TAKEN.json
cargo run --locked -p dui-native-map --example flutter-records -- controls
cargo run --locked -p dui-native-map --example flutter-records -- controls --styles
```

Rust selects the rule files and checks surrounding facts. `context-proof.mts` binds the live converters and Node file APIs. The Wasm build has no filesystem or module loader. Only an exact `--write` argument enables surrounding fixture updates.

The [GTK look tools](../../crates/dui-native-map/examples/look/gtk) in Rust generate the palettes, marks, window frames, title bars, tooltips, menus, popovers, dialogs, calendars, color and font choosers, keyboard shortcuts, lists, grids, tables and trees for both GTK themes. The same registry builds buttons, choices, text fields, panes, sliders and progress indicators. The tools check paint and text colors against the recorded scenes in order. Run `cargo run -p dui-native-map --example gtk-looks -- adwaita` and `cargo run -p dui-native-map --example gtk-looks -- gtk` to compare both tables without recording new observations.

The [platform converter tests](../../crates/dui-native-map/examples/platforms/convert.rs) run a [Rust check](../../crates/dui-native-map/examples/native-input-coverage/main.rs) for every native input linked from `modelProperties[].sourceInputs`. It sends each spelling, including aliases, through `convertElements` with and without just that fact. A passing example changes the final value of a declared property on the same part and state, with a resolved value that the v1 reader accepts. Fixed fallback constants such as border-box sizing alone do not count. This checks that at least one value reaches the model. Other values, other destinations and pixel accuracy need separate tests.

The check reuses the [sample builder](../../crates/dui-native-map/examples/samples/mod.rs). For a group or conditional input that needs more context, add one ordered array of facts per line in [compound-inputs.jsonl](../../crates/dui-native-map/examples/native-input-coverage/compound-inputs.jsonl). Each fact names its full `input` and supplies its SDK value and any required unit or context. The check removes one fact at a time and retains its neighbors in order. An incomplete group can be unresolved in the removal control.

The catalog reads the [matrix](../../rules/support-matrix.v1.json) for every spelling’s model destinations, including mirrored writes and additional properties specific to an alias. It checks that the registered writes appear there. Apple font metrics and trait measurements contribute source hashes without adding SDK names.

If a registered or assessed name is missing from the SDK snapshots, the command still fails. It puts diagnostic tables under `target/platforms/incomplete/` and lists missing names in `missing.txt`. The binding table includes all declared routes. Only observed declarations enter the candidate catalog and crosswalk. A missing name does not create a candidate or a renderer result.

The offline step combines Webref and Chromium data with SDK snapshots. It writes source hashes, a candidate catalog and a [binding](../../rules/input/native.v1.json) report. Candidates include methods, overloads and nonvisual APIs. Coverage is partial. The Apple inputs cover four modules each, using public symbol graphs for iOS and declaration scanning for macOS. Compose covers nine modules. Qt and WinUI include type indexes and selected base members. A missing name is inconclusive. Markup, annotations and SDK changes can affect extraction.

`unchecked` means no assessment. `unmapped` identifies a measured CSS gap. `unconverted:<reason>` marks an assessed native input that stays unconverted for the [reason](#assessed-gaps) the registry records. `converter-inert` marks an input whose accepted constants draw nothing. `converter-value` marks a constant or constructor that converts inside another input, such as a named color. A native binding accepts only the indicated value shape. Renderer fractions count [existing model test cells](support-matrix.md) for each concept. Empty cells have no recorded tests. These counts do not measure source execution or pixel fidelity.

Use one dui style property per row in `concepts.csv`. Input columns list recorded paths, including indirect CSS effects. Renderer columns count supported test cases over registered cases. A blank means no record. Use `concept-inputs.csv` to trace each link to a declaration. A candidate may affect several properties. Its ID hashes platform, kind, path, declaration identity and source file, so changes to these fields require review. Group implementation issues by shared model concept. Keep unchecked candidates separate until evidence establishes a link.

<a id="web-api"></a>

## Web API inventory and behavior

Start at the repository root. Fetch the two [pinned public inputs](../../scripts/platforms/reference/web-inputs.v1.json) once. Keep them local. The [Rust audit](../../tools/check/src/web_api/mod.rs) runs offline with cached dependencies and rejects altered files or a reused output directory. It never reads demo results.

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

`sources.json` lists Webref file hashes. `inventory.jsonl` preserves source paths and JSON pointers for specifications, test paths, IDL signatures, CSS, elements, events, definitions, algorithms and compatibility records. `window.json` links each Window property to its declarations, including overloads, partial interfaces, mixins, aliases and [implicit collection methods](https://webidl.spec.whatwg.org/#es-iterable). `cases.json` links [behavior IDs](../../fixtures/web-api/cases.json) to zero-based positions in `window.json`. `summary.json` flags missing crawls and test paths. These overlapping counts cannot be added into a coverage denominator.

Use `realms.jsonl` to trace a declaration through partial definitions and mixins to its host and [global interface](https://webidl.spec.whatwg.org/#Global). Inspect the [exposure set](https://webidl.spec.whatwg.org/#Exposed), `SecureContext` and `CrossOriginIsolated` separately for each path. A null global, missing receiver or conflicting condition remains unresolved. The `realms` section of `summary.json` lists conflicts and reconciles the source links in `window.json`. Only Window has runtime observations in this fixture.

Read `globals.jsonl` for the property checks each environment still needs. A row identifies a global, receiver, placement and property. Follow `paths` back to `realms.jsonl` and the source records for each declaration, overload and inclusion. Keep their exposure and context conditions separate. `windowProbe` links a matching Window location to its existing index. A null index supplies no Window observation. See `realms.byGlobal` in `summary.json` for the counts, including unresolved paths.

The pinned command above produces 31,065 locations in 10 environments, including 11,167 on Window. Of 19,898 checks outside Window, 607 have no matching Window location. They represent 388 distinct locations when grouped across globals. Check individual members even on shared interfaces. For example, `FileSystemFileHandle.createSyncAccessHandle` and `MediaSource.handle` need a dedicated worker.

Inspect `derivedReceivers` on instance rows for inherited [unforgeable properties](https://webidl.spec.whatwg.org/#LegacyUnforgeable). These 206 additional checks need a specific instance, including 100 outside Window and 52 requiring a secure context. `originWindowProbe` identifies the declaring location only. Acquiring the derived instance and checking its own descriptor remain separate work. These counts do not establish runtime behavior or a support denominator.

Run this check on the pinned index to find the two worker members on shared interfaces. The last column gives the zero-based row in `realms.jsonl`. Expect `FileSystemFileHandle` at 8417 and `MediaSource` at 13245, both on the prototype. Review the 18 conflicting paths in `realms.constraints` separately.

```sh
jq -r 'select(.global == "DedicatedWorkerGlobalScope" and .windowProbe == null and
  (.name == "createSyncAccessHandle" or .name == "handle")) |
  [.receiver, .name, .place, .paths[0].realmRow] | @tsv' "$base/index/globals.jsonl"
```

To compare specification directories with Web Platform Tests, obtain the [pinned manifest](../../scripts/platforms/reference/web-platform-tests.v1.json). The offline command verifies the decoded JSON digest and reads metadata only.

```sh
wpt=ca6f678db45f6b493e1e3df506a1998c00ec84ea
curl -fsSL "https://github.com/web-platform-tests/wpt/releases/download/merge_pr_66729/MANIFEST-$wpt.json.gz" -o "$base/manifest.json.gz"
echo "2354b43b0295bcebd3a222b8d3133a76a66a9c3eff1584c208a469e5fb1c13ee  $base/manifest.json.gz" | shasum -a 256 -c -
gzip -dc "$base/manifest.json.gz" > "$base/manifest.json"
cargo run --locked -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/wpt" --wpt "$base/manifest.json"
```

`wpt-sources.jsonl` preserves the source path, Git object ID, item type, ordered URLs and the specification IDs that include or exclude that file. Match entire directory components, apply exclusions per specification and retain files without a match. Generated variants and query strings identify distinct items. Support files and reference edges add no test items. `wpt-summary.json` records the counts, unlinked items, missing paths and other repositories. Its association digest hashes sorted, distinct UTF-8 records of `spec ID`, type, source and root-relative URL separated by NUL and terminated by LF. These links establish neither applicability nor a test result.

To execute the [reviewed Window selection](../../scripts/platforms/reference/web-window-tests.v1.json), keep `base` and `wpt` from the preceding commands. Fetch the harness and 11 URL parameter tests into a local directory with `curl` and `jq`. The [Rust replay](../../tools/check/src/web_api/wpt/replay.rs) runs offline with cached dependencies and Node on `PATH`. It checks the files and manifest routes, then runs `dui map` and `dui expand --execute` at 390×844 and 1440×920. Build `dui` and `dui-check` together with the same Cargo target and profile. The checker uses the CLI next to its own executable. Each expansion runs with its execution and resource caches disabled.

```sh
plan=scripts/platforms/reference/web-window-tests.v1.json
for file in resources/testharness.js $(jq -r '.tests | keys[]' "$plan"); do
  curl -fsSL --create-dirs "https://raw.githubusercontent.com/web-platform-tests/wpt/$wpt/$file" -o "$base/wpt-input/$file" || exit 1
done
npm ci --no-audit --no-fund
cargo build --locked -p dui -p dui-check
cargo run --locked --offline -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/wpt-window" --wpt "$base/manifest.json" --run-window "$base/wpt-input"
```

Read `wpt-window.json` for the CLI version and hash, inputs, host, viewports and subtest results. The harness must finish and report the 98 expected subtests at each size. The CLI must report an agreeing second execution with no verification warning. The saved report, its metrics and the CLI summary must agree. Check the model for the same URL, served directory and deterministic inputs. Any unexpected execution diagnostic invalidates the run. Duplicate JSON keys invalidate the evidence. The ordered names, statuses and diagnostics in the execution tree must match the materialized model. A failing subtest or inconclusive run returns a nonzero exit code. Inspect the corresponding artifact directory before retrying in a fresh directory. The metadata count in `wpt-summary.json` stays at zero executions. Window results alone cannot qualify an API.

Run the 11 [dedicated worker routes](https://github.com/de-novo/dui/issues/2078) separately with the same pinned input. Each fresh page starts a local classic worker. It loads the verified harness and test script with `importScripts`. The page waits for `fetch_tests_from_worker` and records the messages it receives.

```sh
cargo run --locked --offline -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/wpt-worker" --wpt "$base/manifest.json" --run-worker "$base/wpt-input"
```

Inspect `wpt-worker.json` for the 98 expected subtests at each size. The [Rust verifier](../../tools/check/src/web_api/wpt/replay/worker.rs) checks the staged application, project, script hashes and import order. It requires one worker and an exact match between message counts, the ordered transcript, the execution tree and the materialized model. A missing or late message, unverified route, failure or inconclusive run prevents a clean exit. The harness also checks for `SharedWorker`. Its absence remains in `missingBrowserApis`. This selection exercises dedicated workers only. Keep the Window report and other globals separate.

`params.pair-realm` exercises inner sequences of lengths 0, 1, 2 and 3. For invalid lengths, compare the exception name, constructor, prototype and `instanceof` result against the page's `TypeError`. Check the valid sequence independently. `url.opaque-query` records the path before and after deleting the last query entry and the resulting URL, with and without a fragment. Use the [URL Standard](https://url.spec.whatwg.org/#urlsearchparams) to investigate engine differences. A majority vote cannot decide conformance.

To exercise a build, install the toolchain and project dependencies. `--fixture` builds the [Rust fixture](../../fixtures/web-api/src/lib.rs) to WebAssembly with generated host bindings. Only `--capture` launches Chromium. Set `DUI_CHROMIUM` to the executable if needed. The command compares a reference capture with the same build through `dui map` and `dui expand --execute`. A static fallback cannot supply observations.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
npm ci
cargo build --locked -p dui
cargo run --locked -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/fixture" --fixture
cargo run --locked -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/chromium" --capture
```

To replay an independent engine such as WebKit or Gecko, use a clean browser context with local request interception. Serve only the files from `fixture/app` at `https://dui.invalid/` with `/` mapped to `index.html`. Block all other requests. After the load event and its microtasks, collect all `body > div` text in document order starting at `DUI_00000_`. An earlier snapshot can still contain unfinished cases. Save `$base/reference.json` as one object with `version` set to `1`, `browser` containing the engine and version, `origin` set to `https://dui.invalid/`, `assets` copied from `fixture/assets.json` after checking the file hashes, and `cells` containing one object per width. Each cell needs `width`, `height`, an `errors` array and the unmodified `fragments` array. Use a new output directory for each run. A changed build, page error, missing case or inconsistent viewport invalidates the replay.

Use a versioned name such as `WebKit 27.2`. Duplicate JSON keys at any depth invalidate the evidence, including keys in reconstructed fragments. If a prerequisite returns an invalid primitive, record its value. A missing or throwing scheduler marks the affected cases and preserves independent observations. Incomplete output invalidates the run.

`comparison.json` identifies the builds and reports gaps. `comparison-<width>.json` retains both observations. Descriptor pairs list the reference first, then dui. `F` means function, `D` data, `G` getter, `B` getter and setter, `S` setter only, `M` missing property, `R` missing receiver and `E` inspection error. Compare behavior independently, including results, exceptions and event order. Equal missing values still need investigation.

Constructor overloads link to the same interface object. An exposed callback interface contributes its object and static constants. The operation invoked on a supplied callback has no corresponding prototype method. The Rust fixture records `undefined`, `null` and `false` separately. A missing method marks affected cases `unavailable` and leaves independent observations intact.

The report records the dui binary digest, engine version, operating system, architecture and the versions of Node on PATH, V8, Rust and wasm-bindgen. Both runs must observe the same origin, including the port used for a local capture. Keep environments separate. Changing the host may change API exposure even with identical inputs. `descriptorDifferences` counts unequal codes. `descriptorInconclusiveEqual` counts identical missing, setter-only or unreadable observations.

```sh
cargo run --locked -p dui-check -- web-api "$base/ed" "$base/package/data.json" "$base/replay" --reference "$base/reference.json"
```

Exit success means the requested measurement completed. The [release gate](roadmap.md#release-gate) stays blocked. `supportDenominator` remains `null` until [#2047](https://github.com/de-novo/dui/issues/2047) reconciles all contexts, extensions, conditions and applicable [Web Platform Tests](https://web-platform-tests.org/). Window observations leave workers, permissions, device effects, rendering and many other cases unverified. This audit cannot promote a support row.

## Compare the catalog with released SDKs

The [pinned sources](../../scripts/platforms/reference/pins.json) list the version, scope, file name, origin and SHA-256 digest for each input. This optional audit leaves the product path unchanged. Keep SDK material and generated files local. Collect the catalog snapshots first. Place the additional release archives listed in the manifest in `target/sdk-releases` under the indicated names. GPUI uses the catalog copy of `style.rs`. Android also uses the matching source archive for XML references.

Use Xcode with both 26.5 SDKs for the symbol graphs. Use Flutter 3.50.4 with Dart 3.14.4 and point `DART_PACKAGES` to the package configuration of a separate Dart package with `analyzer` 14.8.0. The collector uses JDK 21 and the local `kotlin-compiler-embeddable` and `kotlin-stdlib` 2.5.0 JARs. It reads declarations without loading the SDK classes. Use a fresh output directory for each run.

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

`declarations.jsonl` retains the original owner, identity, release, classification and reason. Follow `catalogIds` to `candidates.jsonl`, input keys to `binding-details.json` and model destinations to `model.json`. The inverse index is `by-property.json`. `web-grammar.json` records value references, unit families and unresolved or ambiguous terms. `android-xml-links.json` preserves documentation links, including ambiguous and missing endpoints. A reference to an attribute alone establishes no conversion.

The Swift records separate parameter and return types, generic constraints and availability. Dart records explicit types and argument forms. GTK records C symbols and the two sides of an accessor relationship. Use `relatedDeclarations` to inspect unambiguous references within one platform, including constructor fields, property identifiers and owners. A link does not transfer conversion or rendering evidence. The audit leaves duplicate Dart signatures and ambiguous QML exports unmatched.

For Android and Compose, follow a JVM member to its declaring type by archive and binary name. The catalog keeps a JVM `descriptor` separate from a Kotlin source `signature`. A nested class keeps its `$` separator. A type variable or an ambiguous nested name can leave the descriptor absent. Compose records class and file-facade metadata in `declaringClass` and synthetic, bridge and enum markers in `abiFlags`. A public JVM method alone cannot establish Kotlin source access. The source comparison requires public Kotlin metadata and a matching source shape.

`summary.json` separates unmatched catalog records, unclassified SDK declarations and potential style inputs. The six observations are official declaration, model value, source conversion, GPUI rendering, direct match with the same platform and regression test. A compiled CSS pair tests the source path. A native sample starts with an already resolved fact. A matching renderer example cannot establish that an API produced that value. Partial and unknown observations never count as confirmed. `completeStyleCount` stays null until all relevant inputs, values, units, conditions, inheritance and combinations are reviewed. `registered.json` reports only registered inputs and model examples. The two inventories overlap and their counts must stay separate.

## SDK declarations and availability

- Android SDK 37.1 exposes [`TextView.setMinimumFontMetrics`](https://developer.android.com/reference/android/widget/TextView#setMinimumFontMetrics(android.graphics.Paint.FontMetrics)) as a method taking `Paint.FontMetrics`. The catalog keeps the method signature separate from XML attributes.
- The [Material 3 property](https://developer.android.com/reference/kotlin/androidx/compose/material3/package-summary#LocalMinimumInteractiveComponentEnforcement) `LocalMinimumInteractiveComponentEnforcement` is absent from `current.txt`. The 1.5.0 archive still emits a public getter in `InteractiveComponentSizeKt` with a deprecation warning. The snapshot checks Kotlin metadata and the catalog checks the documented source file and symbol. It stays `unconverted:surroundings`.
- In Flutter 3.50.4, `CircularProgressIndicator` and `LinearProgressIndicator` inherit `color` and `valueColor` from `material.ProgressIndicator`. Each inherited link must resolve to a unique indexed property. The four receiver spellings remain distinct.
- On macOS the AppKit and SwiftUI symbol graphs supplement declaration scans. They include imported Objective-C methods (`NSView.addConstraint(_:)` and `addConstraints(_:)`) and extensions on other modules’ types (`NSAttributedString.Key.superscript` in `AppKit@Foundation` and `View.alternatingRowBackgrounds(_:)` in `SwiftUI@SwiftUICore`).

Swift 6.3.3 type checking with SDK 26.5 rejects the following former inputs. Each is excluded from binding and linked-input counts. Only the actual declarations count. This establishes no additional rendering coverage.

| Unavailable input | Reason | Live declaration |
|---|---|---|
| `iOS/SwiftUI.View.alternatingRowBackgrounds(_:)` | Unavailable on iOS, introduced in macOS 14 | `macOS/SwiftUI.View.alternatingRowBackgrounds(_:)` |
| `iOS/UIKit.NSParagraphStyle.addTabStop(_:)` | The immutable type has no insertion method | `iOS/UIKit.NSMutableParagraphStyle.addTabStop(_:)` |
| `iOS/UIKit.NSParagraphStyle.removeTabStop(_:)` | The immutable type has no removal method | `iOS/UIKit.NSMutableParagraphStyle.removeTabStop(_:)` |

## What the comparisons establish

Source links, layout comparisons and picture comparisons answer different questions. The [support matrix](support-matrix.md#source-platforms) counts distinct input spellings and model properties separately. A successful removal comparison establishes one conversion for that spelling. A host picture of a model value cannot establish that every input linked to the value draws correctly.

- [Qt Quick](../../.github/pr-evidence/qt-quick-layers/README.md) matched 112 base and omission pairs on Metal across 21 of 29 registered inputs. The cases distinguish per-draw opacity from a clipped layer, including rotated content. Twelve 2× software references have incomplete pixels. Custom source rectangles and effects remain outside this comparison.
- [Built CSS](../../.github/pr-evidence/web-decoration-thickness/README.md) produced identical underline masks in Chrome and GPUI for 24 page pairs covering `auto`, `from-font` and controls. The comparison uses the listed system fonts and horizontal lines. Whole-page RGB values can differ at glyph edges.
- [React Native](../../.github/pr-evidence/react-native-layout/README.md) matched Yoga geometry for 136 trees with 548 boxes across two viewport sizes. The 41 removed style keys each changed geometry. These results cover the recorded trees only. Stretch with an aspect ratio, absolute percentage sizes, relative offsets in reversed flex layouts and flex minimum sizes remain open. Yoga supplies no paint reference.

## Offline conversion

```sh
node scripts/platforms/android.mjs res/layout/main.xml < res/layout/main.xml
node adapters/native-map/offline-styles.mts < facts.json
```

The Android command reads UTF-8 layout XML and retains hierarchy, unmatched attributes and literal source ranges. Resource references for registered fields stay unresolved. The second command accepts one element’s ordered facts. Each fact provides platform, qualified path, value, optional unit and a [style source](source-model.md) named `from`. Supply lengths with proven model units and colors as four RGBA bytes. Unknown inputs retain their source and reason. Both commands validate declaration fragments against the schema. They do not run on the default map path or establish native layout, cascade or rendering.

In declaration order the later declaration of a property wins. A later fact that cannot be read still replaces the earlier value: the property gets the model's `unresolved` value instead of keeping the stale one. An entry marked `assigns` is a plain property assignment, so a later fact of that input also removes what an earlier one wrote, even when the later constant writes nothing, as for WinUI `Visible` after `Collapsed` or Qt `clip: false` after `clip: true`. Compose `Modifier` functions and SwiftUI view modifiers are marked `modifier`, because they wrap one another instead of replacing one another: repeated padding adds up, the outer size constraint wins and transforms compose. When two modifier calls set one property, every declaration of it stays unresolved, except for equal keywords and for the Compose chains that [one element can express](#android-and-compose-values). The order of size and padding modifiers decides `boxSizing` (entries marked `box`). Compose lists modifiers from the outside in and SwiftUI from the inside out. A size outside every padding sizes the border box, padding outside every size adds to a content box, and an interleaved order leaves `boxSizing` unresolved.

The model maps CSS `word-spacing` and Flutter `painting.TextStyle.wordSpacing` to `wordSpacing`. Web inputs accept `normal` and signed lengths. Percentages remain unresolved. The offline Flutter converter requires an explicit `dp` unit. GPUI applies the adjustment to word separators after whitespace processing, both when measuring lines and when positioning glyphs.

Vector paint inputs take resolved values too. Android vector drawables and Compose `VectorPath` give stroke widths in viewport units without a unit, which the model stores as the drawing's user units. Flutter, Core Animation and SwiftUI stroke widths require `dp` and must be positive, because zero means a hairline or platform default there. Constants such as `evenOdd`, `Round` or a Boolean switch convert only through the values listed in the registry entry. `Shape.trim(from:to:)` writes `pathTrimStart` and `pathTrimEnd`.

The [text shadow model](source-model.md#6-style) uses one `textShadow` property. The native rows below describe resolved facts for the offline converter. Each color is an RGBA byte tuple. A missing or unsupported required field leaves the whole list unresolved.

| Input | Value and unit | Order and conversion |
| --- | --- | --- |
| [CSS `text-shadow`](https://www.w3.org/TR/css-text-decor-3/#text-shadow-property) | `none` or a comma-separated list of offsets, optional blur and optional color | First shadow on top. Reverse for painting. |
| [`androidx.compose.ui.text.TextStyle.shadow`](https://developer.android.com/reference/kotlin/androidx/compose/ui/text/TextStyle), [`androidx.compose.ui.text.SpanStyle.shadow`](https://developer.android.com/reference/kotlin/androidx/compose/ui/text/SpanStyle) | `{offset: {x, y}, blurRadius, color}`, `px` | One layer |
| [`painting.TextStyle.shadows`](https://api.flutter.dev/flutter/painting/TextStyle/shadows.html) | `[{offset: {dx, dy}, blurSigma, color}]`, `dp` | Paint order. Store `2 × blurSigma` as `blur`. |
| [`Gtk.text-shadow`](https://docs.gtk.org/gtk4/css-properties.html) | `[{x, y, blur, color}]`, `px` | Optional `color`. Reverse for painting. |
| [Android `TextView`](https://developer.android.com/reference/android/widget/TextView#attr_android:shadowRadius) | `R.attr.shadowColor`, `shadowDx`, `shadowDy`, `shadowRadius` | Raw XML floats use drawing pixels. A [zero radius](https://developer.android.com/reference/android/graphics/Paint#setShadowLayer(float,float,float,int)) clears the effect. |
| [React Native `TextStyle`](https://reactnative.dev/docs/text-style-props#textshadowoffset) | `textShadowColor`, `textShadowOffset: {width, height}`, `textShadowRadius` | One layer. Offsets and radius require `dp`. |
| [`UIKit.NSAttributedString.Key.shadow`](https://developer.apple.com/documentation/uikit/nsshadow) | `{shadowOffset: {width, height}, shadowBlurRadius, shadowColor}`, `dp` | One resolved layer in logical coordinates. |
| [`UIKit.UILabel`](https://developer.apple.com/documentation/uikit/uilabel/shadowcolor) | `shadowColor`, `shadowOffset: {width, height}` | Logical offsets in `dp`, no blur. Explicit `null` color clears the effect. |

Supply related fields once per declaration with the same `from`. The XML reader groups attributes only within one element and records the source range from the first through the last contributing attribute. Duplicate or incomplete groups retain their original sources in `unresolvedStyle`. Provide colors without a unit. The converter uses `dp` for resolved UIKit logical points. The model's `pt` represents a typographic length. The GPUI blur is approximate and does not establish pixel parity with a native toolkit.

### Compare GPUI Style with native GPUI

The opt-in [GPUI Style check](../../adapters/render-gpui/tools/draw-models/examples/gpui-style/main.rs) runs two paths from the [same resolved fields](../../adapters/render-gpui/tools/draw-models/examples/gpui-style/scene.rs). The [reference](../../adapters/render-gpui/tools/draw-models/examples/gpui-style/native.rs) builds GPUI 0.3.0 divs, records their child bounds at prepaint and captures the native headless renderer. It uses neither the source model nor dui layout or painting. The other path sends the fields to `scripts/platforms/convert.mjs`, then runs the normal `draw-models` validation, layout and GPUI paint. The two paths share the toolkit's GPU backend. This comparison checks conversion and drawing decisions above it.

On macOS, after building the native converter as above, run from the repository root with a working headless GPU renderer.

```sh
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml \
  --target-dir adapters/render-gpui/target --bin draw-models --example gpui-style
adapters/render-gpui/target/debug/examples/gpui-style
```

Under `target/gpui-style` each viewport has the source facts, models, native and dui pictures, bounds and `scores.tsv`. Each removal must change both pictures. The check fails on an unresolved or refused style, different prepaint bounds, or any RGB channel or alpha differing by more than 2. It also records exact channel differences and fractional layout differences before snapping. A native capture failure stops the run. Neither path is used on startup.

GPUI's default display is block even if a flex direction is specified. A display declaration supplies the inherited device-pixel rounding rule. Border widths alone reserve space with transparent ink. GPUI paints the background and border independently, so the antialiased edge of an opaque round border can still show the background underneath. The `foregroundLayers: border` value preserves that coverage and puts the border above content that reaches into it. The `per-draw` rule applies opacity separately to overlapping draws.

Run the same example with `--overlap` to write the [overlap comparison](../../.github/pr-evidence/gpui-style-overlap/README.md) to `target/gpui-style-overlap`. It compares the base scene and 19 single-field removals at each size. An in-flow frame paints its border after its children and before a later overlapping sibling. The second row exercises both a translucent stacking context and, with opacity removed, ordinary positioned content. The two paths use GPUI's resolved `Relative` default when a position is removed. The source records that fallback separately from the `Absolute` declaration. Producers must supply relative positioning where it affects an inset, a containing block or sibling order.

The three overflow frames distinguish the rectangular masks used by GPUI 0.3.0. A non-visible horizontal overflow alone excludes the painted top and bottom edges. A non-visible vertical overflow alone excludes the painted left and right edges. When both axes clip, all four painted edges are excluded. An unpainted border still takes layout space. The last row tests min/max dimensions, flex basis and shrink under width pressure.

The [host ledger](../../adapters/render-gpui/fixtures/platform-verdicts.json) credits GPUI Style only for `style.foregroundLayers=border`. Removing the border's width or color changes the picture but cannot establish paint order. The [recorded comparison](../../rules/controls/measured/gpui-style.v1.json) traces the value to `Style.border_widths` and drops just that one declaration from the overlap frame's model. The child then covers 204 border pixels at each size. The later sibling still covers 576 pixels, which show the border when the sibling's background is removed. The model's layout and prepaint bounds stay fixed when order alone changes.

To refresh the record on Linux (WGPU) or macOS (Metal), run the first command below with a compatible GPU. The archive and host ledger identify the recording platform. A new run replaces the previous comparison and only gives credit to the recorded host. It builds the tools and checks both base scenes, all 17 ordinary and 19 overlap source removals, and the model control at 390×844 and 1440×920. The second command checks the saved inputs, scores, pictures, bounds and ledger offline. Both the column and matrix checks include this offline check.

```sh
cargo run --locked --quiet -p dui-check -- gpui-style --record
cargo run --locked --quiet -p dui-check -- gpui-style
npm run generate:column
npm run docs:column
npm run support:matrix
```

### Compound inputs

One registry entry may write several properties. Such an entry has `writes` instead of one `property` and `kind`. A call or value object arrives as one fact whose `value` holds each bound argument or member as `{value, unit}` under its documented name, for example `{"horizontal": {"value": 16, "unit": "dp"}}` for Compose `padding(horizontal:)` or `{"left": …, "right": …, "top": …, "bottom": …}` for a Flutter `EdgeInsets`. The producer supplies arguments left at their SDK defaults. A name the entry does not list makes the whole fact unresolved, so a new overload or an unknown member never converts partly.

| Write field | Meaning |
| --- | --- |
| `field` | The argument the write reads. Without it the write reads the whole fact value, as for an Android attribute that sets four edges. |
| `fields` | Role names mapped to arguments, for values built from several arguments such as a translation, a scale or four corner radii. All roles or none must be present. |
| `values` | Constants and their meaning: a keyword, a number or a whole model value. With `partial`, a constant this write does not list writes nothing here. |
| `when` | The write applies only when another argument holds one of the listed members, as for a SwiftUI `Edge.Set`. With `owner`, only for a fact with one of these owners: of the text systems of Apple only `NSLayoutManager` leaves the spaces of a `byWord` line out. |
| `equal` | Two physical sides convert to one logical side only when both are equal, as for `EdgeInsets.symmetric`. |
| `unset` | A `null` argument means not set. Without it, `null` (a system default) leaves the fact unresolved. |
| `precedence` | Which write wins when two set one property. Within one call, explicit Compose `Text` arguments rank above the matching `style` member. |
| `default` | A constant the platform uses until something sets the property, such as `boxSizing: border-box` for Android, React Native, GPUI and Flutter `Container` sizes, or GPUI's solid border style. Any explicit declaration of the property replaces it, whatever the order. |
| `needs` | The write applies only when the named arguments hold one of the listed constants, or with `true` any non-null value. Otherwise the fact stays unresolved, as for a Flutter `Text.style` height without the merged `leadingDistribution`. |
| `owners` | With kind `owner`, the constant depends on the element tag that owns the input, as the Android `tint` mode does: `SRC_ATOP` for `ImageView` and `ImageButton`, `SRC_IN` for `vector`, `bitmap`, `nine-patch` and `shape`. Another owner leaves that property unresolved and converts the rest. |

With `emptyIsAbsent`, a null or empty record and a record whose recognized fields are all null give no declarations. For example, Flutter encodes no strut when all its fields are absent. An unknown argument or an input with a missing value stays unresolved.

An entry can also list `accepts` (arguments that must hold one of the listed constants, such as a rectangular shape), `required` (arguments that must be present; a list inside it names alternatives, one of which must be present, such as the color or the brush of a border), `ignore` (arguments with no style meaning for this node, such as the child placement of a SwiftUI frame, which the caller's wrapper node owns), `noEffect` (constants that draw nothing) and `substitute` (a constant that the SDK documents to act as another under a condition, such as Compose `MiddleEllipsis`, which falls back to `Clip` when `maxLines` is 2 or more). If one write fails, the whole fact stays unresolved. Two writes with the same property and precedence also leave it unresolved unless they write the same value.

Some inputs mean something different when another fact of the same element is present. `context` lists such conditions. Each reads the last fact of the named input: `missing` holds when that input is absent or unresolved, `any` and `atLeast` test its value, and an unresolved value leaves the fact unresolved. A holding condition either substitutes the constant `as`, or leaves the fact unresolved with its reason. `scope: "parent"` names a fact of the parent, which one element's facts never show. `overrides` names properties that an input replaces whatever other inputs set, such as Android `lineHeight` over `lineSpacingExtra`; when the overriding input is unresolved, the overridden declarations are unresolved too. `keepUnresolved` writes the model's `unresolved` value when the input cannot be read, because the absent property would read as a default the SDK does not use, such as a transform pivot at the centre.

Android layout attributes have no source order. The XML reader therefore orders each property's declarations by the precedence the [attribute reference](https://developer.android.com/reference/android/R.attr) documents: `padding` over `paddingTop` and `paddingVertical`, `paddingStart` and `paddingEnd` over `padding`, `layout_margin` over every edge, `lineHeight` over `lineSpacingExtra`, and `tintMode` over the owner's default mode of `tint`. When two attributes set different values without a documented order, as `layout_marginHorizontal` and `layout_marginStart` do, or when an unresolved attribute would win, the property stays unresolved. The reader also passes assessed gaps from `unconverted`, so their reasons reach `unresolvedStyle`, and each fact carries its element tag as `owner`. Separate `translationX/Y`, `rotation` and `scaleX/Y` attributes, and Qt `rotation` and `scale`, form one transform list, also across separate declarations; a later value of a part replaces the earlier one. Translation is applied after layout, so it comes first. Rotation and scale turn about the same pivot and commute only for a uniform scale, so a non-uniform scale with a rotation stays unresolved in Qt. Android documents its order in [RenderProperties](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/libs/hwui/RenderProperties.cpp): translate, camera, rotate, scale. Qt `transformOrigin` and Android `transformPivotX/Y` write `transformOriginX/Y`. GTK multiplies the CSS `opacity` by the widget opacity, so the two inputs form one product.

Notable conversions and limits:

- Size constants: Android `match_parent` and `wrap_content` become `fill` and `fit`, Compose `fillMaxWidth()` with fraction 1 becomes `fill`, and Flutter `double.infinity` is the constant `infinity`. Android, React Native, GPUI and Flutter `Container` sizes include padding ([`R.attr.padding`](https://developer.android.com/reference/android/R.attr#padding): "A view's size will include its padding"), so they also write `boxSizing: border-box`. A Flutter `Expanded` child gets exactly its share, so it also writes zero minimum sizes.
- Weights: Android `layout_weight` and Compose `weight` share all the remaining space by their proportion, while `grow` below a sum of 1 hands out only that fraction. A weight converts when it is at least 1, or 0 on Android. A fractional weight and a parent `weightSum` need the siblings and stay unresolved.
- Visibility: Android `visible`, Flutter `Visibility(visible: true)` and GPUI `Visible` write nothing, because on these platforms a hidden ancestor hides the whole subtree and the model's `visible` would show the child again. UIKit `isHidden` and AppKit `hidden` depend on the fact's `parent`: a hidden arranged view of a stack view (`row` or `column`) leaves the layout and writes `display: none`, and one that a `frame` or constraints place keeps its room and writes `visibility: hidden`. Without a `parent` the value stays unresolved.
- Alignment: GPUI places `Start` and `FlexStart` at opposite edges of a reversed row or column, or of lines that wrap in reverse. The model has one `start` keyword, so these values stay unresolved there. `align_self` depends on the parent's wrapping and stays unresolved for them. A SwiftUI flexible frame converts only when an axis has both a minimum and a maximum. Then the frame takes the proposed size clamped to them. With only a maximum it takes the larger of its child and the proposal, and no model property holds that.
- Text: Android `letterSpacing` is in ems. `textStyle` flags write weight and slant. `ellipsize`, Compose and Flutter `TextOverflow`, SwiftUI `truncationMode`, and UIKit and AppKit line break modes write `inlineTruncation`, `blockEllipsis` and `truncationPosition`. SwiftUI `lineLimit` also writes `blockEllipsis`, because SwiftUI marks truncation with an ellipsis. Start and middle ellipses need a single line: with 2 or more lines Android draws none and Compose falls back to `Clip`. A Flutter ellipsis converts only with `maxLines`, because without it Flutter drops every line after the first one that overflows. `DefaultTextStyle` places the extra space of a line height proportionally when `leadingDistribution` is null. A `Text.style` or bare `TextStyle` height needs the `leadingDistribution` it merges with, and a Compose line height needs the `alignment` and `trim` of its `LineHeightStyle`; otherwise they stay unresolved. SwiftUI font designs map to the CSS generic families `system-ui`, `ui-serif`, `ui-monospace` and `ui-rounded`. Apple publishes no numbers for its font weights. The converter uses the CSS weight that the system's own HTML reader turns into the same font, as [Apple values](#apple-values-and-calls) describes.
- Gradients: a Flutter `LinearGradient` or SwiftUI `LinearGradient` converts when both ends lie on a centre line along one axis, the tile mode clamps and every stop is opaque. Other geometry needs the laid-out size, and translucent stops depend on interpolation that the SDKs do not document.
- Shadows: Compose `shadow` writes `elevation`, its two colours and the corners of its shape. Every input that sets an elevation also writes the light that casts it, `elevationLight`: `window` for Android, Compose and React Native, `overhead` for Flutter ([Elevation shadows](source-model.md#elevation-shadows)). A single Flutter `BoxShadow` writes the five `shadow*` properties. Its blur comes from the SDK rule `sigma = radius × 0.57735 + 0.5`. SwiftUI `shadow` and the Core Animation layer shadow follow the content, so they write a `dropShadow` operation of `filter`, whose blur is twice the radius. Borders drawn inside the bounds without moving content (Compose `border`, SwiftUI `border`, `CALayer.borderWidth`) write an outline whose offset is minus its width.
- Borders and opacity: a Flutter `BorderSide` of width 0 with a solid style is a one-pixel hairline and stays unresolved; with style `none` it converts. GPUI border widths default to a solid style, which `border_style` `Dashed` replaces. Qt and GPUI apply opacity to each item or draw, so they write `opacityCompositing: per-draw`; Qt `layer.enabled: true` composites the item as one image (`group`). AppKit `NSBox` `fillColor` and `cornerRadius` draw only for a custom box, and `NSTextField.backgroundColor` only with `drawsBackground`. They convert when the element also has that fact, and stay unresolved without it.

### Names that repeat an input

A toolkit repeats one input under many names: an overload, a setter, a theme field or a widget's own padding. The files in [`rules/input/native-inputs`](../../rules/input/native-inputs) list these names, so that one entry of `native.v1.json` defines what the value means. Each platform group names its `source`, with the reference and, for an open toolkit, the repository and revision that were read.

| List | Meaning |
| --- | --- |
| `aliases` | `inputs` mean the same as the entry `as`. `on` names the part of the element that takes the value, such as the icon of a button. `state` names the only runtime state that draws it, such as `focused`. |
| `bundles` | The value is an object whose members are inputs of the type `of`, as for a Flutter `TextTheme` or `ButtonStyle`. Each member becomes its own fact. A `null` member is not set. |
| `unconverted` | Assessed inputs without a conversion. `reason` is one of the [documented reasons](#assessed-gaps). `needs` names the missing model property, or what the caller has to resolve first. |

Declarations for a part or a state do not apply to the element itself. `convertElement` returns them in `parts`, one list per part and state.

These write fields read the surroundings of the element:

| Write field | Meaning |
| --- | --- |
| `mirrored` | With `true`, the write names a physical side that the model stores by logical side, or the reverse. The fact's `direction` (`ltr` or `rtl`) selects it, and without a direction the fact stays unresolved. With `"swapped"`, as for React Native, `left` is the start side unless the fact says `swapSides: false`. |
| `by` | Another `input` of the element selects the form of the write from `cases`. `missing` names the case for an absent input. A `null` case writes nothing. The input `@parent` reads the fact's `parent`: `horizontal`, `vertical`, `grid`, or `free` for a parent that places children by coordinates. |
| `derived` | The value is computed from other inputs of the element, such as a Material surface tint over the surface color, whatever the order of the declarations. |
| `skip` | Constants that write nothing here. |

Some inputs fill one value together. A later value of one part replaces the earlier one, and one unresolved part leaves the group unresolved.

| Group | Parts |
| --- | --- |
| `fontAxisSet`, `fontFeatureSet` | Font axes and OpenType features of several inputs. Explicit settings win over named ones. |
| `decorationSet` | One switch, color or style per text line. Lines that differ in a value the model holds once stay unresolved. |
| `fillLayerSet` | Background image, size, position, repeat, clip, origin and blend mode lists, with the top layer first |
| `nineSlice` | The GTK `border-image-*` longhands, as one `borderImage` |
| `iconEffect` | The GTK icon shadow and the icon filter, applied in that order |
| `viewShadow` | React Native `shadow*` properties. They are drawn on iOS only. The conversion needs a background known to be opaque, because otherwise the content casts the shadow. |
| `facadeTransform` | WinUI `Translation`, `Rotation`, `RotationAxis`, `Scale`, `CenterPoint` and `TransformMatrix`. A rotation with an uneven scale stays unresolved, because the reference does not state their order. |

A Flutter `ColorFilter.matrix` converts when it equals a color function of CSS Filter Effects 1. Other matrices, blend mode filters and blurs that sample the edge stay unresolved. Shadow lists convert by the rule of each toolkit. Flutter and GPUI paint a later shadow over an earlier one, and CSS and React Native do the reverse. The GPUI blur is a standard deviation, so the CSS blur is twice as large. Qt applies the first transform of a list innermost, and both Qt `transform` and WinUI `RenderTransform` turn about the top left corner.

The names that the web platform lists but Chrome does not support stay out of the model, as in [`browser-chromium-support.v1.json`](../../rules/browser-chromium-support.v1.json). The `corner*` shorthands of CSS Borders 4, which Chrome 161 supports, write the radius and the shape of their corners.

### Apple values and calls

A macOS `QuartzCore.CATextLayer.truncationMode` of `middle` maps to
`truncationPosition=middle-balanced`. After reserving the ellipsis, each
end keeps the longest whole grapheme sequence that fits half the remaining
advance. The [native measurements](../../.github/pr-evidence/balanced-middle/README.md)
include proportional text and both odd and even character capacities.
The iOS binding and the other Apple text controls keep their previous values.


A fact may hold a call of the SDK in place of a resolved value. The value is then `{api, args}`: `api` is the declared name, and `args` holds each argument as `{value, unit}` under the parameter name of the declaration.

```json
{"platform": "iOS", "path": "SwiftUICore.View.padding(_:_:)", "from": {"…": "…"}, "value": {
  "edges": {"value": {"api": "SwiftUICore.Edge.Set.horizontal"}},
  "length": {"value": 8, "unit": "dp"}}}
```

[`native-values/apple.v1.json`](../../rules/input/native-values/apple.v1.json) lists the constants and constructors with the reference that defines them. An argument of `null` is the `nil` of the call. A name that is not listed leaves the fact unresolved with the name as the reason. An input is named after the type that declares it, so an `NSTextField` font is `AppKit.NSControl.font`.

Apple publishes no numbers for its system colors, text styles and font weights. [`apple-measured.v1.json`](../../rules/input/native-values/apple-measured.v1.json) records what the SDK of one named system version resolves them to. A Mac with Xcode and an iOS simulator runtime records them again. The script starts no simulator device.

```sh
node scripts/platforms/apple-values.mjs           # compare with the file
node scripts/platforms/apple-values.mjs --write   # record
```

Such a value may depend on the settings of the screen. The fact supplies them in `environment`: `colorScheme` (`light` or `dark`), `contentSize`, `accentColor`, `contrast` (`normal` when absent) and `level` (`base` when absent). A value that depends on a color scheme, content size or accent color that is not given stays unresolved and names it. Colors of a calibrated or wide-gamut space that sRGB cannot hold stay unresolved.

Fonts and lengths can also use these facts of the app and the screen.

| `environment` | Meaning |
| --- | --- |
| `fonts` | The fonts of the app by the name the code uses: `{"Inter-BoldItalic": {"family": "Inter", "weight": 700, "italic": true}}`, read from the font files. A font named in code without such an entry stays unresolved. |
| `displayScale` | The pixels of a point. `UIFontMetrics.scaledValue` and `@ScaledMetric` round a length to whole pixels. |
| `contentSize` | The text size setting of the reader. macOS has none, so there every text keeps its size. |
| `system` | The source runtime, for example `{"os":"Version 26.5 (Build 23F77)","idiom":"phone","catalyst":false}`. Supply it only when known. |

For `SwiftUICore.View.font(_:)` and `UIKit.UILabel.font`, the converter matches the runtime, resolved point size, design and weight against [measured system font metrics](../../rules/input/native-values/apple-system-font.v1.json). Core Text reads the regular system face at 15, 17, 18, 20, 28 and 34 points from the installed iOS runtime. To reproduce the measurements, pass its `RuntimeRoot` directory to `xcrun swift scripts/platforms/apple-system-font.swift`. The UIKit host independently records `UIFont.ascender` and `UIFont.descender` at 15, 17 and 18 points in [its phone measurements](../../rules/controls/measured/uikit-phone.v1.json).

The model keeps the ascent and positive descent as fractions of the size in `fontAscentOverride` and `fontDescentOverride`. A text style's `fontLeading` fills the distance between baselines after subtracting this height once. An explicit gap stays as given. An explicit metric override, another face, an unmeasured size or an unknown runtime leaves the font's own metrics or the supplied overrides in effect.

The dictionary of a font descriptor names each attribute by the last part of its key (`family`, `size`, `traits`, `featureSettings`), and each trait likewise. A feature is `{type, selector}` with the numbers of the Apple Advanced Typography registry; one that has no OpenType tag is reported. What each symbolic trait does to the system font and to a named family, and how a text style grows a font or a length, is measured on iOS and recorded in [`apple-font-traits.v1.json`](../../rules/input/native-values/apple-font-traits.v1.json) and `fixtures/native-fonts/ios.json`:

```sh
node scripts/platforms/apple-fonts.mjs           # compare with the files
node scripts/platforms/apple-fonts.mjs --write   # record
```

The [support matrix](support-matrix.md) lists possible destinations of an input. A binding's `property` and `also` entries include conditional writes and companion defaults. Aliases share those routes. The `directAlso` list belongs only to the binding or alias group that declares it. For example, Compose layer alpha can cause a clip, while ripple alpha cannot. The set does not say that a particular value writes every property, or that a picture proves one.

- GTK text tag colors need an active decoration. A single line takes `textDecorationColor`. With a second line, a strike takes `lineThroughColor`, which defaults to `currentcolor` if only the other line specifies ink. A color by itself cannot enable a line.
- A horizontal UIKit indicator uses left, right and bottom. A vertical one uses top, bottom and right. Right means end in LTR and start in RTL. Both indicators must agree on shared edges. Flutter scrollbars use the chosen edge and its two ends.
- An offset can supply a zero margin on the other axis. A menu writes the leading edge for its direction and a fallback. A follower can supply absolute placement and default visibility even when only one anchor is set. The follower anchor can also translate the box.
- Compose pagers size the page along the scrolling axis. A fixed page also disables shrinking. An offscreen layer can add a clip, while a blur can clip overflow on both axes.

These fields of an entry describe Swift calls:

| Field | Meaning |
| --- | --- |
| `declared` | The values that the declaration gives to arguments the call leaves out, such as a border width of 1. A default of `nil` that stands for the platform's own spacing stays unresolved, because the SDK does not state it. |
| `inherit` | An argument that another input of the element supplies. SwiftUI `bold()` takes its weight from the font. |
| `also` | Further properties that a value filled by several inputs writes. |
| `part` | The place of this input in such a value, such as the color of a layer shadow. |

| Write field | Meaning |
| --- | --- |
| `automatic` | The reason to report when the argument is absent or `nil` and the platform chooses. |
| `defaults` | Values of the roles in `fields` that the call leaves out. |
| `factor` | A number the value is multiplied by. |

Native input files have three more fields. `families` says that every member of one type means the same as the member of that name on another type, such as the UIKit names that macOS shares. An alias may name an entry of another platform in `from`, and a part that replaces the entry's own in `part`. `value` says how the value of an alias differs in form: a fixed constant (`is`), one argument (`take`, `arg`), other argument names (`rename`), arguments without a style meaning (`drop`), fixed arguments (`given`), an argument that names the state or part (`stateFrom`, `onFrom`), or arguments that must hold certain constants (`only`).

- The y axis of an AppKit view points up unless its superview is flipped. Facts whose meaning depends on it, such as a rotation or a masked corner, need `yAxis: "down"` on macOS. UIKit always points down.
- A trait modifier of SwiftUI changes the font whatever their order: `fontWeight` wins over `bold`, and `bold` over the weight of `font`. Of two equal modifiers the one nearer to the text wins. Both were measured with `ImageRenderer` on macOS 26.5.
- Other modifiers wrap the view before them. The converter joins them when one element can express the order, and reports the rest as needing a wrapper node.
- `rotation3DEffect` turns the view around its anchor, moves it back by `anchorZ` and looks at it from a distance of the longer side of the view divided by `perspective` (1 unless given, and 0 for no perspective). Marks on a turned view lie within 0.6 pixels of those that `ImageRenderer` of macOS 26.5 draws ([`transform_order.rs`](../../crates/dui-native-map/examples/platforms/transform_order.rs)). Each modifier draws a flat picture, so a second turn right after the first starts from a flattened one. A `ShapeStyle` with a `blendMode` draws the same pixels as the view with that mode; as a background it leaves the content on it unblended, and stays unresolved because that needs an element of its own.

#### Auto Layout

A constraint between two views becomes one rule of [`edgeConstraint`](source-model.md) on the element that carries the fact; the rules of one view join into one list. The inputs are the calls that make a constraint: the `constraint(…)` functions of `NSLayoutAnchor` and `NSLayoutDimension`, the system spacing ones of the axis anchors, and `NSLayoutConstraint.init(item:attribute:…)`. The value holds their arguments:

```json
{"platform": "iOS", "path": "UIKit.NSLayoutAnchor.constraint(equalTo:constant:)", "value": {
  "self": {"value": "topAnchor"},
  "anchor": {"value": {"item": "#title", "attribute": "bottomAnchor"}},
  "c": {"value": 8, "unit": "dp"}, "priority": {"value": "defaultHigh"}}}
```

An `item` is `self`, `superview` or `#id` of another child of the same view, which only the reader of the whole tree knows. `priority` and `isActive` are what the source sets on the constraint afterwards. `guide` with `insets` names a layout guide of the item, such as `safeAreaLayoutGuide`: a guide without known insets leaves the constraint unresolved. A constraint that names the element second is turned around.

An anchor or a constraint may also be a named value, such as `{"api": "UIKit.UIView.topAnchor", "args": {"self": {"value": "superview"}}}`, inside the list of `addConstraints(_:)`, `constraints` or `NSGridCell.customPlacementConstraints`. `constraints(withVisualFormat:options:metrics:views:)` is read as the constraints that the format stands for. Such lists stand on the view around the ones they move, as may a single call. The lists of a `UITrackingLayoutGuide` hold for a docked or hidden keyboard, which is near the bottom edge alone.

`controlTree`, the reader of iOS and macOS trees, brings these facts to the view they move with [`tree.rs`](../../crates/dui-native-map/examples/bridge/surroundings/content/geometry/tree.rs), wherever the source writes them. It reads two more fields of a fact:

- `id` on the fact that makes a constraint, or beside `api` and `args` in a list, is the name of the constraint in the source.
- `of` on `NSLayoutConstraint.constant`, `priority` or `isActive` is the `id` of the constraint that the source sets later. The last setting of a view holds. Settings of two views with different values have no known order, so the constraint stays unresolved. A constraint that is set to inactive is no rule, and a setting without its constraint is reported.

A name that is no view beside the element leaves the constraint unresolved too. [`tree.json`](../../fixtures/native-constraints/tree.json) records a tree with such facts and its model. One test reads the tree, another lays the model out, and the case `constraint-later` compares the drawn frames with the picture of UIKit.

Nothing reads these trees from Swift source yet. A source reader for UIKit and AppKit must supply the views with their `id` and children, every constraint call with its items, the `id` and `of` of later settings, `direction`, the insets of guides and margins, whether the superview is flipped on macOS, and for a mask the `container` that the superview had. Whether a branch of the code runs, and so whether a constraint is active, is part of this.

`autoresizingMask` and the constraints of a `CALayer` become rules of `edgeConstraint` as well. They start from the frame of the element, and a mask needs `container`: the `width` and `height` that the superview had when the frame was set.

Measured with UIKit under Mac Catalyst and AppKit on macOS 26.5.2:

- The parts of an axis that a mask lets change share the growth of the superview in proportion to their lengths. A view at the start edge between two flexible margins jumps to the end edge at the first change, which no rule says, so it stays unresolved.
- In a visual format, `-` is 8 points between two views. Before the edge of the superview it is its layout margin in UIKit and 20 points in AppKit. `spacingBaselineToBaseline` changes nothing under Mac Catalyst, against its documentation, so a format with it stays unresolved.
- Mac Catalyst puts the origin of a frame on a whole point also at two pixels for a point, and rounds only the size to device pixels. This is a trait of the measuring host, not a rule of dui; `constraint-half-point` shows it as a known difference.
- Constraints hold for the alignment rectangle of a view, the frame less its `alignmentRectInsets`. A plain width or height of a view with such insets therefore becomes a rule as well, because `width` and `height` are those of the frame.
- The system spacing is 8 points, and 20 from the edge of a superview in AppKit. Between baselines it follows the fonts, so it stays unresolved.
- `UISwitch`, `UIStepper`, `UIActivityIndicatorView`, `UIDatePicker`, `UIColorWell`, `NSSwitch` and `NSStepper` hug their size at 750 on both axes. Sliders, segmented controls, progress bars, page controls and bars do so vertically, as do the text fields, pop-up buttons, date pickers and tables of AppKit. Every other view hugs at 250. The converter writes these as `contentHuggingX` and `contentHuggingY` unless a fact sets them.

The cases `constraint-…` of `scripts/platforms/value-cases` compare the pictures of UIKit with dui.

### Android and Compose values

[`native-values/android.v1.json`](../../rules/input/native-values/android.v1.json) lists the constants, constructors and default values of the Android SDK and the androidx Compose libraries, read from the SDK resources and the androidx source archives. A fact may name one of them in any value position:

| Form | Meaning |
| --- | --- |
| `{api}` | A named value, such as `ButtonDefaults.ContentPadding` or the theme color `R.attr.colorPrimary`. `alpha` replaces the alpha of a color, and `over` names the opaque color under it. |
| `{api, args}` | A constructor such as `RoundedCornerShape`, or a function that returns a value object with the defaults of the SDK, such as `ButtonDefaults.buttonColors`. An argument replaces the default of that name. |
| `{selector: [{states, value}]}` | An Android state list. Each state gets the first item that matches it, as a part of its own. A `-` before a state negates it. |
| `{members}` | A value object, such as a `TextStyle`. |

A value that the app's theme decides is never assumed. `convertElement(facts, …, {values})` and `androidLayout(file, xml, {values, direction})` take the values of the theme by name. Without them the fact stays unresolved and names the theme value. `sdkTheme("Compose", "light")`, `"dark"` and `"expressiveLight"`, and `sdkTheme("Android", "Theme.Material")` and `"Theme.Material.Light"`, return the themes that the SDK itself defines.

In the file, `use` shows an input that takes the value, with `@` in its place, and `sample` stands for a theme value that the SDK leaves to the app. Both serve the tests, which convert every listed name.

These fields describe Android and Compose inputs:

| Field | Meaning |
| --- | --- |
| `always` | On a write: the constant holds whatever the arguments are, as for a call without arguments. |
| `equalInput` | On a write: the opposite side is an input of its own. `layout_marginLeft` converts without a text direction when `layout_marginRight` is equal. |
| `appends` | On an entry: each call adds tracks to the ones before it, as `GridConfigurationScope.column` does. |
| `generic` | On an entry or a list: the reference documents the name, but the SDK data does not list it, such as a parameter of a composable. |
| `style` | On a bundle: the value is a style resource. An attribute that the element sets itself wins over the same one in the style. |

A fact also carries what its meaning depends on. `owner` is the element tag. `container` holds the `tag` and `orientation` of the element around it, which decide what `layout_gravity` means. `parent` is the layout axis, `row` or `column`. `size`, a `width` and a `height` in dp, is the laid-out box, which Compose polygons in the smaller side need. The XML reader fills in the first two, reads `layoutDirection` from the element or its ancestors, and turns `?attr/name` into a theme value.

A Compose shape that is no rectangle becomes a `boxPath` in shares of the box: a `clipShape` for a clip, a `boxShape` for a background, a border or a shadow. [`material-shapes.v1.json`](../../rules/input/material-shapes.v1.json) holds the outlines of `MaterialShapes` as the library answers them, and `toShape(startAngle)` turns them. `regularPolygon`, `star`, `pillStar` and the steps of `PolygonShape.transform` are calculated from the fact's `size`; without it the fact stays unresolved and says so. The tests compare the calculation with outlines of the library ([`compose-polygons.json`](../../fixtures/compose-polygons.json)). With `JAVA_HOME` (JDK 21) and `DUI_GRADLE` set, record both files again with `cargo run --locked -p dui-native-map --example android-looks -- shapes --write`. Omit `--write` to compare without writing. A corner with `smoothing` and the outline between two polygons (`MorphPolygonShape`) stay unresolved.

A composed SwiftUI shape becomes the outline that its own `path(in:)` gives ([`sdk/outline.rs`](../../crates/dui-native-map/src/inputs/sdk/outline.rs)): `inset(by:)`, `offset`, `rotation`, `scale`, `size`, `transform` and `trim` of a shape, and `union`, `intersection`, `subtracting` and `symmetricDifference` of two. [`swiftui-shapes.json`](../../fixtures/native-corners/swiftui-shapes.json) holds what SwiftUI answers.

- `clipShape` and `background(_:in:)` need the laid-out `size` of the fact, and give a `boxPath` in shares of the box. `path(in:)` of a shape that is drawn itself has its `rect`, and gives `pathData`.
- An intersection is two clips. A union is both outlines in one path, a symmetric difference the same by the even-odd rule. Both hold only for outlines that go around one area once; any other pair stays unresolved.
- A shape that the app writes itself arrives as `{ api: "SwiftUICore.Shape.path(in:)", args: { path } }` with the path its code returned.
- A shape with a leading side is mirrored as a whole from right to left, so it needs the `direction`.
- `ContainerRelativeShape` reads `environment.containerShape`: `{ cornerRadius, style, distance }` with the smallest of the four distances to the edges of the container, or `null` where no container has a shape. `Shape.buttonBorder` reads `environment.buttonBorderShape`: a shape, or `null` where none is set. Without the fact both stay unresolved.
- `stroke(lineWidth:)` and `stroke(style:)` without a paint show the paint of a `fill` that follows, or else the foreground style ([`around/views.rs`](../../crates/dui-native-map/examples/bridge/around/views/mod.rs)). `strokeBorder` with dashes, other joins or no antialiasing is a stroke of the shape inset by half the line width, so it needs `SwiftUICore.GeometryProxy.size`. On a shape that is also filled such a stroke needs a node of its own and stays unresolved.

Views, layers and images of Apple need more than one of their facts. The rules were measured on Mac Catalyst and macOS 26.5:

- The views of one SwiftUI `overlay` or `background` form a stack that is aligned as a whole over or behind the view. A style of `background()` is the nearest `backgroundStyle` around it. An overlay that is a paint goes to the part `overlay` of the element ([`modifiers.rs`](../../crates/dui-native-map/examples/bridge/device/modifiers.rs)).
- `opacity` of SwiftUI fades each drawing by itself (`opacityCompositing: per-draw`), and after `compositingGroup()` or `drawingGroup()` the view as one picture.
- `mask` of a view or a layer is a clip when it is an outline or a box in one opaque color, and a mask layer when it is a gradient over the whole view ([`modifiers.rs`](../../crates/dui-native-map/examples/bridge/device/modifiers.rs)). On macOS its `yAxis` has to be `down`.
- `CALayer.isGeometryFlipped` mirrors the content of the layer, and `NSView.boundsRotation` turns it about the corner that the y axis starts from ([`around/views.rs`](../../crates/dui-native-map/examples/bridge/around/views/mod.rs)).
- Cap insets need the size of the image in points (`UIImage.size`, `NSImage.size`) and become an `imageSlice` ([`around/views.rs`](../../crates/dui-native-map/examples/bridge/around/views/mod.rs)). UIKit and SwiftUI repeat from the left and the top, AppKit from the left and the bottom. An image view that keeps the ratio of its image cuts the caps in the box of the image, which the model cannot say, and one that keeps the size does not stretch. `NSImageView.imageScaling` is a needed fact, as its usual value does not stretch the image.
- `imageOrientation` turns an image as its name says; `withHorizontallyFlippedOrientation()` needs the orientation that it starts from.
- A symbol configuration joins its settings ([`shapes.rs`](../../crates/dui-native-map/examples/bridge/surroundings/constructors/resolver/shapes.rs)): a text style and a point size replace each other, a weight of its own stays over that of a text style, and `configurationWithoutTextStyle()` keeps the size but not the weight.
- `tintAdjustmentMode` `dimmed` turns the tint into the gray of the same light, at 80% of its opacity.
- `preservesSuperviewLayoutMargins` needs the margins and the size of the view above it and the frame of the view: each margin is at least what the outer margin still covers of the view.
- `edgesIgnoringSafeArea` leaves out the safe area of the screen. What it does with an open keyboard could not be measured, so it stays unresolved there.
- A layer's `compositingFilter` by name, such as `multiplyBlendMode`, is a blend mode ([`around/views.rs`](../../crates/dui-native-map/examples/bridge/around/views/mod.rs)). A Core Image filter object, given as `{ type: "CoreImage.CIFilter", arguments: { name, … } }`, mixes linear light, so only `CIGaussianBlur` and the modes that pick one of the two parts convert. Apple's reference excludes both properties for iOS.
- `NSStackView.detachesHiddenViews` around a hidden view decides whether the view keeps its room.

A chain of Compose modifiers converts when one element can express it:

- Padding outside everything that is drawn becomes a margin. Padding values add up.
- An outer exact size fixes the inner ones. A `required` size or `wrapContent` inside it needs a wrapper node.
- Opacity multiplies, and transforms join in the order of the chain.
- An effect after a background, such as `background().alpha()`, does not reach that background, so it needs a wrapper node.

Limits:

- A corner size of 50 percent or more on every corner is a full round. Any other share of the smaller side has no model property.
- `Modifier.blur` converts with an unbounded edge. The default edge repeats the border pixels, which the model's blur does not do.
- `autoSizeStepGranularity` and preset sizes have no model property, so the text fits without steps.
- A gradient color of a border or of a tint stays unresolved.
- Sizes in `ems` count line heights (`lh`), as `TextView` computes them.
- Fourteen Android part colors write only `background` on the named part. The [color tests](../../crates/dui-native-map/tests/android_colors.rs) list the attributes and parts. Thirteen have direct RGBA bindings. `focusedSearchResultHighlightColor` uses `searchResultHighlightColor` in the focused state. Resolved theme colors and color state lists retain their values. A shape, image, gradient, invalid channel or missing theme value stays unresolved.
- Android [`textColorHighlight`](https://developer.android.com/reference/android/R.attr#textColorHighlight) accepts a color or a reference that resolves to a color. The converter folds the `selectedText` background into the text’s `when.highlight = "selection"` style and preserves alpha. A drawable’s solid fill cannot supply the selection color. The view background and selection handles still accept drawables.
- A drawable resource as a `background` or `foreground` is resolved to `{drawable, …}`: `color`, `image` with the project path of a vector or bitmap, `shape` with its resolved elements, or `inset` with `inset`, `insetLeft`, `insetTop`, `insetRight`, `insetBottom` and another drawable as `child`.
  - A `ring` takes `innerRadius` or `innerRadiusRatio` (3), `thickness` or `thicknessRatio` (9), `useLevel` (true) and the drawable's `level` (0 to 10000), and becomes a `boxShape` around the middle of the box. The ratios count shares of the width, so they need a known `layout_width`. An open ring with a stroke has no form in the model. The stroke of a closed one becomes an inset shadow along both edges, so the fill ends under the outer edge of the stroke and not in its middle.
  - An inset may be a length or a fraction. A tiled picture inside one, and a fraction inside another inset, stay open. The padding that a drawable gives its view is not written.
- The shadow of a view with an `elevation` is as strong as the outline of the view is opaque. A color as `background` gives an outline as opaque as itself, so the converter writes its opacity into `elevationAmbientColor` and `elevationSpotColor`, and `elevationUnderBox: whole` when it is see-through. A plain view without a background has no outline and no shadow. `outlineProvider` with `bounds` or `paddedBounds` makes it opaque (`elevationUnderBox: band`), and with `none` takes it away. A drawable of the application, a style or a class with a background of its own does not tell its outline, and the converter leaves the shadow as it is. The `alpha` of the view multiplies the opacity of its outline, and below 1 the shadow fills the whole box, also under an opaque background: twelve views with four values of `alpha` and three outlines give the same shadow as views whose outline has the product as its opacity. So the converter writes `elevationUnderBox: whole` for a faded view with a known outline. A view that shows only its background also gets `opacityCompositing: per-draw`, with which dui draws the measured views within 2 of 255 levels. A view with a text or with other views inside gets `opacityCompositing: shadow-apart`: Android fades its content as one picture, and its shadow by itself below that picture. dui is within 1.5 of 255 levels of the two views that the [Android motion host](#android-motion-host) draws that way. A Compose layer with an `alpha` below 1 and a `shadowElevation` converts the same way, but its [outline](https://android.googlesource.com/platform/frameworks/support/+/refs/heads/androidx-main/compose/ui/ui-graphics/src/androidMain/kotlin/androidx/compose/ui/graphics/layer/AndroidGraphicsLayer.android.kt) takes the opacity of the layer too, so its shadow fades twice.

### Mesh gradients

Compose's `MeshGradientPainter` in `Modifier.paint` becomes a [mesh gradient](source-model.md#platform-mapping-for-layered-fills) layer. The recorder gives `{rows, columns, hasBicubicColor, vertices}`, where each vertex has the `row`, `column`, `position`, `color` and handles of its `setVertex` call. AndroidX (Apache-2.0) [describes](https://android.googlesource.com/platform/frameworks/support/+/refs/heads/androidx-main/compose/ui/ui-graphics/src/commonMain/kotlin/androidx/compose/ui/graphics/MeshGradient.kt) the rest: a missing handle follows the line between the two neighbors, 0.33 of the way to the next one, colors mix in Oklab, and `hasBicubicColor` makes them `smooth`. The painter has no size of its own, so it fills the box at every `contentScale`. `drawing-measures.mjs compose` draws seven grids both ways with Compose Multiplatform 1.13.0: straight, uneven, bent and folded ones, with see-through colors and with handles of their own (2026-12-24). The painter is on average within 1.2 of 255 levels of every picture. The rest comes from the desktop host, which mixes a color only at the corners of triangles about 8 pixels apart: up to 12 levels where a mix leaves sRGB, and coarser edges. With the same triangles, straight grids agree within 4. Android runs the colors in a shader for each pixel, as dui does.

A SwiftUI `MeshGradient` becomes the same layer with the patch `sides` and mostly `smoothLevel` colors, over its `background`, however its points are given (`points`, `bezierPoints`, `locations`) and in both color spaces. The painter is within 3 of 255 of the recorded SwiftUI pixels, and within 5 in the perceptual space ([rules](source-model.md#measured-rules-of-native-drawings)).

### Flutter decoration pictures and logo

The members of a `DecorationImage` make one fill layer over the gradient of the decoration. Its provider resolves to `{path, scale}`, a file of the project. `scale` and the provider's own scale multiply into `resolution`. The fit is `scaleDown` and the place the center unless set. The opacity, the color filter and the inversion follow in this order as the layer's `filter`, as Flutter's engine applies them; the inversion is the engine's own matrix, which also raises the opacity of see-through pixels. A color filter is a matrix or a color with a blend mode. The modes `clear`, `src`, `dst`, `srcIn`, `dstIn`, `srcOut`, `dstOut`, `srcATop` and `modulate` are matrices; the others mix by the opacity of the pixel, or are not linear, and stay open. `centerSlice` needs the pixel size of the file.

`FlutterLogo` is the control `brand-logo`. The mark is a trademark and is not in this repository: the caller passes its picture as the argument `picture`, a widget with a width and a height, which fills the slot `mark`. Its look has the sizes of [`flutter_logo.dart`](https://github.com/flutter/flutter/blob/master/packages/flutter/lib/src/painting/flutter_logo.dart): a square of `size`, 24 unless given, that holds the mark alone, with the name beside it (`horizontal`) or below it (`stacked`). Without the picture the control lists the mark under `open`.

### Assessed gaps

`unconverted` lists assessed inputs that stay unconverted, each with one reason from `reasons`. The converter reports the reason text in `unresolvedStyle`.

| Reason | Meaning |
| --- | --- |
| `not-visual` | It changes behaviour, focus, input, accessibility or motion, not what one state draws. |
| `runtime-state` | It is drawn only in a runtime state, such as focus, press, selection or an empty field. |
| `context` | Its meaning depends on the owning class, the parent layout or a wrapper node that the caller must resolve first. |
| `resource` | The value is a drawable, image, shape or theme object that needs resource resolution. |
| `physical-side` | It names a physical left or right side, and the model stores start and end sides. |
| `no-model-property` | No model property holds this concept yet. |
| `no-recipe` | The SDK reference does not document its values, unit or composition precisely enough to convert. |
| `text-grammar` | The value is text in another grammar, which this converter does not parse. |
| `shorthand` | The toolkit resolves it into longhands, which arrive as their own facts. |
| `element` | It makes the content, control or particles of the element, which the [element tables](#icons-and-content) read. |
| `component` | It is one component of a value. The fact supplies the whole value under the input that takes it. |
| `layout-result` | It reports a size or position that layout computed, and sets neither. |
| `not-a-style` | Its name matches a style concept, but it is a key, a direction, a count or a member of a calculation. |
| `measure-code` | The app's own measuring or drawing code computes the result, which the caller must run first. |
| `device` | The window or the device decides the value, so the caller must supply the resolved value. |

Inventory members that are neither bound nor listed remain `unchecked`. The registry assesses the style members of each platform's main view, text, layout and paint APIs. It does not assess every inventory record.

Concepts without a model property include a size that comes from both the content and the proposal, background tints and blend modes of a background drawable, line height as a multiple of the font's natural spacing, layout-affecting rotation, sizes that ignore the parent's constraints, children clipped to their own bounds by their parent, constraints between edges of different views, a repeated copy of an element, a custom shader, and a shadow that follows a given path.

### Motion

A motion fact becomes items of the model's [`animations`](source-model.md#animations). `node adapters/native-map/offline-styles.mts --motion` reads `{"target": NODE, "facts": [...]}` from standard input. A fact has a `platform`, its source in `from` and one `motion`:

| `motion` | Meaning |
| --- | --- |
| `change` | The values of `inputs`, or the `box`, move by `spec` when the application changes them |
| `animate` | One `input` runs through `values` (`from`, `by`, `to`) or through the keyframes of `spec` |
| `transition` | How the element appears and goes away |
| `widget` | A widget of the platform animates its content by itself |
| `shared` | The element comes from the box of `matched` on another screen |
| `effect` | A view animation resource of Android, such as `<alpha>` in a `<set>` |
| `bodies` | UIKit's physics move the element among the other `items` of its animator |

[`rules/input/motion.v1.json`](../../rules/input/motion.v1.json) holds the curves, springs, durations, transitions and widgets of each platform, each with the page it comes from: the official documentation, or the published source of Android, Jetpack Compose and Flutter. Only the constants and formulas of such a source are used, none of its code. A duration, curve or spring that neither gives is an `open` entry with the reason, and nothing takes its place. Three results come from measurements on macOS 26 and iOS 18, as no document states them: how a duration and a damping ratio give a UIKit or SwiftUI spring, that a persistent SwiftUI spring moves in steps of 1/300 second, and the deceleration rates of a scroll view. Any style input of the registry can be animated.

GTK documents the names and the default durations of the transitions of `GtkRevealer` and `GtkStack`, but no curve. `scripts/platforms/gtk-host/motion.py` therefore looks at a revealer and a stack after every frame of an animation of one second. Each pixel of the two pages says where it lies in its page, so a picture shows how far each page moved and what is cut off. `cargo run -p dui-native-map --example gtk-looks -- motion --write` compares the values with the standard easing curves and records the nearest in [`rules/controls/measured/gtk-motion.v1.json`](../../rules/controls/measured/gtk-motion.v1.json). In GTK 4.24.1 every size, place and opacity follows a cubic ease-out within two points, or two of 255 steps, and only the crossfade of a stack is linear. A revealer that slides right or down holds its child at the edge that moves, and one that slides left or up at the edge that stays. The transitions that swing or rotate turn in depth, and GTK does not state the perspective, so they stay `open`. The file also has the knob of a switch (100 ms, the same curve) and the spinner (one turn in two seconds, linear); a look has no place for motion yet.

A movement that friction slows down takes its distance, and an Android fling its length too, from the speed at the start. A fact gives that speed as an argument of the spec, in density-independent pixels per second for a fling. A page that covers another one has two widget rules: that of its builder for the page on top, and the same name with `.delegatedTransition` for the page below. Compose spline keyframes convert for inputs whose values are numbers.

A box that moves along an arc takes the [`path`](source-model.md#animations) of its spec or of the fact: Compose's `ArcMode`, the arc tweens of a Flutter hero, and Android's `arcMotion` and `patternPathMotion`. A hero without a tween of its own takes the arc that a `MaterialApp` gives it; the fact names `RectTween` for a `CupertinoApp`. The simulations of Flutter that change their forces on the way (`BouncingScrollSimulation`) or stop at a bound (`ClampedSimulation`) become keyframes at the places the simulation has, to within 0.05 pixels. `cargo run --locked -p dui-check --example motion-host -- samples compose flutter` samples these ways and simulations from the frameworks themselves into [`samples.json`](../../fixtures/native-motion/samples.json), which the tests of both sides read. Set `DUI_GRADLE` and `JAVA_HOME` for Compose and `DUI_FLUTTER` for Flutter. Name just one host to keep the other recording unchanged. Android's two come from the published source, as no host runs them.

The physics of UIKit (`UIDynamicAnimator`) take the `items` with their middle and size, the `behaviors` as calls, each with the places of its own items in that list, and the `item` that the element is. An item may have a `shape` of `ellipse` or a `path` of segments around its middle (`collisionBoundsType`, `collisionBoundingPath`), and one with `members` holds the items at those places together (`UIDynamicItemGroup`). The converter runs them in UIKit's steps of 1/120 second and gives keyframes within 0.05 points. Gravity, pushes, attachments, item properties, eight kinds of field, straight boundaries and items that meet convert. An item that never comes to rest needs the `seconds` to show. Apple's reference gives units but no equations, so `scripts/platforms/uikit-motion-host` lets the real behaviors run under Mac Catalyst and `node scripts/platforms/uikit-motion.mjs` records the places in [`uikit-bodies.json`](../../fixtures/native-motion/uikit-bodies.json). The converter agrees with all of them within 0.005 points, except that an item which reaches a boundary slowly, or lies on one that moves, stops up to 0.1 points away from UIKit's place.

These rules were measured:

- The weight of an item is its area. A circle is a true circle. The curves of an oval or a path become lines of about 10 points, and the middle of the weight, not of the item, is what the item turns around. A group shows itself at whole points and counts a box where the box is, but any other shape in the middle of the group.
- A boundary and the outline of an oval or a path touch 0.9 points before their edge, a box and a circle at the edge. Under 100 points a second nothing bounces.
- All contacts of a step are solved together in eight turns, the slide before the push. What lies deeper than 0.45 points in another is then pushed out by a fifth of the rest, up to three times.
- An item that would pass something that does not move is stopped on the way, there pushed out by three quarters of the depth at a time, and moves on for the rest of the step. Two items that both move are stopped like that only if gravity acts on one of them.
- An item that snaps hangs on four springs of four swings a second, each 50 points long: two pull its top left corner and two its bottom right one, in line with the sides of the item as it was. Its `damping` is theirs, 0.5 unless the fact says otherwise.
- The spring field divides by the mass and the vortex field by its square; the field looks at the middle of the item.

These stay `open`: the noise fields; a slide that a bounce stops; boxes that start on top of each other. So do contacts of an item that has turned or touches with a corner, as every oval does, of a group with other shapes than boxes, and of three or more items that press on each other at once.

Mac Catalyst does not snap, scrolls pages its own way and has neither the keyboard nor the status bar of a phone. `node scripts/platforms/uikit-simulator.mjs` (`--steps=NAME,…` for some of them) therefore records those in [`uikit-simulator.json`](../../fixtures/native-motion/uikit-simulator.json) and [`uikit-status-bar.json`](../../fixtures/native-motion/uikit-status-bar.json). It is a measuring tool that nothing on the default path calls: it makes one simulated device from an installed iOS runtime, runs the host in `scripts/platforms/uikit-simulator-host`, then shuts the device down and deletes it. The results on iOS 26.5:

- A page view controller that scrolls moves both pages by one width along a half cosine in 0.3 seconds, and forward comes from the right, also in an app that reads from right to left.
- The status bar fades for both `.fade` and `.slide`, always eased at both ends, as long as the animation the application runs around the change. Without one it changes at once.
- Scroll indicators flash for 1.5 seconds: a third to appear, a third to stay and a third to go.
- A zoom takes 0.1 seconds and 0.3 more for each time the scale changes by the factor *e*, at most 0.4 seconds in all. The way back into the limits after a pinch follows the same rule.
- Fingers that ask for the scale *s* past the largest zoom *M* get `M (2 − M / s)`, and below the smallest zoom *m* they get `m / (2 − s / m)`. The fact has this as `pinch`: the `scale` that they ask for, the scale `drawn` that the content is laid out at, and whether it `isHeld`. With `bouncesZoom` off the zoom stops at its limit.
- What the application animates beside a transition (`animate(alongsideTransition:)`) takes the timing of the transition that the fact names, or of the application's own: 0.5 seconds of a critically damped spring for a screen that covers, dissolves or is a sheet, 0.7 seconds eased for a flip, and for a push or pop a critically damped spring of stiffness 438.65 that begins with 8.77 times the way a second. For a push Core Animation holds an even way of 0.35 seconds, but this spring is what it shows.
- What the application animates with the keyboard before it moves takes a critically damped spring of 0.3833 seconds, and after it has moved one of 0.5 seconds.
- A finger that is the share *p* of the scroll view past an edge has the content `1 − 1 / (0.55 p + 1)` of its length past it. Once it lets go, content that is `A` points away comes back as `(A + b t) e^(−11 t)`, where `b` is the speed away from the content plus `1.15 A`. A fling comes to the edge with `A` 0. The fact has this as `impact`: the `side`, the `length`, how far the finger `pulled` and its `velocity`; without it the content rests. `bounces`, its two directions, `alwaysBounce…` and the `bounce` of a section of a collection view say whether the content leaves the edge at all.

The behaviors may change while they run: `changes` lists at which second the application `removes` some or all of them, or puts the `item` elsewhere (`updateItem(usingCurrentState:)`). What a removed `UIDynamicItemBehavior` set goes back to its defaults, and an item that no behavior has stops at once.

An animation that starts while another one moves the same property has what is `shown` then beside its `from`. A place is the sum of both animations, with and without `beginFromCurrentState`. Any other property, and every animation with keyframes, starts from where the one before was going to, or from what shows with that option ([`uikit-interrupted.json`](../../fixtures/native-motion/uikit-interrupted.json)). An animation of a layer that the application takes away comes with `removedAfter` in seconds; the layer then has its own value again.

Some values only the running application has: the time that a transition of its own or the system's gives it, the transform the system goes to, the time of the Writing Tools. The fact writes `{"reads": NAME}` in their place and has the value under that name in `given`; without it the input stays unresolved. A transition of the application's own is the animations it runs, as `animate` facts with a `presence` trigger.

A `started` fact is a value that the application starts, snaps, stops or seeks with `call`, such as `Animatable.animateTo`, `updateTransition`, `SeekableTransitionState.seekTo` or `DrawerState.snapTo` ([`compose-started.json`](../../fixtures/native-motion/compose-started.json)). The `starts` table of [`motion.v1.json`](../../rules/input/motion.v1.json) says how each call moves the value and which spec it takes by default. The facts around the call come with the fact: `values` has the value before the call and the one it goes to, `startsAfterMs` when the application calls, `stopsAfterMs` when it stops the animation that `running` starts, `fraction` where a seeking transition is held, and `velocity` the speed of the value when it starts. Compose ends a spring once its swing can no longer reach past `visibilityThreshold` of the goal, so a spring with a threshold becomes a curve of points with that length. A transition that seeks on without a spec goes on by the clock of its animations; with one, the share of its way follows that spec. A fling (`ScrollableDefaults.flingBehavior`, `animateDecay`) goes on from `velocity` by the decay of its spec. Compose cuts the length of a spline fling to whole milliseconds and reads the curve from a table of 100 even times, in straight lines between them.

A scroll that the application starts goes by a spring as well. `ScrollState.animateScrollTo` and `animateScrollBy` take `spring()` from the position before the call. `animateScrollToItem` of a lazy list or grid moves by one spring only to an item in view, which the adapter says by `inView`; Compose scrolls toward an item out of view in steps that the items coming in decide, and that stays a gap. `PagerState.animateScrollToPage`, `CarouselState.animateScrollToItem` and `ScrollFieldState.animateScrollToOption` take `values` in pages, with `pageSize` (a page with its spacing) and `visiblePages` from the layout. A page out of view and three or more pages away is first jumped to, as many pages before it as show at once. `animateZoomBy`, `animatePanBy` and `animateRotateBy` of a `TransformableState` go from their start (zoom 1, pan and rotation 0) to their target with `SpringSpec(stiffness = Spring.StiffnessLow)`. The application decides what the change moves, so the fact converts only when it names `input`. `animateBy` moves the three together, and they end with the last of them: the adapter gives all their distances as `together`. `BringIntoViewSpec` stays needs-context: Compose retargets that scroll every frame, so it is not one spring, and it is still to be measured. The scroll positions are whole pixels, so their rows allow half a pixel. A Compose `shared` fact keeps the element of the other screen whose `rememberSharedContentState` has the same key as `matched`. The element is shared unless its config turns it off. `SharedContentConfig()` and `SharedTransitionDefaults.SharedContentConfig` leave it on. A config of the application says it with `isEnabled`, which comes as `enabled`; `enabled: false` leaves the element without shared motion. The deferred phase of a `DeferredTransition` follows the application's gesture and stays needs-context. A fling that snaps (`rememberSnapFlingBehavior` of a lazy list or grid, `snapFlingBehavior` with their providers) runs a spline decay toward a place one average item short of its end. At the first frame of the screen past that place, a `Spring.StiffnessMediumLow` spring takes the content on with the speed of that frame. It goes to the next snap point in its direction, or to the nearest one under 400 dp/s, and stops there rather than swing past. Compose decides both steps at frames of the screen. So the fact gives `frameMs`, the `density`, the average `itemSize` of the items in view and the `snapPoints` where an item sits at the snap position. The keyframes are the whole-pixel places that the list shows at those frames. A provider of the application stays needs-context. `PagerDefaults.flingBehavior` works the same way with pages. The decay says how many pages the fling would pass, and `pagerSnapDistance` holds that within its pages (one by default, so then there is no decay). The decay goes to one page short of there. A fast fling then snaps to the next page start in its direction. A slow one goes by the drag that ended in it: past `snapPositionalThreshold` of a page it goes on to the next page, past the smaller of 56 dp and half a page it goes back to the page it left, and otherwise to the nearest page. The fact gives `pageSize`, `pageSpacing`, `pageCount`, the `bounds` of the scroll position and the `dragDelta` of the finger, 0 for a fling that the application starts. The carousel's flings stay needs-context: their keylines decide where the pages snap. The fling of `AnchoredDraggableDefaults` picks an anchor from the `anchors` that the fact gives. Without a speed it picks the nearest anchor, at 125 dp/s or more the next one in its direction, and slower it goes on past half of the way between the two anchors and back otherwise. It snaps there by its spec. A spring takes the speed and stops at the anchor at the frame it would pass it. `animateToWithDecay` goes to `values.to` by the decay when the decay would reach it, and stops at the frame that passes it. Otherwise, or against the speed, it goes by the snap spec. A Material 3 tooltip fades by the scheme's fast effects spec and scales from 0.8 by its fast spatial spec as it shows and hides ([Tooltip.kt](https://android.googlesource.com/platform/frameworks/support/+/androidx-main/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/Tooltip.kt)). In `AnimatedContent` the content that comes has the `targetContentZIndex` of its transform. The one that goes keeps the z-index it came with, which the fact gives as `initialContentZIndex`. With equal ones the content that comes is above.

A carousel of material3 flings by its pager. `CarouselDefaults.singleAdvanceFlingBehavior` is the pager fling that passes one item at most, `multiBrowseFlingBehavior` the one that goes to the item the decay reaches, both with a spring of stiffness 400 to the snap; `noSnapFlingBehavior` is the decay alone. An item snaps where its keylines put it rather than at the start of the view; the adapter gives that place of each item as `snapPositions`, beside the facts of the pager. The Compose host reads the snap positions from the carousel's pager and records its flings in [`compose-started.json`](../../fixtures/native-motion/compose-started.json).

A Flutter scroll view that a finger lets go of is a `started` fact with the physics as `call`, or a widget such as `PageView` with its `physics` among the `arguments` ([`flutter-physics.json`](../../fixtures/native-motion/flutter-physics.json)). Without a physics of its own the view takes that of `targetPlatform`: clamping on Android, Fuchsia, Linux and Windows, bouncing on iOS and macOS. `values.from` is the place, `velocity` the speed of the scroll position, `extents` the least and most scroll offset, `viewport` the length of the view, and `pixelRatio` and `refreshRate` those of the screen. The physics makes the simulation that `createBallisticSimulation` makes: clamping content stops at an edge and springs back from past one, bouncing content slows by friction (with a steady loss for `ScrollDecelerationRate.fast`) and a spring takes it back, and a page view springs to the page that the place and the speed choose. A fling slower than `1 / (0.05 × pixelRatio)` points per second does not move. Flutter tests at each frame whether the simulation is done and leaves the content where that frame has it, so the place the content stops at depends on `refreshRate`. Content let go of past an edge without speed comes back by the rubber band spring of `BouncingScrollPhysics`, which halves its distance each 70 ms.

An Android window that a navigation brings or takes away is a `navigation` fact. Its `attribute` is the one the system reads for that navigation, such as `activityOpenEnterAnimation` for the activity that opens and `activityOpenExitAnimation` for the one it covers. `windowAnimationStyle` is the style that the window's theme names. The style names an animation resource for the attribute, and that resource comes in or goes out as `presence`. The styles and resources of the platform are in [`android-windows.v1.json`](../../rules/input/android-windows.v1.json), written from the resources that layoutlib ships; the application's come as `styles` and `resources`. A style without the attribute, or with `@null`, shows the window at once. A share of the parent is one of the screen, read only for a window as large as the `screen`. Of the set, `zAdjustment` keeps the window above (`top`) or below (`bottom`) the other while it moves, and `hasRoundedCorners` clips it to the corners of the screen, whose radius is the fact `screenCornerRadius`. `detachWallpaper` concerns only the wallpaper, which dui does not draw. Android no longer draws the deprecated `background` of a window animation, and a set with `showBackdrop` stays unresolved. A fragment of the platform (`android.app.Fragment`) reads `fragmentOpenEnterAnimation` and the other fragment attributes of the same style, which name animator resources: their animators run on the fragment's view, all at once or, with `ordering="sequentially"`, each after the whole of the one before. An animator starts with the frame after the one it is started in. A popup window (`popup`) takes its window animation style from `popupAnimationStyle`. `@empty` gives none: the Material list popups run transitions instead. The default style gives the drop-down styles to a popup that drops down from its anchor (`isDropDown`), from below or above it (`aboveAnchor`), and none to any other popup. Forty attributes of seven platform styles were compared with what the Android host's framework does.

The screen under the windows of an Android navigation is a `navigationBackdrop` fact with the `windows` of the navigation, each with its `attribute`. A window animation that shows a backdrop (`showBackdrop`) gives the screen a background for as long as the longest window animation runs. Its color is the navigation's `optionsColor`, else the animation's `backdropColor`, else the task theme's `colorBackground` where that is opaque, always without alpha. A task that opens or closes lays the overview background of the system's palette, which the wallpaper gives, so it stays unresolved unless a window is `translucent` or the `wallpaper` shows. A shown window whose frame moves, such as a dialog that the input method pushes up, is a `windowMove` fact with its place `before` and `after`. It slides from the old place over `window_move_from_decor` (400 ms, `decelerate_quint`), unless the theme sets `windowNoMoveAnimation` or the window is `pinned`. Both come from the window manager's source, which the layoutlib host does not run.

The views of an Android window or fragment while a side of a navigation runs its content transition are a `windowTransition` fact. Its `attribute` is the side, such as `windowEnterTransition` for the window that comes and `windowReturnTransition` for the one that goes back, or `fragmentEnterTransition` for a fragment. The `theme` of the window and its own `items` name the transition resource of the side; the application's resources come as `transitions`. A return side without its own transition takes the enter one, and a reenter side the exit one. `@null`, or a theme without `windowActivityTransitions`, moves nothing. The views that move are those the framework takes (`captureTransitioningViews`): each visible view, or a group that moves as one, which is one with `transitionGroup`, a background, a transition name or an outline of its own. A view off the window or shared with the other screen does not move. The fact gives these `views` with their boxes, the element's `node` among them, and the `window` or, for a fragment, its container `root`. A transition takes the views its targets allow, by id, transition name or class, after its exclusions. `fade`, `slide` and `explode` move the views that come in or go out. Slide and Explode wait for each view by its place: a slide by its distance from the edge, an explode by its distance from the `epicenter`. The longer wait of each is less that of the nearest, on the pixels of `density`. A set plays its children together, or one after the other with the frame after the last animator ended, on the frames of `refreshRate`. A view takes its first value at once and holds it while it waits. A side whose overlap flag is false waits for the other side to go, by `waitsMs`, which `transitionLength` reads from that side's facts. The window background (`part: "background"`) fades in over `windowTransitionBackgroundFadeDuration` while the window comes the first time. On the return side it fades out once the system has made the window translucent, a time that the application does not set, so it stays unresolved. Explode sends a view at the epicenter in a random direction, which also stays unresolved. Twelve takes on the Android host compare the views of the theme's fade, slides, explodes and a sequential set, coming and going, to a thousandth of a dp. The coordinators that pass a side between two activities do not run in layoutlib, so their defaults, overlaps and the background are read from the framework's source.

A shared element of a side is a `windowTransition` fact whose `attribute` is a shared element side, such as `windowSharedElementEnterTransition`. It is given to the element of the window that comes, with the `matched` element that has its transition name on the other screen. A return side, which takes the enter transition when it has none of its own, is given to the element of the window that comes back. The ChangeBounds of the side's transition moves the element from the matched box to its own, with its content laid out once, as the host's ChangeBounds takes show. In a window the element is painted above the rest in the window's overlay, unless `windowSharedElementsUseOverlay` is false; in a fragment it moves in its place. The exit and reenter sides hand the element over and keep its box. ChangeTransform, ChangeClipBounds and ChangeImageTransform change only what differs between the two elements: where the adapter says they differ in it (`differs`), the side stays unresolved. A ChangeBounds along a path motion also stays unresolved.

A change of scene on Android is a `sceneTransition` fact: the views of the scene root, `before` and `after`, the element's `node` among those after (or `gone` among those before), the `fromScene` and `toScene` names, the transition `manager` and the scene `root`. The manager's transition for the two scenes runs, else its transition for the scene that comes, else AutoTransition, which fades out what goes, moves what stays and fades in what comes, each after the other. Views of the two scenes match by the transition's `matchOrder`, by transition name and then by id by default, where only one view of each scene has it. A view that comes or goes with its parent does nothing of its own. ChangeBounds moves a matched view from its `matched` box by its place in its parent. A window with `windowContentTransitions` changes scene each time its content is set after the first, by its `windowContentTransitionManager`, from the application's `managers`. Two takes on the Android host, an AutoTransition and a slide, match the converter to a thousandth. A view whose parent changes, where the two parents lie apart, is moved by ChangeTransform (`reparent`) from where the old parent put it on the screen. With ChangeBounds at the same timing, as in `@android:transition/move`, the box moves on the screen in a straight line. It is drawn above the scene (`topLayer`) unless `reparentWithOverlay` is false (`scene-reparent*`, to the whole pixel that ChangeBounds sets). Items of a list with stable ids, which the list matches by its adapter's ids at run time, stay unresolved. So do a set whose transitions match in different orders, a view that moves in a parent that moves too, a view of a new parent without ChangeTransform's `reparent` or at another timing, and a path motion.

An Android popup window that comes or goes by the transitions of its style is a `popupTransition` fact. Its `attribute` is `popupEnterTransition` or `popupExitTransition`; a popup without an exit transition goes by a copy of the one it came with, and `@null` has none. The style is the application's `items`, or the platform's style that the `theme` names for the kind of popup, such as `listPopupWindowStyle` (`popups` in [`android-windows.v1.json`](../../rules/input/android-windows.v1.json)). The fact has the `size` of the popup's background, the `epicenter` (the anchor's box relative to the popup, or `null` for a popup shown at a place without one), the `density` and the `refreshRate`. The platform's popups reveal themselves from the anchor while they fade in: the background is moved so that its middle is the anchor's, cut to the anchor's box, and raised from no height to its `popupElevation`, and each frame moves it by whole pixels. So the reveal is a keyframe for every frame of the device ([`android.json`](../../fixtures/native-motion/android.json), `popup-*`). A popup that goes is hidden when the first transition of its set ends, as each one hides it at its own end.

The fullscreen area of an input method runs the `effect` of `imeExtractEnterAnimation` or `imeExtractExitAnimation` from its theme as the extract view or the candidates come or go while the input method is shown. The platform's input method themes name fades of `config_shortAnimTime` ([`android-windows.v1.json`](../../rules/input/android-windows.v1.json)).

A child of an Android group with a layout animation is an `effect` fact with the group's `layoutAnimation` controller and the child's `place`. The place is `{ index, count }` among the children, or `{ column, row, columns, rows }` for a `gridLayoutAnimation`. A GridView fills the grid by its columns. The controller starts each child's animation later: by its index times `delay` of the animation's duration, the other way for `reverse`, or in a grid by `columnDelay` and `rowDelay`, after `direction` and `directionPriority`. The wait goes through the controller's interpolator, and the arithmetic is Java's, in floats. The duration of a set without its own is that of its longest child. A random order takes its places from `java.util.Random`, so it stays unresolved. Eight takes on the Android host match the start offsets that the framework gave each child exactly.

A compiled resource holds a dimension or a share as a complex value: a 24-bit number whose radix keeps 23, 15, 7 or no bits after the point. So `110%` is read as 1.0999756. A path interpolator (`fast_out_slow_in`, `<pathInterpolator>` and the others that Android draws as a path) reads a table of points in straight lines, which `Path.approximate` makes to within 0.002, not the curve itself. These rules come from the public sources of [`ResourceTypes.cpp`](https://android.googlesource.com/platform/frameworks/base/+/main/libs/androidfw/ResourceTypes.cpp) and [`Path.cpp`](https://android.googlesource.com/platform/frameworks/base/+/main/libs/hwui/jni/Path.cpp).

A `scrollTo` fact is content that SwiftUI scrolls to a `target` or keeps in place while its size changes ([`swiftui-scroll-places.json`](../../fixtures/native-motion/swiftui-scroll-places.json)). With a `scrollTargetAnchor` that part of the target lies at the same part of the view; without one the view goes no further than it must. Content that gets longer keeps its offset, except that content at the place of its `defaultScrollAnchor` stays there unless `scrollContentOffsetAdjustmentBehavior` is `disabled`. What moves beside the caret of a drop takes the caret's spring (stiffness 400, damping 35).

A `phases` fact is a view that goes through `phases` with one of `animations` on the way to each, without end or `once` for a trigger ([`swiftui-phases.json`](../../fixtures/native-motion/swiftui-phases.json)). The next phase begins when the duration of the animation is over. For a spring that is one undamped swing, `2π √(m / k)`, although it has not come to rest; for an `interpolatingSpring` given by its constants SwiftUI leaves the mass out of it. A spring that follows takes over the place and the speed, and a curve blends from the spring that goes on under it to its own end. The first rounds then differ from the later ones and are an animation of their own. `Transaction.tracksVelocity` changes nothing that shows: a spring after a finger begins at rest, with it and without it ([`swiftui-followed.json`](../../fixtures/native-motion/swiftui-followed.json)).

A property animator that waits, runs backwards or goes on, and a transition that a finger drives, take their state from the fact: `fractionComplete`, `isReversed`, `isRunning`, `finalPosition` and what `continueAnimation` got, or the `percentComplete` of the finger and whether the transition `finishes`. UIKit starts the rest of the way anew: a curve goes on from where it has the value that shows, and a spring takes the way that is left. The host of Mac Catalyst records these with its clock held (`uikit-running.json`). A motion effect and the layout between two layouts of a collection view stand still at the place of the viewer or the `transitionProgress` that the fact gives.

Core Animation's own values convert from the same host. Its clock can stand still, so a layer is compared at exact times (`uikit-layers.json`). Cubic keyframes take their tangents from `tensionValues`, `continuityValues` and `biasValues`, and paced ones their times from the distances. A `path` gives a movement, with a turn for `rotationMode`. An additive value uses `composition`, a cumulative one goes on from the repetition before, and each animation of a `CAAnimationGroup` becomes one of its own on the clock of the group. A tile of a `CATiledLayer` fades in evenly in 0.25 seconds or in its `fadeDuration`; `cargo run --locked -p dui-check --example motion-host -- record tile-fade --write` records that in [`tile-fade.json`](../../fixtures/native-motion/tile-fade.json). Copy `k` of a `CAReplicatorLayer` shows its content as it was `k` times `instanceDelay` earlier, and the delays of replicators within each other add up; that is the style property `repeatedCopyDelay`. An animation that the app does not keep at its end is over for all copies when it is over for the first of them. One that is kept without a fill mode is taken to end so too, although there every copy goes on to its own end. `cargo run --locked -p dui-check --example motion-host -- record copy-delay --write` records both in [`copy-delay.json`](../../fixtures/native-motion/copy-delay.json).

A `KeyframeTrack` of SwiftUI with cubic or spring keyframes needs its `initialValue`. `KeyframeTimeline` gives the value at any time, so [`swiftui-tracks.json`](../../fixtures/native-motion/swiftui-tracks.json) compares whole tracks. A track of a value with several numbers (`AnimatableValues`) moves each number as a track of its own would, so the producer gives one fact for each property. A cubic keyframe takes its speeds from its neighbours, and a spring without a duration ends with 0.0001 of its way left. The converter follows SwiftUI also where the answer is odd, such as the speed after a spring that creeps. An animation that the application writes itself (`CustomAnimation`) comes with `samples`: `[seconds, share of the way]` from 0 to its end, which `Animation.animate` computes for a way of 1. They become a `points` easing, and `repeatCount`, `speed` and `delay` apply to it as to any other: on the way back SwiftUI runs the same samples forward from the other end. [`swiftui-customs.json`](../../fixtures/native-motion/swiftui-customs.json) has what a view showed, the same on iOS and macOS.

A piece of `glassEffect` that comes or goes in a `GlassEffectContainer` depends on the other pieces, so its fact has `glass`: the pieces `before` and `after` the change in the order of the views, each a box with its `node` and, where the source gives one, the `id` of `glassEffectID`; its own `node`; the `spacing` of the container (8 without one); and `content`, the nodes that lie on it with their boxes. Both hosts show the same ([`swiftui-glass.json`](../../fixtures/native-motion/swiftui-glass.json)). With `matchedGeometry`, the default, a new piece becomes out of an old one when one covers half of the other (of the smaller area), one old piece for each new one: the glass goes from box to box, and the contents fade into each other, the new one from 0.2 of its size and the old one down to it. Otherwise a piece within the `spacing` of another that has more than a third of its area comes out of the nearest such one: from a box no larger than that piece, at its side, at 0.2 of the size. One without such a neighbour, and every piece with `materialize`, comes from 1.2 times its size, but at most 16 points more on each axis, and fades in. What lies on these fades in and has a blur of 10 that goes to 0. A piece that goes takes the same way back. All of it is straight along the way of the animation, whichever that is, and the contents keep their layout while the glass has another size (`decorationArea`). When every piece has an `id` and the list of them stays the same, nothing comes or goes. Close pieces of glass flow into one outline, which the model does not have: it draws each with its own.

A text whose glyphs change one by one has them as `glyphs` in its fact: those of the text `before` and `after` the change, each with its `text`, the box of a text that has only this glyph, and the box of its `ink`, all as they lie in the new text. The converter hides the new text while it changes and returns each glyph as one of the `parts`, with its `text`; the old text goes at once. `ContentTransition.interpolate` fades the old and the new glyphs into each other along the animation of the application. They add up (`blendMode: plus-lighter`) inside the text, and nothing moves, not even what both texts have in common. `numericText` keeps the glyphs that both texts begin with and those that both end with, and moves them along that animation. All others change, also one that is the same in both texts, and each on two springs of the system, whatever the application gives: opacity, size (from 0.4) and blur (from a quarter of the height of the ink) on one with a stiffness of 350 and a damping of 37.4, and the way of 0.6 times the height of the ink on one of 235 and 17. A new glyph comes from below and an old one goes up, or the other way round with `countsDown` or when the `value` is smaller than the `previousValue`. The first one on each side begins at once, and the next ones follow after 0.12 s each, or faster, so that the last one begins no later than after 0.16 s. A glyph that keeps its character but gets another font stays unresolved. The hosts hold the time that SwiftUI reads, so that a recording does not depend on what else the Mac does, and both show the same ([`swiftui-texts.json`](../../fixtures/native-motion/swiftui-texts.json)).

A `scroll` fact is an element that changes with its place in a scroll view: `scrollTransition` with the `size` of the element along the `axis`, the `viewport`, and one of the `values` for each phase. It becomes keyframes on the `view` timeline of the element ([`swiftui-scrolls.json`](../../fixtures/native-motion/swiftui-scrolls.json)). The `animated` form is a `change` instead, at the moment when half of the element is seen.

Transitions between two contents or screens are compared as pictures and layers (`uikit-transitions.json`, `uikit-screens.json`). `CATransition` fades both contents while they move, and `startProgress` and `endProgress` cut it. A flip of `UIView.transition` turns around the middle of the element with the eye at 1.5 times its width and height together, under a shade of up to 75% black, so it needs the `size` of the element. Screens cover, dissolve and flip with UIKit's own spring or curve; `.presenting` after the name of the flip gives the screen below. Table rows take 0.3 s. Contents of SwiftUI are drawn with an animation that stays at one share of its way ([`swiftui-contents.json`](../../fixtures/native-motion/swiftui-contents.json)): `blurReplace` starts from 90% of the size and a blur of 7 points, and `upUp` goes away to 110%. The transition types (`MoveTransition(edge:)`, `AsymmetricTransition`) read like the members of `AnyTransition`, and an offset takes a size or two numbers. A `CABasicAnimation` with a `CAValueFunction` animates that one part of the transform. The page curls stay `open`: they bend the page over a mesh.

A screen that zooms out of an element (`UIViewController.Transition.zoom`, SwiftUI's `navigationTransition(.zoom)`) needs its `size`, its `background` and `cornerRadius`, and the `source`: the `node` of the element, where it is on the screen, and its own background and corners. A box goes from the element to the screen. The screen and a copy of the element lie in it, and the new one is there after 65% of the way. The converter returns what UIKit adds as `parts`: the shade over the screen below, the ground of the box, and the copy, whose `copyOf` names the node to copy. Several parts `before` an element keep their order. `.source` after the name of the transition hides the element while its copy moves, and `.presenting` keeps the screen below. UIKit moves these layers frame by frame on a spring of 0.34 seconds, so [`uikit-zooms.json`](../../fixtures/native-motion/uikit-zooms.json) holds frames with their times; the converter is within 0.25 points of them. On its way back SwiftUI also makes the box up to 34.67 points narrower, a frame behind the way at 60 frames a second. A `dimmingVisualEffect` is one more part over the shade: `backdropBlur` blurs and saturates what is behind it and `background` is its color, each as far as the box has gone. `regular` and `prominent` need the `colorScheme`. The system materials stay `open`, because Mac Catalyst draws those of the Mac. The elements beside the source do not move: it keeps its place and its size, and only its opacity is 0 while its copy moves. With `matchedGeometryEffect` too the neighbours have their final places at once (`keepsPlace`), but the content is laid out again at each size of the box, so there is no `scaled`.

A `symbol` fact is an effect on an SF Symbol: the `effect` with its way (`bounce.up`, `replace.downUp.wholeSymbol`), the `phase` of one that comes or goes, the `options` for speed and repetition, and the `layers` when the effect goes through the nodes of the symbol one after the other. `runs` says what starts it in SwiftUI, a new `value` or a switch that is `active`, and `removed` that it ends. A wiggle to a side needs the `pointSize`. The hosts draw the symbol frame by frame, and its place, size, angle and opacity are read from the picture ([`uikit-symbols.json`](../../fixtures/native-motion/uikit-symbols.json)). Symbols that draw their lines, magic replacements and a wiggle without a way stay unresolved.

AppKit has a host of its own, `scripts/platforms/appkit-motion-host`, whose windows are never shown on a screen; `node scripts/platforms/appkit-motion.mjs` records [`appkit-motion.json`](../../fixtures/native-motion/appkit-motion.json). The layers, keyframe tracks, contents and scroll transitions of the UIKit fixtures look the same there, so `macOS` takes the rules of `iOS` and adds what differs. In a layer whose y axis goes up, `fromTop` and `fromBottom` of a `CATransition` change their sides, so they need the `yAxis` of the view around it (`up`, or `down` in a flipped one). Views of `NSViewController.transition` take 0.6 s, rows of `NSTableView` 0.2 s and pages of `NSPageController` 0.25 s. A page that lies on another one has a shadow in the dark appearance only, so it needs the `colorScheme`; `.back` after the name of the style is the way back. A scroller that lies over the content flashes for 1.25 s. Pictures of an animated `NSImageView` keep their own times, but none is shorter than 1/30 s. An effect of a symbol that is removed leaves an `NSImageView` scaled, where UIKit and SwiftUI bring the symbol back. A popover fades in while it grows from the tip of its arrow, on a spring with a response of 0.32 s and a damping ratio of 0.8, and goes back on one of 0.35 s and 0.85, so `NSPopover.animates` needs the `anchor`: the side of the popover where the arrow is. The window server moves that window. The host opens it far outside every screen, asks the server for its frame and opacity (`CGWindowListCopyWindowInfo`) and stops if it would come near a screen. Stays `open`: a dragged picture, as a drag takes the mouse of the person at the Mac and the documentation gives no time.

The mark under a chosen Material tab of Flutter grows on its way to the next one and shrinks again: the box takes the `stretch` way, unless the mark is as wide as the tab.

A veil is one color that a transition lays over or under a screen. It is no node of the application, so the converter returns it as one of the `parts` beside the `animations`: an absolute node that covers its box, last inside the element, or before or after it in the parent, with a fading `background`. Compose's `unveilIn` and `veilOut` lay it over the content, or over the parent with `matchParentSize`; Flutter's zooming page lays it under the page that comes. Both were read from pictures of the hosts, every 40 and 25 ms, with the size and the opacity of Flutter's two pages.

The page below a sheet of iOS (`CupertinoSheetRoute.delegatedTransition`) moves down by 7% of its height, shrinks around the middle of its top and gets darker, or lighter in the dark theme. Round corners cut it on the way: they start at those of the device, which Flutter takes as 0.9 times the room at the top (none when that is 20 or less), and end at 12. The fact gives the `size` of the page, the `brightness` and `topViewPadding`. The cut is Flutter's rounded superellipse as a path, and it goes away with the sheet. A page that is a sheet itself takes `CupertinoSheetTransition.secondary`. Seven cases were compared with the host's widgets every 25 ms.

A Flutter page route that the navigator pushes or pops is a `route` fact with the route's `type`, its `side` and the `targetPlatform`. On the `pushed` side a `MaterialPageRoute` takes the builder of its theme's `pageTransitionsTheme` for the platform, or the default one (`PredictiveBackPageTransitionsBuilder`, which fades forwards, on Android, Cupertino's slide on iOS and macOS, the zoom on Windows and Linux), and runs as long as that builder says, 450 ms for the fade and 300 ms for the zoom. A `CupertinoPageRoute` always slides for 500 ms, and a full-screen dialog rises. A route class that overrides `transitionDuration` or `reverseTransitionDuration` gives them among its `arguments`, and each way runs for its own length. On the `below` side the fact names the route above in `next`: the page below follows it by its own builder when both routes have the same transition for it, by the one the route above hands down (`receivedTransition`) when they differ, and not at all under a full-screen dialog. It goes as long as the route above comes and comes back as long as it goes. The rules are those of `MaterialRouteTransitionMixin`, `PageTransitionsTheme`, `CupertinoRouteTransitionMixin` and `ModalRoute.didChangeNext` ([`routes.rs`](../../crates/dui-native-map/examples/platforms/routes.rs)); a route class of the application has no rule. On Android both pages are measured in Flutter's host, for the default route and a route with lengths of its own ([`flutter-routes.json`](../../fixtures/native-motion/flutter-routes.json)).

The navigation bars of two iOS screens do not move with their screens (`transitionBetweenRoutes`). Each part of both bars flies above them: the backgrounds go with the curve of the screens, the buttons fade, a new title comes from the edge, and the old title turns into the label of the back button in size, weight, spacing and color. The model needs no copies: the parts themselves are painted above the screens (`topLayer: painted`) and keep their place in the bar (`holds`). One fact stands for one part: its `role` (`background`, `leading`, `backChevron`, `backLabel`, `middle`, `largeTitle`, `trailing` or `bottom`), the `side` of its screen (`below` or `above`), and both `bars` with their `width`, `large` for an expanded large title, `userMiddle`, `searchable`, `border`, the `parts` with their `box` (and the `textBox` inside it, where they differ) and the `styles` of `title`, `largeTitle` and `back`. Six pairs of bars were compared with every part of the host's flight, there and back, also from right to left. A swipe back, which moves the screens with the finger, and a flight that turns around on its way are known only in playback.

The circle of ink under a pressed Flutter control is such a part as well, under the content of the control. A free circle is a round node that scales; one that the control cuts off covers the control and is clipped to the circle, which may reach its corners. `InkRipple`, `InkSplash` and the circle behind a checkbox, a radio button and a switch convert. The fact gives where the finger is, in pixels from the middle, and whether it stays: only playback knows both. They were compared with every circle the host draws, as place, radius and opacity. `InkSparkle`, the default on Android, becomes two such nodes with a [`ripple`](source-model.md#platform-mapping-for-layered-fills) paint, one for the circle and one for its glitter, because the two fade at different times. The noise starts at the `turbulenceSeed` of the fact, or at 1337, where Flutter's debug builds start; a release build starts at random. Ink that its control does not cut off, and a `customBorder`, stay unresolved. It was compared with Flutter's pixels at five times.

A marquee runs content that is too long for its box past it, with a copy of itself behind: Compose's `basicMarquee` rests before each run, and an Android `TextView` after it. The target is the node around the content, inside the box that cuts it; it moves, and [`repeatedCopies`](source-model.md) draws its content once more. The fact gives the widths of the content and its container as `sizes`, because the distance and the time follow from them. Compose was compared by which column of the content a place shows, from the left, from the right and with a negative velocity; Android follows the constants of its public source, and its [host](#android-motion-host) runs it that way.

Other distances depend on the container as well, and they become a [`translateInContainer`](source-model.md#6-style): a percentage of the container's content box, so the same fact holds at every viewport. This covers Compose's `slideIntoContainer` and `slideOutOfContainer`, Android's `Slide` and the `%p` of its animation resources. The marquee keeps pixels, because the platforms give its speed in dp per second. A slide of Compose that needs only the size of its own content becomes a percentage. All directions were compared with the Compose host, with and without a container that changes its size; an enter counts from the size that the container had before, which the fact gives with the new one as `sizes.containerBefore` and `sizes.container` when they differ. A value that is a place in the parent (`x`, `y`, a layer's `position`) becomes a distance from `place`, where layout puts the node. Two Android properties that follow `pathData` get keyframes along the path at one speed, at most half a pixel off, as in Android itself.

A Flutter builder (`AnimatedSwitcher.transitionBuilder`, `CupertinoDialogRoute.transitionBuilder`, the two of `DualTransitionBuilder`) is the application's own code, so what moves depends on it. Where it returns a transition of the framework around its child (`FadeTransition`, `ScaleTransition`, `SlideTransition`, `RotationTransition`, `SizeTransition`, also one inside another), the fact gives that call and it is converted, with a `Tween` or `CurvedAnimation` between. Any other widget in the builder leaves the motion unresolved.

A scroller that a fling runs into its end glows there on Android before version 12 (API level 31) and under Flutter's `GlowingOverscrollIndicator`. The fact names the widget (`OverscrollConfiguration` of Compose, `EdgeEffect` of an Android view, or that of Flutter) with its color, and gives as `impact` the `side` and the `velocity` in the platform's own unit per second; for Android the `apiLevel` decides whether it glows at all. The glow is a part of the scroller: a node at the edge, cut to the slice of a circle that the platform paints, which grows from the edge and fades. Its lengths and sizes come from the public sources of [Android `EdgeEffect`](https://android.googlesource.com/platform/frameworks/base/+/main/core/java/android/widget/EdgeEffect.java) and [Flutter](https://github.com/flutter/flutter/blob/stable/packages/flutter/lib/src/widgets/overscroll_indicator.dart); six cases were compared with what the Flutter host paints. Not given: the glow under a finger that still pulls, whose size depends on the whole way of the finger, and its place off the middle.

Since version 12 Android stretches the content instead (`overscroll` of Compose, `EdgeEffect` of a view), and so does Flutter's `StretchingOverscrollIndicator`. This becomes keyframes of the filter [`edgeStretch`](source-model.md#6-style) on the scroller. Android's spring moves the distance, so its `impact` also gives the `length` of the scroller in the pixels of the velocity; Flutter's spring moves the strength itself. For content that a finger lets go of, `impact` says how far it was `pulled`, as a share of that length, with the velocity of the finger away from the content. An effect without a visual part (`withoutVisualEffect`, or none at all) draws nothing, and one that the application writes stays unresolved. Six Flutter cases were compared with the host, and the shape of the stretch with the pixels of Flutter's own shader (`flutter-host/test/stretch_test.dart`, which needs `--enable-impeller`). The Android numbers come from the source of `EdgeEffect` and were not yet compared with a picture.

A Flutter bar with `stretch` keeps its place while the list below it is pulled down, so it grows by the pull. The fact names the part by its `role`: the `bar` and the `background` of a `FlexibleSpaceBar` change their height from the `extent` at rest, `blurBackground` adds a node that blurs it, `fadeTitle` fades the title, and the large title of `CupertinoSliverNavigationBar` gets up to a tenth larger. `spec` is the simulation that brings the list back; a list that was let go at rest takes `BouncingScrollPhysics.rubberBandSpring`. Flutter ends that movement at once when less than a device pixel is left, and the model lets it run out.

An item of a Flutter menu has its turn by its `index` among `count`. The panel, its items and the lens over text were compared with the values of the host's own widgets.

An effect of an Apple symbol becomes tracks of the symbol's node, or of a node for each of its layers when the fact names them as `layers`: every layer then has its own turn, at most three frames after the one before. The `effect` may be a name with its ways (`bounce.down.wholeSymbol`) or a call with arguments, and `options` takes `speed`, `repeat` and `delay`. Bounce, wiggle, scale, appear, disappear, rotate, breathe, pulse, variable color and the replacement of one symbol by another convert. UIKit was held at single frames by the time of its display link, and size, place, angle and opacity were read from the pixels; the replacement and the effects that SwiftUI shares run by the same curves there. Not known from outside the symbol, and so unresolved: the way of a `wiggle` that names none, which layers turn together in `rotate`, the lines of `drawOn` and `drawOff`, and the magic replacement.

Two marks that a control paints itself come and go. The indicator of a scroller fades out some time after the gesture that scrolls: keyframes of `scrollbarColor`, for the scroll bars of Flutter, Compose Material 3 and Android. The cursor of a Flutter field blinks: keyframes of `caretColor` that repeat every second, either on and off or in the five steps of a cursor that fades, whose times were measured to the millisecond. A fact gives the colors; where a theme or the platform decides one, or whether the cursor fades, and the fact does not say it, the input stays unresolved. UIKit's cursor is a view of its own, `UITextCursorView`, and its `background` fades in steps.

Two more views of UIKit move by themselves ([`uikit-widgets.json`](../../fixtures/native-motion/uikit-widgets.json)). The filled part of a page indicator grows from 8 to 26 points over the time the page stays; with a `UIPageControlProgress` it stands where the application puts it. A `pictures` fact holds the pictures of an `animationImages` sequence, and becomes keyframes of the `background` of a part that covers the element. Each picture has the same time, 1/30 second unless `animationDuration` says otherwise, and the sequence repeats without end unless `animationRepeatCount` is above 0. UIKit shows it in place of the element's own picture, so an element that has one stays unresolved.

An `<animation-list>` of Android is a `pictures` fact as well, whose `spec` gives the `durations` of its items and `oneshot`: each picture shows for its own time, and the list starts again or stays at its last picture. With `asBackground` the pictures take the place of the element's own background. `<extend>` in an animation resource lets the edge of a window go on past it while the window slides, and becomes keyframes of the filter [`edgeExtend`](source-model.md#6-style); a fraction needs the `size` of the window. The system paints that extension, not the framework, so the host has no picture of it. That it repeats the outermost row or column of pixels follows from the public source of the [window animations](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/libs/WindowManager/Shell/src/com/android/wm/shell/transition/TransitionAnimationHelper.java), which leaves the corner between two extended edges empty, where `edgeExtend` fills it. No resource of the framework extends two edges that meet.

An `<animated-vector>` is an `animatedVector` fact: the animators of each `<target>` run on the group, path or clip path of its vector that has that name, which the adapter gives as `nodes` with their model `id`, `type` and attribute `values`. A group sets its rotation, scale and translation outright, so each keyframe replaces its part of the transform: the two axes of a part move in one track, the group keeps its own amounts of the other parts, and two axes on different clocks stay a gap. Path data morphs node by node, as Android allows it only between paths with the same commands. An arc that changes stays a gap, because Android blends the arc's own numbers. A color blends as `ArgbEvaluator` blends it: its channels raised to the power 2.2, the alpha apart (the model's `gamma`). A path interpolator's `pathData` is read as the table that `PathInterpolator` makes of it. With `reversed` every animator runs backwards from the end of the whole drawable. An `<animated-selector>` is an `animatedSelector` fact. A change between two items runs the drawable of the `<transition>` between them, backwards from a reversible transition's `toId` to its `fromId`, and a transition written later for the same two items takes the place of an earlier one (`AnimatedStateListDrawable.selectTransition`). The other item's picture shows when the transition ends. The splash screen's animated icon is an animated vector that runs for its own length; the shell no longer reads `windowSplashScreenAnimationDuration`. The Android host reads the nodes of the framework's radio button, check box and indeterminate progress drawables at every frame, forward and reversed, through an animated selector with a reversible transition, and the colors of `ArgbEvaluator` (`vector-*` in [android.json](../../fixtures/native-motion/android.json)). [android-vectors.json](../../fixtures/native-motion/android-vectors.json) pairs them with the converted animations, which `vector_motion.rs` samples with the model's own sampler: every value is within 0.001 of the host's, and the colors are exact. The host does not draw these drawables, because layoutlib runs every animator at the frame time of Studio's preview each time it draws one.

The shared elements of Compose are painted in the overlay of their `SharedTransitionLayout`. That layout gets [`topLayerScope: painted`](source-model.md#6-style), so the overlay is over its content, in its clip and opacity, and under what follows it. An element inside another shared one is cut by that one's `OverlayClip` unless it has one itself; the fact names the outer element with `cutBy`. The Compose host draws both ([`samples.json`](../../fixtures/native-motion/samples.json), `sharedNesting`).

A speed that the application hands a shared element with `prepareTransitionWithInitialVelocity` is a `started` fact with that call, the speed along its `input` in `velocity` and the screen's `frameMs`. The element's box moves by an offset that starts at 0 with that speed, one frame after the call, and comes back by the default bounds spring: critically damped at a stiffness of 400, ending within half a pixel. Compose reads the bounds spec before the application's bounds transform gives its own, so a spring or tween of the application does not change it; the Compose host measures that in [`compose-started.json`](../../fixtures/native-motion/compose-started.json).

A Compose layer that paints into a picture of its own has only its box to paint into, so it cuts what its content paints outside: with an opacity below 1, a blend mode, a color filter, a render effect or `CompositingStrategy.Offscreen`, and not with `ModulateAlpha` (`layerCuts` in [`samples.json`](../../fixtures/native-motion/samples.json)). The converter writes that cut as a `clipShape` of the box, or as `overflow: clip` where the shadow of the layer or the spread of a blur goes past the box. While an element fades, a track of `clipShape` with the composition `intersect` cuts it, and the clip goes when the opacity is 1 (`fadeCuts`). The layer cuts at its rectangle also where its shape is round, so `overflow: clip` then comes with `overflowClipRadius: 0`. A clip or a layer around a `scale` or a move, as in `alpha(0.5f).scale(1.5f)`, stays where it is while the element moves in it: the converter writes it as the rectangle that it is inside the transform, with its distances and radii divided by the scale, and a blur around a scale likewise. A shared element whose content is scaled is cut at the changing box while it fades (`clipsFading`; `sharedCuts`). One case stays open and is named: a cut around an element that turns, or around one whose blur or shadow it leaves whole.

[`rules/input/motion-inputs.v1.json`](../../rules/input/motion-inputs.v1.json) records one verdict for each assessed motion input: `converted`, `same-as`, `needs-context`, `not-visual` or `open`, the last three with the reason. [`fixtures/native-motion`](../../fixtures/native-motion) holds values at chosen times, computed from the documented formulas or measured, and the `native_motion` test in `dui-core` compares the sampler with them.

<a id="android-motion-host"></a>
#### The framework's own motion on the Android host

`node scripts/platforms/android-motion.mjs` runs the framework's classes with the library that also draws its [views](#measured-looks), sets its clock forward a frame at a time and compares what the views did with [`fixtures/native-motion/android.json`](../../fixtures/native-motion/android.json); `--write` records it again. It needs the host's folder and a JDK, no device. The tests read only the record. Positions are whole pixels of a screen at 2x, so half a dp is the finest step.

These do what the conversion takes from the public constants: `Slide` at all six edges, `Fade`, the `%p` of animation resources, `propertyXName` and `propertyYName` along `pathData`, `ArcMotion` and `PatternPathMotion`, `marqueeRepeatLimit`, and the glow and the stretch of `EdgeEffect`. The library runs the stretch's shader, so its picture could be compared too: it shows each line within 0.3 dp of where the formula has it. The speeds and lengths of `EdgeEffect` are pixels of the device, not dp.

The host also answers what the constants alone do not:

- **`animateLayoutChanges`.** `LayoutTransition` lists waits, but it clears them before it starts. A view that appears fades in from the first frame while the others make room, and one that goes fades out while they close up. Each part takes 300 ms.
- **Scroll bars.** A bar that a scroll has to show first stays 750 ms, a constant of `View`. One that is still visible stays for `scrollbarDefaultDelayBeforeFade`, which is 400 ms in the Material themes and 300 ms in the older ones. Then it fades evenly for 250 ms.
- **`ChangeBounds`.** The layout is the final one at once, and each target of the transition runs from its old bounds to its new ones. Without named targets that is every view, so the neighbours seem to follow; a neighbour that is not a target jumps to its last place on the first frame. The content is laid out once, at the final size, and never scaled. With `resizeClip` the view keeps its old size, a clip shrinks, and the final size comes at the end. Every box change of Android therefore has `keepsPlace` and `keepsContent` in its [`geometry`](source-model.md#9-motion).
- **`indeterminateBehavior` and `indeterminateDuration`.** They move the level of a drawable that does not animate itself, evenly from 0 to 10000 in the duration: `repeat` starts again and `cycle` runs back. The indeterminate drawables of the Material themes animate themselves and ignore both.
- **`animationResolution`.** `ProgressBar` has no field that keeps it, so it changes nothing.

### Recorded samples

`crates/dui-native-map/examples/samples/mod.rs` builds one sample fact for each write in the registry and records the result in [`fixtures/native-styles/samples.json`](../../fixtures/native-styles/samples.json). The converter test fails when the record is stale. The `native_style_fixtures` test in `dui-core` checks every recorded declaration, and every declaration in the per-platform fixtures, against the model's value rules for its property.

## Controls

A platform control such as `Switch(checked = true)` becomes the [`control`](source-model.md#platform-controls) of an element. [`rules/controls/bindings.v1.json`](../../rules/controls/bindings.v1.json) says which SDK class is which control, which look draws it, and what its arguments mean. The arguments that decide the kind are read first, in the order of the table, because another argument can mean something else for each kind: `state` of an `NSButton` is `checked` for a checkbox and `expanded` for a disclosure button. It binds the classes of the visible controls in the SDK snapshots: Android views 44, Material Components for Android 37 and 29 in its design before Material 3, Compose 89, Flutter 165, GTK 90, WinUI 112, iOS 115, macOS 101, Qt Quick 4.

```sh
echo '{"platform": "compose", "type": "Switch", "arguments": {"checked": true}, "location": {"file": "A.kt", "line": 1, "column": 1, "start": 0, "end": 22}}' | node adapters/native-map/offline-styles.mts
```

A JSON object on standard input is a tree of widgets. A JSON list stays the facts of one element. Each widget has `platform`, `type`, `arguments`, `facts` (its own style), `children` and `location`. Children inherit the platform and the location. An argument is a literal, a text, or another widget. The output is a source-model element. Arguments that the binding does not know go to `unresolvedStyle` with a reason. The Android layout reader adds `control` to each element whose class has a binding, and `controlTexts` for the literal texts of its slots.

### Measured looks

The `appkit` look comes from AppKit itself. `scripts/platforms/appkit-host` is a Swift program that the installed Xcode builds. It uses public API only and needs no simulator. It draws each standard control offscreen: light and dark, in an active and an inactive window, in every state and size. The window is never shown, takes no focus and asks for no permission. For each case it writes pictures and the facts that AppKit answers: intrinsic size, alignment insets, baselines, cell rects, fonts and the system colors of each appearance. Numbers that no API gives are read from the 2x picture and marked `measured`: a fill color, a corner radius found by the area the corner leaves out, or a sub-pixel edge. `node scripts/platforms/appkit-controls.mjs --write` records the result, with the OS, build and scales, in [`rules/controls/measured/appkit.v1.json`](../../rules/controls/measured/appkit.v1.json). Without `--write` it compares. The pictures are build output and stay out of the repository, and so do SF Symbols, which are named and never stored. `cargo run -p dui-native-map --example apple-looks -- appkit --write` turns the measurements into [`rules/controls/appkit.v1.json`](../../rules/controls/appkit.v1.json). A color that changes in an inactive window gets a second token for the `inactive` state. One token has one inactive color: when two controls dim the same color differently, such as the stepper's arrows and a pop-up button's, each needs its own token, and the generator stops until it has one. What the host cannot capture stays in `open` with its reason.

`cargo run -p dui-native-map --example apple-looks -- tints appkit --write` draws the cases once more as an app with an accent color of its own: the host in a bundle whose `NSAccentColorName` names a color of its asset catalog. No setting of the user is read or changed, and kinds that open a window are left out. [`rules/controls/measured/appkit-tints.v1.json`](../../rules/controls/measured/appkit-tints.v1.json) has every color of the look that changes, and eight more accents for the colors that are no plain mix. What `tint(_:)` and `accentColor(_:)` change is drawn beside the untinted control in the usual run ([`SwiftUICases.swift`](../../scripts/platforms/appkit-host/SwiftUICases.swift)). `gpui-pictures platform --host appkit --seed #2e7d32` compares the pictures of the accent run. The ring of a progress is a picture that AppKit colors in steps, with the pure hue, the saturation and the brightness of the accent in turn; a single picture of it in 343 tints gave the steps. A gray accent on glass, which AppKit draws lighter than the accent, is not taken over yet. SwiftUI gives no pressed picture, so the pressed look of a tinted bordered or glass button is open.

Two probes in [`scripts/platforms/host-shared`](../../scripts/platforms/host-shared) read the geometry that no API answers. `Edge.swift` walks inward from one side of the frame along one row or column. It gives the inset of the first pixel unlike the window, the width and color of that run, and the color inside it. The toolbar and small-square bezels draw a box inside their frame, and their four edges give its insets, outline and fill. An unpressed toolbar bezel shows the window inside its outline, so the look draws no fill there. `Runs.swift` reads the runs of ink down one column; down the middle of the help button these are the hook, stem and dot of its question mark. The host also reads the tick marks at both ends of a slider's bar and records how many marks the slider states. A row's label is the app's layout, not the row view's, so the comparison places a row's content at the label's alignment rect. Where a field or a group box draws its text inside the title rect comes from the picture too: the same string is drawn alone, and the shift between the two inks is the text's origin.

Some controls have no `draw(_:)` picture of their own. `Layers.swift` draws a view's layer tree into a texture with `CARenderer`, public API of QuartzCore. `Staged.swift` holds the controls that AppKit lays out in a window: alerts, the dialogs that SwiftUI presents as a sheet, the bar of a window with its title, toolbar and accessories, the tabs of a window, the color panel, the font panel and a drawer. The buttons of the pickers in the color panel carry pictures of the system, so the host puts a plain block of the same size on each: what they stand on and where is measured, and a picker of the app gives its own picture. That window is never ordered in, so nothing reaches the screen. The host records where AppKit put each text, button and picture. The materials behind them stay open, because only the window server can draw what shines through. Menus and popovers exist only while AppKit shows them. `Unseen.swift` makes their window transparent, and deaf to the mouse, while AppKit still prepares it, reads the layers and the labels at once and closes it, so nothing is seen. If a window could be seen or a menu stayed open for two seconds, the host would stop. Suggestions under a field open only in the active application, which the host never is. AppKit gives no offscreen picture of the actions behind a swiped row or of an open or save panel either, so these are not measured. The script runs the host in four processes, each with a quarter of the cases, and joins their facts.

AppKit gives the motion of an indeterminate progress indicator to Core Animation, whose public classes answer the durations, keyframes and curves. `Motion.swift` starts the indicator in a transparent window, writes that motion down and draws the exact pictures of some moments with `CARenderer`. The look says the same motion in `moves`, and the comparison samples the model at the same moments. In a bar, a pill runs through the track and fades behind its head, then runs back as in a mirror: two runs of 0.95 s. A spinner shows 24 frames in 0.8 s, in which eight spokes only change their opacity; an inactive window halves it. The filled part of a known progress begins a tenth of its height before the track, which cuts it. When the share is shorter than its round ends, AppKit draws the ends pressed to six tenths of their width; between that and twice as much the look is up to three points too long.

The other measured kinds are drawn one by one: date pickers and the month grid, level indicators and gauges, segmented controls, combo buttons, path controls, push buttons with a picture, and steppers that stop at a limit. The comparison gives each one the same content as the host did: its texts, and a plain block for each picture.

Tables, lists with sections, column browsers, rule editors, rulers, scrubbers, split views, tab views, the find bar, sheets and the items of the Touch Bar are measured with the rows, columns or panes that an application gives them. The font panel exists once per process and keeps the look of an active window once it was key, so the host draws it inactive first. It fills its list of families only on a screen, so the list stays empty in the picture and is named in `open`. The colors that a user keeps in the color panel are never recorded.

The accessory gauges of SwiftUI have the same shapes on macOS as on iOS, so both looks are built by the same rules, [`accessory.rs`](../../crates/dui-native-map/examples/look/native/accessory.rs), from what their own host measured. The capacity style of macOS draws the bar of a progress indicator, which is gray in an inactive window, in place of the thin bar of iOS.

A form cell (`NSFormCell`) is the variant `form` of a text field: it writes its title before a field with the old square bezel, and in Helvetica 12 as long as the application names no font. A disclosure button is an `expander` without a title, and SwiftUI's `DisclosureGroup` is its variant `group`. In dark mode AppKit draws the triangle of the group brighter than that of the button, and it does not dim it when the group is disabled.

Marks that AppKit draws from symbols (the check, pop-up and stepper chevrons, the search magnifier, the combo box and push-disclosure arrows, the help button's question mark) are drawn from plain geometry in [`marks.rs`](../../crates/dui-native-map/examples/look/marks.rs), at the box, vertices and stroke the host measured. The look marks each one as its own drawing. `cargo run --locked --release --quiet -p dui-check --example gpui-pictures -- platform` draws every measured case with the GPUI renderer and compares it with the host's 1x picture, or with `--scale 2` its 2x one. A mark whose box starts or ends between two points is placed in the whole points around it, so that the renderer never scales it to whole pixels. The control gets the frame that AppKit's layout gave it. The comparison reports each control as equal, near or different, and lists separately pixels inside the title rect, borders fainter than the color limit, and cases that the host cannot capture.

On macOS 26.5 the comparison gives these counts over all sizes, states and the four scenes (light, dark, and both in an inactive window). Equal means at most 8 differing pixels and near at most 2% of the frame. A picture is different in any case when a square of 4 x 4 points outside its texts differs in every pixel, such as an icon that is not drawn, when a text has another number of lines than the host's (its ink is half a line or more higher or lower), or when a text is not found near its place. It is near at best when such a square is more than 9 steps of 255 off to one side: a faint fill. A case that is not drawn is no picture of these numbers, so the report names each one with its reason: no look draws its kind, another host compares it, or the host's picture is missing. The square has two limits. A wrong part that is thinner than 4 points is not found by it, whatever its length, because an edge that stands a pixel further looks the same. A color that is off by 24 steps or less in every channel does not count as different, so of such parts only the faint fills are found. The report of a run (`--json`) has the side of the largest square of every picture as `solid`, in points. One whose look does not describe its variant is limited, never equal ([`rules.rs`](../../tools/check/examples/gpui-pictures/platform/rules.rs)). Texts whose height cannot be compared, fills that are 7 to 9 steps off and sizes that the look does not describe are counted and printed.

AppKit lays a view out for the screen of the Mac, which has two pixels for a point, also when the picture has one. A label takes a width of whole screen pixels, a button one of whole points with its title in the middle, and a cell draws its text as wide as it is ([`inactive.rs`](../../crates/dui-native-map/examples/look/inactive.rs), `textWidthRounding`). `--scale 2` compares the 2x pictures, which show what a Mac shows: 5,591 of 5,648 are equal, 41 near and 16 different. At 1x 5,592 are equal, 54 near and 2 different.

Options of a control are numbers of it, drawn by [`OptionCases.swift`](../../scripts/platforms/appkit-host/OptionCases.swift): `capsule` (button, segmented control), `no-arrow` (pop-up button), `vertical` and `untinted` (slider), `tiered` (level indicator), `filled-only` (rating), `bordered` and `borderless` (date picker) and `borderless` (box). A vertical slider is the level one turned a quarter ([`slider.rs`](../../crates/dui-native-map/examples/look/builders/appkit/slider.rs)). A round slider is the kind `circular-slider`.

A date field gives each part of a date a room as wide as the widest text the part may have (a day that of 1 to 31, a year that of four equal digits) and sets the part at its end; a mark between two is as wide as it is. So [`calendar-formats.v1.json`](../../rules/input/calendar-formats.v1.json) turns the date into one `date-field` for each part and mark. SwiftUI asks for digits of one width, which the number `equal-digits` says.

The suggestions under a text field are a window that AppKit opens in the program that owns the field, so the host reads them like any other view ([`SuggestionCases.swift`](../../scripts/platforms/appkit-host/SuggestionCases.swift)). The host makes each window transparent from its making ([`Unseen.swift`](../../scripts/platforms/appkit-host/Unseen.swift)), also those that AppKit makes itself.

A swipe over a table row uncovers its actions. The host sends the table a scroll event of its own process, so AppKit asks for the actions and makes their buttons, and reads them once each has stopped growing ([`SwipeCases.swift`](../../scripts/platforms/appkit-host/SwipeCases.swift)). A hidden window does not carry the swipe on, so the host gives the buttons the width they ask for. The row's cells move aside by that width, as they do while the buttons open. Whether the fill of a selected row moves with them is not measured.

Flags that change a control in one state only are numbers too, drawn by [`FlagCases.swift`](../../scripts/platforms/appkit-host/FlagCases.swift): `hugging` puts the picture of a wide button beside its title, `hover-border` leaves the bezel out until the pointer is over the button or presses it, and `full-size` lets the content of a popover fill its window with the arrow.

The bar of a window is drawn in all of its styles by [`BarCases.swift`](../../scripts/platforms/appkit-host/BarCases.swift). A centered group stands in the middle of the window while there is room for it, items before the title are `navigational`, and a space is a gap of its own ([`apple/mod.rs`](../../crates/dui-native-map/src/content/widgets/apple/mod.rs)). A search field can stand in the middle of the bar or, with the placement `sidebar`, over the list of the side pane, 9 points from what is above and below it and 10 from the sides. That is the room AppKit keeps around every accessory of a pane.

A SwiftUI sheet offers its content 470 points across, and `page` 704 points and the height of the window less 40. Whether the sheet takes them depends on the content: a text takes what it needs, a list all of it. [`sheet.rs`](../../crates/dui-native-map/src/content/sheet.rs) finds that out with the list of views in the rule `$offers`. The smallest sheet is 100 by 80 points.

AppKit's own layouts place the items of a collection view as a CSS grid does ([`actions/collections.rs`](../../crates/dui-native-map/examples/bridge/actions/collections.rs)). A grid layout has as many columns as `maximumNumberOfColumns` says, or as there are items when these are fewer. Columns and rows share the view, up to the largest size of an item. A flow layout has as many columns as fit into the width of the view, spreads them from edge to edge, and puts a column that is alone in the middle. Without that width the places stay open.

A SwiftUI list on iOS that is edited puts signs beside its rows, drawn by [`CasesListEdit.swift`](../../scripts/platforms/uikit-host/CasesListEdit.swift): a disc that deletes the row, a circle for a row that can be chosen, which becomes a disc with a check, and a handle that moves the row. Each sign before the row takes its content 40 points aside. The circle and the handle have the color `tertiaryLabel`. The converter gives them as numbers of the row (`editing`, `delete`, `choose`, `chosen`, `reorder`), and the look draws them.

A set of masks says which states an AppKit button shows (`highlightsBy`, `showsStateBy`). A press shows with `pushInCellMask` or `changeGrayCellMask`, and that the button is on with `changeGrayCellMask` or `changeBackgroundCellMask`. The other title and the other picture show when exactly one of the two sets has `contentsCellMask` for a state that the button is in ([`masks.rs`](../../crates/dui-native-map/src/content/masks.rs)).

A menu in the style of a palette stands in its parent as a row of its items (`menu-palette`, `menu-swatch`): discs of a color, or the pictures of the application. The items share the width of the menu, and the menu is at least as wide as they ask for. A menu that holds a submenu keeps the column of the arrows in every row.

The pictures of the hosts give each control the frame that its toolkit gave it, so they cannot show that a control asks for a wrong size by itself. That size is compared with the `fittingSize` that AppKit answers.

| Kind | Equal | Near | Different | Equal at 1x | Near at 1x | Different at 1x | What differs |
|---|---|---|---|---|---|---|---|
| `alert-dialog` | 44 | 0 | 0 | 44 | 0 | 0 | |
| `autocomplete-field` | 88 | 0 | 0 | 88 | 0 | 0 | |
| `bottom-sheet` | 4 | 0 | 0 | 4 | 0 | 0 | |
| `button` | 1492 | 8 | 0 | 1488 | 12 | 0 | in dark mode the light at the ends of tinted glass |
| `calendar` | 24 | 0 | 0 | 24 | 0 | 0 | |
| `carousel` | 28 | 0 | 0 | 28 | 0 | 0 | |
| `checkbox` | 240 | 0 | 0 | 240 | 0 | 0 | |
| `circular-slider` | 84 | 0 | 0 | 84 | 0 | 0 | |
| `color-button` | 152 | 0 | 0 | 152 | 0 | 0 | |
| `color-picker` | 36 | 0 | 0 | 36 | 0 | 0 | |
| `column-browser` | 24 | 0 | 0 | 20 | 4 | 0 | at 1x the tips of the arrows, in columns whose width is no whole number of points |
| `date-picker` | 236 | 0 | 0 | 235 | 1 | 0 | at 1x the words of another script |
| `divider` | 4 | 0 | 0 | 4 | 0 | 0 | |
| `drawer` | 16 | 0 | 0 | 16 | 0 | 0 | |
| `drop-down-list` | 108 | 0 | 0 | 108 | 0 | 0 | |
| `expander` | 76 | 0 | 0 | 76 | 0 | 0 | |
| `find-bar` | 12 | 0 | 0 | 12 | 0 | 0 | |
| `font-picker` | 7 | 1 | 0 | 6 | 2 | 0 | in dark mode the light at the corners of the list |
| `gauge` | 170 | 30 | 0 | 190 | 10 | 0 | long texts in a ring, whose digits are up to a quarter of a point off; the faint shadow at the end of a whole ring |
| `group-box` | 8 | 0 | 0 | 8 | 0 | 0 | |
| `list` | 128 | 0 | 0 | 128 | 0 | 0 | |
| `list-row` | 8 | 0 | 0 | 8 | 0 | 0 | |
| `menu` (with `menu-item`, `menu-separator`) | 60 | 0 | 0 | 60 | 0 | 0 | |
| `menu-button` | 68 | 0 | 0 | 68 | 0 | 0 | |
| `navigation-bar` | 140 | 0 | 0 | 127 | 13 | 0 | at 1x the light along the edge of the glass and titles between whole pixels |
| `page` | 58 | 2 | 0 | 60 | 0 | 0 | in dark inactive windows the line of the box, which AppKit covers with some of the tabs at its side |
| `password-field` | 20 | 0 | 0 | 20 | 0 | 0 | |
| `path-control` | 80 | 0 | 0 | 80 | 0 | 0 | |
| `popover` | 16 | 0 | 0 | 16 | 0 | 0 | |
| `progress-bar` | 92 | 0 | 0 | 92 | 0 | 0 | |
| `progress-ring` | 60 | 0 | 0 | 60 | 0 | 0 | |
| `radio-button` | 100 | 0 | 0 | 100 | 0 | 0 | |
| `radio-group` | 44 | 0 | 0 | 44 | 0 | 0 | |
| `rating-bar` | 36 | 0 | 0 | 36 | 0 | 0 | |
| `rule-editor` | 12 | 0 | 0 | 12 | 0 | 0 | |
| `ruler` | 24 | 0 | 0 | 24 | 0 | 0 | |
| `scrollbar` | 52 | 0 | 0 | 52 | 0 | 0 | |
| `search-field` | 40 | 0 | 0 | 40 | 0 | 0 | |
| `segmented-control` | 180 | 0 | 0 | 180 | 0 | 0 | |
| `slider` | 248 | 0 | 0 | 248 | 0 | 0 | |
| `split-button` | 104 | 0 | 0 | 104 | 0 | 0 | |
| `split-view` | 34 | 6 | 0 | 36 | 4 | 0 | the light along the edge of a pane where content reaches it: AppKit brightens and saturates the colors under it, and the model has only white light |
| `status-item` | 16 | 0 | 0 | 16 | 0 | 0 | |
| `stepper` | 88 | 0 | 0 | 88 | 0 | 0 | |
| `suggestion-list` | 64 | 0 | 0 | 64 | 0 | 0 | 16 pictures more are not compared: SwiftUI draws the list under a search field in a bar on a material, which mixes with what is behind the window |
| `swipe-actions` | 44 | 0 | 0 | 44 | 0 | 0 | |
| `switch` | 160 | 0 | 0 | 160 | 0 | 0 | |
| `tab-bar` | 20 | 0 | 0 | 20 | 0 | 0 | |
| `table` | 172 | 0 | 0 | 172 | 0 | 0 | |
| `text-field` | 208 | 0 | 0 | 208 | 0 | 0 | |
| `text-label` | 40 | 0 | 0 | 40 | 0 | 0 | |
| `toggle-button` | 280 | 0 | 0 | 280 | 0 | 0 | |
| `touch-bar-item` | 52 | 0 | 0 | 52 | 0 | 0 | |

The caution sign of a critical alert is dui's own drawing from plain geometry, with the size and the colors of the measured picture ([`sign.rs`](../../crates/dui-native-map/examples/look/builders/appkit/find/sign.rs)). The glass of an alert depends on its height: in the dark a panel below about 180 points is lighter, `#222222` at 96 points and `#1f1f1f` at 122 instead of `#1b1b1b`, and lit from two corners instead of alike all round.

How the light along the edge of a pane mixes with content under it was measured with blocks of 17 colors. For a color `c` in sRGB from 0 to 255 and its luminance `L = 0.2126 r + 0.7152 g + 0.0722 b`, each channel of the light is `38.5 + 2.97 c - 1.62 L` in the dark and `229.4 + 1.51 c - 1.41 L` in the light, cut to the range. It covers 57% of the outer half point and 33% of the inner one on a straight side. 204 measured channels differ from this by 0.25 on average and by 3.5 at most. The look does not draw this yet.

`scripts/platforms/uikit-host` does the same for UIKit and SwiftUI on iOS 26. It is built for Mac Catalyst with the iPad idiom and runs as a background app without a simulator. `node scripts/platforms/uikit-controls.mjs --write` records [`rules/controls/measured/uikit.v1.json`](../../rules/controls/measured/uikit.v1.json). The measurements were taken on macOS 26.5 (25F71) with Xcode 26.6. Besides UIKit's own answers, the host reads each kind's insides from the 2x picture: the track, knob and thumb of the switch and slider, a button's fill, title and glass edge, a field's fill and border, the search magnifier, the stepper's symbols and divider, and the segmented control's selected capsule and title weight. `cargo run -p dui-native-map --example apple-looks -- uikit --write` turns them into the `uikit` look, [`rules/controls/uikit.v1.json`](../../rules/controls/uikit.v1.json), which the `ios` bindings give UIKit and SwiftUI. Its `system` is iOS 26; an older iOS would be another table. A color read from a picture becomes a system color token when that token, painted over the window, gives the measured color in both schemes. Otherwise it is a token of its own, marked `measured`.

`cargo run -p dui-native-map --example apple-looks -- tints uikit --write` draws the same cases in an app with a tint of its own, on the window for UIKit and on the hosted view for SwiftUI, and records in [`rules/controls/measured/uikit-tints.v1.json`](../../rules/controls/measured/uikit-tints.v1.json) every color of the look that changes. The generator writes a color as a shade of the tint only when one opacity and one color under it give both measured colors to one step of 255. Nine more tints are drawn for prominent glass and the grays. `gpui-pictures platform --host uikit --seed #2e7d32` then compares the tinted pictures. Not taken over yet: a gray tint on glass, which UIKit draws lighter than the tint, and the grays of bar buttons in an inactive Mac window. `accentColor(_:)` was drawn in the same cases in place of `tint(_:)`: it colors only what `tintColor` colors.

The text area is `UITextView` and `TextEditor`. A text view whose app gives no font draws Helvetica in 12 points, the font of `NSAttributedString.Key.font`; the host takes that from the width of the line. The room that a text style adds to a line is below the words. The host never has the keyboard, so the cursor is not measured.

`scripts/platforms/value-host` proves single values rather than whole controls. `cargo run --locked -p dui-check --example gpui-pictures -- values` gives each case of [`value-cases`](../../scripts/platforms/value-cases) to a Mac Catalyst app, which sets the native inputs on real views and saves a picture at 2x, the scale at which Catalyst always draws. `gpui-pictures platform --host uikit-values` converts the same inputs and compares what dui draws. A case marked `exact` counts single pixels, because the usual comparison forgives an edge that is one pixel off. A case with a `limit` counts smaller differences of color, for something as faint as the stripe of a table. Values that only AppKit has go to a second host, [`appkit-value-host`](../../scripts/platforms/appkit-value-host), which draws the layers of its views without a window on screen; `--host appkit-values` compares its pictures. Nine of ten are equal, and one shows a known difference. At 168 points the cut in `text-not-tightened` falls inside a word, so removing `truncationPosition: end-filled` gives the same picture. At 151 points the space after “at” fits before the ellipsis in `text-before-space`. AppKit drops that space, which distinguishes the two settings. The marks of a slider (`NSSlider.numberOfTickMarks`) stay under its bar on macOS 26.5, also with `tickMarkPosition: above`. The first run of the UIKit host gave these rules:

- An edge of a layer is smoothed only with `allowsEdgeAntialiasing`; the mask alone does nothing. An edge that is not smoothed and lies half way between two device pixels goes up and left, and down and right when another edge of the layer is smoothed.
- `shadowPath` casts the shadow of the whole path in place of the layer's own, and always fills by the nonzero rule.
- `byWord` leaves out the spaces only with `NSLayoutManager`. `UILabel`, `NSAttributedString.draw` and `NSTextLayoutManager` draw through them.
- A line is as tall as its rounded ascent and its rounded descent together. `lineHeightMultiple`, `minimumLineHeight` and `maximumLineHeight` change it above the glyphs only. The line gap of the font follows below, not rounded. A `UILabel` leaves it out.
- A text style of Apple has a gap of its own between two lines, which labels keep: `body` is 17 points large, 20 high and 22 from line to line. `Font.leading(_:)` takes 2 points off or adds 2, but `subheadline` and `footnote` have no loose form.
- Mac Catalyst sets the system font wider below 20 points than macOS does, by 0.31 points a letter at 17. An iPhone sets it narrower than Mac Catalyst, so the cases use larger text.
- A `Text` of SwiftUI takes as little room as it is given, down to none, and is no wider than its longest line, rounded up to a device pixel. A stack puts the next view right after it, also when the text was shortened.
- The last line of a label holds as much of the rest of the text as fits before the ellipsis, also a part of a word. `UILabel`, `NSTextField` and `Text` do the same (`truncationPosition: end-filled`).
- No space stands before the ellipsis of a last line that is cut at its end.
- A line that is clipped and wider than its box is no matter of the web rule, and its place depends on the owner (`overlongLineAlign`). It begins at the left edge, whatever its alignment and in right-to-left text too, in a `UILabel` of one line, a drawn string, both text systems, a button title and an `NSTextField`; a centered line of an `NSTextField` stands 2 points further right, which dui does not draw. In a `UILabel` of several lines the last line holds the rest of its paragraph and keeps its alignment, so of a right-aligned one the end shows. In an `NSTextContainer` it holds the rest too and begins at the left edge.
- A `UILabel` of one line does not wrap, also with `byWordWrapping`. A paragraph style, a button title and an `NSTextField` wrap only with `byWordWrapping`. Android and GTK are not measured, so they keep the rule of CSS.
- `adjustsFontSizeToFitWidth` and `minimumScaleFactor` choose the largest font size that fits among the whole quarters of a point. The smallest size is rounded to the nearest one. `UILabel` then centers the smaller line from top to bottom.
- `redacted(reason:)` sets one glyph of the system font (U+100BB7) for every letter, space and line break, 0.4375em wide, and 0.4883em with the letter spacing of the size in the system font. A line may end after any of them. With `.privacy` only content under `privacySensitive()` is replaced.
- A corner that follows its container (`UICornerRadius.containerConcentric`) takes the radius of the container's corner less the larger distance to its two edges.
- `controlSize(_:)` on a stack is the size of the buttons in it, unless one states its own.

The comparison of these cases gives 106 equal pictures, 5 near and none different of 111. Four of the near ones show a known difference and nothing else. Such a case has a `gap` with its side and its reason. It counts as what it is, the comparison names it, and the run fails once the picture is equal, so that this list stays true:

| Case | Side | Pixels | Known difference |
| --- | --- | ---: | --- |
| `text-line-multiple` | host | 261 | Mac Catalyst puts the baselines of these lines on whole points, and an iPhone on the half points where dui has them. |
| `constraint-half-point` | host | 80 | Mac Catalyst puts the origin of a frame on a whole point, also where a half point is a whole device pixel. dui draws it at the half point, as an iPhone does. |
| `constraint-glyph-start` | dui | 38 | dui places a glyph up to a quarter of a device pixel to the left of where UIKit draws it. |
| `redacted-lines` | dui | 783 | The first of two lines of bars reaches the end of the room. dui makes both as wide as their glyphs and centers them. |
| `slider-tall` | dui | 4287 | dui puts a slider at the top of a frame that is taller than it, and AppKit in the middle. |

The other cases stay clear of these, because a case is there to show one rule. The near picture left over is `text-struck-words` (164).

**The same cases on an iPhone.** `cargo run --locked -p dui-check --example gpui-pictures -- values --iphone` draws them with the same host on a simulated iPhone SE with iOS 26.5, which has two pixels for a point, and adds the materials and the vibrancy, which are an iPhone's own. The command makes the simulator and deletes it at the end. `--record` writes the measured file again without drawing. `--host iphone-values` compares the pictures. With the recorded phone font metrics, 162 of 175 are equal, including all three title leadings and all three stack priority cases. Eleven are near, one differs and one has another text color. The table lists the recorded differences. The run also reports `symbol-hierarchical` as near and `control-switch-thumb` as different.

| Cases | Side | Pixels | Known difference |
| --- | --- | ---: | --- |
| `constraint-hugging`, `constraint-hugging-last`, `constraint-resistance`, `constraint-resistance-last`, `constraint-glyph-start`, `constraint-wrapped`, `constraint-baseline`, `constraint-last-baseline` | dui | 29 to 190 | An iPhone puts the baseline of a label on a whole point, and dui on the device pixel under its place. |
| `text-letterpress` | dui | 443 | dui does not draw the dark upper edge of pressed letters. |
| `text-struck-words` | dui | 239 | The line through words is one point thick on an iPhone and one and a half in dui. |
| `redacted-lines` | dui | 752 | The first of two lines of bars reaches the end of the room. dui makes both as wide as their glyphs and centers them. |

A popover on an iPad that may not cover its source (`UIPopoverPresentationController.canOverlapSourceViewRect`) is at most as tall as the room above or below the source and at most as wide as the room to the left or right of the middle of the source, each less the 13 points of the arrow. With the permission it keeps its size and moves back into the window. Both were measured on the iPad simulator ([`uikit.json`](../../fixtures/native-popovers/uikit.json)), and the layout engine is compared with the 88 places.

The marks of a `UISlider` stand where the style puts them: `tickMarkPositions` gives the look a number for each mark, and `tickMarks` how many there are at equal steps. In a slider that is 160 points wide the middle of a mark is at 18 + 123 *p* points for a share *p*. UIKit lays marks out when the size of the slider changes, so a slider that gets its marks after its size shows none until then; dui always draws them.

A popover with a background view of the application (`UIPopoverBackgroundView`) has the arrow that this view states. The tip touches the source, so `arrowHeight()` is also the margin toward the source on the side that `permittedArrowDirections` names, and a popover with one permitted direction stays on that side (`placementFallbacks: none`). `popoverLayoutMargins` count from the edges of the window, and the arrow stays at the middle of the source when the popover moves. Nine pictures of an iPhone show it (`popover-*` of `iphone-values`), and every box and arrow is at the same half point. UIKit computes `arrowOffset` itself; it is the distance from the middle of the popover to the middle of the source, which dui reads from the source. The shadow and the round corners that UIKit adds are no input and are not converted. `UIViewController.preferredContentSize` is the size of the content of a popover, inside `contentViewInsets()`; for any other controller it depends on the parent.

The color that an app gives a track or a thumb (`controlTrackColor`, `controlThumbColor`, from `trackTintColor`, `maximumTrackTintColor` and `thumbTintColor`) replaces the one of the look in sliders and progress views. The thumb of a switch stays white whatever `thumbTintColor` says, under Mac Catalyst and on a simulated iPhone with iOS 26.5 ([`iphone.json`](../../fixtures/native-materials/iphone.json)).

The `uikit` table `extends` the `cupertino` look, which describes Flutter's Cupertino widgets from Flutter's documentation. Each kind, color, text style or glyph that the host has not measured comes from there. The expanded control names each such entry in `open` as not measured for `uikit`. A kind leaves `cupertino` once the host measures it and Flutter does not draw it: the labeled value, icon label, menu picker, control group and split view.

Mac Catalyst draws some of these values differently from an iPhone. The look cites them as `catalyst`. Public documentation says:

| What | Under Mac Catalyst | Documentation |
|---|---|---|
| Size on screen | The iPad idiom shows views and text at 77% (17 pt text appears as 13 pt). The host measures in UIKit points before that scaling, so the look's sizes are iPad sizes. | [HIG: Mac Catalyst](https://developer.apple.com/design/human-interface-guidelines/mac-catalyst) |
| Split view, sheets, menus | Split views and form sheets take a Mac-like appearance, and pop-up and pull-down menus look like macOS menus. The split view's column is Catalyst's. | [HIG: Mac Catalyst](https://developer.apple.com/design/human-interface-guidelines/mac-catalyst) |
| `systemGray` in dark | Measured (152, 152, 157); the HIG gives (142, 142, 147) for iOS | [HIG: Color](https://developer.apple.com/design/human-interface-guidelines/color) |
| Inactive window | Only a Mac window is inactive. Tints turn gray there, and every `Inactive` token is Catalyst's. | — |

Apple publishes no values for the element colors (`label`, `systemBackground`, the fills, the separator), so the look cannot say which of their measured values an iPhone shares. The measured `label` is black at 85% and the dark `systemBackground` is `#1e1e1e`. The HIG values of `systemBlue` for iOS 26, `#0088ff` and `#0091ff`, match the measurement.

`cargo run --locked --release --quiet -p dui-check --example gpui-pictures -- platform --host uikit` compares every case except the hosted SwiftUI ones, which hold plain blocks to measure gaps. Light, dark, active and inactive, on macOS 26.5:

| Kind | Equal | Near | Different | Open |
|---|---|---|---|---|
| `switch` | 16 | 0 | 0 | the knob's shadow |
| `slider` | 22 | 0 | 2 | the thumb's shadow; the fill of a SwiftUI slider, which keeps its color in an inactive window |
| `search-field` | 24 | 0 | 0 | glass blur and shadow, SwiftUI's own list of suggestions |
| `button` | 392 | 2 | 6 | glass blur and shadow; in the dark, active prominent style the 1x picture of Catalyst is its 2x glass made smaller, so the window shows through the edge |
| `text-field` | 20 | 0 | 0 | focus ring and cursor |
| `progress-bar` | 12 | 0 | 0 | a progress view without a value |
| `segmented-control` | 10 | 6 | 0 | the selected capsule's shadow; the selected title's weight (semibold) is matched by ink against the system font drawn alone, because its label reports regular |
| `stepper` | 12 | 0 | 0 | |
| `progress-ring` | 16 | 0 | 0 | the words under a large ring |
| `list-row` | 40 | 0 | 0 | a disabled row; the wider space around a symbol |
| `calendar` | 52 | 0 | 0 | today's number, because the model does not say which day it is; a chosen week in rows of another height |
| `table` | 22 | 2 | 0 | a table in a compact width |
| `empty-state` | 12 | 0 | 0 | |
| `tab-bar` | 16 | 0 | 0 | glass blur and shadow |
| `tab-sidebar` | 8 | 0 | 0 | glass blur and shadow |
| `alert-dialog` | 10 | 10 | 0 | glass blur and shadow |
| `date-picker` | 41 | 3 | 0 | 8 with a missing text, see [below](#uikit-text-check); the compact style, which Mac Catalyst draws as a Mac's text field |
| `color-button` | 16 | 0 | 0 | |
| `gauge` | 8 | 0 | 0 | the labels of marked values, which the default style does not draw |
| `group-box` | 12 | 0 | 0 | |
| `navigation-bar` | 60 | 8 | 0 | glass blur and shadow; the subtitle, which UIKit draws in a narrower font |
| `page-indicator` | 8 | 0 | 0 | |
| `toolbar` | 11 | 1 | 0 | glass blur and shadow |
| `list` | 48 | 40 | 8 | the color of a chosen row in a `List` with grounds, see below; an index longer than the table |
| `picker-wheel` | 4 | 0 | 0 | the rows fade without steps; each has the ink of its middle |
| `find-bar` | 8 | 0 | 0 | glass blur and shadow; the number of found words; the field for replacing |

The edge of glass shines where it faces the top left or the bottom right corner, by the cosine of its angle to that diagonal, and the light fades out within a point. UIKit and AppKit draw the same light: on the same fill it has the same strength. The model has it as `surfaceLighting`, two opposite `distant` lights, over a `convex` `surfaceRelief`; `surfaceReflection` holds the brightest color, which follows from the edge color the host reads on a side ([`marks.rs`](../../crates/dui-native-map/examples/look/marks.rs)). With `--scale 2` all 400 button pictures, 24 of a search field and 12 of a toolbar are equal. In AppKit the glass buttons, bars, sidebars, menus and window tabs have the same light. In a menu it lies behind the rows, because a chosen row covers it.

A `List` of SwiftUI is a `list` whose children are `list-section`s, in the styles `inset-grouped`, `grouped`, `plain` and `inset`; `sidebar` and a list without a style draw like `inset-grouped`. The collection view behind it answers for the places of the rows, titles and footers. Its rows are 52.5 pt high at least, a point more than those of a `UITableView`, and its texts lack the wider letter spacing of UIKit's own. SwiftUI's texts are no labels, so their antialiasing counts as other pixels: 32 of its 48 pictures are near at 1x for that reason. The 8 different pictures show a chosen row in a style with grounds. Mac Catalyst paints it there in the color of the other rows in light and of the ground in dark, while the look gives it the gray of a chosen row elsewhere; the color of an iPad is not measured.

UIKit lays out some of these only in a window, so the host gives a window of its own to the search controller, the alert, the bottom accessory and the search tab. No scene holds that window and nobody sees it. The sizes of the `tab-sidebar` are Mac Catalyst's: its rows are 41.5 pt high, a Mac row's 32 pt divided by 0.77. SwiftUI's compact tab bar and its tab sections cannot be drawn this way, because SwiftUI refuses a phone's idiom in this window. A table view cell draws its states only inside its table, so the host puts it in a table of one row. UIKit covers a pixel by the share of it that lies inside a shape, so the look sets [`pixelSnapping`](source-model.md#6-style) to `none`; tables, bars, search fields and SwiftUI's sliders stand on whole pixels and keep `auto`. A pressed row, in a table or a collection view, is the same picture as one that is not. The first dark inactive pictures of a process keep the active tint, so the host draws a switch in every scene before it records anything.

`scripts/platforms/flutter-host` does the same for Flutter's Material 3 and Cupertino widgets. Flutter draws without a device: `flutter test` renders widgets headlessly, and the host captures each one with `RenderRepaintBoundary.toImage` at 1x and 2x. `DUI_FLUTTER=<sdk>/bin/flutter cargo run --locked -p dui-native-map --example flutter-records -- controls --write` copies the package into `target/flutter-host`, runs it there and records [`rules/controls/measured/flutter.v1.json`](../../rules/controls/measured/flutter.v1.json). The SDK is not part of the repository. The measurements were taken with Flutter 3.50.4 and Dart 3.14.4 on the test platform, which is Android. Each case is drawn in a light and a dark theme; Flutter has no inactive window. Besides the pictures the host records what Flutter answers: each widget's frame, the rect of each text it lays out, the window colors (Material's `colorScheme.surface` and Cupertino's `systemBackground`), the colors of Material's scheme, and a Material button's style as Flutter resolves it in the case's states (fill, foreground, overlay, elevation, padding, minimum size, corner, side and text). For a widget made of others, such as a dialog, it also records each text, icon and box in paint order (`described`). Text uses Roboto from the SDK's `material_fonts`. No San Francisco font ships with Flutter, so the host loads the one of the Mac it runs on, and `cupertino_icons` from the package; the comparison counts text pixels apart. Each case names its look, and the comparison draws it in that look on that look's window: `cargo run --locked --release --quiet -p dui-check --example gpui-pictures -- platform --host flutter`.

The host also runs on Linux. `DUI_FLUTTER_OFFLINE=1` takes the packages from the pub cache of the machine. Without Apple's San Francisco font it draws only the cases of the `flutter` look, and the record keeps those of `cupertino`. The comparison follows the same limit: San Francisco cannot be installed on another system, so the Cupertino pictures with a text have the state `needsMac` there. They are neither equal nor different, are not in the total, and are printed as a count of their own. A Mac judges them.

A dialog for a date or a time can hold texts that a hand entered. The argument `entered` of the state has them, in the order of the fields. dui checks them once, as the button OK does: the form of the date in the language of the app, then the first and the last date, then the order of a range, or the hours and minutes of the clock. A field whose text does not pass takes the error colors and a message: that of the app (`errorFormatText`, `errorInvalidText`, `errorInvalidRangeText`) or the word of the language. The headline of a range follows the entered dates, and that of a single date stays. The last field keeps the focus. Texts that pass close the dialog, so what it shows then stays open in the model. With `emptyInitialInput` the fields of a time start empty, and `initialCalendarMode` opens a calendar at its years.

Flutter's bindings give its Material widgets the `flutter` look, [`rules/controls/flutter.v1.json`](../../rules/controls/flutter.v1.json). It `extends` `material3` with what only Flutter draws: the 2023 slider, the underlined text field with its prefix, suffix, counter and outside icon, the switch's padding, the progress ring's size, the text colors of tinted containers, the calendar and the list of years, the date and time dialogs with their entry modes, table rows with a sorted column, tables that show a page of their rows, the views that a search opens, the 56 dp app bar and the toolbars over selected text. What Compose and Flutter both draw stays in `material3`. On a touch platform Flutter pads a button, chip, switch or segmented control to a 48 dp tap target. These looks give such a control a [`minInteractiveSize`](source-model.md#6-style) of 48, so layout grows its frame and centers the control in it. In the comparison a Material widget sizes itself inside a box of its measured frame, and text uses Roboto from the SDK's `material_fonts`. The engine behind `flutter test` keeps a view of 3 device pixels per dp, and `Canvas.drawShadow` takes the light in device pixels, so the shadows of the 1x pictures are those of a box three times as high. The comparison multiplies our elevations by 3 for that reason.

`cargo run --locked -p dui-native-map --example flutter-records -- cupertino --write` keeps the measured part of the `cupertino` look in step with this host: the system colors from every `CupertinoColors` constant in both schemes, and the checkbox's fill and mark from the inks the host samples inside the box. It edits only those lines; the rest of the table is written from Flutter's documentation and checked by the comparison. Compared with Flutter, the looks give 1022 equal, 54 near and 0 different of 1076 pictures (light and dark):

| Kind | Look | Equal | Near | Different | What differs |
|---|---|---|---|---|---|
| `avatar` | `flutter` | 6 | 0 | 0 | |
| `back-button` | `flutter` | 2 | 0 | 0 | |
| `button` | `flutter` | 68 | 0 | 0 | |
| `calendar` | `flutter` | 6 | 2 | 0 | the outline of the chosen year at one pixel a point: Skia draws a stroke of at most one pixel by its method for hairlines, which covers less where the line runs askew |
| `checkbox` | `flutter` | 24 | 0 | 0 | |
| `chip` | `flutter` | 54 | 0 | 0 | |
| `classic-tab-bar` | `flutter` | 20 | 0 | 0 | |
| `date-picker` | `flutter` | 8 | 0 | 0 | |
| `drop-down-button` | `flutter` | 20 | 0 | 0 | |
| `expander` | `flutter` | 12 | 0 | 0 | |
| `floating-action-button` | `flutter` | 4 | 0 | 0 | |
| `grid-paper` | `flutter` | 4 | 0 | 0 | |
| `icon-button` | `flutter` | 24 | 0 | 0 | |
| `list-row` | `flutter` | 106 | 0 | 0 | |
| `menu-item` | `flutter` | 6 | 0 | 0 | |
| `message-bar` | `flutter` | 8 | 0 | 0 | |
| `navigation-bar` | `flutter` | 24 | 0 | 0 | |
| `navigation-indicator` | `flutter` | 2 | 0 | 0 | |
| `navigation-rail` | `flutter` | 12 | 0 | 0 | |
| `progress-bar` | `flutter` | 12 | 0 | 0 | |
| `progress-ring` | `flutter` | 12 | 0 | 0 | |
| `radio-button` | `flutter` | 18 | 0 | 0 | |
| `range-slider` | `flutter` | 46 | 0 | 0 | |
| `search-view` | `flutter` | 16 | 0 | 0 | |
| `segmented-control` | `flutter` | 12 | 0 | 0 | |
| `slider` | `flutter` | 72 | 0 | 0 | |
| `snack-bar` | `flutter` | 16 | 0 | 0 | |
| `step-list` | `flutter` | 9 | 9 | 0 | the block the host puts where an icon would be: it has the default icon color of the theme, white in dark, and ours the text color |
| `switch` | `flutter` | 16 | 0 | 0 | |
| `table` | `flutter` | 11 | 1 | 0 | the arrow of the sorted column |
| `text-field` | `flutter` | 278 | 0 | 0 | |
| `text-selection-toolbar` | `flutter` | 6 | 0 | 0 | |
| `time-input` | `flutter` | 2 | 0 | 0 | |
| `time-picker` | `flutter` | 1 | 3 | 0 | the keyboard glyph; in landscape the time and the dial stand 2 points lower |
| `button` | `cupertino` | 20 | 0 | 0 | |
| `checkbox` | `cupertino` | 10 | 0 | 0 | |
| `date-picker` | `cupertino` | 5 | 35 | 0 | rows of the wheels whose ink is 2 to 6 pixels wider or narrower than Flutter's; the comparison counts this since 2026-12-25, and the cause is open |
| `navigation-bar` | `cupertino` | 16 | 0 | 0 | |
| `picker-overlay` | `cupertino` | 6 | 0 | 0 | |
| `progress-ring` | `cupertino` | 4 | 0 | 0 | |
| `radio-button` | `cupertino` | 14 | 0 | 0 | |
| `search-field` | `cupertino` | 2 | 0 | 0 | |
| `segmented-control` | `cupertino` | 2 | 0 | 0 | |
| `slider` | `cupertino` | 4 | 0 | 0 | |
| `switch` | `cupertino` | 15 | 3 | 0 | the edge of the picture on the thumb |
| `tab-bar` | `cupertino` | 4 | 0 | 0 | |
| `text-field` | `cupertino` | 6 | 0 | 0 | |
| `time-picker` | `cupertino` | 2 | 14 | 0 | the same; and in German the lean of the wheels, which Flutter takes from the width of the names and the look has for the English ones |

The look draws San Francisco at the optical size 17 (`fontOpticalSize`), as the host does. It leaves out the spacing that the font brings for each size (`fontTracking` `none`), because Skia turns it off in every Core Text font ([`SkCTFontCreateExactCopy.cpp`](https://github.com/google/skia/blob/main/src/utils/mac/SkCTFontCreateExactCopy.cpp), BSD). UIKit keeps it: of the labels of the iPhone host whose width tells the two apart, 57 are as wide as with it and 2 as without it. The columns follow the rules of [`date_picker.dart`](https://github.com/flutter/flutter/blob/3.41.0/packages/flutter/lib/src/cupertino/date_picker.dart) (BSD), read as facts: each is as wide as the widest of all texts it can show, with 12 px on both sides, and the first and the last share the rest. Which text is the widest depends on the font, so the model gives a hidden room all of them. A year has the room of "2018" and may stand out of it. The seconds of a timer start 4 px and the difference between the names of both columns after the middle, but not before it. The recorded bands of the host confirm the widths: 50.70 px for hours ("20") and 51.83 px for minutes ("44").

A device has another optical size. The Flutter engine registers the large system face once, from the system font at 29 points ([`platform_mac.mm`](https://github.com/flutter/flutter/blob/3.41.0/engine/src/flutter/txt/src/txt/platform_mac.mm), BSD), and Skia keeps the optical size of a face at every text size. The wheels use that face, so on a device they have optical size 29. This follows from the sources and was not measured on a device, so the look does not say it yet.

`scripts/platforms/compose-host` does the same for Jetpack Compose's Material 3, using Compose Multiplatform for desktop on the JVM. It needs no Android SDK, no emulator and no licence acceptance. `ImageComposeScene` draws each composable offscreen with Skia at 1x and 2x, inside a `Surface` as an app screen is. The host drives 125 frames of 16 ms before it takes a picture, so state layers and ripples have settled. Where a caret stands it drives 150, because a caret is hidden for every second half second and a date field takes the focus only 300 ms after it appears. The delays of the composables follow the frames' time and not the machine's clock, so the pictures do not depend on how busy the machine is. States come from the interactions the host sends to the composable's `MutableInteractionSource`: a press at its centre, a hover and a focus. A control that keeps its interactions to itself gets a real press of the pointer. A selected filter chip carries the check that Compose's documentation adds as its leading icon. A menu, a dialog, a tooltip or a scrim is opened over the screen and pictured there. The host runs in the locale `en-US`, and the dates and times come from the case.

Run it with `DUI_GRADLE=<gradle>/bin/gradle JAVA_HOME=<jdk 21> GRADLE_USER_HOME=<cache> node scripts/platforms/compose-controls.mjs --write`. The script copies the Gradle project into `target/compose-host`, compiles it there with at most 4 workers, draws the cases in 3 processes and records [`rules/controls/measured/compose.v1.json`](../../rules/controls/measured/compose.v1.json). Neither the JDK nor Gradle is part of the repository.

Versions are pinned in `build.gradle.kts`: Kotlin 2.5.0, Compose Multiplatform 1.13.0 and Material 3 1.13.0. Every library they bring is pinned in `gradle.lockfile` (`--write-locks`). All of them are under the Apache License 2.0. The measurements were taken with Gradle 9.9.4 (Apache-2.0) and Temurin JDK 21.0.13.1 (GPL-2.0 with the Classpath Exception). The host is a test tool and is never shipped.

Text uses the Roboto files that dui draws with: the `damascene-fonts-roboto` crate, or the folder in `DUI_COMPOSE_FONTS`. As on Android, a text that names no font family, or the sans-serif, is set in Roboto; desktop Compose would take the system font of the machine.

Besides the pictures, the host records:
- each composable's frame;
- the frame without `LocalMinimumInteractiveComponentSize`, as `ownFrame`, when it differs;
- the width the app gave it (`given`);
- the rect and the text style of each text it lays out, and the rects of named parts, such as each half of a split button. A text that only a screen reader gets, such as the number on a clock, is found by its description;
- the `content` the host put in: texts, controls of their own, solid blocks where an app puts an icon, and covers where it puts a picture, so that the comparison can put the same content into a control;
- the window color (`colorScheme.surface`) and the color of its content (`onSurface`);
- what the `…Defaults` objects answer in the case's states: a button's colors, padding, minimum size, corner, border and text style, and the colors, sizes, gaps and stroke caps of the other kinds.

Desktop Compose pads every clickable control to the 48 dp `minimumInteractiveComponentSize`, as Android does:
- buttons (40), segmented rows (40), filter chips (32), sliders (44) and switches (32) grow in height;
- checkboxes and radio buttons grow from 24 × 24 to 48 × 48;
- text fields (56 dp) and progress indicators are not padded.

Compose 1.13 follows newer Material 3 tokens than Flutter 3.50 in several places, so Compose bindings take the `compose` look. [`rules/controls/compose.v1.json`](../../rules/controls/compose.v1.json) extends `material3`, and `cargo run -p dui-native-map --example android-looks -- compose --write` generates it from the measured file. A kind Compose draws otherwise starts from its `material3` entry and adds, after that entry's rules, the colors the `…Defaults` objects answer. Each color is named by the Material 3 token whose light and dark values it has. These kinds change:
- The outlined button and the filter chip take `outlineVariant` and `onSurfaceVariant`. Disabled filled and elevated buttons take `onSurface/0.1` and `onSurfaceVariant/0.38`.
- A disabled filled field keeps its container. A disabled checked box keeps the enabled mark color: `CheckboxDefaults` names another one, but the pictures do not show it.
- The checkbox box is 20 dp across, because Compose centres its 2 dp stroke on an 18 dp square. The check takes the vertices the host drew.
- Progress indicators take round caps, a 4 dp gap, a `secondaryContainer` track and a 4 dp stop dot.
- The slider takes the handle design: a 16 dp track with 8 dp outer and 2 dp inner corners, and a 4 × 44 dp handle with a 6 dp gap on each side that narrows to 2 dp when focused or pressed. The pictures give the sizes that `SliderDefaults` does not answer.
- State layers take the content color and the shape of their container in every variant.
- Toggle buttons are round, take a 12 dp corner when selected and 8 dp when pressed, and have 16 dp of padding. A toggle button of a button group keeps the 24 dp of a common button.
- The larger and extended floating action buttons take the paddings, gaps, corners and text styles the host laid out. The one that opens a menu turns round and changes its colors.
- A search bar has no lens and no shadow of its own.
- The slider also has a centered variant, whose track fills from the middle, and a vertical one, also reversed. Steps are dots.
- Progress indicators also have the variant `wavy`. A `progress-ring` and a `refresh-indicator` have the variant `morphing`, a shape that turns from one glyph into the next; the ring also has it on a container.
- Icon buttons are plain, `filled`, `tonal` or `outlined`. Icon toggle buttons are not measured.
- List rows have the variant `segmented`, where the first and last row of a group take the large corners.
- A short navigation bar puts the icon above or beside the label. A navigation rail also comes wide, open or closed. A top bar can have two rows.
- A menu can hold groups with labels. A tooltip can be rich, with a title and an action.
- An outlined field breaks its border around the raised label.
- A date picker shows a month, the months of a range, or one or two fields to type into. A dialog can hold a date or time picker.
- A carousel has the variant `centered-hero`.

These kinds are not in `material3`, so `compose` describes them from the measurements alone: `split-button`, `split-button-leading`, `split-button-trailing`, `button-group`, `floating-action-button-menu`, `floating-action-button-menu-item` and `search-view` (the variants `docked`, `docked-gap`, `full-screen` and `contained`), `menu-group`, `menu-label`, `pane-divider`, `scrim`, `time-input`, `time-scroll` and `picker-wheel`, and the variants `floating` and `floating-vertical` of a `toolbar`. The builders are in `look/android/compose` of the `android-looks` example, one file for each family.

`--only a,b` draws only those kinds and records nothing, which is quicker while a look is being written. The pictures of the other kinds stay.

Every other kind comes from `material3`, and its `open` says so.

The menu that a selected text opens under a mouse belongs to Compose Foundation, which keeps the composable to itself, so the host reaches past its visibility. Desktop Compose has no `FloatingNavigationBar`. The sizes of its items come from the published source ([FloatingNavigationBar.kt](https://android.googlesource.com/platform/frameworks/support/+/refs/heads/androidx-main/compose/material3/material3/src/commonMain/kotlin/androidx/compose/material3/FloatingNavigationBar.kt)) and their colors are those of the short bar's items; no picture proves them.

What desktop Compose cannot stand for:
- **Android's text stack.** Skia on the JVM shapes and rasterizes text with the given Roboto files. Android's font fallback, hinting and subpixel positioning are not reproduced, so the comparison counts text pixels apart.
- **The window's light.** An elevation shadow depends on where the box stands in the window. The host cuts its pictures from a scene of 640 × 320 dp, so the comparison draws ours in a window of that size.
- **Ripple timing.** The pictures show the settled pressed state. A ripple's growth and fade are not compared.
- **System bars and window insets.** There is no status bar, navigation bar, display cutout or IME.
- **Dynamic colour.** The host uses the baseline `lightColorScheme()` and `darkColorScheme()`. Android 12's wallpaper-derived schemes need a device.
- **Density buckets and font scale.** Scales are 1x and 2x with a font scale of 1. Android's resource selection by density does not apply.

Compared with `cargo run --locked --release --quiet -p dui-check --example gpui-pictures -- platform --host compose`, the counts in light and dark are 730 equal, 0 near and 0 different of 730:

| Kind | Equal | Near | Different | What differs |
|---|---|---|---|---|
| `button` | 114 | 0 | 0 | |
| `button-group` | 2 | 0 | 0 | |
| `carousel` | 4 | 0 | 0 | |
| `checkbox` | 14 | 0 | 0 | |
| `chip` | 12 | 0 | 0 | |
| `date-picker` | 16 | 0 | 0 | |
| `dialog` | 10 | 0 | 0 | |
| `floating-action-button` | 76 | 0 | 0 | |
| `floating-action-button-menu` | 4 | 0 | 0 | |
| `icon-button` | 40 | 0 | 0 | |
| `list-row` | 30 | 0 | 0 | |
| `menu` | 6 | 0 | 0 | |
| `menu-group` | 8 | 0 | 0 | |
| `menu-item` | 4 | 0 | 0 | |
| `navigation-bar` | 4 | 0 | 0 | |
| `navigation-rail` | 8 | 0 | 0 | |
| `navigation-rail-item` | 28 | 0 | 0 | |
| `pane-divider` | 4 | 0 | 0 | |
| `picker-wheel` | 10 | 0 | 0 | |
| `progress-bar` | 8 | 0 | 0 | |
| `progress-ring` | 20 | 0 | 0 | |
| `radio-button` | 12 | 0 | 0 | |
| `range-slider` | 8 | 0 | 0 | |
| `refresh-indicator` | 2 | 0 | 0 | |
| `scrim` | 2 | 0 | 0 | |
| `search-field` | 6 | 0 | 0 | |
| `search-view` | 8 | 0 | 0 | |
| `segmented-control` | 4 | 0 | 0 | |
| `slider` | 30 | 0 | 0 | |
| `split-button` | 2 | 0 | 0 | |
| `split-button-leading` | 40 | 0 | 0 | |
| `split-button-trailing` | 64 | 0 | 0 | |
| `switch` | 12 | 0 | 0 | |
| `tab-bar` | 2 | 0 | 0 | |
| `tab-bar-item` | 28 | 0 | 0 | |
| `text-field` | 36 | 0 | 0 | |
| `time-input` | 8 | 0 | 0 | |
| `time-picker` | 10 | 0 | 0 | |
| `time-scroll` | 10 | 0 | 0 | |
| `toolbar` | 16 | 0 | 0 | |
| `tooltip` | 8 | 0 | 0 | |

`scripts/platforms/gtk-host` does the same for GTK 4 with libadwaita. It is a Python program that uses the public API through GObject introspection, draws each widget offscreen with `GtkWidgetPaintable` and the Cairo renderer, and needs Linux with an X or Wayland display. dui neither ships nor links it. `setup.sh ROOT` unpacks an Ubuntu release into a folder, so the machine keeps its own packages, and `run.sh ROOT OUT` draws every case there under Xvfb. `DUI_GTK_RUN=answers run.sh ROOT OUT` draws no control. It answers single questions about layout and text instead: baselines, the width of a cursor, missing glyphs, font settings and highlighted lines. `DUI_GTK_RUN=dialogs run.sh ROOT OUT` draws only the pages of GTK's dialogs, the cells that draw themselves and the lock buttons, and `DUI_GTK_RUN=marks run.sh ROOT OUT` measures the marks for characters without ink. `DUI_GTK_RUN=models` draws only the lists, grids and tables that take their rows from a model, and `DUI_GTK_RUN=baselines` writes on which pixel row each of GTK's renderers puts a text. Copy `OUT` to `target/gtk-host`; on any machine, `cargo run -p dui-native-map --example gtk-looks -- controls --write` then records [`rules/controls/measured/gtk.v1.json`](../../rules/controls/measured/gtk.v1.json), and `cargo run -p dui-native-map --example gtk-looks -- adwaita --write` turns it into the `adwaita` look, [`rules/controls/adwaita.v1.json`](../../rules/controls/adwaita.v1.json).

The recorded run used the newest versions that Ubuntu packages, those of Ubuntu 26.10: GTK 4.24.1, libadwaita 1.10.0, Pango 1.58.0 and Cairo 1.18.4, with the font Adwaita Sans 11 and the blue accent color. GTK and libadwaita are under the LGPL, so the [clean-room rule](../../CONTRIBUTING.md#2-clean-room-rule) limits the host to three sources: the public documentation, what the public API answers at runtime, and the pixels a running GTK draws. No theme file, icon or source text of theirs is read or stored. An icon in a case is the host's own solid square, and the marks of the look are plain geometry. Where the toolkit shows artwork of its own, as for a gesture or over an empty list of apps, a plain shape of dui stands in for it. The look says so in `open`, the report of each drawn picture repeats it, and the picture stays `different`.

`GtkWidget` frames, text layouts, fonts and text colors come from the API. Fills, corners, shadows and marks come from the 2x pictures. Each control is also drawn over black and over white, which gives the opacity of what it paints. A builder in the [GTK look tools](../../crates/dui-native-map/examples/look/gtk) writes a color as the table does, such as `$text/0.1`, and names the place in a picture that shows it. The generator stops when the picture of either scheme differs from it by more than 2 of 255 steps. The `adwaita` look describes libadwaita's style sheet in both schemes. A color chooser keeps the colors that another one of its process was given, so the host draws each of its pictures in a process of its own. Kinds that the host does not draw say so in `open`.

The dialogs that GTK builds itself follow from their properties. An about dialog without pages for its credits gives its name the focus, which selects it; GTK paints that selection over the letters. An app picker (`app-picker`, `app-row`) shows the groups of apps that its `show-*` properties ask for, and its text for an empty list. A lock button shows its icon and its text for the permission it stands for. In Adwaita a link inside a text is as transparent as that text, while a link button is not.

A font chooser (`font-picker`) shows the installed fonts from the chosen one on, a line of text and the size on a slider and in a field. Which fonts are installed is a fact of the machine: the state gives their names as `fonts`, and without them the look says in `open` that the rows are missing. The size comes from the font that the app names. Each row writes its name in its own family, weight and slant, which the converter reads from the name of the font.

`DUI_GTK_RUN=shown` draws what GTK shows for a while or in one state of its window ([`cases_shown.py`](../../scripts/platforms/gtk-host/cases_shown.py)). The host rests the pointer on a button, types into a field or opens a combo box, and takes the picture of the surface that appears.

- A tooltip has one line below a light edge. A long text wraps; the look takes the longest line that was measured (467 points with its padding) as the limit.
- A `GtkSpinner` that does not spin draws nothing (`off`). So does a disabled one.
- A cell that the user edits has its editor over it, which also covers the rows below and does not make its own row higher. A combo box there (`editor`) fills the cell. With an entry (`entry`) the entry has square corners, and its text is selected, as is that of a spin button in a cell (`cell`). In `adwaita` the text of the cell shows through the editor; the look leaves it out. The host lays the editor out while it opens, up to 2 points further in, so these pictures are limited.
- The list of a `GtkComboBox` is a menu whose rows have their text in a cell (`cell`), and the selected row looks like one under the pointer. The list of a `GtkEntryCompletion` is a menu with the variant `completion` that holds the rows of a tree view.
- A maximized window (`maximized`) keeps its title bar, and its third button shows a smaller square. A window in full screen (`fullscreen`) hides its title bar. The virtual screen has no compositor, so a window there has a frame of lines (`solid`) in place of round corners and a shadow; without `solid` the look draws neither and says so.
- A `GtkShortcutsWindow` with several sections names the one on show on a button in its title bar (slot `section`).
- GTK 4.24.1 has no titles for the sections of a `GtkGridView` and no `modifier-tap` in `GtkCellRendererAccelMode`, although lists of its API name them.
- The editor of a cell lies over the cell, whose own text GTK draws below it. Two runs lay it out differently, so its pictures count as limited.

A row of a shortcuts window for a gesture shows a hand in GTK. The hand is GTK's own drawing, so dui draws a ring for each finger and an arrow instead ([`glyphs.rs`](../../crates/dui-native-map/examples/look/gtk/glyphs.rs)), and `open` says so. Those pictures stay `different`.

A list, a grid or a table that shows a model has parts of its own. The title of a section is a `list-section-header`; in a table its variant is `table`, and it takes the whole width. The arrow and the indent of a row in a tree are a `tree-expander` inside the row, with the numbers `depth`, `children` for a row that can open and `bare` without `indent-for-icon`. A column that can be sorted (`sortable`) keeps the room of the arrow. A cell of a `GtkGridView` takes `share` of the width. A cell of a `GtkIconView` has the variant `icons`: all are 62 points wide, their text wraps in that width, and each is as high as the highest of its line. In a header, `ascending` or `descending` is the place of the sorted column, whose arrow follows its title.

A GTK label with `ellipsize` set to `start` or `middle` keeps the last letter at the end of its line. The converter writes `truncationPosition: start-flush` or `middle-flush`. For a `GtkInscription`, the two GTK looks keep the authored `start` or `middle` on the control and apply the corresponding flush value to its text. After rounding the text runs, the layout adds the remaining space to the ellipsis advance. The glyph keeps its measured width.

The [archived inscription comparison](../../.github/pr-evidence/gtk-ellipsis/README.md) covers both themes, four scenes, two scales and four overflow settings. All 64 pictures compare equal. Removing the authored position restores the default end ellipsis. Removing the explicit `end` has no visible effect, so that case gives no independent proof of the position.

GTK's GPU renderers put the baseline of a text on the nearest whole pixel. Only the Cairo renderer, which the host uses, puts it on quarters of a pixel, so some texts of the pictures stand up to half a pixel from where a screen shows them.

The comparison counts text pixels separately. One limit remains for Adwaita Sans. The renderer does not apply the weight axis of this variable font, so bold labels look too light and regular ones too heavy.

In a tree, a cell that is an expander (`is-expander`) shows the picture of `pixbuf-expander-open` for open and for closed rows. With `pixbuf-expander-closed` alone it shows its own `pixbuf`. That is what GTK 4.24.1 draws, so dui does the same.

Two cells of a list move by the number that an app sets, so their pictures are fixed ones:

- A `GtkCellRendererProgress` that pulses shows a block of one fifth of its bar, in whole points. Each pulse moves it by one twelfth of the free room, and 24 pulses take it there and back. Its bar is as high as its text, 18 points.
- A `GtkCellRendererSpinner` has twelve spokes of 2 by 5 points that start 3 points from its middle. The opacity of each is one twelfth more than that of the one before, and each pulse turns the wheel by 30 degrees. The spokes are black in both schemes.

Compared with `cargo run --locked --release --quiet -p dui-check --example gpui-pictures -- platform --host gtk`, the original 896-picture run across the four scenes recorded 868 equal, 24 near, 0 different and 4 limited. The look written from the documentation alone had 118 equal, 75 near and 587 different of 784.

| Kind | Equal | Near | Different | Limited | What differs |
|---|---|---|---|---|---|
| `alert-dialog` | 20 | 0 | 0 | 0 |  |
| `button` | 80 | 0 | 0 | 0 |  |
| `calendar` | 8 | 0 | 0 | 0 |  |
| `checkbox` | 48 | 0 | 0 | 0 |  |
| `color-button` | 12 | 0 | 0 | 0 |  |
| `color-picker` | 24 | 0 | 0 | 0 |  |
| `divider` | 8 | 0 | 0 | 0 |  |
| `drop-down-list` | 20 | 0 | 0 | 0 |  |
| `expander` | 12 | 0 | 0 | 0 |  |
| `gauge` | 24 | 0 | 0 | 0 |  |
| `group-box` | 4 | 0 | 0 | 0 |  |
| `icon` | 8 | 0 | 0 | 0 |  |
| `icon-button` | 20 | 0 | 0 | 0 |  |
| `link` | 24 | 0 | 0 | 0 |  |
| `list` | 4 | 0 | 0 | 0 |  |
| `list-row` | 20 | 0 | 0 | 0 |  |
| `menu` | 8 | 0 | 0 | 0 |  |
| `menu-bar` | 8 | 0 | 0 | 0 |  |
| `menu-button` | 24 | 0 | 0 | 0 |  |
| `message-bar` | 20 | 0 | 0 | 0 |  |
| `navigation-sidebar` | 4 | 0 | 0 | 0 |  |
| `number-field` | 12 | 0 | 0 | 0 |  |
| `page` | 4 | 0 | 0 | 0 |  |
| `password-field` | 12 | 0 | 0 | 0 |  |
| `popover` | 4 | 0 | 0 | 0 |  |
| `progress-bar` | 12 | 0 | 0 | 0 |  |
| `progress-ring` | 0 | 0 | 0 | 4 | the spinner turns, and a picture shows one moment |
| `radio-button` | 40 | 0 | 0 | 0 |  |
| `scrollbar` | 8 | 0 | 0 | 0 |  |
| `search-field` | 16 | 0 | 0 | 0 |  |
| `segmented-control` | 16 | 0 | 0 | 0 |  |
| `slider` | 128 | 0 | 0 | 0 |  |
| `status-bar` | 4 | 0 | 0 | 0 |  |
| `switch` | 40 | 0 | 0 | 0 |  |
| `table` | 16 | 0 | 0 | 0 |  |
| `text-area` | 8 | 0 | 0 | 0 |  |
| `text-field` | 52 | 0 | 0 | 0 |  |
| `text-label` | 24 | 0 | 0 | 0 |  |
| `title-bar` | 4 | 0 | 0 | 0 |  |
| `toggle-button` | 36 | 0 | 0 | 0 |  |
| `toolbar` | 4 | 0 | 0 | 0 |  |
| `tree` | 10 | 26 | 0 | 0 | the shape of a mark, or a few pixels of glyphs in cells, whose places GTK does not answer; an editor that the host lays out while it opens is limited |
| `volume-button` | 12 | 0 | 0 | 0 |  |
| `window-controls` | 4 | 0 | 0 | 0 |  |

An app without libadwaita shows GTK's own default theme, the `gtk` look. `DUI_GTK_THEME=gtk run.sh ROOT OUT` draws it. Copy that `OUT` to `target/gtk-default-host`; `cargo run -p dui-native-map --example gtk-looks -- controls --write` then records [`rules/controls/measured/gtk-default.v1.json`](../../rules/controls/measured/gtk-default.v1.json), and `cargo run -p dui-native-map --example gtk-looks -- gtk --write` turns it into [`rules/controls/gtk.v1.json`](../../rules/controls/gtk.v1.json). The look extends no other: every color of the theme differs from those of `adwaita`, so no entry would draw the same. Both themes share their builders, which take the edges, graded fills and lines of this theme from its own measurements. A kind the host does not draw is not in the table. The `gtk` bindings give the `adwaita` look, because source code alone does not say which theme runs; an input that knows names the look.

Compared with `--host gtk-default`, the counts are 854 equal, 38 near, 0 different and 4 limited in the original 896-picture run.

| Kind | Equal | Near | Different | Limited | What differs |
|---|---|---|---|---|---|
| `alert-dialog` | 20 | 0 | 0 | 0 |  |
| `button` | 80 | 0 | 0 | 0 |  |
| `calendar` | 8 | 0 | 0 | 0 |  |
| `checkbox` | 48 | 0 | 0 | 0 |  |
| `color-button` | 12 | 0 | 0 | 0 |  |
| `color-picker` | 24 | 0 | 0 | 0 |  |
| `divider` | 8 | 0 | 0 | 0 |  |
| `drop-down-list` | 20 | 0 | 0 | 0 |  |
| `expander` | 12 | 0 | 0 | 0 |  |
| `gauge` | 24 | 0 | 0 | 0 |  |
| `group-box` | 4 | 0 | 0 | 0 |  |
| `icon` | 8 | 0 | 0 | 0 |  |
| `icon-button` | 20 | 0 | 0 | 0 |  |
| `link` | 24 | 0 | 0 | 0 |  |
| `list` | 4 | 0 | 0 | 0 |  |
| `list-row` | 20 | 0 | 0 | 0 |  |
| `menu` | 8 | 0 | 0 | 0 |  |
| `menu-bar` | 8 | 0 | 0 | 0 |  |
| `menu-button` | 24 | 0 | 0 | 0 |  |
| `message-bar` | 20 | 0 | 0 | 0 |  |
| `navigation-sidebar` | 4 | 0 | 0 | 0 |  |
| `number-field` | 12 | 0 | 0 | 0 |  |
| `page` | 4 | 0 | 0 | 0 |  |
| `password-field` | 12 | 0 | 0 | 0 |  |
| `popover` | 4 | 0 | 0 | 0 |  |
| `progress-bar` | 12 | 0 | 0 | 0 |  |
| `progress-ring` | 0 | 0 | 0 | 4 | the spinner turns, and a picture shows one moment |
| `radio-button` | 40 | 0 | 0 | 0 |  |
| `scrollbar` | 8 | 0 | 0 | 0 |  |
| `search-field` | 16 | 0 | 0 | 0 |  |
| `segmented-control` | 16 | 0 | 0 | 0 |  |
| `slider` | 116 | 12 | 0 | 0 | the knob that points at marks: GTK draws it 20 points wide at one pixel a point and 18 at two, and the look has the size of the 2x pictures |
| `status-bar` | 4 | 0 | 0 | 0 |  |
| `switch` | 40 | 0 | 0 | 0 |  |
| `table` | 16 | 0 | 0 | 0 |  |
| `text-area` | 8 | 0 | 0 | 0 |  |
| `text-field` | 52 | 0 | 0 | 0 |  |
| `text-label` | 24 | 0 | 0 | 0 |  |
| `title-bar` | 4 | 0 | 0 | 0 |  |
| `toggle-button` | 36 | 0 | 0 | 0 |  |
| `toolbar` | 4 | 0 | 0 | 0 |  |
| `tree` | 10 | 26 | 0 | 0 | the shape of a mark, or a few pixels of glyphs in cells, whose places GTK does not answer; an editor that the host lays out while it opens is limited |
| `volume-button` | 12 | 0 | 0 | 0 |  |
| `window-controls` | 4 | 0 | 0 | 0 |  |

`scripts/platforms/android-host` does the same for Android's own views, those of the View system. It is a Java program that draws them with [layoutlib](https://android.googlesource.com/platform/frameworks/layoutlib/), the library behind the layout preview of Android Studio, which runs the framework's real view classes on a plain JVM. It starts no emulator, needs no Android SDK and accepts no licence on anyone's behalf. dui neither ships nor links it. `setup.sh target/android-host` downloads about 190 MB from Google's Maven repository and Maven Central, and with `JAVA_HOME` naming a JDK 21, `node scripts/platforms/android-controls.mjs --write` draws every case and records [`rules/controls/measured/android.v1.json`](../../rules/controls/measured/android.v1.json). `cargo run -p dui-native-map --example android-looks -- android-views --write` turns it into the `android-views` look, [`rules/controls/android-views.v1.json`](../../rules/controls/android-views.v1.json). The pictures stay out of the repository.

The recorded run used layoutlib 17.1.1, which is Android 17 (API level 37), under the Apache-2.0 licence like its resources. The theme is `Theme.DeviceDefault` in both schemes with the system's default palette; a device takes its accent from the wallpaper. Frames, texts, fonts, elevations and theme colors come from the public API. Fills, corners and marks come from the 2x pictures, with each view also drawn over black and over white. As for GTK, a builder in `scripts/platforms/android-look` names the place in a picture that shows a color, and the generator stops when a picture differs. Kinds the host does not draw keep the values that the Android Open Source Project publishes, each with its file in `source`.

The time of a page stands still. A view without an endless movement is drawn when every movement has ended. An endless one is drawn in the middle of its first round, 667 ms after its start. `AnalogClock` reads a fixed time.

What the host cannot show as a device does:

- **Shadows.** layoutlib draws a shadow of its own under a raised view, not the ambient and spot shadows of a device. The look states the elevation.
- **Ripples.** The ripple of a pressed view is drawn when it has reached the edge. Its light pattern is not drawn.
- **Windows.** There is no window manager. A menu and an alert dialog are the framework's layouts in a view that has the background and the elevation the theme gives their window. A popup is drawn in the same way. A toast is the framework's own layout, which an application still gets for a toast with a view; since Android 11 the system draws a plain text toast itself.
- **Text magnifier.** `Magnifier` copies pixels of the window's surface, and there is no surface.
- **Lists.** A list draws the highlight of a pressed or selected row, so a row alone has no such picture.

Android rounds the sizes of views to whole pixels, and no device of today has one pixel for a point. The recorded sizes and the comparison are therefore at 2x, where the limit of 8 pixels is stricter; a size that is different at 1x is recorded as `frame1x`. Text keeps the room its font asks for (`fontExtentPadding: font-extents`), as `includeFontPadding` does, except where a view draws text itself.

Compared with `cargo run --locked --release --quiet -p dui-check --example gpui-pictures -- platform --host android`, the counts in light and dark are 352 equal, 2 near and none different of 354. The look written from the published values alone had 69 equal, 5 near and 180 different, 24 of them for a text that was missing or in another color.

| Kind | Equal | Near | Different | What differs |
|---|---|---|---|---|
| `alert-dialog` | 8 | 0 | 0 |  |
| `autocomplete-field` | 6 | 0 | 0 |  |
| `avatar` | 6 | 0 | 0 |  |
| `back-button` | 6 | 0 | 0 |  |
| `button` | 44 | 0 | 0 |  |
| `calendar` | 2 | 0 | 0 |  |
| `carousel` | 2 | 0 | 0 |  |
| `checkbox` | 20 | 0 | 0 |  |
| `clock` | 2 | 0 | 0 |  |
| `date-picker` | 6 | 0 | 0 |  |
| `divider` | 2 | 0 | 0 |  |
| `drop-down-list` | 8 | 0 | 0 | a spinner draws the text of its item [a little narrower](#narrowed-items); text pixels do not count |
| `icon-button` | 20 | 0 | 0 |  |
| `keyboard` | 2 | 0 | 0 |  |
| `link` | 2 | 0 | 0 |  |
| `list` | 2 | 0 | 0 |  |
| `list-row` | 12 | 0 | 0 |  |
| `media-controls` | 4 | 0 | 0 |  |
| `menu` | 6 | 0 | 0 |  |
| `menu-button` | 6 | 0 | 0 |  |
| `menu-item` | 10 | 0 | 0 |  |
| `menu-separator` | 2 | 0 | 0 |  |
| `navigation-bar` | 4 | 0 | 0 |  |
| `picker-wheel` | 4 | 0 | 0 |  |
| `popover` | 4 | 0 | 0 |  |
| `progress-bar` | 10 | 0 | 0 |  |
| `progress-ring` | 6 | 0 | 0 |  |
| `radio-button` | 20 | 0 | 0 |  |
| `rating-bar` | 10 | 0 | 0 |  |
| `scrollbar` | 4 | 0 | 0 |  |
| `search-field` | 6 | 0 | 0 |  |
| `slider` | 12 | 0 | 0 |  |
| `switch` | 20 | 0 | 0 |  |
| `tab-strip` | 2 | 0 | 0 |  |
| `text-field` | 12 | 0 | 0 |  |
| `text-label` | 6 | 0 | 0 |  |
| `time-picker` | 8 | 0 | 0 |  |
| `toast` | 4 | 0 | 0 |  |
| `toggle-button` | 18 | 0 | 0 |  |
| `toolbar` | 2 | 0 | 0 |  |
| `toolbar-button` | 14 | 0 | 0 |  |
| `tooltip` | 2 | 0 | 0 |  |
| `zoom-button` | 6 | 0 | 0 |  |
| `zoom-controls` | 0 | 2 | 0 | the framework has bitmaps with embossed edges; the look describes them with gradients and inset shadows |

**Pickers made of wheels.** `datePickerMode` and `timePickerMode` with `spinner` show three wheels in place of the calendar or the clock (`date-picker` and `time-picker` with the variant `spinner`). The conversion fills them around the chosen value: the days of the month and nothing past a limit that is chosen. The wheels stand in the order in which the language writes the pattern `yyyyMMMdd` ([`DatePickerSpinnerDelegate`](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/widget/DatePickerSpinnerDelegate.java), Apache-2.0): the numbers `month-place`, `day-place` and `year-place` name it, and without them it is that of English (United States). The case `date-picker.spinner-day-first` shows it in English (United Kingdom).

**Windows that a view opens.** `isDialogShowing` of a dialog, list or text preference and `isPopupShowing` of a spinner or of a field that completes its text show the window over the view or next to it: a dialog with its title, icon, message and buttons, with a text field or a list of choices in it, or a list of entries. The words of the buttons are "OK" and "Cancel" unless `positiveButtonText` and `negativeButtonText` name others. `completionHintView` names another layout file, which the producer has to include, so it stays unresolved.

**Pages and views of Flutter.** The converter reads what a screen shows, so the producer says what the application's code answered:
- `source` of a `PaginatedDataTable` is `{rowCount, isRowCountApproximate, rows}` with the rows of the page alone. The range, the size of a page and the arrows come from `rowsPerPage`, `initialFirstRowIndex`, `onRowsPerPageChanged` and `showFirstLastButtons`.
- `isOpen` of a `SearchAnchor`, or of its `searchController`, shows its view with `suggestions`, the widgets that `suggestionsBuilder` returned. The view covers the screen unless `isFullScreen` is false, as on a touch platform.
- `SearchDelegate` stands for the page of `showSearch`, with what its methods returned.

The words "Rows per page:" and "Search" are the English ones. `page-size-label` and `placeholder` replace them.

**A column of numbers.** `ScrollField` of Compose shows three numbers on each side of the chosen one, from `itemCount` and `selectedOption` or `targetOption`. An application that writes the numbers another way with `field` is not converted yet.

<a id="android-text-widths"></a>
**Widths of texts.** A text view gives each glyph an advance of whole pixels of the screen; kerning keeps its fraction. Its own width is rounded up to a pixel. Letter spacing stands only between glyphs, so a line of `n` glyphs has it `n - 1` times. With these rules the recorded widths of the texts of all three looks follow from the font, where a text in the middle of its box is recorded on an even number of pixels. The looks therefore set `glyphAdvanceRounding` and `textWidthRounding` to `device-pixel` in their `base`, and the converter of XML writes all three for a view with a text that no look covers. For the letter spacing they set [`letterSpacingEdges`](source-model.md) to `trim`; the initial value `keep` has it after the last glyph too. Compose uses the same text engine on Android, but the `compose` look is recorded from pictures of the desktop, where advances keep their fractions, so it says nothing about this; on a device Compose rounds them too.

<a id="narrowed-items"></a>
**Narrowed items (open).** A `Spinner` shows its item narrower than its text is. A `TextView` with `ellipsize="marquee"`, one line and no `textScaleX` of its own narrows a line that is slightly too wide ([`TextView.compressText`](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/widget/TextView.java), Apache-2.0). In pixels of the screen, with `over = (text + 1 - box) / box`, the scale is `1 - over - 0.005` where `over` is above 0 and at most 0.07; otherwise nothing changes. A hardware accelerated window turns this off, and every window of a device is one, so ordinary views never do it. A spinner measures its item before it takes it into the window, so there it happens, with the text's own width rounded up as the box. Five texts in the host agree to 0.001 (`narrowed-spinner` in [`android.json`](../../fixtures/native-motion/android.json)), from an `I` that is over the limit to 0.99 for a long item. The scale depends on the text and on the density of the screen, so no look can give it; it needs a rule in the layout of the control's text.

#### Material Components for Android

Most Android applications draw their controls with Material Components (`com.google.android.material`, Apache-2.0), not with the framework's own. Its views have a second look, `android-material`. `node scripts/platforms/android-host/libraries.mjs target/android-host material` downloads version 1.14.0 and the AndroidX libraries it needs into the folder of the host, about 11 MB with a sum for each file. `node scripts/platforms/android-controls.mjs --material --write` draws the library's views in `Theme.Material3.Light` and `Theme.Material3.Dark` and records [`rules/controls/measured/android-material.v1.json`](../../rules/controls/measured/android-material.v1.json), and `cargo run -p dui-native-map --example android-looks -- android-material --write` writes [`rules/controls/android-material.v1.json`](../../rules/controls/android-material.v1.json). The library is a tool of the measurement; dui neither ships nor links it.

The look extends `material3`, the look that Compose extends too, and gives only what differs. The first 146 cases drawn in plain `material3` had 101 equal, 39 near and 152 different of 292; in `compose` they had 93, 36 and 163. Cards, dividers and menus need nothing of their own. The library's sliders, progress indicators and text fields are the current ones of Material, as in `compose`, so the generator starts from that look's entries. What differs for almost every kind is the line of a text: a text view is as high as its font asks for, while Compose uses Material's line heights.

Compared with `--host android-material`, 634 of the 636 pictures of the 318 cases are equal, 2 are near and none is different. The kinds are `alert-dialog`, `badge`, `bottom-sheet`, `button`, `card`, `carousel`, `checkbox`, `chip`, `date-picker`, `divider`, `drop-down-list`, `floating-action-button`, `icon-button`, `list-row`, `menu`, `menu-item`, `navigation-bar`, `navigation-drawer`, `navigation-rail`, `progress-bar`, `progress-ring`, `radio-button`, `range-slider`, `search-field`, `search-view`, `segmented-control`, `slider`, `snack-bar`, `split-button`, `switch`, `tab-bar`, `tab-strip`, `text-field`, `time-input`, `time-picker`, `toolbar` and `tooltip`.

- A list row under the pointer is 1dp high and its card is see-through, so the shadow under it shows. Android decides by the opacity of the view's `Outline`, not by that of its background. With an opaque outline the shadow goes on under the box to the inner edge of its [band](source-model.md#elevation-shadows), and beyond that edge nothing is drawn (`elevationUnderBox: band`). With a see-through outline it fills the whole box (`whole`), weaker by the opacity of the outline. A view with an `alpha` below 1 casts it that way too, also with an opaque outline: three boxes 4 and 8dp high at half opacity equal the host's within 2 of 255 levels with `whole`, their shadow behind the faded box and faded with it (2026-12-24). A `MaterialShapeDrawable` always has an opaque outline; a color or a shape of the framework has one as opaque as its fill, and none when it is clear. Sixteen boxes with a clear fill, 1, 2, 4 and 8dp high and with both kinds of outline, follow the formulas of the band within 11 of 255 levels, apart from single pixels on the inner edge.
- The two pictures of an uncontained carousel differ by 46 pixels. The library narrows the last item, which stands at the edge of the row, so that it shows the start of a round corner. With `rest` for the room that the whole items leave and `item` for the width of an item, both with the margins, its width is `1.5 × rest`, or `max(0.85 × item, 1.2 × rest)` when that is more than `0.85 × item`. The corners in the pictures of items of 100, 120, 150, 160 and 165dp agree with this within 1dp. A look has no condition for how many items fit, so dui cuts an item of full width.
- The colors are those of the library's baseline theme. A device with dynamic color takes them from the wallpaper.
- A pressed button shows its ripple 448 ms after the press, when it covers the button. The library ends the ripple of a `MaterialButton` by itself soon after; the host does not say why.
- The loading indicator shows its first shape. The host does not run the spring that turns it into the next ones, so that motion stays `open`.
- A wavy indicator is flat below 10% and above 90%. Its wave rises only after the value has moved, so the host moves the value once the view is on the page. The waves of a bar fill it without a rest, so in a bar whose width is no multiple of 40dp they are longer: a bar of 190dp has four waves of 47.5dp. The look says so with a glyph that [stretches](source-model.md#platform-controls): its part has the width of a whole number of waves, and the line keeps its thickness. The glyph has 100 waves, so a bar wider than 4000dp has none past that point. As many whole waves of at least 15dp as fit stand on the ring.
- A slider with steps has a mark at each step and at both ends, and none under the handle. The library draws at most one interval per 8dp of the track (`mtrl_slider_tick_min_spacing`): where the steps are closer, `floor(track / 8dp)` even intervals take their place. A range slider has no mark under either handle. The library leaves out a mark whose middle lies in the room beside the handle, and so does the look. Only between the two handles of a range slider it cuts such a mark at the edge of that room, and `open` says so; no recorded picture shows it.
- In a toolbar the text buttons take the color of what stands on the bar. Every button there has sides of 16dp, with a style of its own or without one.
- The host draws the pickers without their dialog's activity, and a carousel at its start. The list of years shows the years that the layout gives, from the row of the chosen one on. The turning hand and the scrolling carousel have no picture. The highlights of the buttons of the pickers were measured one by one: the pointer, a finger and the focus on the arrows, the month, the mode button, the two boxes and the two halves of the day. The box of the hour or the minute stands 3dp high while it is pressed, and its row cuts the shadow off.
- An application starts with its drawer and its search page closed. A view with `layout_gravity` at a side of a `DrawerLayout` and a `SearchView` therefore convert with `display: none`, which comes from the name of the element. A state that opens them takes it away.

The library also has the design from before Material 3, in the styles `Widget.MaterialComponents.*`. It is a third look, `android-material2`. `node scripts/platforms/android-controls.mjs --material --older --write` draws the views in `Theme.MaterialComponents.Light` and `Theme.MaterialComponents` and records [`rules/controls/measured/android-material2.v1.json`](../../rules/controls/measured/android-material2.v1.json), and `cargo run -p dui-native-map --example android-looks -- android-material2 --write` writes [`rules/controls/android-material2.v1.json`](../../rules/controls/android-material2.v1.json). Where a shape is that of the newer design or of the framework, the generator starts from the entry of that look.

Compared with `--host android-material2`, all 446 pictures of the 223 cases are equal. The kinds are `alert-dialog`, `badge`, `bottom-sheet`, `button`, `card`, `checkbox`, `chip`, `date-picker`, `divider`, `drop-down-list`, `floating-action-button`, `menu`, `menu-item`, `navigation-bar`, `navigation-drawer`, `navigation-rail`, `progress-bar`, `progress-ring`, `radio-button`, `range-slider`, `segmented-control`, `slider`, `snack-bar`, `switch`, `tab-bar`, `tab-strip`, `text-field`, `time-input`, `time-picker`, `toolbar` and `tooltip`.

- A filled field and a chip paint their color over that of the page and let nothing through, so they look the same on a raised surface. In the dark a surface is lighter the higher it stands; each kind has the color of its usual height.
- The styles `*.PrimarySurface` have the accent color in light mode and that of the surface in the dark. Their variant is `primary-surface`, whose rules ask for `!scheme:dark`.
- A `BottomAppBar` stands 8dp over the page and paints its shadow itself, the same on all sides: black at 27% at the edge of a box 2dp lower than the bar, at 8% halfway and clear after 6dp. The newer design has no shadow there. The cut for a floating button is an arc 5dp around it with a small arc of 8dp at each side, and the shadow follows it. With `fabAlignmentMode="end"` the middle of the button is 60dp from the end, and the actions move to the start. In the newer design only `Widget.Material3.BottomAppBar.Legacy` has the cut; the plain style puts the button into the bar, at its end and without a shadow. The shadow of the `Legacy` bar reaches 2.5dp and lies 1dp lower. A floating button of a layout whose `layout_anchor` names the bar becomes a child of the bar in its `floating-button` slot. Any other anchored child of a `CoordinatorLayout` is placed by `edgeConstraint`: `layout_anchorGravity` names a point of the anchor, `layout_gravity` the side of the point it lies on (centered on it by default), and its margins keep it inside the parent.
- An exposed dropdown menu is a `drop-down-list`: the text field with an arrow at its end. An error gives the arrow the color of the error and adds no second mark. A row of a menu has the highlight of the framework's lists, not the one of Material. A `Spinner` keeps the look of the framework.

A layout names a view of the library by its class or by its style. The design is the one that the view's own style names, `@style/Widget.Material3.*` or `@style/Widget.MaterialComponents.*`, or else that of the theme, `Theme.Material3.*` or `Theme.MaterialComponents.*`, given as `androidLayout(file, xml, {theme})`. Without either it is Material 3, except for a class that only the older design has. With such a theme or style a plain `Button`, `CheckBox` or `RadioButton` is the library's view too, as the library's own inflater decides. The text typed into a `TextInputEditText` belongs to the `TextInputLayout` around it, and a button inside a `MaterialButtonToggleGroup` is a segment. A toolbar gives the picture buttons in it a style of their own, with larger pictures, and a floating toolbar is upright when the row in it is. A `NavigationView` has round corners inside a `DrawerLayout` and none beside the page. A `RecyclerView` whose `layoutManager` is `CarouselLayoutManager` is a carousel; its items come from the application's adapter, so the layout alone leaves it empty. A drawer and a `SearchView` show their open state, although an application starts with both closed: a layout does not say when they open.

macOS thickens the strokes of glyphs for its own screens (`AppleFontSmoothing`). Android and GTK do not, so the comparison with these hosts turns that off for the program that draws our pictures, under a name of its own (`draw-models-plain`); the setting of the user stays as it is.

Text pixels count apart, because the two sides rasterize glyphs differently. So the comparison checks each text itself ([`texts.rs`](../../tools/check/examples/gpui-pictures/platform/texts.rs)): at the place the host recorded for it, both pictures must show ink of the text's color, or neither. Texts that are there cover from 0.46 to 1.6 times the host's ink, and the check asks for a quarter of it. This decides before the other pixels do and has three verdicts of its own:

- **`textMissing`.** One picture shows a text there and the other does not, or the model has no place for a text that the host was given. AppKit and Compose have no such case. Flutter has none in its Cupertino pictures. UIKit has 8, all in the wheels of its date picker.
- **`textWrong`.** Both show a text in the place, and it is another one ([`words.rs`](../../tools/check/examples/gpui-pictures/platform/words.rs)). Neither the ink nor the color tells that: a calendar with other numbers in every day was `near`. Where the host records the string of a label, the words that dui paints there must have the same letters, down to one letter in a long line; the render report lists them with their boxes (`texts`). Capitals that the model makes (`textTransform`), the marks of a hidden text (`textMask`) and what an ellipsis leaves are the host's text too. A mark that SwiftUI's host sets on the ink of a slot counts as that slot's text when the host found the word there. A value case says itself what its picture shows where that is not the text it is given (`shows`): the markers of a list, the visible mark of a space, the bars of a redacted text. Where the host records no string, or only what a screen reader says, and both sides draw the same faces (AppKit, UIKit, Compose), the shapes of the glyphs decide: more than 0.6 of the host's ink is unlike ours, wherever within 2 points ours is laid on it. A right text of AppKit or UIKit stays at about 0.5 or less, and another word has about 1. One wrong letter in a long text changes too little of the shape to be seen there. Where the app gave the text and dui paints it there, only shapes that are clearly others speak against it (more than 0.7): six pictures of AppKit had short words of 9 to 13 points at 0.60 to 0.64, and each was the right word. A control that was given no text, such as a stepper, has no such place: all of its pixels are compared.
- **`textColor`.** Both show a text, and its color is another one. Two rasterizers may put the same ink on more or fewer pixels: the darkest pixel of a colon in AppKit is 53 in one picture and 103 in the other, with the same ink in all. So the darkest pixel alone does not decide. The colors differ when no factor makes one of the other within the color limit (24), or when the whole ink of the text is weaker by the same factor as its darkest pixel. A text with fewer than four rows of ink, such as the squeezed last row of a wheel, has no color to compare. Neither has a color that the other picture shows somewhere in the same place, such as the edge of a badge that lies a pixel further out. A thing that only one side draws in the place of the text counts: the check found the text cursor that our focused Flutter fields did not have.

<a id="uikit-text-check"></a>In UIKit's 8 cases the text is the outermost row of a wheel, a strip two pixels high that has almost faded. UIKit's strip lies 11 steps from the ground and ours 17, and the check's limit of 12 lies between them.

A text whose place the host did not record cannot be checked, and is counted per kind instead of passed over: 12 in AppKit (8 in text fields, 4 in navigation bars), 4 in Compose (the items of a closed menu) and 16 in Flutter (the widest month, which a wheel measures and does not show).

`textColor` stands in 47 pictures, and each of them is open:

- AppKit, 30: disabled glass buttons in light mode (20), the buttons of SwiftUI's accessory bar (8) and a small date field with a border (2);
- UIKit, 15: a drop-down list in an inactive window, whose title keeps the tint; a disabled title in a navigation bar, which UIKit draws fainter; texts on the glass of navigation bars, tab bars and toolbars in light mode, where ours are 25 steps lighter; the large title;
- Flutter, 2: a month in the wheels of Cupertino at the end of February.

Android, Compose and GTK with libadwaita have none. GTK's own theme has 28 on a Linux machine: the dialogs that name a license, in dark mode (26), and the cut last row of its font chooser (2), whose name stands in another weight there. On Linux Flutter has 9: the first number of a step list (7), whose digit stands one pixel higher there, and the two months at the end of February. The colors in the model of these texts are those that the hosts recorded.

<a id="moved-texts"></a>A text can also be there and stand elsewhere, which none of these counts says. So the comparison looks for each text where ours stands ([`shifts.rs`](../../tools/check/examples/gpui-pictures/platform/shifts.rs)). It reads both pictures as ink, from the ground's color to the text's, and moves our ink up to 6 points sideways and 8 up or down until it lies on the host's. A text that lies there already has not moved, and one that fits nowhere, because it is wider for example, is not counted. Each moved text is listed with its host, name and shift in pixels, and the last lines give the number of texts that moved by more than one pixel and by one. The verdicts do not change: equal still says nothing about the place of a text. A shift by one pixel is often only a place between two pixels that each side rounds its own way. Two hosts have a rule for that place, and the looks name it in their `base` ([`pixelSnapping`](source-model.md)). GTK gives a text a width of whole points and puts it on a whole point, dropping the rest on both axes: `text-point`, with `textWidthRounding: whole`. The title of a window and the value over a slider go from halfway to the point after it instead: `text-nearest-point`. Android starts a view at a whole pixel, and a line in the middle of one by its width without what goes past an even number of pixels: `text-pixel`. A button is one view with its text; the name of a tab or of a place in a bar is a view of its own, which the look says with `textAlign`. A chip and a keyboard draw their text themselves, so it stands where it falls. With them the `adwaita` look has no text that moved by more than a pixel and 16 by one, where 496 had moved by one before; the `gtk` look has none and 23, where 325 had. Of the Android looks `android-views` has only the narrowed item of a spinner, `android-material` 19 texts by one pixel, all of fields, where 746 had moved, and `android-material2` 114. There 80 are the `Cancel` of a dialog: the host draws it a pixel further in, as if the room of its line were 120 pixels wide in a button that has 119. The cause is open.

In `appkit` 10 texts moved by more than a pixel and 52 by one, of 4096 pictures. The 10 are the shortcuts of one menu whose keys differ in width: AppKit gives the keys a column as wide as the widest key of the menu, and a row of a look knows only its own. In the Cupertino pictures of `flutter` texts moved by more than a pixel in the timer with German names alone, whose rows away from the chosen one stand up to 5 px elsewhere: the lean of the wheels is written for the English names, and Flutter takes it from the width of the names.

A window whose size is no whole number of pixels ends inside a pixel, and the host's picture leaves that last column or row blank. The comparison skips it and prints for each picture how many pixels it skipped, so the rule hides nothing quietly. It touches one of the recorded pictures, a Flutter `button` with 12 pixels.

A window whose size is no whole number of pixels covers the last column or row of its picture only in part. The host leaves the rest transparent, so the comparison skips those pixels, and only those: a window of whole size has none ([`window_end`](../../tools/check/examples/gpui-pictures/image/report.rs)).

The `macos` bindings give AppKit and SwiftUI on macOS the `appkit` look. A SwiftUI toggle is a checkbox there unless its style says otherwise, with the variant `swiftui`: its words stand closer to the box than those of `NSButton`, and a disabled toggle button that is on keeps whiter words. The words of a switch stand before it. A key equivalent of Return makes the default button. A renamed `NSButton.BezelStyle` takes the variant of its new name, as the SDK's availability data says.

### Style cases

Some style values change no standard control, so no measured look shows them. A host can also draw plain cases: one small box, field or text that sets the value through the toolkit's own API.

- **Android.** Each case is a layout file of the application in [`scripts/platforms/android-host/app`](../../scripts/platforms/android-host/app). `node scripts/platforms/android-controls.mjs --layouts --write` draws them and records them in [`android-layouts.v1.json`](../../rules/controls/measured/android-layouts.v1.json). The converter reads the same layout file.
- **Flutter.** [`styles.dart`](../../scripts/platforms/flutter-host/test/styles.dart) builds each widget and writes down the arguments it was given. `cargo run --locked -p dui-native-map --example flutter-records -- controls --styles --write` records both in [`flutter-styles.v1.json`](../../rules/controls/measured/flutter-styles.v1.json).
- **Jetpack Compose.** The cases of [`compose-android-host`](../../scripts/platforms/compose-android-host) are composables that the Android host draws in a view of its own. `node scripts/platforms/android-host/libraries.mjs target/android-host compose` downloads the libraries they need, each with its sum. `node scripts/platforms/android-controls.mjs --compose --write` builds the cases with Gradle, draws them and records them in [`compose-styles.v1.json`](../../rules/controls/measured/compose-styles.v1.json).
- **GTK.** [`styles.py`](../../scripts/platforms/gtk-host/styles.py) builds each widget and writes down what it was given. The host needs Linux: `DUI_GTK_RUN=styles scripts/platforms/gtk-host/run.sh ROOT OUT` draws the cases, and `cargo run -p dui-native-map --example gtk-looks -- styles --write` records them in [`gtk-styles.v1.json`](../../rules/controls/measured/gtk-styles.v1.json). `DUI_GTK_RUN=options` draws the options of the controls in [`cases_options.py`](../../scripts/platforms/gtk-host/cases_options.py) the same way.

The models come from the converters of the native inputs, not from a look ([`styles.rs`](../../tools/check/examples/gpui-pictures/platform/styles.rs)). So an equal picture that changes without the value proves both the drawing and the conversion. The comparison knows the cases as the hosts `android-layouts`, `flutter-styles`, `compose-styles` and `gtk-styles`.

Flutter's `TextStyle.height` sets the line height factor and [`fontMetricsRounding: line-from-bottom`](source-model.md). The six-line cases use both even and proportional leading. With 14 px Roboto, factors 1.6 and 1.61 give 22 and 23 logical px per line. At text scale 1.25, factor 1.63 gives 29 px. [The host test](../../scripts/platforms/flutter-host/test/line_metrics_test.dart) measures each baseline from the rounded line bottom using the fractional descent. The alphabetic distance used to paint the text is the unrounded ascent including leading. At 1.6 with proportional leading, the line reports 17.3333 px and the alphabetic distance is 17.7333 px, so the glyphs stand at 18 px. Device scale changes the picture resolution and leaves those logical distances intact.

Flutter's [StrutStyle](https://api.flutter.dev/flutter/painting/StrutStyle-class.html) also selects completed-line rounding. Its family, weight and slant choose the metrics of the invisible run that sets a minimum or an exact line height. They leave the visible text in its own font. A resolved family can include spaces. A fallback list without the available families and a height that still needs the paragraph's leading distribution stay unresolved. So does a zero height, which Flutter uses for [kTextHeightNone](https://api.flutter.dev/flutter/dart-ui/kTextHeightNone-constant.html).

What the cases found and the model cannot say yet:

- **`RawScrollbar.padding`** also shortens the thumb: its share is (viewport − padding) / (content − padding). The model's scrollbar insets only move the track, so the cases set the margins and leave the padding out.
- **A thumb that always shows over the content** (`thumbVisibility`, `fadeScrollbars="false"`) has no value of its own. The cases state a classic scrollbar environment instead.
- **`LineHeightStyle.Mode.PerLine` in Compose.** Android's text layout gives the lines after a taller line that line's font metrics too. dui measures every line by its own content, so the cases put the taller word in the last line.
- **`BlurredEdgeTreatment.Rectangle` in Compose** clips the blur at the edge of the element. The model has no value for it, so the cases use `Unbounded`.
- **Grain and the blur of what is behind an element** are not in a released Compose library, so no picture shows them.
- **Marks for characters that draw nothing in GTK** (`TextTag.show-spaces`). [Pango show flags](https://docs.gtk.org/Pango/flags.ShowFlags.html) can be combined. The `spaces` flag maps to `spaces tabs separators`, `line-breaks` to `line-breaks` and `ignorables` to `ignorables`. The [host probes](../../scripts/platforms/gtk-host/marks.py) distinguish the return arrow at U+2028 from LF and U+2029, which show no arrow. At five sizes they show a dot for U+00A0 and U+2003 and boxed labels for U+00AD, U+200B, U+200C, U+200D, U+200E, U+202A, U+2060 and U+FEFF. Other default ignorables and separators without measurements remain unresolved, as do joiners outside the measured simple context. TextKit’s invisible-character switch marks spaces alone. Its control-character switch has no measured visible mark.
- **A character without a glyph in GTK** (`fallback: false`) is a box with its code. dui draws the character from another font and reports `fontFallback`.
- **The line at the edge of a scrolled Android view** is tinted with the color of the theme. The cases use the host's DeviceDefault theme, so another theme may give it another color.

### Android's clock, zoom buttons and keyboard

The Android host measures the sizes of the clock and the zoom buttons, but these three come from the resources of the Android Open Source Project (Apache-2.0), each part with the file it was read from:

- **`clock`.** The dial and the hands are the vector drawings `clock_dial`, `clock_hand_hour` and `clock_hand_minute`, turned as `AnalogClock` turns them. The colors are the system's own; a device takes them from the wallpaper. The hands need the time of the screen; without it only the dial shows, and `open` says so.
- **`zoom-controls`.** The two buttons are bitmaps. Their faces, edges and signs are a drawing fitted to one bitmap each, the 2x files: its sizes, colors and gradients say nothing of a rule behind them, and the bitmaps of other densities may differ in detail. A `ZoomButton` alone has no picture of its own, only the image the application gives it.
- **`keyboard`, `keyboard-row` and `keyboard-key`.** `KeyboardView` draws a character at 22 sp and a longer label at 14 sp in bold. A pressed key shows the platform's preview above it. A preview layout of the application's own (`keyPreviewLayout`) is not converted, because it depends on the key under the finger.

### Open kinds

A look uses only values that the platform publishes. These bound kinds have no such values yet. Their content is shown with a placeholder that names the reason:

| Look | Kinds | Why |
| --- | --- | --- |
| `uikit` | `image-placeholder`, `photo-picker`, `print-dialog`, `tooltip`, `video-editor` | The base look and its parent lack entries for these kinds. Check the actual loading phase, system surface, pointer or media. See [control bindings and remaining gaps](ios-controls.md#panels). |
| `appkit` | `circular-slider`, `custom-box`, `file-picker`, `form`, `icon-label`, `old-style-box`, `palette`, `text-area`, `token-field` | The open and save panels give no picture offscreen. The others are not measured yet, and no other look describes them. |

Every bound kind of Android, Compose, Flutter and GTK has a look. In `adwaita` nine kinds take their sizes from the pictures of the GTK documentation, because the reference host has not drawn them: `dialog`, `emoji-picker`, `file-picker`, `font-button`, `media-controls`, `page-setup-dialog`, `print-dialog`, `video-player` and `wizard-dialog`. `DUI_GTK_RUN=desktop` draws them.

A kind that is drawn can still miss a detail, such as the exact outline of an icon or the shadow of a window. The table lists each one under `open`, and the drawn control repeats it.

## Icons and content

An icon name becomes the [`symbol`](source-model.md#icons-and-particles) of an element. The tables in [`rules/icons`](../../rules/icons) hold the names and code points of the published sources, each with its URL, SHA-256 and license. Run `cargo run --locked -p dui-check -- icon-tables --check DIR` to compare all six tables. Omit `--check` to regenerate them. Both modes download missing pinned sources into `DIR` (default `target/icon-sources`). The [six missing moves](flutter-animated-icons.md) remain a known gap.

| Table | Used for |
| --- | --- |
| `flutter-material-icons`, `cupertino-icons`, `flutter-animated-icons` | Flutter `Icons`, `CupertinoIcons` and `AnimatedIcons` |
| `material-icons`, `material-symbols` | Compose `Icons` and the Google fonts. These code points differ from those of Flutter's own font |
| `segoe-icons` | WinUI `Symbol`, `FontIcon` and `SymbolIcon` |

GTK icon names keep their name and use the installed theme. Apple symbol names keep their name, variant and rendering mode. The repository holds no picture of them.

[`rules/input/content.v1.json`](../../rules/input/content.v1.json) says for each argument of a native widget where its content goes: child elements, an image source, a symbol, a named slot, a state or a number. A platform control reads its own arguments first. An argument that no table explains goes to `unresolvedStyle`.

Setter calls and view modifiers become arguments first, so that the rules have one form to read. `calls` names what `setItems(_:animated:)` or `insertSegment(withTitle:at:animated:)` changes. `modifiers` names what `.navigationTitle(_:)` gives to the bar around the page, or what `.sheet(isPresented:content:)` shows over it. Neither runs any code: the producer lists the calls with their values, in the order of the source. A modifier with `beside`, such as `.safeAreaInset(edge:)`, puts its content next to the view. Without a `spacing` the two are 8 points apart, and two texts above each other touch, as in an `NSHostingView` of macOS 26.5. Beside one text the distance follows the font, so it is reported. A view that ignores the safe area, and a page that is scrolled, go on under such a bar; the box beside it does not show that. One with `around`, such as `.inspector(isPresented:content:)`, puts the view into a widget of the named class, at the argument that `as` names. `$gathers` lets a container take what the widgets inside it say, by one argument or several: a `List` collects the `sectionIndexLabel` of its sections for its index, and an `NSMenu` the states of its items, since one item with a mark moves the words of all. `$rows` is for a SwiftUI `List`, whose children are any views: it puts a `list-row` around each child that is none, and marks the ones whose `tag` is in the `selection`. A `Section` is a `list-section` only in there, with its own children as rows; in any other container it adds nothing to its header, content and footer. The `listStyle` decides the variant. On iOS every row stands in a section (`loose`): rows outside one are a section without a title, as SwiftUI draws them. iOS uses the rule for a `Form` too, which Apple documents as a grouped list there and as an aligned stack on macOS.

SwiftUI `ImagePaint` becomes an image layer whose tile is a `part` of the picture, as wide as that part times `scale`. In an `ImageRenderer` picture of macOS 26.5 the tiles begin `origin × (pixels − 1)` image pixels from the corner of the shape, not at the corner, so the fact gives the `width` and `height` of the image in pixels and its `scale`.

A `CAEmitterLayer` becomes [`particles`](source-model.md#icons-and-particles). What Apple's documentation leaves open was measured with `CARenderer` on macOS 26.5. A range is even and lies half on each side of its value. `emissionRange` is the half angle of a cone in space. `points` and `outline` of a shape start at its corners and edges, and a flat shape has no `surface` or `volume` of its own. `unordered` draws like `oldestFirst`, and `backToFront` sorts only inside a cell. `additive` adds the light of the particles to each other, not to the layer below. The `velocity` and `lifetime` factors of the layer reach the cells inside its cells too, `birthRate` and `spin` do not, and `scale` reaches them through their parents. A cell with cells of its own draws nothing while its velocity is 0. `minificationFilterBias` changes no pixel.

`composes` names the control that a class builds into itself. `SwitchListTile` is a row with a `Switch` at its end, so `value` and `thumbIcon` move to that switch, and `controlAffinity` puts it at the start. `CupertinoTextFormFieldRow` is a form row that keeps `prefix` and gives its text field everything else.

`themes` names the widgets and theme objects that give arguments to the controls below them: the nearest `ListTileTheme` above a tile, then `listTileTheme` of the nearest `Theme`, then `visualDensity` and `materialTapTargetSize` of that theme for every class. The control's own argument always wins. `merge` adds to the theme above it, `copyWith` keeps what it does not name, and `darkTheme` counts only when `themeMode` asks for it. A theme fact that no control reads is reported with its name, such as `theme.dense`.

`entries` of a platform lists what its own names show, such as `UITabBarItem.SystemItem.search`. `cargo run --locked -p dui-check --example motion-host -- record uikit-names` compares these lists with UIKit under Mac Catalyst; it needs macOS with Xcode. The labels "Share…" and "Rename" of `ShareLink` and `RenameButton` were read from pictures of the same SDK in English. GTK texts with markup are read by [`markup.rs`](../../crates/dui-native-map/examples/bridge/surroundings/content/rich/markup.rs), which leaves a text with an unknown tag or attribute unresolved.

Rules of one concept that touch several classes stand in a file of their own in [`rules/input/content`](../../rules/input/content), in the same form as `content.v1.json`. [`content/mod.rs`](../../crates/dui-native-map/src/content/mod.rs) combines them in filename order, and no two files may say something about the same argument.

Some arguments are code that the converter does not run. The producer runs it and gives the result:

- The argument of a closure holds the views that it returned: `content` of `ForEach`, `rowContent` of `List`, one entry for each row on screen. The data of the closure is a `through` rule: it shows nothing of its own, and it stays open when the result is missing.
- A format, a formatter, a date style or a span of time is an object with the text that it wrote in `output`. A value without that text stays open.
- The `runs` of an attributed string are its parts in order. Each is an attributed string with its own style facts, a text, a picture or a view.

Some values hold for every view inside the one that says them. `environment` lists them: `values` says what each one does to the controls in it (`states`) or which classes take it as an `argument`, `holders` names the arguments of UIKit that carry traits, and [`environment.rs`](../../crates/dui-native-map/src/content/environment.rs) hands them down.

- `disabled(true)` and `environment(\.isEnabled, false)` give the same pictures on macOS 26.5. `disabled(false)` enables nothing that a view around it disabled.
- `activeAppearance` is the trait with which the inactive UIKit look was measured. In SwiftUI on macOS only the prominent button follows `appearsActive` and `controlActiveState`; 24 other controls and texts keep their picture.
- At compact width a split view shows one column. The application says which (`preferredCompactColumn`, `compact`, or `topColumn` of a `UISplitViewController`); without that the view stays open.
- On macOS the size classes and `isLuminanceReduced` changed no picture. `isFocused`, `isPresented`, `isSearching` and `colorSchemeContrast` can only be read, so they set nothing.

Where a scroll view starts is read by [`scroll.rs`](../../crates/dui-native-map/examples/bridge/surroundings/windows/scroll.rs) from `$scroll` of its class. It was measured on macOS 26.5 and with Mac Catalyst, in a view of 200 by 120 with rows of 50.

- An offset holds as given (`initialScrollOffsetX`, `initialScrollOffsetY`), and an edge shows that end of the content (`initialScrollPosition`). A `contentOffset` of UIKit counts from the content, so the `contentInset` before it is added. A place before the start shows empty space and stays open. The model ends every offset at the end of the content; UIKit can show empty space there.
- An id that is set after the view has appeared moves the view with that id into sight. The `anchor` of the modifier says where; the one inside `ScrollPosition` changed nothing. Without an anchor a view larger than the scroll view shows its start on macOS (`into-view`) and its end on Mac Catalyst. An id that is there before the view appears moves nothing, so the producer leaves it out for that first picture.

In Compose the state object of a lazy list, a grid or a pager names an item ([`lazy.rs`](../../crates/dui-native-map/src/content/widgets/lazy.rs)), so the converter marks that item (`initialScrollTarget`) and needs the views of all items before it.

- Offsets of Compose are in pixels of the screen. The converter needs the `density` around the view, or the start stays open. A place inside an item, or before it, is an empty box with that distance to the item. The padding before the content becomes `scrollPaddingTop` or `scrollPaddingLeft`.
- A call such as `scrollToItem` counts more than where the state began. A list never starts beyond its last item or the end of its content.
- A staggered grid that begins with a later item fills its lanes from that item on, so the converter leaves out the items before it. Where the remaining items do not fill the view, Compose brings earlier ones back, and the model does not. An item that such a grid was scrolled to keeps the lane it had, so that start stays open.
- `ScrollController.initialScrollOffset` of Flutter and `scrollX` and `scrollY` of Android are offsets of the model. A `CarouselView` rests at the `initialItem` or `leadingItem` of its controller.
- A scroll view of any toolkit measures its content without a limit, so its children keep their length (`shrink` 0, [`layout.rs`](../../crates/dui-native-map/src/content/widgets/layout.rs)). Before that a list of fixed rows showed all of them squeezed into its height.

The bars of Compose take the place of their `scrollBehavior` ([`bars.rs`](../../crates/dui-native-map/src/content/widgets/bars.rs), rules `compose-moved-bars.v1.json`). The offsets of its state are in pixels of the screen and need the `density`.

- A top bar with one row gets lower by its `heightOffset` and keeps its content in the middle. It takes the scrolled color when the content has scrolled more than a hundredth of its height (`scrolled`).
- A bar with two rows is the bar with one row when its offset is at the limit. Between its two heights both titles show in part, and that stays open. Measured on the Compose host at rest: 112 dp (medium), 152 (large), 112 and 120 (the flexible ones), and 136 and 152 with a subtitle.
- A bottom bar keeps its size and leaves its room to the page. A floating toolbar moves out in its exit direction.

A row of Compose that has more items than fit shows an indicator for the others ([`overflow.rs`](../../crates/dui-native-map/src/content/widgets/overflow.rs), rules `compose-overflow.v1.json`).

- With more items than its `maxItemCount`, an `AppBarRow` or `AppBarColumn` shows one item less than that and the indicator. Whether the items fit its width is a fact of the laid-out screen, given as `visibleItemCount`, also for a `ButtonGroup`. Without it all items show.
- When the `menuState` says `isShowing`, the other items are the entries of a menu at the indicator.
- `FlowRow`, `FlowColumn` and their contextual forms need `shownItemCount` for an `expandIndicator` or `expandOrCollapseIndicator`. Without it the row stays open.

Some views of Compose stand in the tree of the page and show in a window of their own ([`windows.rs`](../../crates/dui-native-map/src/content/widgets/windows.rs), rules `compose-windows.v1.json`). A component that is such a view itself is drawn alone.

- A dialog stands in the middle of the screen, over a page dimmed by 60%. The confirming button of an `AlertDialog` stands last.
- A `ModalBottomSheet` comes up to half of the screen, or as high as it is when it is lower, expanded, or without a half state. The sheet of a `BottomSheetScaffold` looks out by its peek height until it is expanded. A modal sheet, drawer or rail has the scrim of the app, else the `scrim` color of its theme at 32%.
- A menu shows only while `expanded` is true. Without that argument it does not show, and the reason is written. It stands under the start of the layout around it, under its end when it has no room there, and over it when there is none below. dui-layout chooses the place. In a part of a control it needs the only other view there. The menu of an `ExposedDropdownMenuBox` is as wide as the box.
- `expand`, `partialExpand`, `hide`, `open`, `close`, `collapse` and `toggle` on a state object say where it stands.
- An expanded search bar (`ExpandedFullScreenSearchBar`, `ExpandedDockedSearchBar` and their other forms) shows only while its `SearchBarState` is expanded. A docked one stands over the bar with the same state, from its top down, and needs that bar beside it. A `progress` between the two states is reported.

The carousels of Compose at rest have large, medium and small items by the width of the row ([`carousel.rs`](../../crates/dui-native-map/src/content/widgets/carousel.rs), [`keylines.rs`](../../crates/dui-native-map/src/content/widgets/keylines.rs), rules `compose-carousels.v1.json`). `laidOut: {width}` gives that width when the modifier does not. The items at the start, at the end and between were compared with the Compose host. A carousel between two items is reported.

The bars of Flutter take parts from the route they are on ([`route.rs`](../../crates/dui-native-map/examples/bridge/device/route.rs), rules `flutter-routes.v1.json`): the way back, the button of a drawer and the title of a `CupertinoPageRoute`.

- The app gives `canPop` or `isFirst` as an argument of the route, or the `pages` of its `Navigator`. Without them the way back stays open, and a bar without any route shows none.
- `AppBar` shows a back button, or a close button on a full-screen dialog. The bars of Cupertino show an arrow with the title of the page below, or "Cancel" in the language of the app. What the app gives itself (`leading`, `middle`) stands instead of it, also of `previousPageTitle`.
- The arrow of Cupertino starts 14 points from the edge and its label 33.25 points, while a widget of the app starts at 16 (`implied-back`). On a `CupertinoPageScaffold` that is not scrolled the bar has neither a background nor a line (`resting`).
- `CupertinoSliverNavigationBar` shows its large title in portrait only. With the `orientation` landscape it is the small bar, with that title in the middle.

Values that move or come from above are read at the moment on show:

- An animation of Flutter (`AlwaysStoppedAnimation`, `AnimationController`, `CurvedAnimation`, `ReverseAnimation` and the others of `flutter-animations.v1.json`) is its `value`, or follows from the animations it is made of ([`around/stopped.rs`](../../crates/dui-native-map/examples/bridge/around/stopped.rs)). One without either stays open.
- `flutter-handed-down.v1.json` names what a widget hands down: `MediaQueryData.alwaysUse24HourFormat` decides over the language in a time picker, and `DefaultTabController` gives its position to the tabs and pages without a controller. `TabBarView` and `CupertinoTabScaffold` show the page of that tab only.
- A field with `maxLength` writes its counter, such as "3/10", unless the decoration or the `result` of `buildCounter` gives one.
- A widget of the application stands for the `result` that its code returned. Without it the widget is reported.

Android builds some parts from other files of the app or from the state of the device (`android-parts.v1.json`):

- `<include>`, `ViewStub` and the `layout` of a `Preference` show the views of that layout. The caller gives the root view of the file (`result`). An `<include>` with both lengths and a `ViewStub` keep their own layout parameters. Without the view the place is reported.
- `TextClock` writes its `time` in `format12Hour` or `format24Hour` by the `is24HourFormat` of the device, and `Chronometer` its `elapsed` time, which starts at 00:00. A `TextClock` without the time stays open.
- An action bar and a `Toolbar` show the items of their menu by `showAsAction` in the order of `orderInCategory`. How many `ifRoom` items fit is a fact of the bar (`shownActions`), as is whether the overflow menu is open (`isOverflowMenuShowing`).
- `windowSplashScreen*` attributes make the start window of the app: its icon in the middle and the branding image at the bottom.
- `R.attr.level` picks the item of a `LevelListDrawable` and scales a `ScaleDrawable` or `ClipDrawable`.

GTK shows some widgets by a property of their own (`gtk-shown.v1.json`):

- `GtkRevealer` shows its child only with `reveal-child`, which is false by default. An action bar and an info bar with `revealed: false` take no room.
- A `GtkMediaFile` that plays, and a `GtkSvg` with an animation or a state above 0, show one moment. The app gives the picture of that moment as `frame`. Without it the value is reported.

A `ShareLink` whose fact says `isPresented` shows the share sheet with its `SharePreview` ([`pictures.rs`](../../crates/dui-native-map/examples/bridge/surroundings/windows/pictures.rs)). Measured on an iPhone 17 Pro with iOS 26.5 (simulator): the image fills the card of 64 points and is cut to it. An icon stands in the center with 32 points and corners of about 1.4, or fills the card when it is 64 points wide or more; its height does not matter. Beside an image the icon does not show. The converter needs the width of the icon in the fact (`size`). A preview without a picture has the application's own icon on the card, so it stays open.

A range of selected text becomes the `textSelection` of the screen's state ([`selection.rs`](../../crates/dui-native-map/src/content/widgets/selection.rs)). `NSRange` counts UTF-16 units and the model counts UTF-8 bytes, so a range that ends inside a character is reported. So are several ranges and a second field with a selection, because the model has one. `node adapters/native-map/offline-styles.mts --state` prints it beside the tree. Measured on an iPhone 17 Pro with iOS 26.5 (simulator) and on macOS 26.5:

- iOS shows a selection only while the field has the keyboard. It lies under the text, which keeps its color: the tint of the view with 0.2 of alpha in light mode and 0.35 in dark mode, and `#0054a6` where the application sets no tint. A handle in the tint stands at each end; no look draws the handles.
- A text view of AppKit always shows its selection: `#b3d7ff` and in dark mode `#3f638b` (`selectedTextBackgroundColor`), and `#dcdcdc` and `#464646` while its window is not in use. In dark mode the selected text turns white, whatever color it has; in light mode it keeps its color.
- A place without a length shows a text cursor. The `compose` look draws one behind the text; no other look draws one, so these inputs stay open.

`TextRange` of Compose and `TextSelection` of Flutter can run backwards, from where the user began. Measured with Compose Multiplatform 1.13.0 and Flutter 3.50.4:

- A Compose field shows the selection of its state also without the focus, in the primary color with 0.4 of alpha. It drops the selection itself when it loses the focus.
- A Flutter field shows it only with the focus (`FocusNode.hasFocus`): the primary color with 0.4 of alpha in Material, the tint with 0.2 in Cupertino.
- With the focus Compose for desktop draws two handles too. They are not those of an Android device, so the case of the host has no focus.

A list or a group of SwiftUI that reads rows from `children` shows each entry that has any as a closed group: [`lists.rs`](../../crates/dui-native-map/src/content/widgets/tables/lists.rs) looks at the key path in the data of each row. A producer that knows which groups are open gives them as the `DisclosureGroup` that SwiftUI makes. Without the data of every row the argument stays open. macOS lists report it too, because the `appkit` look has no such row.

The `snapshot` of a `UICollectionView` holds the items of an outline, each with the cell that the application's code made for it. [`navigation.rs`](../../crates/dui-native-map/examples/bridge/surroundings/navigation/mod.rs) leaves out the cells of items in one that is not expanded. A tab that `TabViewCustomization` hides has no row in the sidebar, and the bar of tabs keeps it; this was measured on macOS 26.5 and with Mac Catalyst.

A SwiftUI `List` whose `editMode` is `active` or `transient` shows what the user can do with each row ([`editing.rs`](../../crates/dui-native-map/src/content/widgets/tables/editing.rs)). A loop with `onDelete` puts the delete control before the row, one with `onMove` a handle (`line.3.horizontal`) after it, and a `selection` of several values a circle before it, which is `checkmark.circle.fill` for a chosen row. `deleteDisabled` and `moveDisabled` of a row take theirs away. A list with one selected value, and a row without any of these, look as before. `EditButton` says "Edit" or "Done"; in a bar it shows a prominent checkmark in place of "Done". All of this was read from the cells and the bar items that SwiftUI makes on Mac Catalyst 26.5. There the circle and the handle are black with 0.25 of alpha in light and white with 0.25 in dark, and the check of a chosen row is white on the tint; the look has no place for these colors yet, so the symbols take those of its slots.

`setContentOffset(_:forSegmentAt:)` of a `UISegmentedControl` moves the title or the picture inside its segment by exactly that size, and the segment stays (measured with UIKit on Mac Catalyst 26.5). [`calls.rs`](../../crates/dui-native-map/src/content/widgets/calls.rs) writes it as a `transform` of the content, which keeps it under a new title. A control without a width of its own also gets narrower by an offset to the right: two segments of 54 points become 46 with 10 points and 42 with 6 points in both. That is not converted, because no rule was found for it.

A style that SwiftUI takes as a class (`PlainListStyle()`) is read as its word (`.plain`) by [`modifiers.rs`](../../crates/dui-native-map/src/content/widgets/modifiers.rs), and a class that starts with `Default` as `automatic`. A collection view with `UICollectionViewCompositionalLayout.list(using:)` is a table in the style of its `appearance` ([`sections.rs`](../../crates/dui-native-map/src/content/widgets/tables/sections.rs)). `listItemTint` colors the labels of the rows, groups and sections it stands on; on the `List` itself it has no effect, and `monochrome` makes their pictures gray (measured with SwiftUI 26.5 on Mac Catalyst and macOS).

The cell of a `UICollectionView` sorts the accessories of the system itself: delete, insert, the circle of a selection and the arrow of an outline before the content, and label, checkmark, detail, menu, chevron and handle after it, whatever order the application lists them in. A view of the application stands beside the content unless its placement names another accessory ([`navigation.rs`](../../crates/dui-native-map/examples/bridge/surroundings/navigation/mod.rs), measured with UIKit on Mac Catalyst 26.5). A tab whose `defaultVisibility` in the sidebar is hidden has no row there, and the tabs of a group with `sidebarAppearance = .inline` stand without its heading. An item of a toolbar with `hidden(true)` is not in the bar, and `toolbar(.hidden, for: .bottomBar)` takes the bar under the page away. The `placement` of `searchable` puts the field in the middle of the bar or in its usual place; another one, such as the sidebar, is reported.

A `UITableViewController` hands `isEditing` to its table (UITableViewController.h), and the table to its rows. The table's or the row's own value is stronger. What another view controller changes while it edits is its own code, so `isEditing` of a plain `UIViewController` stays unresolved.

On macOS a `step` gives a SwiftUI slider a mark at every step, and the marks in `ticks` replace those. A step that does not end at the end of the range stays open.

The states of a cell were compared with `updated(for:)` of the default backgrounds and contents under Mac Catalyst 26.5. A cell that a drop would go into looks as a selected one. `isPinned`, `isExpanded` and `cellDragState` change nothing. `isFocused`, `isSwiped` and `isReordering` change the ground of a row, which the look does not draw yet.

A row that is swiped and the disc of a pull stand where their state says ([`moved.rs`](../../crates/dui-native-map/examples/bridge/surroundings/windows/moved.rs)). `SwipeToDismissBox` of Compose always draws what is behind the row, and `progress` counts only between two different places. `PullToRefreshDefaults.IndicatorBox` stands at `distanceFraction` × `maxDistance` less its own 40 dp, and the edge above it cuts it.

A tooltip is part of the picture only when the application or the producer says that it shows: `isVisible` in the state of a `TooltipBox` of Compose, `isTooltipVisible` on a widget of Flutter. The rules for Flutter stand in [`tooltips.v1.json`](../../rules/input/content/tooltips.v1.json), and [`tips.rs`](../../crates/dui-native-map/src/content/widgets/tips.rs) reads them. A `Tooltip` that does not show leaves its child alone. One that shows stands 24 below the middle of the widget, or at `verticalOffset` and on the side of `preferBelow`. A tooltip near an edge of the window is not moved into it, as Flutter does. A tooltip of an entry (a segment, a tab, a destination of a rail) shows with `isTooltipVisible` on the entry. The buttons inside Flutter's calendars, clocks, tables, chips and search views have tooltips of their own: `visibleTooltip` on the control names the one that shows. The tooltip of a column title, of an item of a `BottomNavigationBar` and of the button for more entries of a toolbar stays open.

An icon does not always have the color of the text beside it. An `Icon` of Flutter without a color takes the one of the nearest `IconTheme`: 87% black or white from a Material theme, the primary color from a Cupertino theme, and that of a control only in the places where the control sets one. A `Card`, a `Dialog` or a `Step` sets none, so an icon in it is not `onSurface`. [`flutter-icons.v1.json`](../../rules/input/content/flutter-icons.v1.json) lists the controls and their places, and [`themes.rs`](../../crates/dui-native-map/examples/bridge/surroundings/content/rich/themes.rs) hands down what `ThemeData.iconTheme` and `IconTheme` say, to icons and not to texts. An icon that takes the color of the app's theme is a `theme-icon` control, so it follows the scheme. `ImageIcon` does not take part yet. In Compose an `Icon` has the content color, as a text has. What `CompositionLocalProvider` gives as `LocalContentColor` colors both, and the color of a provided text style only the texts ([`compose-content-colors.v1.json`](../../rules/input/content/compose-content-colors.v1.json)).

A Flutter Material 3 chip gives its avatar an icon theme. The widget's `iconTheme` wins over `ChipThemeData.iconTheme` as a whole. Missing fields then take the chip defaults, including 18 dp for size. An explicit `Icon.size` still wins. The [slot rules](../../rules/input/content/flutter-icons.v1.json) feed the selected values to the icon through the [native mapper](../../crates/dui-native-map/src/flutter/icon_theme.rs). The avatar box has separate constraints. At the usual label height it is 20 dp square, even with a 12 dp icon. [Measurements and pictures](../../.github/pr-evidence/flutter-chip-avatar/README.md) cover the two boxes separately.

An `InputChip` with no press, selection or deletion callback has disabled interaction even when `isEnabled` is true. Flutter still uses the declared enabled state to choose the default border and ink, then dims the label and avatar. The [content rules](../../rules/input/content.v1.json) record that distinction as the disabled state with the `no-action` count. An explicitly disabled chip uses disabled colors regardless of its callbacks.

Some of what a widget shows is made by code of the application: the rows of a `ListView`, the icon of a step, an annotated string. No converter runs that code. The producer runs it for the state on show and gives what it returned as `{"result": …}`, one entry for each item of a list; a widget or a function of the application itself has its `result` beside its `type`. Without it the argument stays open with the reason "What the code in … returns is not known", so a report can count these cases. The rules are in [`flutter-builders.v1.json`](../../rules/input/content/flutter-builders.v1.json), [`compose-lazy-items.v1.json`](../../rules/input/content/compose-lazy-items.v1.json) and [`compose-texts.v1.json`](../../rules/input/content/compose-texts.v1.json).

- `itemCount` of Flutter keeps as many results as it says. The views of an `errorBuilder` or a `loadingBuilder` stand in the place of the whole image. Nothing below an opaque `OverlayEntry` shows. A `TreeSliver` without a builder has the rows of Flutter's own one.
- In Compose the views of one item follow each other in a list, and lie over each other in a grid and in a staggered grid. An item without a view still takes the space between items, or a cell.
- The name of a string resource (`R.string.title`) is not its text and stays open. Content in the line of a text takes the box of its placeholder; the places `Center` and `TextCenter` of a placeholder have no name in the model and stay open. The selected text of a `SelectionContainer` counts over all its texts.
- A `SearchAnchor` that is open shows its page with the results of `suggestionsBuilder`, or what `viewBuilder` makes of them. An `ExpansionPanelList` draws the header that `headerBuilder` returned, and the body of an open panel, on one card for each run of closed panels ([`flutter/controls.rs`](../../crates/dui-native-map/src/flutter/controls.rs)).
- `selectionOverlayBuilder` of the date and timer wheels runs once for each column: its result is a list with a view, or null, for each wheel in the order in which they stand. Each view lies over the chosen row of its own wheel, and the usual band over all of them is gone ([`controls.rs`](../../crates/dui-native-map/examples/calendar/controls.rs)).
- Still open: `ButtonStyle.backgroundBuilder`. The code gets the content of the button with its padding and builds around it, so its result does not say which part is the background alone.

A list of GTK shows the rows of a list model, and models wrap each other. [`gtk-model-lists.v1.json`](../../rules/input/content/gtk-model-lists.v1.json) says what each class does with the rows below it: a slice, several models in one, the selected row, a tree of values. The converter follows them down to the values and gives each row the view that the factory returned, with the header of a table and the rows below an open one of a tree. A row of a `GtkListView` has the variant `view`: in GTK's own theme a chosen one is gray until the view has the focus, unlike that of a `GtkListBox`. A filter, a sorter and a function of the application have their `result`: one answer for each row, the place in the model of each row in the new order, or the new rows. The arrow of a sorted column, the titles of the sections and the indent of a `GtkTreeExpander` come from the same models.

The arrow in the header of a `GtkColumnView` follows `primary-sort-column` and `primary-sort-order` of its sorter. A `GtkShortcutsWindow` shows the section that `section-name` names, or its first; the title bar of a window with several sections is not measured. The dialog of a `GtkAppChooserButton` shows with `isDialogOpen`, and an edited `GtkCellRendererSpin` is a number field with `digits` places.

What a field of GTK opens shows when the producer says so ([`gtk-opened.v1.json`](../../rules/input/content/gtk-opened.v1.json)): `popup-shown` of a `GtkComboBox`, and `isPopupShowing` of a `GtkEntry` with a completion and of an edited `GtkCellRendererCombo`. The list of a completion has the rows whose text begins with the text of the entry, in capitals or not. A `match-func` of the application decides instead, with one answer for each row in its `result`. A window with `maximized` has the button that restores it in its title bar, and one with `fullscreened` has no title bar.

Flutter's own controls write words in the language of the application: the buttons of a dialog, the weekdays, the entries of a toolbar, the names of the keys beside a menu entry. [`flutter-words.v1.json`](../../rules/input/flutter-words.v1.json) has the words of 117 languages, written from the translation files of `flutter_localizations` (BSD-3-Clause) by `cargo run --locked -p dui-check --example flutter-words -- SDK --write`; without `--write` the command checks the file. Words that only a screen reader says are left out. The `words` of [`rules/input/content/flutter-words.v1.json`](../../rules/input/content/flutter-words.v1.json) say which label stands in which slot, and [`surroundings/content/words/mod.rs`](../../crates/dui-native-map/examples/bridge/surroundings/content/words/mod.rs) puts them there. A calendar and a clock also write their own numbers in the digits of the language: `digits` has the first digit of as, bn, fa, mr, my, ne, ps and Egyptian Arabic, and the look has a slot for each number (`day-12`, `dial-00`). The dates of Arabic have Arabic digits everywhere, and its numbers only in Egypt, as the `intl` package has it. A list of years writes each year as the language writes it in a date (`2025년`, `2025.`). The font of the host has none of these digits, so its pictures show an English calendar and clock with the Latin digits exchanged, which proves that every number comes from the language.

- The application names its language with `locale` of `MaterialApp`, `CupertinoApp`, `WidgetsApp` or `Localizations`. Of `supportedLocales` the nearest one holds, as in `basicLocaleListResolution`. Words of the application's own delegates come first.
- Without a language the looks keep their English words, which are those of `DefaultMaterialLocalizations` and `DefaultCupertinoLocalizations`. The result says so beside the tree: `language` is `en` with the `source` `default`, or the language of the application with the `source` `state`.
- `today` in the `environment` of a widget is the day that a calendar marks and that the date wheel calls "Today". No clock is read. `targetPlatform` there chooses the names or signs of the keys; without it they are those of Android.
- Measured with Flutter 3.50.4 in German, Finnish and Canadian French, and with the order of Korean in English, because the font of the pictures has no Korean: a clock of 24 hours has a dial with two rings and wider boxes, the box between them is wider for `h`, and the half of the day can stand before the time.
- A dialog that opens with a text field for the date has that date selected.
- Still open: `useMaterial3: false` writes labels in capital letters.

A widget that is no control shows its `content` as children. Something for another place of a control is then reported.

The text of a date or a time comes from the published format of its platform in [`rules/input/calendar-formats.v1.json`](../../rules/input/calendar-formats.v1.json), with the date, time zone and locale the application gives. No clock is read.

The `inputs` of [`content.v1.json`](../../rules/input/content.v1.json) and of the files in [`content`](../../rules/input/content) record the assessed inputs.

An input that they have as `needs-control` is `converted` only with a case in [`fixtures/native-content`](../../fixtures/native-content) that proves it. A case is a widget as an application writes it, the facts it gives, and the inputs that each place in it stands for. The input is proven when three things hold: the whole widget converts, removing the value changes the facts, and the look of the control has a place for the change. Every argument label of a Swift initializer has to pass on its own. An input whose value reaches the model without a place in the look stays `needs-control`, and the note names the missing place. `node adapters/native-map/proof-host.mts` compares the cases with what the converter gives, and `--write` records it.

An input whose meaning comes from what stands around the element has a rule in [`native-surroundings.v1.json`](../../rules/input/native-surroundings.v1.json): the safe area, the keyboard, a text direction of its own, the scroll position, the size of a parent or child, or another fact of the same element. The caller gives these as facts of the platform in `around`, such as `widgets.MediaQueryData.padding`, and `Class.member@part` in a rule names the fact of a part. Without one of them the result is unresolved and names it. The rules of UIKit, AppKit and SwiftUI are in [`around/visual/apple.rs`](../../crates/dui-native-map/examples/bridge/around/visual/apple.rs): the padding of the scene, clipping, borders, the shadow of an `NSView`, the text of a label that is disabled or highlighted, and the font of a bar button. The rules `callback` and `callbackPlace` read what the app's own code returns, which the caller runs and gives as `{ result }`. Each input has a case in [`fixtures/native-surroundings`](../../fixtures/native-surroundings), and `node adapters/native-map/context-proof.mts` checks that the value and every fact around it matter.

The blocks of a Compose [`Style`](https://developer.android.com/reference/kotlin/androidx/compose/foundation/style/package-summary) that hold in one state, such as `pressed { … }` or `state(StyleStateKey.Disabled) { … }`, are one fact each, whose `facts` are the properties that the block sets. The caller gives the state of the element in `around`: `StyleState.isPressed`, `StyleState.triStateToggle` and the others, the interaction that the element is in, or the values of the app's own keys under `StyleStateKey.processInteraction`. While the state holds, the facts of the block stand in its place among the others, as Compose runs it, and otherwise there are none ([`blocks.rs`](../../crates/dui-native-map/examples/bridge/around/blocks.rs)). A state that nothing gives is missing and not taken as off. The names of the states and of their blocks are in `states` of the platform. `toggleableState` stays open: no published version of the library has it.
SwiftUI sizes a view from the room around it ([`around/views.rs`](../../crates/dui-native-map/examples/bridge/around/views/mod.rs)). Each rule gives the plain frame with which SwiftUI draws the same picture:

- `aspectRatio` and `gridCellUnsizedAxes` read the offered room, `SwiftUICore.GeometryProxy.size`. `containerRelativeFrame` reads the container that scrolls, `SwiftUI.ScrollGeometry.containerSize`.
- `position` needs the laid-out `size` of the view, because it names the middle of it.
- `alignmentGuide` takes the `result` of the app's code, and `SwiftUICore.ViewDimensions`: the largest value of that guide in the stack. Every other view of the stack gets the same fact with its own value, 0 for one without the modifier. Only the leading and top guides convert.
- `visualEffect` takes the effects that the app's code returned: `{ result: [{ name, value }] }` with the names of the `View` modifiers.
- `ViewThatFits` takes the `index` of the view that fits.

| Verdict | Meaning |
| --- | --- |
| `converted` | The value reaches the model |
| `same-as` | Another input holds the same fact |
| `needs-control` | It belongs to a control that no look draws yet, or that the binding does not read |
| `needs-context` | The producer has to supply more, such as the result of a closure or the traits of the screen |
| `not-visual` | It does not change a settled picture |


SwiftUI sizes a view from the room around it ([`around/views.rs`](../../crates/dui-native-map/examples/bridge/around/views/mod.rs)). Each rule gives the plain frame with which SwiftUI draws the same picture:

- `aspectRatio` and `gridCellUnsizedAxes` read the offered room, `SwiftUICore.GeometryProxy.size`. `containerRelativeFrame` reads the container that scrolls, `SwiftUI.ScrollGeometry.containerSize`.
- `position` needs the laid-out `size` of the view, because it names the middle of it.
- `alignmentGuide` takes the `result` of the app's code, and `SwiftUICore.ViewDimensions`: the largest value of that guide in the stack. Every other view of the stack gets the same fact with its own value, 0 for one without the modifier. Only the leading and top guides convert.
- `visualEffect` takes the effects that the app's code returned: `{ result: [{ name, value }] }` with the names of the `View` modifiers.
- `ViewThatFits` takes the `index` of the view that fits.
