# GTK font metrics and viewport clipping evidence for #708

Date: 2026-12-03 (updated 2026-12-04 UTC)<br>
VM: original capture Boat `bx_pymkm5m3`; regression recapture Boat `bx_dj93c7pv`, Linux amd64, GTK 4 / Pango 1.56.x / Xvfb, scale factor 1

## Root cause

The dominant compression was not a Pango point/pixel conversion error and not a measurer/painter line-height disagreement. The capture window was asked to be 1440×920, but the tall `Gtk.Fixed` document canvas made GTK realize a much taller window. `Gtk.WidgetPaintable` was then snapshotted at only 1440×920, so GSK fit the tall window into the smaller paintable viewport. The whole page was uniformly compressed and its glyphs looked flat and wide.

The fix gives the window a viewport-sized clipping child with `Gtk.Overflow.HIDDEN`. The document keeps document coordinates and is clipped like a web viewport rather than scaled. In the fixed capture the hero, controls and tab strip occupy their full CSS-pixel size; content below 920px is clipped instead of compressed.

Font handling was also made explicit and shared: the measurer and painter now use one helper for Pango font descriptions, letter spacing and line-height attributes. CSS family lists are parsed as lists; `system-ui`/`ui-sans-serif` map to the platform `sans-serif` generic and `ui-monospace` to `monospace`. Pango/fontconfig skips unknown concrete families. No site, class or text is special-cased.

## Korean missing-glyph regression investigation

The first version of this evidence did show every Hangul syllable as a missing-glyph box in the Obora GTK capture. Controlled reproduction on `bx_dj93c7pv` did **not** find a renderer-code regression. With `fonts-noto-cjk` temporarily removed, `fc-list :lang=ko` was empty and the same input/tree rendered through both `origin/main` and this branch produced byte-identical tofu PNGs (`font-fallback-ablation.json` records both SHA-256 hashes). After installing a Korean-covering font, the unchanged branch paint path again shaped Hangul with zero unknown glyphs. The root cause was therefore that the PR capture VM lacked any Korean-covering fontconfig face, while the older #707 capture was produced in an environment that did have Korean glyph coverage. Pango cannot invent glyphs when fontconfig has no covering face.

The regression prevention added here is structural and generic: measuring layout construction is exposed as `measuring_layout`, fragment painting uses the same `configure_text_layout` helper through `paint_text_fragments`, and `check_expanded.py` now fails if the string `한국어 中文 😀` has any Pango unknown glyphs in either path. This checks per-glyph fallback through a deliberately missing concrete family followed by generic families; it does not key on an application, text node, class or language-specific family name.

The recaptures below use the proven Obora expanded inputs whose hashes are recorded in the #704 evidence (`ca535aa8…30f3` for 390×844 and `d437140c…038f` for 1440×920). Korean-capable font input was present on the capture VM; proprietary font binaries themselves are environment inputs and are not committed.

## Per-factor text metric table

`pt` below is the size passed to Pango (`CSS px × 0.75`). Before the patch the painter duplicated the same conversion; after the patch both sides call the same helper, so equality is structural rather than incidental. `D` means the face resolved by fontconfig on the VM: DejaVu Sans for the sans stack, DejaVu Sans Mono for the monospace stack, and Liberation Sans for Arial. Chrome is the supplied oracle capture and uses its host platform system fonts; the important comparison is the CSS size/line-height factor, not identical glyph shapes across platforms.

| run | CSS input | Chrome computed | before measurer | before painter | after measurer | after painter |
|---|---|---|---|---|---|---|
| logo `dui` | sans, 20px/31px, 800 | 20px/31px | D Sans Bold, 15pt, lh 31 | same 15pt/lh 31 | same face/units/lh, shared helper | same as measurer |
| branch `main` | mono, 11px/17.05px, 600 | 11px/17.05px | D Sans Mono Bold, 8.25pt, lh 17.05 | same | same, shared helper | same as measurer |
| nav `Overview` | sans, 13.5px/20.925px, 500 | 13.5px/20.925px | D Sans, 10.125pt, lh 20.925 | same | same, shared helper | same as measurer |
| badge | sans, 12px/18.6px, 600 | 12px/18.6px | D Sans Bold, 9pt, lh 18.6 | same | same, shared helper | same as measurer |
| hero h1 | sans, 48px/52.8px, 700, ls -1.44 | 48px/52.8px | D Sans Bold, 36pt, lh 52.8, ls -1.44 | same | same, shared helper | same as measurer |
| hero paragraph | sans, 17px/26.35px | 17px/26.35px | D Sans, 12.75pt, lh 26.35 | same | same, shared helper | same as measurer |
| install command | mono, 13px/20.15px | 13px/20.15px | D Sans Mono, 9.75pt, lh 20.15 | same | same, shared helper | same as measurer |
| `Copy` button | Arial, 12px, 600, normal | 12px/normal | Liberation Sans Bold, 9pt, Pango normal | same | same, shared helper | same as measurer |
| tab button | Arial, 13px, 600, normal | 13px/normal | Liberation Sans Bold, 9.75pt, Pango normal | same | same, shared helper | same as measurer |
| section h2 | sans, 24px/37.2px, 700 | 24px/37.2px | D Sans Bold, 18pt, lh 37.2 | same | same, shared helper | same as measurer |

The conversion was therefore already correct: e.g. 48 CSS px becomes exactly 36 Pango pt at 96dpi. Explicit line heights are the same in the tree and the painter. Remaining width differences from the Chrome oracle are fallback-face differences (the oracle was not using Linux DejaVu); the fix does not pretend those faces are identical. The fallback chain now has the required generic-family semantics.

## Site index at 1440×920

Files in `site-index-1440/`:

- `chrome.png` / `chrome.json`: supplied Chrome oracle;
- `gtk-before.png`: before capture, with the full 3.7kpx page visibly compressed into 920px;
- `gtk-after.png`: after capture, full-size text and controls with the page clipped at the viewport;
- `tree.json`, `boxes.json`, `gtk-after.bounds.json`, `gtk-after.report.json`: regenerated shared-layout artifacts;
- `gtk-before-vs-chrome.json` and `gtk-after-vs-chrome.json`: full geometric reports.

Geometry report summary:

| capture | within 2px all axes | within 4px all axes | notes |
|---|---:|---:|---|
| before | 57/187 (30.5%) | 64/187 (34.2%) | approved #707 tree/oracle comparison |
| after, regenerated with the Linux Pango measurer | 3/187 (1.6%) | 3/187 (1.6%) | wider Linux fallback glyphs rewrap long text; positions after the first rewrap inherit vertical drift |

The numeric regression is a font fallback effect in the regenerated layout, not viewport scaling: DejaVu Sans is wider than the oracle host's system-ui face, so long copy wraps earlier. This is reported rather than hidden. The visual compression defect is gone in `gtk-after.png`. The updated recapture remains at the same 3/187 within-2px and within-4px result as the original PR capture, so it is not worse geometrically.

## Obora login gate

The Obora captures use the unchanged approved #707 shared-layout trees so this renderer-only change is isolated from unrelated cascade/layout work. The oracle comparison files copied here as `gtk-after-vs-chrome.json` remain 25/25 within 2px at both sizes. The fresh GTK recaptures were compared box-for-box against those approved GTK bounds in `gtk-recapture-vs-707.json`:

| viewport | oracle gate | recaptured GTK boxes within 2px of #707 GTK |
|---|---|---|
| 390×844 | 25/25 within 2px | 31/31 exactly (worst delta 0px) |
| 1440×920 | 25/25 within 2px | 31/31 exactly (worst delta 0px) |

`chrome.png`, `gtk-after.png`, and a concatenated `side-by-side.png` are in both Obora directories. In the updated captures, `오보라`, `Google로 계속하기`, `이메일`, `인증 코드 보내기`, `한국어` and the footer text are shaped Hangul, not tofu boxes.

## Checks run on the VM

- `xvfb-run -a python3 adapters/render-gtk/tools/check_expanded.py`: **17/17 pass**, including `css-font-fallback-semantics` and the new `cjk-emoji-glyph-fallback-measurer-and-painter` regression check
- Python compile for `pango_measurer.py`, `gtk_expanded.py`, `gtk_native.py`, `check_expanded.py`: **pass**
- `cargo build --locked -p dui`: **pass** (used to produce the regenerated measurement tree)
- `cargo test --workspace --locked`: not run; no Rust files changed
- `npm run lint`: **pass**
- `npm run format:check`: **pass**
