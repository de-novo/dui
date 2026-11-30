# Model JSON after a width_query substitution

| Model outcome | Cause |
|---|---|
| 16 comparisons resolved all four padding edges to 12px at the original declaration. | Eight queries that the pinned extractor left uncertain matched at both tested widths under Lightning CSS 1.33.0. For example, the library folded `calc(390px)` into a 390px threshold. |
| 2 comparisons resolved the padding to 8px and moved its source. | At both widths, the library interpreted the negation in `not  all and (min-width: 390px)`. Dropping the media rule exposed the base declaration. |
| 16 comparisons produced identical models. Both arms returned a parse error in 4 more. | 14 model comparisons agreed after executing the predicate. The comma list bypassed it at both widths. Two sheets failed before the media walk at both widths. |

We selected 13 predicate counterexamples and six controls, then ran each at 390 and 1440 CSS pixels. Both arms call `extract_at_width` on identical source bytes. The candidate reads decisions computed in advance by npm Lightning CSS 1.33.0 for the exact query slices passed by tree-sitter. The experiment tests the effect of those decisions on schema-v1 output. A live parser integration and its latency remain unmeasured.

## Map

`prepare-map.mjs` copies `experiments/cascade-media-parity/candidate.mjs` beside this package and calls its `evaluate()` and `typedRecord()`. Node resolves npm `lightningcss` 1.33.0 from this package. The Linux run loaded `lightningcss-linux-x64-gnu` 1.33.0, MPL-2.0. License text is in [evidence/license.txt](evidence/license.txt).

The map is `evidence/decision-map.json`.

- `entries` is an object. Each key is the exact raw `&str` handed to `width_query`. JSON object-key equality is the lookup. There are 14 keys.
- Each key stores a typed record and a cell at width 390 and a cell at width 1440. A cell is `verdict`, `reason`, `op`, `threshold`, and `negate`.
- The boolean policy is the copied candidate: one media type `all`, one finite non-negative px width feature, and a `not` qualifier flips that boolean. Every other typed shape is `unknown`.
- `authored` records `evaluate()` of every authored query string, including five strings that are not lookup keys (`inLookupMap: false`). The map pass does not consult `authored`.
- `notLoadedDuringExtract` is true. Lightning CSS runs only while the map is built.

`scratch-overlay/decision_map.rs` loads that file when `CASCADE_MEDIA_MODE=map` and `CASCADE_MEDIA_MAP` points at it. It does not parse CSS and does not call Lightning CSS. On each `width_query` call it logs `hit` or `miss`, the map fields, and the pinned function's verdict. A hit returns the stored boolean (`matched` is `Some(true)`, `false` is `Some(false)`, `unknown` is `None`). A miss returns `None` and the proof fails. A miss is not reported as a Lightning unknown. Lookup latency was not measured.

## How the scratch extractor is built

`materialize.py` checks three hashes of `crates/dui-lang-typescript/src/style/built.rs`, then copies the crate sources to `generated/scratch` (gitignored):

| Pin | Value |
|---|---|
| Commit | `0276127126ded559680f2caae34fea582deddc8e` |
| Blob | `03250028a6bf760d31e8fe353f71ea245afb9fdf` |
| `width_query` body SHA-256 | `d60caef511986dbc1d24a7e77377fd2f64a4665882c0b38e121f97835728faa1` |

The pinned function is renamed `width_query_pinned`. The new `width_query` calls it, then `decision_map::decide`. On a `media_statement` whose named children are exactly `[query, body]`, the scratch records `note_query(raw, node_kind)` and calls `width_query` with `f.text(query)`, the node's source slice. Any other child list records `note_skip` with each child's kind and text, then takes the original uncertain branch and does not call `width_query`. The scratch package is `cascade-media-scratch` version `0.2.0`, so a successful model still reports extractor `dui-lang-typescript` `0.2.0`.

`CASCADE_MEDIA_MODE=capture` returns the pinned verdict and still logs the raw string. That pass must be byte-identical to stock. It is the check that the wrapper and the logs do not change the model when the decision is unchanged.

## Fixture

One file pair per case. JSX is shared. CSS is `.card { padding: 8px; }` plus `@media QUERY { .card { padding: 12px; } }`. Widths are 390 and 1440. `extract_at_width` rejects width 0, so 0 is not in this run.

Shared `App.tsx` SHA-256: `b932474dcf3fe19f5b3dc5ea3c51bfd06d62c9390b149329a8d64a343cc3d58f`.

Byte identity is `serde_json::to_string` of the value returned by `extract_at_width` (schema version 1), not a second pretty-printer. Full documents are in [evidence/paired.json](evidence/paired.json). Per-width SHA-256, class, raw string, calls, skips, declaration rows, and unresolved rows are in [evidence/summary.json](evidence/summary.json). The lookup proof is [evidence/lookups.json](evidence/lookups.json).

## Counts

19 cases × 2 widths = 38 rows. `project.mjs` failures: `[]`.

| Check | Result |
|---|---|
| Capture pass byte-identical to stock | 38 / 38 |
| Map-pass `width_query` lookups | 32 calls, 32 hits, 32 match the map cell |
| Map keys | 14 |
| Source slices equal `from.text` or unresolved `text` | 340 / 340 |

| Class | Rows |
|---|---:|
| changed | 18 |
| identical-execution | 14 |
| sheet-rejected | 4 |
| skipped | 2 |

No row was `decision-diff-model-identical`, `same-decision-model-differs`, `skipped-model-differs`, or `sheet-rejected-differs`.

| Group | Rows | Byte-identical | Changed | Skipped | Identical execution |
|---|---:|---:|---:|---:|---:|
| counterexample | 26 | 8 | 18 | 0 | 4 |
| ordinary-width | 4 | 4 | 0 | 0 | 4 |
| ordinary-range | 4 | 4 | 0 | 0 | 4 |
| unknown-comma | 2 | 2 | 0 | 2 | 0 |
| unknown-compound | 2 | 2 | 0 | 0 | 2 |

32 calls = 16 cases that reach `width_query` × 2 widths. The other three cases never call it: one comma list (skipped) and two sheets rejected before the walk.

Every successful model also has unresolved style text `card`, reason `Unsupported style syntax`, syntax `class`, file `App.tsx`, bytes 49–53, line 2 column 26. The slice is the class token inside `className="card"`. It is identical on both arms and is outside the media decision. After the reducer slices by `location.file`, that slice matches.

## Changed models

Nine queries change the serialized model at both widths. Eight of them change only the four padding value objects. `from.location` and `from.text` stay put. Stock keeps an unresolved `padding: 12px;` because the media rule is uncertain (`None`). The candidate matches, so those four edges become length `12px`. The unconditional `8px` rule is absent on both arms: the uncertain media declaration displaces it on stock, and the winning `12px` declaration displaces it on the candidate. Each changed value is 20 JSON pointers, all under `/components/0/root/style/{0,1,2,3}/value/{kind,reason,text,unit,value}`. Stock reason text is `Cannot determine style value from built CSS`. Document size is 2127 bytes stock and 1887 bytes candidate at both widths.

The raw string equals the authored query. `reason` is `single-width-px`, `negate` is false, and the map verdict is `matched` at both widths. The pinned verdict is `unknown`.

| Case | Node | Raw handed to `width_query` | Threshold | `built.css` bytes | Stock SHA-256 | Candidate SHA-256 |
|---|---|---|---:|---|---|---|
| cx-unitless-10 | feature_query | `(min-width: 10)` | `>= 10` | 59–73 | `011b9717cd489ae316c0ccf587872a7abea14a3334aaf97a28c70eeb4de63927` | `935017f1d29463337b7cd8a6235170aea32086348306445880fc4d9e31b03eae` |
| cx-calc-390 | feature_query | `(min-width: calc(390px))` | `>= 390` | 68–82 | `6d50010f9f1ab57d3a705331e363a337fdb32bc12cdddc4e875ad9dc99b87197` | `5819ef9b8d0188ba51f56e56f8f91edab7e81710c119fe94e4b22c1f42146830` |
| cx-calc-sum | feature_query | `(min-width: calc(100px + 1px))` | `>= 101` | 74–88 | `3bb7b47c00dc2646a561bf9b2c31e8d20d0b12ec34614f33d289ae645dd33596` | `ab05d929f9d32d23f58acc18ebbb8ef589c887d0216fab6df19b4d1f052a79b3` |
| cx-comment-inside | feature_query | `(min-width: 390px /* note */)` | `>= 390` | 73–87 | `b31b2112d23d46946f1509402be14a1d1ebb246ff0898eb76ba191a405275558` | `780e2db7ade108a4bf6a679b1ac01f352151667690fdbf900ce9ab71cc217e3d` |
| cx-double-paren | parenthesized_query | `((min-width: 390px))` | `>= 390` | 64–78 | `cb21c7611b06bb1ab378a90f1b28b225ec62f4a10b16fe98b86293b8dfe456bf` | `1b3cd1b58ded0077925fe502e0613fb8b6d00a42638660c5a0f2012e6126c59e` |
| cx-all-and | binary_query | `all and (min-width: 390px)` | `>= 390` | 70–84 | `04d27b33c82097e43e86581bf1dfa0f816f2e28e0cc373c0754fce7d23d0d852` | `6501dd66c56adfdfd0467e4c63e49dda74375a0813a3914b49a75981d8e53162` |
| cx-upper-name | feature_query | `(MIN-WIDTH: 390px)` | `>= 390` | 62–76 | `a10f0e607838f7e794f22683a3d5f64f6937c3b2d224c14fca6142c637c4dd50` | `4bc1fc5ac223d8852bed8242af6539a74c4899055577d6704fb32e775c58d31d` |
| cx-upper-unit | feature_query | `(min-width: 390PX)` | `>= 390` | 62–76 | `6f771a7d591ad57857c3a318d1a3be3d3fed044d119199156105ea0da1df7b46` | `179804e07b2d77cdaa1a68ff1a425f72478e1c9e34e100cf1fb403afcd558321` |

The comment inside `(min-width: 390px /* note */)` stays inside the `feature_query` node. That authored string is a map key, and the model changes. The two outside-comment cases do not: tree-sitter drops those comments before `width_query`. See identical execution below.

Those SHA-256 values are the same at 390 and at 1440. The other rows in this file use the same full digest from `evidence/summary.json` when a prefix is not enough to name the document.

### Provenance moves on `not  all and`

`cx-not-two-spaces` is the only changed case whose source range moves. Authored and raw are both `not  all and (min-width: 390px)` (two spaces). Node kind is `binary_query`. The map says `false` at both widths: `single-width-px`, `>= 390`, `negate: true`. The pinned verdict is `unknown`.

Stock keeps the uncertain media declaration: unresolved `padding: 12px;`, `built.css` bytes 75–89, 2127 bytes, SHA-256 `13bfd4138a4010f5043be9b95fe8e3c66f245fb68a5c52557f68206cc7002874`. The candidate drops the media rule: length `8px`, text `padding: 8px;`, `built.css` bytes 8–21, line 1 column 9, 1871 bytes, SHA-256 `5e2bcc178ab2f3eeebb4de47d8b864022e006b879bedbe41f70fcf6d77e090da`. Forty pointers change, on each of the four edges: `from.location` (`column`, `end`, `line`, `start`), `from.text`, and `value` (`kind`, `reason`, `text`, `unit`, `value`). Same document at both widths.

## Rejected stylesheets

`cx-not-upper` (`NOT ALL AND (min-width: 390px)`) and `cx-trailing-dot` (`(min-width: 390.px)`) never reach the walk. Both arms return the same 45-byte document at both widths:

```json
{"error":"Cannot parse built CSS: built.css"}
```

SHA-256 `15b52df0c524ecce4f2e0f839b2b82d19ec2f085e9f55d68f87b6399d387b369` on both arms and both cases. The call log is empty. Class is `sheet-rejected`.

`authored[]` still evaluates those strings, and they are not lookup keys. `NOT ALL AND (min-width: 390px)` would be `false` at both widths (`single-width-px`, `>= 390`, `negate: true`) if `width_query` had been called. `(min-width: 390.px)` is `unknown` at both widths, typed reason `parse-error`, thrown `Unexpected token Delim('.')`. That predicate disagreement does not appear in a schema-v1 value.

## Skipped

`unknown-comma`, authored `(min-width: 1px), (min-width: 2px)`, has three named children, so the else branch runs. `note_skip` records `feature_query` `(min-width: 1px)`, `feature_query` `(min-width: 2px)`, and the block. `width_query` is not called. The authored string is not a map key. Its `evaluate()` result is `unknown` / `query-count` and was not used. Both arms are byte-identical: unresolved `padding: 12px;`, `built.css` bytes 78–92, 2127 bytes, SHA-256 `01aad192235f59096fc546157362fa752a4bc359ae1d9fa80d08cf1441c6e3a7`, both widths.

## Identical execution

`width_query` was called, the map verdict equals the pinned verdict, and the serialized documents are equal. Zero JSON diffs.

| Case | Raw | Kind | 390 | 1440 | Winning declaration |
|---|---|---|---|---|---|
| cx-comment-before | `(min-width: 390px)` | feature_query | matched | matched | `padding: 12px;` bytes 67–81, 1887 bytes, prefix `cb3821ad4216` |
| cx-comment-after | `(min-width: 390px)` | feature_query | matched | matched | `padding: 12px;` bytes 67–81, 1887 bytes, prefix `1a98ef8f2846` |
| ordinary-width | `(min-width: 800px)` | feature_query | false | matched | 390: `8px` at bytes 8–21. 1440: `12px` at bytes 62–76. |
| ordinary-width-boundary | `(min-width: 390px)` | feature_query | matched | matched | `12px` bytes 62–76, 1887, prefix `cd9befcb1f8c` both widths |
| ordinary-range | `(width >= 800px)` | parenthesized_query | false | matched | 390: `8px` at bytes 8–21. 1440: `12px` at bytes 60–74. |
| ordinary-range-strict | `(width > 390px)` | parenthesized_query | false | matched | 390: `8px` at bytes 8–21. 1440: `12px` at bytes 59–73. |
| unknown-compound | `(min-width: 100px) and (max-width: 4000px)` | binary_query | unknown | unknown | unresolved `padding: 12px;` bytes 86–100, 2131, prefix `5c51690c8c2c` |

`cx-comment-before` authored `/*c*/(min-width: 390px)` and `cx-comment-after` authored `(min-width: 390px)/*c*/`. The handed raw is `(min-width: 390px)` in both. Those authored strings are not map keys. Their typed `evaluate()` is `matched`, and that result was not the lookup. The two comment files are not the same document: the full SHA-256 differs because the CSS bytes differ, while the arms of each file match each other.

`ordinary-range-strict` uses operator `>`, not `>=`. At 390 both arms are false. At 1440 both arms match. `unknown-compound` is one `binary_query` node, so it is called. Both sides are `unknown` with reason `condition-operation` and null `op`, `threshold`, and `negate`. That is identical execution, not a skip.

## Reproduction

From this directory on a Linux machine with the pinned source, an edition-2024 Rust toolchain, Python 3 and npm, run the following. The npm lockfile is included. The original standalone harness Cargo.lock was not retained.

```sh
sh run.sh
```

`run.sh` does not start a VM. It runs `npm ci`, writes fixtures, materializes the scratch crate, records the toolchain, `cargo build --release` of the harness, the capture pass, `prepare-map.mjs`, the map pass, and `project.mjs`. The release build is compile time. It is not a lookup benchmark.

This measurement ran on Boat sandbox `bx_b2433yv3` (`dui-render-forms`, type small). `evidence/toolchain.txt` records rustc 1.97.1 (`8bab26f4f` 2026-07-14), cargo 1.97.1, Node v24.22.1, npm 11.19.1, Python 3.12.3, and VM commit `06e2298dab57d99defbcca76c6ad6fdb7cd65361`. `materialize.py` accepted `built.rs` on that tree as blob `03250028a6bf760d31e8fe353f71ea245afb9fdf`. Host stop and snapshot fields are in [host.json](host.json).

## Limits

- One `@media` rule and two declarations per file. No selector list, no layer, no nested media.
- The map contains only raw strings the capture pass actually handed to `width_query`, evaluated only at 390 and 1440. It is not a parser wired into `Sheet`.
- Five authored strings never become lookup keys. Two of those fail CSS parse before `width_query`. Two lose their comments inside tree-sitter. One is a comma list and takes the skip branch.
- `Some(false)` drops the media rule. `Some(true)` and `None` keep it. `None` sets the uncertain flag, which is why an unknown query leaves `padding: 12px` unresolved and drops the earlier `8px` declaration from the resolved edges.
- The class-token unresolved entry is present on every successful model and is not a media result.
- No browser computed style. No product crate edit. No third-party source is vendored. `candidate.mjs` is copied at prep time into a gitignored file so Node resolves this package's `lightningcss`.
- Lookup latency was not measured.
