# Registering Compose and Android length equivalences

These checks compare a fixed publication with the Apple and Flutter ledger at `019de562662aa70eaf60fa24d2cfda2eb8201ce7`. The two independent writers must reproduce the combined ledger byte for byte. [The audit](check.mjs) removes precisely their additions and checks every prior host, finding, mandatory observation and GPUI cell against that commit. It also checks the host and distinct-cell totals in the generated matrix. The checkout needs that Git history.

| Source | New equivalent forms | New direct forms | Evidence |
| --- | ---: | ---: | --- |
| Compose | 92 | 0 | [32 gap, 20 diameter and 40 text background spreads](../results/candidates.json) |
| Android XML | 22 | 0 | [11 horizontal and 11 vertical initial scroll offsets](../../android-lengths/findings.json) |

The prior 36 hosts, 2,273 findings and 64 mandatory series survive unchanged. Each Compose form adds one series of four observations. Android checks all four windows in its own pinned replay. The 114 additions are globally distinct. All other GPUI column entries stay identical. The column has 7,401 supported cells out of 8,941. The matrix attributes 1,568 examples to native hosts and leaves 977 without official proof.

## What the checks measure

The [Compose originals](../native/pictures) are tight light-mode layoutlib captures from a 411×891 host. The stock comparator checks the corresponding crop at both scales. Replay checks full GPUI pixels, every box, text placement and measured font units at both window sizes. The [original report](../results/replay.json) retains each unsuccessful attempt. Both automatic marker forms and twelve additional diameter forms stay outside the ledger, as do unavailable glyph measurements. See [control selection and exclusions](../README.md) and [the Android exclusions](../../android-lengths/README.md).

For both marker properties, the original constant clamps alone cannot distinguish which operand was chosen. The [additional trials](clamps.json) exercise lower clipping, an in-range preference and upper clipping. At 5 px the operands in minimum, preferred, maximum order are (5, 2, 9), (2, 5, 9) and (2, 9, 5). At 10 px they are (10, 7, 14), (7, 10, 14) and (7, 14, 10). Independent SDK measurements fix the text edge at 28 px, the other dimension at 5 px and the two doses at 5 and 10 px. Both markers must land at x = 23 − dose. Their width must be 5 px for the gap trials or exactly the dose for the size trials. A separate 10 px request in the 5 px model must reproduce the alternate, change the marker geometry and clear the existing visible difference threshold against the original.

| Capture | 390×844 | 1440×920 |
| --- | --- | --- |
| GPUI marker | [1×](390-1-bullets_default.png) · [2×](390-2-bullets_default.png) | [1×](1440-1-bullets_default.png) · [2×](1440-2-bullets_default.png) |
| GPUI text background | [1×](390-1-text_background_word_border.png) · [2×](390-2-text_background_word_border.png) | [1×](1440-1-text_background_word_border.png) · [2×](1440-2-text_background_word_border.png) |
| Android SDK scroll | [X](../../android-lengths/source/sdk/390x844/1/scroll_initial_x_scrollx_original.png) · [Y](../../android-lengths/source/sdk/390x844/1/scroll_initial_y_scrolly_original.png) | [X](../../android-lengths/source/sdk/1440x920/1/scroll_initial_x_scrollx_original.png) · [Y](../../android-lengths/source/sdk/1440x920/1/scroll_initial_y_scrolly_original.png) |
| GPUI scroll | [X](../../android-lengths/dui/390x844/1/scroll_initial_x_scrollx_original.png) · [Y](../../android-lengths/dui/390x844/1/scroll_initial_y_scrolly_original.png) | [X](../../android-lengths/dui/1440x920/1/scroll_initial_x_scrollx_original.png) · [Y](../../android-lengths/dui/1440x920/1/scroll_initial_y_scrolly_original.png) |

## Replay from the checkout

Use Node 26, installed workspace dependencies and the repository Rust toolchain. Run from the repository root on the render Mac. For replay alone, set `DUI_ANDROID_HOST` to a directory containing `fonts/Roboto-Regular.ttf` and `DUI_DRAW_FONTS` to the directory with that face and ComingSoon.ttf. The recapture below also supplies these inputs. The checked-in fallback face comes from the adapter.

```sh
export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export CARGO_TARGET_DIR="$PWD/target"
e=.github/pr-evidence/compose-style-controls/registration
g=adapters/render-gpui
mkdir -p target
work=$(mktemp -d "$PWD/target/lengths.XXXXXXXX")
npm run build:native-map
cargo build --locked -p dui-core --example expand_controls
cargo build --locked --manifest-path "$g/tools/draw-models/Cargo.toml"
```

If using fresh SDK inputs, run the next section here. Then run the following commands.

```sh
bash "$e/replay.sh" "$work/replay"
node --test --test-concurrency=2 "$e/../controls.test.mjs" "$g/scripts/compose-lengths.test.mjs" "$g/scripts/android-lengths/"*.test.mts
cargo test --locked -p dui-check column::
cargo test --locked -p dui-check matrix::evidence
npm run check:column
npm run docs:column -- --check
npm run support:matrix -- --check
```

[Replay](replay.sh) checks all 12 retained Compose windows and all 108 Android windows byte for byte. Its private ledger and detailed results stay under the new output directory. The standard writers are `npm run generate:column`, `npm run docs:column` and `npm run support:matrix`. [CLI excerpts](checks.txt) show the measured results.

## Optional fresh SDK captures without downloads

Use the installed layoutlib 17.1.1 mac-arm jars, JDK 21, Gradle 9.9.4 and the Compose host’s Kotlin 2.5.0 dependency cache. [Stage](stage.sh) reads a parent containing the installed `android-host/compose` and `compose-host/gradle-home` directories. It streams compiled library classes, their resources and number table, library jars, Gradle metadata and compiler dependencies. It excludes SDK pictures, rendered models, app builds, Gradle credentials and the Gradle distribution. Extract into a new private directory or use a private copy of the previously staged inputs. Set `INSTALLED` and `JARS` to absolute paths on the corresponding machines.

```sh
mkdir "$work/input"
bash "$e/stage.sh" "$INSTALLED" | tar -xf - -C "$work/input"
```

On the render Mac, set `JAVA_HOME` and `DUI_GRADLE` to the JDK and installed Gradle executable, then run the following.

```sh
bash "$e/recapture.sh" "$work/input" "$JARS" "$work/sdk"
export DUI_ANDROID_HOST="$work/sdk/host"
export DUI_DRAW_FONTS="$DUI_ANDROID_HOST/compose/drawn/fonts"
```

[Recapture](recapture.sh) links individual read-only jars into a private tree, blocks the setup downloader and runs Gradle offline with two workers. It verifies the Compose facts, 78 light controls, 16 original image hashes and font hashes, then compares all Android source files, SDK windows and geometry. Replay uses the checked-in originals after these equality checks. Neither viewer nor renderer reads this evidence as application input.
