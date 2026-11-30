# Padding shorthand substitution

Issue #404 asks whether declaration values and shorthands can be delegated to a library while source ranges stay in the adapter. This run tests that claim for padding only. Stock `extract_at_width` at `0276127126ded559680f2caae34fea582deddc8e` is compared with the same call after one linked npm Lightning CSS 1.33.0 transform of the authored CSS. Schema v1 is unchanged in the product tree. The scratch is research-only.

## Root cause

13 authored stylesheets × widths 390 and 1440 = 26 full v1 documents. 16 documents match. 10 differ. Every differing path is a padding value. Source ranges and `from.text` match on all 224 style and unresolved slices (`rangeDiffCount` 0). Width 1440 repeats the width 390 stock hash and candidate hash for every case.

| Authored CSS | Stock `0276127` | Lightning CSS 1.33.0 value consumed by the scratch | v1 document |
|---|---|---|---|
| `padding: 8px`, `8px 12px`, `8px 12px 4px`, `8px 12px 4px 12px` | Logical lengths. Four values are stored when left equals right | Same lengths from typed physical sides, mapped LTR (`end` = right, `start` = left) | Identical |
| `padding-inline: 4px 9px` | start 4px, end 9px | Typed `inlineStart` / `inlineEnd` stored as those lengths | Identical |
| `padding-block: 4px 6px` | top 4px, bottom 6px in the horizontal writing mode used by the fixture | Typed `blockStart` / `blockEnd` stored on those edges | Identical |
| `padding-left: 8px` | `paddingStart` and `paddingEnd` unresolved. Text is the whole declaration. Reason is `Cannot determine style value from built CSS` | Visitor typed one 8px length. The scratch logged `physical-logical-ambiguity` and stored no length, so the same unresolved wrapper remains | Identical. The typed length is only in the sheet-read log |
| `color: #ff0000` | `{kind: color, value: #ff0000}` | Transform ran. The color declaration was not rewritten. Padding sheet-reads: 0 | Identical |
| `.card { padding: 1px 2px 3px 4px; }` | Four edges unresolved. Value text `1px 2px 3px 4px`. Reason `Unsupported CSS value`. The shorthand keeps four values only when right equals left | Typed sides top 1px, right 2px, bottom 3px, left 4px. LTR map stores top 1, end 2, bottom 3, start 4 | Differs. 20 value diffs |
| `:root { --space: 8px; }` and `.card { padding: var(--space); }` | Unique root custom property is substituted. All four edges are 8px. Provenance text stays `padding: var(--space);` | `padding` stays property `unparsed` with a `var(--space)` token. The custom property is a separate typed declaration. The scratch does not substitute it | Differs. Stock has 8px. Candidate is unresolved with the whole declaration and `Cannot determine style value from built CSS` |
| `.card { padding: calc(8px + 4px); }` | Unresolved. Value text `calc(8px + 4px)`. Reason `Unsupported CSS value` | Visitor value is already a 12px dimension on all four sides. The scratch stores 12px | Differs |
| `.card { padding: 8vw; }` | Unresolved. Value text `8vw`. Reason `Unsupported CSS value` | Visitor unit is `vw`. The v1 length set used here has no `vw`, so the scratch returns no length and the adapter wrapper uses the whole declaration and `Cannot determine style value from built CSS` | Differs. 8 diffs. One of the two shortest differing stylesheets tested (24 bytes) |
| `.card { padding: 2pt; }` | Unresolved. Value text `2pt`. Reason `Unsupported CSS value`. The stock length parser accepts `rem`, `em`, `px`, and `%` | Visitor unit is `pt`. v1 `LengthUnit` includes `pt`, so the scratch stores 2pt | Differs. Same CSS length as `8vw`; the shorter-document reducer keeps `unit-vw` because it occurs first |

The library expansion reproduces the padding values stock already accepts, including logical `padding-inline` and `padding-block`. It does not preserve the v1 document for the rest of this corpus. Unequal physical sides, root `var()` substitution, folded `calc`, `pt`, and the unresolved wrapper for `vw` each move the serialized model. A later adapter could reject those library results and fall back to stock; this run does not do that, so the differences stay visible.

### Shortest counterexample in this corpus

`unit-vw`, width 390, 24 CSS bytes:

```css
.card { padding: 8vw; }
```

Stock edge:

```json
{"kind":"unresolved","text":"8vw","reason":"Unsupported CSS value"}
```

Candidate edge:

```json
{"kind":"unresolved","text":"padding: 8vw;","reason":"Cannot determine style value from built CSS"}
```

Both use `built.css` bytes 8..21, line 1, column 9. `from.text` on both is `padding: 8vw;`. Document SHA-256 stock `aa224b3e4759a0c881adb1da3e23c6ad2ca3ffca4d16a04146ec0fd39549b846`, candidate `7c27dadcd906fc79e4d903327848a978b158b29438a2cc2106cfe12ee9d846b0`. The same pair of hashes appears at width 1440.

## Linked execution

Each scratch `extract_at_width` spawns `node expand.mjs` once and writes the authored `built.css` bytes to that process. The Rust sheet then reads the returned declarations in memory. Those reads are not a file lookup and this note does not time them. `evidence/expansions.json` on the VM is written by `project.mjs` after the extracts. The scratch does not read it. `lookupFile` is null on the report and on every execution record.

| Proof | Measured |
|---|---|
| Mode | `linked-execution` |
| Extractor call | `extract_at_width`, schema 1 |
| Package | `lightningcss` 1.33.0, MPL-2.0 |
| Binding loaded by the VM process | `lightningcss-linux-x64-gnu` 1.33.0 |
| Executions | 26, all with `transformCalls` 1 and `declarationsMatchVisitor` true |
| Execution ids | 26 distinct ids |
| Audit | `project.mjs` called `expandCss` again for each stylesheet. Typed declaration bodies matched the extract log. The audit id differed from the extract id. `failures` is empty |
| Sheet-reads | 84, of which 64 applied a length. `color` contributed 0. `padding-left` contributed 2 refusals per width |
| Slices | 224 of 224 matched the file bytes |
| Cargo release compile | 5.36s on the warm VM. Compile time only |

`padding: 8vw` arrived as a typed dimension `{unit: "vw", value: 8}`. `calc(8px + 4px)` arrived as 12px, not as a calc node. `var(--space)` arrived as `unparsed`. `padding-left: 8px` arrived as one length-percentage. Those shapes are the visitor output stored in the execution log.

## Pin

| | |
|---|---|
| Extractor commit | `0276127126ded559680f2caae34fea582deddc8e` |
| `style.rs` blob | `38e091dad14e045162715b1f482803044afd0293` |
| `built.rs` blob | `03250028a6bf760d31e8fe353f71ea245afb9fdf` |
| `shorthand` SHA-256 | `6621e70af680a6873b1a8d8502354b6cbed06f02a2cebabc252924f376fd1aaf` |
| Crate diff against the pin | empty |
| Scratch package version | 0.2.0, same extractor version string as stock |
| VM git HEAD | `06e2298dab57d99defbcca76c6ad6fdb7cd65361` (crate blobs still match the pin) |
| Toolchain | rustc 1.97.1, cargo 1.97.1, Node v24.22.1, npm 11.19.1, Python 3.12.3 |

Local evidence is the compact comparison at width 390 plus the pin, toolchain, and license. Full VM files, with SHA-256:

| File | Bytes | SHA-256 |
|---|---:|---|
| `evidence/summary.json` | 140515 | `9decb88df9e2bb88ed855a2530afa88ca81dd8b188e8d4eb44fe7ca8ead91c4f` |
| `evidence/paired.json` | 286493 | `099d6eded67ec61de9e4ebdfa07d4878a2e0d387b2ef931cdf376435c32ff737` |
| `evidence/expansions.json` | 41025 | `eadbdfa6f4e1f6191a56ffe96aed2d196210587e112af7da99b9b8c045a58314` |

## Limits

This is not a product dependency and not a change to schema v1. The Rust `lightningcss` crate was not built. No browser ran. No duration is reported for the extract or the sheet-reads. The corpus is these 13 stylesheets, not the cascade of the app. Percentages, negative padding, `!important`, and vertical writing mode were not included.

## Host

Sandbox `bx_b2433yv3` (`dui-render-forms`, small). Inbound `boat-only`. Public URL is null. Stop `stop_87cb162f8c4b3f16` completed with `forced: false` at `2026-11-30T01:07:54.569Z`. Snapshot `1ec86f5c-88a9-4d91-977b-b2e49aebacd6` completed at `2026-11-30T01:07:49.533Z`. Its tree contains `evidence/summary.json` (140515 bytes), `paired.json` (286493), `expansions.json` (41025), `compact.json` (63278), `pin.json`, `toolchain.txt`, and `license.txt`. Details are in [evidence/host.json](evidence/host.json).
