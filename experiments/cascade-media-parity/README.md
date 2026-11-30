# Parsing-only media queries

One candidate, compared with the frozen `width_query` in [`built.rs`](../../crates/dui-lang-typescript/src/style/built.rs) at `0276127126ded559680f2caae34fea582deddc8e`. Issue #404 suggests delegating media-query parsing to a library while cascade decisions for unknown inputs and source byte ranges stay in the adapter. This harness checks that idea for width conditions. It does not change the extractor, and it does not adopt the candidate.

Selector specificity is a separate experiment. This directory does not measure it.

## Candidate

Pinned npm `lightningcss` **1.33.0**, MPL-2.0, which is also the version the npm registry reported during the run. The Boat process loaded optional package `lightningcss-linux-x64-gnu` 1.33.0, MPL-2.0. The lockfile records that pin and the other optional platform packages at the same version. License text is in [evidence/license.txt](evidence/license.txt).

The probe wraps each condition as `@media … { .x { color: red } }` and reads the typed media list from the Lightning CSS visitor. A boolean is produced only when that list has one query, the media type is `all`, and the condition is one width feature whose length is a finite, non-negative `px` value. A `not` qualifier on that query flips the boolean. Calc expressions that the library has already folded to `px` are treated as that length. Every other typed shape stays `unknown`, including compounds, intervals, nested `not`, non-`px` units, and other media types. The visitor location is stored in the parse record and is not used as model provenance.

Lightning CSS rewrites `min-width` and `max-width` into a `width` range operator before the probe sees them. `(min-width: 390px)` arrives as `width >= 390px`.

The Rust `lightningcss` crate was not built. No product crate or pnpm workspace gained a dependency. No third-party source is vendored.

## Baseline

`baseline/build.rs` runs `git show` on `0276127126ded559680f2caae34fea582deddc8e:crates/dui-lang-typescript/src/style/built.rs` and compiles the `width_query` function from that blob. The generated file adds a caller. The function body is the pinned source.

| Pin | Value |
|---|---|
| Commit | `0276127126ded559680f2caae34fea582deddc8e` |
| Blob | `03250028a6bf760d31e8fe353f71ea245afb9fdf` |
| `width_query` SHA-256 | `d60caef511986dbc1d24a7e77377fd2f64a4665882c0b38e121f97835728faa1` |

`Some(true)` is `matched`, `Some(false)` is `false`, and `None` is `unknown`. The same three words are used for the candidate.

## Predicate counts

107 queries × 7 widths (`0`, `389`, `390`, `391`, `1439`, `1440`, `1441`) = **749** cases.

| | Cases | Agree | Counterexamples |
|---|---:|---:|---:|
| All | 749 | 658 | 91 |
| Boundary, including 390 and 1440 | 91 | 91 | 0 |
| Strict and inclusive ranges | 98 | 98 | 0 |
| Minifier prefix `not all and ` | 77 | 77 | 0 |
| Fractional thresholds | 98 | 98 | 0 |
| Non-px and unitless | 63 | 56 | 7 |
| Invalid or opaque text | 154 | 126 | 28 |
| Compounds | 91 | 77 | 14 |
| Case, comments, and spacing | 77 | 35 | 42 |

Direction of the 91 disagreements:

| Baseline → candidate | Cases |
|---|---:|
| unknown → matched | 56 |
| unknown → false | 28 |
| matched → unknown | 5 |
| false → unknown | 2 |

Eighty-four disagreements are places the typed parser decides a condition the frozen function leaves unknown. Seven are the single token `(min-width: 390.px)`, which the frozen function accepts and Lightning CSS rejects with `Unexpected token Delim('.')`.

Shared verdicts on the supported surface, read from the pinned function (the candidate matched all of these groups):

| Query | Width | Verdict |
|---|---:|---|
| `(min-width: 390px)` | 389 | false |
| `(min-width: 390px)` | 390 | matched |
| `(min-width: 1440px)` | 1439 | false |
| `(min-width: 1440px)` | 1440 | matched |
| `(width > 390px)` | 390 | false |
| `(width >= 390px)` | 390 | matched |
| `(width < 1440px)` | 1440 | false |
| `(width <= 1440px)` | 1440 | matched |
| `(min-width: 390.5px)` | 390 | false |
| `(min-width: 390.5px)` | 391 | matched |
| `not all and (min-width: 391px)` | 390 | matched |
| `not all and (min-width: 391px)` | 391 | false |
| `(width >= 800px)` | 390 | false |
| `(width >= 800px)` | 1440 | matched |

Also in agreement, and left unknown by both: `em`, `rem`, `vw`, `in`, `pt`, and `%`; `screen and …`; `only screen` and `only all`; comma lists; `and` / `or` compounds; `(100px <= width <= 4000px)`; `not (min-width: …)`; and `not all and(min-width: 390px)` with the space missing (Lightning CSS reports `Unexpected token Function("and")`). Bare `(min-width: 0)` is typed as `0px` and agrees at every width, including 0. `(min-width: 1e2px)` and `(min-width: +390px)` agree as 100px and 390px.

## Counterexamples

Thirteen queries account for all 91 rows. The typed form is what Lightning CSS returned. These rows are why the candidate cannot replace `width_query` without a change in matched, false, and unknown.

| Query | Typed decision | Baseline |
|---|---|---|
| `(min-width: 10)` | `width >= 10px` | unknown |
| `(min-width: calc(390px))` | `width >= 390px` | unknown |
| `(min-width: calc(100px + 1px))` | `width >= 101px` | unknown |
| `(min-width: 390px /* note */)` | `width >= 390px` | unknown |
| `((min-width: 390px))` | `width >= 390px` | unknown |
| `all and (min-width: 390px)` | `width >= 390px` | unknown |
| `(MIN-WIDTH: 390px)` | `width >= 390px` | unknown |
| `(min-width: 390PX)` | `width >= 390px` | unknown |
| `not  all and (min-width: 390px)` | not `width >= 390px` | unknown |
| `NOT ALL AND (min-width: 390px)` | not `width >= 390px` | unknown |
| `/*c*/(min-width: 390px)` | `width >= 390px` | unknown |
| `(min-width: 390px)/*c*/` | `width >= 390px` | unknown |
| `(min-width: 390.px)` | parse error | false below 390, matched at and above 390 |

Full rows, typed queries, and the discarded Lightning CSS locations are in [evidence/predicate.json](evidence/predicate.json). Locations on this probe are `{source_index: 0, line: 0, column: 1}` inside the synthetic wrapper. They are not declaration byte ranges.

## Extractor control

Predicate parity is the candidate comparison. A second control calls the real `extract_at_width` from `dui-lang-typescript` 0.2.0 (schema 1) on a one-element TSX file plus built CSS. The candidate is not inserted into `Sheet`. Model JSON of a substituted parser was not measured.

The checkout that built the control is `06e2298dab57d99defbcca76c6ad6fdb7cd65361`. `built.rs` is unchanged between that commit and the pinned blob, so the control and the predicate use the same `width_query` body. Every recorded declaration has `from.text` equal to the CSS slice at `from.location`.

`e2e/fixture/built.css` at 390 and 1440:

| Declaration | 390 | 1440 | Source |
|---|---|---|---|
| `padding: 8px` | four edges, 8px | displaced | line 1, bytes 8–21 |
| `padding: 12px` inside `(min-width: 800px)` | absent | four edges, 12px | line 3, bytes 62–76 |
| `color: red` inside `(min-width: 100px) and (max-width: 4000px)` | unresolved | unresolved | line 6, bytes 143–154 |
| `gap: 4px` inside `(max-width: 100px)` | absent | absent | dropped |
| `width: 40px` inside `(min-width: 390px)` | 40px | 40px | line 12, bytes 249–261 |
| `border-radius: 2px` inside `not all and (min-width: 391px)` | 2px, plus the four corners and the shorthand | absent | line 15, bytes 316–335 |

Unresolved values use the existing reason `Cannot determine style value from built CSS` and still point at the declaration. The compound color rule stays in the model. The false `gap` rule is omitted. The minifier negation contributes a length only at 390.

`e2e/fixture-range` uses `(width >= 800px)`. Extraction succeeds. Padding stays 8px at 390 (bytes 8–21) and becomes 12px at 1440 (bytes 60–74). That matches the predicate for `(width >= 800px)`.

`e2e/fixture-comma` is `(min-width: 1px), (min-width: 2px)` around `padding: 12px`, with an unconditional `padding: 8px`. At both widths the four padding edges are unresolved and point at `padding: 12px` (bytes 78–92). The comma query is not reduced to a boolean, and the unknown declaration displaces the unconditional 8px rule. The predicate also returns unknown for that comma string, because the typed list has two queries.

`extract_at_width` rejects viewport width 0. Width 0 appears only in the predicate table.

## Limits

The supported px surface agrees, including the 390 and 1440 boundaries, strict and inclusive operators, fractional thresholds, and the exact minifier spelling `not all and `. The typed parser still decides syntax the frozen function leaves unknown, and it rejects `390.`. Keeping unknown for compounds and non-px units holds only while the probe refuses every typed shape other than one non-negative px width feature. Folded `calc()`, case folding, comments, extra parentheses, and `all and` are outside that preservation.

This is not a production substitution, a fixture-parity claim for the v1 model, or a browser computed-style check. No product dependency was added.

## Reproduce

From a checkout that contains commit `0276127`:

```sh
sh experiments/cascade-media-parity/run.sh
```

The script installs from [package-lock.json](package-lock.json), compiles the pinned function, writes [evidence/predicate.json](evidence/predicate.json), then release-builds the extractor control and writes [evidence/model.json](evidence/model.json) and [evidence/model-summary.json](evidence/model-summary.json).

The measured run used Boat sandbox `bx_b2433yv3` (small), rustc 1.97.1, Node v24.22.1, npm 11.19.1, and Python 3.12.3. The baseline release build finished in 5.87 s. The extractor release build finished in 40.27 s. Host notes are in [evidence/host.json](evidence/host.json).

The sandbox was stopped without `--force`. Stop `stop_f897ac34e9708023` completed at `2026-11-30T00:19:44.346Z` with `forced: false` and no error. State is `stopped`, `url` is null, and inbound remains `boat-only`. The newest completed snapshot is `22aad2a2-4334-4035-93a9-1c3dee8d4437`, verified at `2026-11-30T00:19:07.810Z`. That is the snapshot `boat info` reports. No later snapshot id was recorded after the stop. The harness files were written before that snapshot, and the reports were copied out before the stop.
