> Optional reference only. The default viewer uses GPUI. See the [runtime contract](roadmap.md).

# Linux GTK renderer (dui 0.4)

English | [简体中文](../zh-CN/render-linux-gtk.md) | [한국어](../ko/render-linux-gtk.md)

`adapters/render-gtk` is the dui 0.4 G3 adapter for Linux GTK. It reads a schema-v1 source model and draws it with GTK 4 rendering technology. The adapter is data-driven only: platform support is recorded in [`rules/render/gtk.json](../../rules/render/gtk.json), and shared crates are not changed.

## Renderer environment

| Item               | Value                                                      |
| ------------------ | ---------------------------------------------------------- |
| Official renderer  | GTK 4, rasterized through a `GskCairoRenderer` render node |
| Container image    | `debian:trixie-slim`                                       |
| GTK                | 4.18.6+ds-2                                                |
| Cairo              | 1.18.4                                                     |
| Pango              | 1.56.3                                                     |
| Display            | Xvfb inside a local Linux/aarch64 Docker container         |
| Scale factor       | 1                                                          |
| Fixture font scale | 1.5                                                        |
| Unicode coverage   | Host fontconfig faces; CJK/emoji captures need covering fonts |

The host used for the initial implementation was macOS arm64. Because it is not Linux, GTK runs in the pinned local container above. No Boat or remote VM is used.

## Running the check

```sh
python3 adapters/render-gtk/tools/check.py
```

A single cell can be rerun with the exact command stored in the column file, for example:

```sh
python3 adapters/render-gtk/tools/check.py --cell 'style.width=length:px'
```

The check builds the standalone Rust source-model validator when needed, validates every fixture model with `dui-core`, builds the local GTK image when needed, renders each fixture at 390×844 and 1440×920, samples pixels with RGB channel tolerance at most 2, verifies the column inventory, and exits nonzero on any failure. Captures and the last machine-readable result are written under `adapters/render-gtk/.rendered/`, which is not committed.

## Architecture

- `tools/cells.py` derives the complete 1382-cell inventory from the merged schema and probes `dui-core` validation for accepted value kinds. It keeps the three `inherit` cells that the current validator rejects for `tracks`/`transforms`, because the 0.4 cell contract requires them; those cells are reported unsupported rather than hidden.
- `tools/model-validator` is a standalone Rust crate with its own workspace and lock file. It links `dui-core` by path and does not modify shared crates.
- `tools/gtk_native.py` builds a real GTK widget tree. `Gtk.Widget` size requests, margins, alignment, visibility, expansion, and opacity, `Gtk.Box`, `Gtk.Grid`, `Gtk.Overlay`, and GTK CSS through `Gtk.CssProvider` produce layout and painting. GTK/GSK rasterizes the realized window in the official Linux environment.
- `tools/generate_fixtures.py` writes schema-valid model JSON files and separate `.assert.json` pixel assertions.
- `tools/gtk_batch.py` renders fixtures and evaluates the assertions inside the container.
- `tools/generate_column.py` writes the platform column.

## Current coverage

The current column reports 427 supported cells out of 1382. The remaining 955 cells are explicitly `unsupported` with reason `not-implemented`; unsupported `unresolved` placeholder cells are not counted as supported by design. The supported set currently covers exact length, clamp, spacing, sizing constraint, background, border-width, border-radius, border-color, display, flex direction, flex alignment, nowrap behavior, order, growth, flex basis, opacity, and foreground color fixtures that pass the automated GTK pixel checks.

## Layout path

The schema-cell proof path still uses GTK widget layout, not adapter-computed frames. For expanded-model captures, the renderer also has an explicit shared-layout mode: `dui layout-boxes` writes a `dui-layout` box tree using Pango text measurement, and `gtk_capture.py --layout-tree` paints widgets at those exact boxes with an absolute allocation manager. In that mode GTK remains responsible for fills, borders, text, images, SVG and native control painting, but GTK container layout no longer chooses box geometry.

When a box contains additive `textLines`, shared-layout mode paints those fragments directly with a small Pango/Cairo canvas. The fragment position and baseline are box-relative CSS-pixel values produced by the same Pango measurer used for layout. The canvas disables wrapping and uses fractional, unhinted advances, fragment foreground color, font family/size/weight/style, letter spacing, line height, and grayscale antialiasing. GTK therefore does not re-wrap text or apply a second text-alignment decision inside the widget. If a box has no `textLines` (for older consumers or non-text boxes), the previous widget text path remains the fallback.

The measurer and fragment painter construct their Pango font descriptions and text attributes through the same helper. The fragment painter returns no invented glyph coverage: Pango/fontconfig must have a covering face for a script, otherwise the missing-glyph box is the honest result. The expanded regression suite measures and paints a mixed Hangul/CJK/emoji string and fails when either path reports a nonzero Pango unknown-glyph count. CSS font-family lists are parsed as comma-separated family lists rather than plain strings; unknown concrete families are left for Pango/fontconfig fallback to skip, while the CSS generic UI aliases `system-ui` and `ui-sans-serif` map to the platform `sans-serif` generic and `ui-monospace` maps to `monospace`. Font size remains a CSS-pixel-to-point conversion at the fixed 96 dpi CSS reference pixel: one CSS pixel is 0.75 Pango point. This shared construction is what keeps shaped width, baseline, explicit line height and letter spacing identical between layout measurement and painting.

Capture windows are viewport-sized clipping boxes. The document canvas may be taller than the requested capture viewport, as a web page is; GTK must clip the overflow at the viewport edge rather than fit the whole document into the window. Without that clipping constraint, a tall `Gtk.Fixed` canvas can make the realized window grow beyond the requested height while `Gtk.WidgetPaintable` is asked to snapshot only the smaller viewport, which vertically compresses the painted result. The clip is part of viewport capture semantics and is independent of any page, class or text content.

Without `--layout-tree`, the legacy path resolves units such as `rem`, `em`, viewport units, `sp`, percentages, and `clamp` into GTK logical pixels and feeds those numbers to native APIs: `Gtk.Widget.width-request`/`height-request`, widget margins, `halign`/`valign`, `hexpand`/`vexpand`, visibility, `Gtk.Box` orientation and spacing, `Gtk.Grid.attach`, `Gtk.Overlay`, and GTK CSS `min-width`/`min-height`, padding, borders, radius, background, color, and font properties through `Gtk.CssProvider`.

## Form-control appearance

For `button`, `input`, `textarea`, `select`, `meter` and `progress`, `appearance` chooses the paint source only; it does not choose or remove the control's semantics. When the winning model declarations include author box styling — background or fill layers, padding, border width/color/style, or radius — or when `appearance` is `none`, GTK paints one neutral container with the model's CSS box and draws no native control chrome inside it. Declarations whose provenance is `userAgent` do not count as author box styling. Width, height, margins and other layout declarations also do not count; they constrain the same outer box in either mode.

The control still receives the native accessibility and interaction facts the renderer can prove: role, accessible label, sensitivity and focusability. Text inside a CSS-painted control receives only text paint properties, so a label never inherits the control's background, border or padding as a second framed box.

GTK uses a native control widget only when the model requests platform appearance with `appearance: auto`, or with the compatible platform keyword (`button`, `textfield` or `menulist`), and no author box styling wins. If there is no such platform-appearance request, or the control shape is outside the bounded GTK mapping, the same neutral CSS-box painting path is used. This rule is generic over model declarations and never depends on application names, classes or text.

`max-width` and `max-height` are the only custom-layout exceptions in the current supported set. GTK 4 has no native `max-width` or `max-height` API, so those cells use a documented custom `Gtk.LayoutManager` whose mapping says exactly that. Positive wrapping with `wrap` and weighted flex `shrink` are unsupported because `Gtk.FlowBox`/`Gtk.Box` did not reproduce the required CSS-flex geometry in proof captures; they are not falsely claimed as supported.

This is not yet complete dui 0.4 perfect support. In particular, text layout beyond foreground color, general grid track sizing, transforms, motion, roles, `when` conditions, shadows, overflow behavior, table layout, writing direction, isolation, positive wrapping, weighted shrink, and most keyword/value-kind cells still require implementation and official-renderer proof.
