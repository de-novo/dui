# simplecss 0.2.2 specificity adapter versus conservative v1

Pin `0276127126ded559680f2caae34fea582deddc8e`. Scratch HEAD matched that pin (`evidence/scratch-head.txt`). `stock.rs` brace-matches `fn ident` and `fn simple_selector_weight` in pin blob `03250028a6bf760d31e8fe353f71ea245afb9fdf` (`evidence/stock-pin-match.txt` is `match`). Host Linux Boat `bx_8n7e9nby`. rustc 1.97.1, cargo 1.97.1, node v24.22.1. simplecss lock `version=0.2.2`, checksum `7a9c6883ca9c3c7c90e888de77b7a5c849c779d25d74a1269b0218b14e8b136c`.

The CLI comparison substitutes the two-line public adapter. The tokenizer guard ran only in the function probe. The generated string set includes malformed and empty inputs, so its disagreement count measures helper behavior rather than application frequency.

## Cause table

| Question | Cause | Measured result |
|---|---|---|
| Can `Selector::parse` plus `specificity()` keep the pinned `u32::MAX` uncertainty and delete the hand-written helper? | simplecss 0.2.2 returns `None` for the empty selector, for `>>`, and for a leading combinator. It returns a weight for `+`, for `.card.card`, and for a prefix ending at `,` or `{`. Each component saturates at 255. Stock splits on `>` and ASCII whitespace, drops empty tokens, and uses `checked_add`. | Body non-empty lines: stock 14, candidate 2, guard 16. File non-empty lines: 21, 4, 18. The 2-line adapter changes v1 JSON. Stop. |
| What is the smallest disagreement? | Exhaustive scan of alphabet `` *.#>+a1-_,{`` at lengths 0–4 (22,621 strings). | Shortest stock-versus-candidate and stock-versus-guard selector is `""`, length 0. Stock `Some(0)`. Candidate `None`. Guard `None`. Scan diffs: candidate 3,557, guard 3,065. |
| Which disagreement changes v1 JSON? | `dui model PROJECT App.tsx --built-css built.css` with `PATH=""` and `DUI_CHROMIUM=/absent`. | `.missing + .card` is the unsupported sibling. Stock sha256 `16196bf889d0bc7ab2e5bdda0ff07d8d6a883468ee641810c957342f70ade2a9`: four unresolved edges, text `padding: 8px`, `built.css` line 1 column 41 start 40 end 52. Candidate sha256 `dafa15e6c2c839a8feb223bcf51809fdf165bd402e294d1722fc08d2ccee6d5a`: four length 12px edges from `padding: 12px`, line 1 column 8 start 7 end 20. Trace `.missing + .card` `0,2,0` × 4. |
| Does a public tokenizer allowlist delete the hand-written body? | `SelectorTokenizer` is public. `Component` and `Combinator` are private. There is no public subset query. The allowlist accepts universal, type, class, descendant, and child, then calls `specificity()`. | Guard body is 16 non-empty lines. Stock body is 14. The guard returns `None` for `.missing + .card` and also for `""`, `div>>.card`, `div > > .card`, `>div`, `div>`, `>`, `1div`, and `--card`, where stock returns `Some`. It returns `Some(1025)` for `div.card` and `Some(2048)` for `.card.card`, where stock returns `None`. It returns `Some(1)` for `div, .card` and `div{`. Probe only. No second parser. |
| Was `specificity()` the value the candidate returned? | The probe calls `Selector::parse` and `specificity()` separately and exits 2 when the packed `[a,b,c]` differs from `candidate::call`. The trace binary logs that triple, calls `specificity()` again for the weight, and its stdout sha256 is compared with the uninstrumented candidate. | Probe `parseCalls` 22,903, `specificityCalls` 3,213, exit 0. `traceAgrees` true on every control that produced a trace. |
| Do the supported positives stay byte-identical? | Same `dui model` entry point. | `supported-ancestor` and `supported-ancestor-tie` are identical. Function weights for `div .card`, `section > .card`, `* > .card`, `.card`, `div`, and `*` match on stock, candidate, and guard. |
| Did the official corpus run? | `scripts/check-tsx-model.mts` has 57 extractions. This driver does not call it. | The candidate fails the sibling, malformed-separator, compound, saturation, and overflow controls. The [earlier 57 extractions](../cascade-tsx-fixture-parity/README.md) all matched using the same stock and candidate binary hashes. |

## Adapter

[candidate.rs](candidate.rs) (2 non-empty body lines):

```rust
fn simple_selector_weight(sel: &str) -> Option<u32> {
    let [a, b, c] = simplecss::Selector::parse(sel)?.specificity();
    Some(u32::from(a) << 20 | u32::from(b) << 10 | u32::from(c))
}
```

[stock.rs](stock.rs) is the pin helper (14 non-empty body lines). [guard.rs](guard.rs) is the probe allowlist (16 non-empty body lines). Counts are `probe-head.json`.

## Function probe

Named rows are [evidence/named.tsv](evidence/named.tsv). Counts are [evidence/probe-head.json](evidence/probe-head.json). Full probe JSON is [evidence/probe.json](evidence/probe.json).

| Selector | Stock | Candidate | Guard | `specificity()` |
|---|---|---|---|---|
| `div .card` | Some(1025) | Some(1025) | Some(1025) | [0,1,1] |
| `section > .card` | Some(1025) | Some(1025) | Some(1025) | [0,1,1] |
| `* > .card` | Some(1024) | Some(1024) | Some(1024) | [0,1,0] |
| `.card` | Some(1024) | Some(1024) | Some(1024) | [0,1,0] |
| `div` | Some(1) | Some(1) | Some(1) | [0,0,1] |
| `*` | Some(0) | Some(0) | Some(0) | [0,0,0] |
| `.missing + .card` | None | Some(2048) | None | [0,2,0] |
| `div>>.card` | Some(1025) | None | None | None |
| `div > > .card` | Some(1025) | None | None | None |
| `>div` | Some(1) | None | None | None |
| `div>` | Some(1) | None | None | None |
| `>` | Some(0) | None | None | None |
| `""` and `"   "` | Some(0) | None | None | None |
| `1div` | Some(1) | None | None | None |
| `1div .card` | Some(1025) | None | None | None |
| `-card` | Some(1) | Some(1) | Some(1) | [0,0,1] |
| `--card` | Some(1) | None | None | None |
| `_card` | Some(1) | Some(1) | Some(1) | [0,0,1] |
| `div.card` | None | Some(1025) | Some(1025) | [0,1,1] |
| `.card.card` | None | Some(2048) | Some(2048) | [0,2,0] |
| `div, .card` | None | Some(1) | Some(1) | [0,0,1] |
| `div{` | None | Some(1) | Some(1) | [0,0,1] |

Tokenizer errors recorded in the same rows: `UnexpectedCombinator` on `>>`, a spaced `> >`, a leading `>`, and a lone `>`; `SelectorMissing` on `div>`, `""`, and spaces; `InvalidIdent` on `1div`, `1div .card`, and `--card`.

Saturation, space-separated `.c` chains and `d` tag chains:

| Chain | Stock | Candidate | `specificity()` |
|---|---|---|---|
| 256 classes | Some(262144) | Some(261120) | [0,255,0] |
| 4,194,304 classes | None | Some(261120) | [0,255,0] |
| 255 tags | Some(255) | Some(255) | [0,0,255] |
| 256 tags | Some(256) | Some(255) | [0,0,255] |

`classFirstDiff.count` is 256. `classStockNone.count` is 4,194,304.

## Model controls

Debug binaries, reused when the prior sha256 matched: stock-dui `ef25f40314dc9dbd478d6095f37f54a2ff3594df21b2b44f34849298e97fba1d`, candidate-dui `a90a33d06ba2f0f5edbba8a4478ec4e23cc2be554b66d2d92bd627c7bc0bdb54`. Trace binary built on the scratch in 3.89s: candidate-trace-dui `5c4d0ec313ba6661a3b75437c046d76cc3cfcf9ef60948e4eed0cf0542d9073d`. Hashes: [evidence/built-binaries.sha256](evidence/built-binaries.sha256). The trace records the candidate parse. `traceAgrees` compares that process with candidate-dui.

Rows: [evidence/models-slim.json](evidence/models-slim.json). Exact stdout files below match those sha256 values. Slim trace text for the 256-class, 255-class, and overflow selectors is shortened (`<len N>`); the trace files and [evidence/class-overflow.trace-length.txt](evidence/class-overflow.trace-length.txt) hold the lengths. The 12,632,078-byte `models.json` and the 50,331,680-byte overflow trace stayed on the boat.

| Control | CSS bytes | Identical | Stock sha256 / result | Candidate sha256 / result | Trace |
|---|---:|---|---|---|---|
| supported-ancestor | 61 | true | `2a8b7b26495a55c9d452b1b985c50fd06ab96b2d48b22745b62e7125001186f9`, 4,739 bytes, 0.002s. Four length 12px from `padding: 12px`, line 2 column 19 start 45 end 58. | same sha256, bytes, and provenance, 0.002s | `div .card` `0,1,1` × 4 |
| supported-ancestor-tie | 61 | true | `1ec2ac40b3668efcc5e63d967df811051f7b820080fc37d3419dd5c8ae1810fa`, 4,975 bytes, 0.001s. Four unresolved, text `padding: 12px`, line 2 column 13 start 45 end 58. | same, 0.001s | `div .card` `0,1,1` × 4 |
| sibling | 54 | false | `16196bf889d0bc7ab2e5bdda0ff07d8d6a883468ee641810c957342f70ade2a9`, 4,308 bytes, 0.001s. Four unresolved, text `padding: 8px`, line 1 column 41 start 40 end 52. | `dafa15e6c2c839a8feb223bcf51809fdf165bd402e294d1722fc08d2ccee6d5a`, 4,072 bytes, 0.001s. Four length 12px from `padding: 12px`, line 1 column 8 start 7 end 20. | `.missing + .card` `0,2,0` × 4 |
| malformed-gtgt | 48 | false | `e9d940ff54cf507aa072197957ce659872844ed2bbcec6b6a654e5ad9a2bf67f`, 4,072 bytes, 0.001s. Four length 12px from `padding: 12px`, line 1 column 8 start 7 end 20. | `9ea52f853405f7c8d1f9fc36d428795177d5337138fcde0488d89c6df62a93c7`, 4,308 bytes, 0.001s. Four unresolved, text `padding: 8px`, line 1 column 35 start 34 end 46. | `div>>.card` `none` × 4 |
| malformed-spaced-gt | 51 | false | `c18dae4bcd0643fcea1dc65901007c3c91701a83e8e117267ffb7db8c3346ab2`, 4,072 bytes, 0.001s. Four length 12px from `padding: 12px`, line 1 column 8 start 7 end 20. | `b2cac28fae32a15a8f9be273bdc71b566ea9133a0ec5046f032fcc554c4fa476`, 4,308 bytes, 0.001s. Four unresolved, text `padding: 8px`, line 2 column 16 start 37 end 49. | `div > > .card` `none` × 4 |
| ident-digit-descendant | 48 | false | exit 2, stdout 64 bytes, stderr 0, 0.001s. No sha256 (non-zero exit). | exit 2, stdout 64 bytes, stderr 0, 0.001s. | trace file 0 bytes, `traceOk` false |
| ident-double-dash | 44 | true | `781517fe5b81d4e03a98eb59180944887ad34e808ee4f0a3ce7f504b835698f6`, 4,072 bytes, 0.001s. Four length 12px from `padding: 12px`, line 1 column 8 start 7 end 20. | same sha256, bytes, and provenance, 0.001s | trace file 0 bytes, `traceOk` true |
| compound-two-classes | 48 | false | `069f531aa9e07e2d3d69e3d977a59aaf9533869cc67489cbe375dec27b16906b`, 4,308 bytes, 0.001s. Four unresolved, text `padding: 8px`, line 2 column 13 start 34 end 46. | `41e257c3e5566a88e154f29e5dbdbe6dc6e3c0b070bfc9693bd7f2165e765acb`, 4,072 bytes, 0.001s. Four length 12px from `padding: 12px`, line 1 column 8 start 7 end 20. | `.card.card` `0,2,0` × 4 |
| class-saturation | 1,568 | false | `b0d359c072e54e5c069933430c4cf94b903504c11e91fff23fb20d80a8db8e2e`, 4,198 bytes, 0.002s. Four unresolved, text `padding: 8px`, line 1 column 771 start 770 end 782. | `1b6fa0a43271a5cd91145aa7634be47b29ca97cfdf7d9268a3a61b7d5c48ad05`, 4,214 bytes, 0.002s. Four unresolved, text `padding: 12px`, line 2 column 768 start 1552 end 1565. | 256-class line 775 chars `0,255,0` × 4; 255-class line 772 chars `0,255,0` × 4 |
| class-overflow | 12,582,949 | false | `eb5cb9d5962c1405125101a2c549627473d7e9c2c3c23626b4b268ba21811813`, 4,377 bytes, 9.458s. Four unresolved, text `padding: 8px`, line 2 column 12582914 start 12582935 end 12582947. | `e9fa51829a274008acd8638d8fa21a21a79ca632e6240ab75b5f205327e7c185`, 4,069 bytes, 10.557s. Four length 12px from `padding: 12px`, line 1 column 8 start 7 end 20. | 4 lines, 12,582,919 chars, selector 12,582,911 chars, 4,194,304 classes, `0,255,0` |

Exit codes are 0 except ident-digit-descendant. No control timed out at 120s. Stderr is empty on every row. The ident-digit stdout, re-read from the same project and binaries, is `{"reason":"Cannot parse built CSS: built.css","status":"error"}` on both sides ([evidence/ident-digit-descendant.stdout.txt](evidence/ident-digit-descendant.stdout.txt)).

Sheets:

- supported-ancestor: `<section><div className="card">`. CSS `div .card { padding: 8px }` then `section > .card { padding: 12px }`.
- supported-ancestor-tie: same TSX, CSS order reversed.
- sibling, malformed-gtgt, malformed-spaced-gt, ident-digit-descendant, ident-double-dash, compound-two-classes: `<div className="card" id="home">`. CSS `#home {padding: 12px}` plus `.missing + .card`, `div>>.card`, `div > > .card`, `1div .card`, `--card`, or `.card.card` with `{padding: 8px}`.
- class-saturation: `<div className="c">`. 256 times `.c` with `padding: 8px`, then 255 times `.c` with `padding: 12px`.
- class-overflow: `<div className="c" id="home">`. `#home {padding: 12px}` plus 4,194,304 times `.c` with `{padding: 8px}`.

Saved stdout: [evidence/supported-ancestor.stock.json](evidence/supported-ancestor.stock.json), [evidence/supported-ancestor.candidate.json](evidence/supported-ancestor.candidate.json), [evidence/sibling.stock.json](evidence/sibling.stock.json), [evidence/sibling.candidate.json](evidence/sibling.candidate.json), [evidence/malformed-gtgt.stock.json](evidence/malformed-gtgt.stock.json), [evidence/malformed-gtgt.candidate.json](evidence/malformed-gtgt.candidate.json), [evidence/class-saturation.stock.json](evidence/class-saturation.stock.json), [evidence/class-saturation.candidate.json](evidence/class-saturation.candidate.json), [evidence/class-overflow.stock.json](evidence/class-overflow.stock.json), [evidence/class-overflow.candidate.json](evidence/class-overflow.candidate.json).

## Decision

The public 2-line adapter removes the 14-line body and changes v1 JSON and provenance. The smallest selector in the length 0–4 scan is `""`: stock `Some(0)`, candidate `None`. The sibling sheet is the unsupported combinator case: stock unresolved `padding: 8px` (`16196bf889d0bc7ab2e5bdda0ff07d8d6a883468ee641810c957342f70ade2a9`), candidate length 12px from `padding: 12px` (`dafa15e6c2c839a8feb223bcf51809fdf165bd402e294d1722fc08d2ccee6d5a`), with `specificity()` logged as `0,2,0` × 4. The allowlist is 16 body lines against the stock 14, and its shortest disagreement is the same empty selector. This experiment stops there. The [official corpus comparison](../cascade-tsx-fixture-parity/README.md) exercised these same two uninstrumented binaries. All 57 outputs matched there. Here, six of nine successful extractions changed, and the tenth fixture returned the same parse error in both arms.

## What stayed untested

- Patching [guard.rs](guard.rs) into `dui`.
- Release WASM size and representative extraction speed. The debug overflow control ran once per arm, with 9.458s for stock and 10.557s for the candidate.
- Servo `selectors`.
- The product tree. Scratch `/home/user/cascade-tsx-src` stayed at the pin with only the pre-existing untracked `driver.mts`. Donor `/home/user/dui` stayed at `cde937da2b68b1daffec3ec8e834ea3d30c98aef` with the pre-existing untracked `experiments/run39-rule-fixtures/` and `experiments/style-wrapper-round2/`.
- Machines other than `bx_8n7e9nby`.
- Grammar edges that the probe scored and the model driver did not extract: `>div`, `div>`, `>`, `""`, spaces, `1div`, `-card`, `_card`, `div.card`, `div, .card`, and `div{`.
- `1div .card` produced no v1 JSON. Both binaries exited 2 with the 64-byte parse error above.
