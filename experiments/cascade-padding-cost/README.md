# Cascade padding cost (#404)

On a one-element TSX input with symmetric padding, the two extractors produced identical model bytes. The median extraction took 0.1714 ms with the pinned implementation and 32.0739 ms with the candidate, which launches Node for each stylesheet. On the asymmetric input, both the model and the elapsed time changed. Each comparison used 11 kept samples per arm after two warmup rounds.

[Paired extraction and process measurements](evidence/recovered-404/summary.json) use the working adapter from `1efd0828`. The [earlier library-only series](evidence/summary.json) measures the parser and wrapper separately.

## Cause

| Cause | What the measurement shows |
| --- | --- |
| `load` borrows the sheet text | `File.src` is `String`. `pub fn load(css: &str)` is `padding_expand.rs:44`. The generated `built.rs:522` is `load(&f.src)?`. `cargo build --release --offline -p cascade-padding-cost` finished in 25.74s. |
| Candidate time includes a new Node process | `load` runs `node` on `expand.mjs` inside `extract_at_width`. The `Instant` starts before that call and stops after it returns. `decide()` then reads the value already produced. There is no second timer around `decide()` alone. |
| One Lightning CSS transform per call | Kept candidate rows: `transformCalls` 1, `lookupFile` null, `declarationsMatchVisitor` true, `linkedExecutions` 1. Warning rejection did not fire. This is not a file lookup. |
| Asymmetric stock stays unresolved | `shorthand` expands a four-value `padding` when right equals left. `1px 2px 3px 4px` stays `Unsupported CSS value` on `paddingTop`, `paddingBottom`, `paddingStart`, and `paddingEnd`. Compact sha256 `40c2a92c2c2f0a53a925c40b682df1124fb8da01acbb92023bb2a9a47a2468b4`. |
| Asymmetric candidate stores the four sides | Same fixture, LTR map in the overlay (end is physical right, start is physical left): top 1px, end 2px, bottom 3px, start 4px. Compact sha256 `ba6cf2a69c4bb6fd878379be05ad7504b6a185a89002ff2c770ba5be4a745df1`. |
| Symmetric models match | `#home { padding: 1px 2px 3px 2px; }` is top 1px, end 2px, bottom 3px, start 2px for stock and candidate. Both compact sha256 values are `6d66ad62bd0a76a5870b500a5ebbc578873730d701381da9a1084f2d9dab4e86`. |
| Node startup is inside the candidate number | Each candidate sample starts its own `node`. The 11 kept execution ids are distinct in the in-process series and again in the fresh-process series. No id is shared between those series. The figure is the child process as `load` implements it. It is not a measurement of an in-process Rust parser. |

## Correctness

Separate from the timers. Every kept sample for an arm and fixture produced one compact model sha256. Stock sha256 values match the earlier stock-only run. Width is `None`. No browser.

Lightningcss 1.33.0, license MPL-2.0. `load` accepts only a `lightningcss-*` binding at version 1.33.0, one `transform()`, and a matching CSS sha256. Physical sides, one `padding` declaration, `important` false:

| Arm | Fixture | top | end (right) | bottom | start (left) |
| --- | --- | --- | --- | --- | --- |
| stock | asymmetric | unresolved `1px 2px 3px 4px` | unresolved same text | unresolved same text | unresolved same text |
| candidate | asymmetric | 1px | 2px | 3px | 4px |
| stock | symmetric | 1px | 2px | 3px | 2px |
| candidate | symmetric | 1px | 2px | 3px | 2px |

| Arm | Fixture | compact model sha256 | bytes | pretty file sha256 | pretty bytes |
| --- | --- | --- | --- | --- | --- |
| stock | asymmetric | `40c2a92c2c2f0a53a925c40b682df1124fb8da01acbb92023bb2a9a47a2468b4` | 2128 | `4f4e79a337df5b6376c035151bf4fc75586433d38fc70a0217146cf7a1736da2` | 4275 |
| candidate | asymmetric | `ba6cf2a69c4bb6fd878379be05ad7504b6a185a89002ff2c770ba5be4a745df1` | 1968 | `b8a7d7d8314e8cc705333a85d9b624fcfea933a3191e4f5f4f7a98094db85f6c` | 4115 |
| stock and candidate | symmetric | `6d66ad62bd0a76a5870b500a5ebbc578873730d701381da9a1084f2d9dab4e86` | 1968 | `d1c8ffe273dec947fa80adcd4eb4c4c6eeaed6b3a3177e792036e49e612bf79b` | 4115 |

In-process and fresh-process kept rows carry the same compact sha per arm and fixture (11 and 11).

## Timings

Unit is milliseconds. Quantile is linear interpolation at index `(n-1)*p`. Spread is max minus min. IQR is q3 minus q1. `n` counts kept samples. Rounds 0 and 1 are warmup and are discarded. Rounds 2–12 are kept.

Release profile of the scratch workspace is `lto = false`, `codegen-units = 16`. These times are for that profile.

Even rounds call stock asymmetric, candidate asymmetric, candidate symmetric, stock symmetric. Odd rounds reverse that order. Both arms use the same fixtures, the same `extract_at_width(..., None)` call, and the same `Instant` around that call. `serde_json` and the padding projection are outside the `Instant`. The fresh-process wall is `time.perf_counter_ns` around `once <arm> <fixture> <fixture-root>` for both arms. `process-e2e-inner` is that child `Instant`.

### Paired stock and candidate, this run

Binary sha256 `ec22c48f58a6cb001d4b6200683400667146104d4cfd4e537df3bc1b7488ab0e`.

| Stage | Arm | Fixture | n | min | q1 | median | q3 | max | iqr | spread |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| extract-at-width | candidate | asymmetric | 11 | 30.4646 | 31.5111 | 32.0689 | 32.9432 | 39.0700 | 1.4321 | 8.6054 |
| extract-at-width | candidate | symmetric | 11 | 28.2039 | 30.7454 | 32.0739 | 33.3878 | 35.9216 | 2.6424 | 7.7177 |
| extract-at-width | stock | asymmetric | 11 | 0.1678 | 0.1971 | 0.2017 | 0.2167 | 0.2406 | 0.0196 | 0.0728 |
| extract-at-width | stock | symmetric | 11 | 0.0808 | 0.0900 | 0.1714 | 0.1981 | 0.2254 | 0.1082 | 0.1446 |
| process wall | candidate | asymmetric | 11 | 31.1503 | 31.8035 | 32.8252 | 34.1708 | 35.7217 | 2.3672 | 4.5714 |
| process wall | candidate | symmetric | 11 | 31.6919 | 32.2717 | 35.6960 | 37.1448 | 41.3554 | 4.8732 | 9.6635 |
| process wall | stock | asymmetric | 11 | 1.2988 | 1.3531 | 1.4321 | 1.4805 | 1.6791 | 0.1274 | 0.3803 |
| process wall | stock | symmetric | 11 | 1.0073 | 1.1250 | 1.2122 | 1.3286 | 1.5188 | 0.2035 | 0.5116 |
| process inner | candidate | asymmetric | 11 | 30.0572 | 30.7740 | 31.6724 | 33.2192 | 34.7284 | 2.4453 | 4.6712 |
| process inner | candidate | symmetric | 11 | 30.6043 | 31.1171 | 34.7653 | 35.8452 | 40.3286 | 4.7281 | 9.7242 |
| process inner | stock | asymmetric | 11 | 0.2343 | 0.2388 | 0.2727 | 0.2794 | 0.3330 | 0.0407 | 0.0988 |
| process inner | stock | symmetric | 11 | 0.1764 | 0.2128 | 0.2278 | 0.2397 | 0.2893 | 0.0269 | 0.1129 |

The candidate medians sit next to the earlier cold `node expand.mjs` medians (about 26 ms). This run does not split Node startup from the rest of `extract_at_width`, so the few milliseconds above that cold Node figure are not assigned to `decide()`.

The paired stock in-process medians (0.2017 ms and 0.1714 ms) are the stock calls inside this interleaved loop. They are a different series from the earlier stock-only hot loop below.

### Earlier library-only and stock-only series

Retained. Not remeasured. Raw rows remain `evidence/paired-rows.json` and `evidence/bundle.json`. `paired.mjs` is the script that produced the paired library-versus-stock table. It was recovered from boat history `cmd_yzsn0ruvd3ng` (the copy lived under `/tmp`, which a snapshot does not keep). It was not run again. Its `once` argv is fixture root then fixture, which matches `harness/stock-main.rs`. This run's binary takes `once <arm> <fixture> <fixture-root>`.

`paired.mjs` finished at 2026-11-30T01:10:14.350Z. One Node process imports `expand.mjs`, then runs 13 rounds. Rounds 0 and 1 are warmup and are discarded. Even rounds call stock-process asymmetric, library-warm asymmetric, library-warm symmetric, stock-process symmetric. Odd rounds reverse that order. Library time is `expandCss` only. Stock-process time is `spawnSync` of the stock harness `once` and includes process start. `inner` is the `Instant` around `extract_at_width` inside that fresh process.

| Stage | Fixture | n | min | q1 | median | q3 | max | iqr | spread |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| library-warm expandCss | asymmetric | 11 | 0.2827 | 0.3190 | 0.3316 | 0.3446 | 3.5418 | 0.0257 | 3.2591 |
| library-warm expandCss | symmetric | 11 | 0.1870 | 0.2231 | 0.3402 | 0.4135 | 0.6247 | 0.1903 | 0.4378 |
| stock-process wall | asymmetric | 11 | 1.1122 | 1.1577 | 1.2189 | 1.3022 | 1.4019 | 0.1446 | 0.2898 |
| stock-process wall | symmetric | 11 | 1.1110 | 1.1253 | 1.2326 | 1.3332 | 1.3606 | 0.2080 | 0.2496 |
| stock-process inner | asymmetric | 11 | 0.1288 | 0.1351 | 0.1479 | 0.1786 | 0.1857 | 0.0435 | 0.0569 |
| stock-process inner | symmetric | 11 | 0.1362 | 0.1428 | 0.1516 | 0.1710 | 0.1743 | 0.0281 | 0.0382 |

The asymmetric library max, 3.5418 ms, is one sample. The median is 0.3316 ms and the IQR is 0.0257 ms.

#### Stock `extract_at_width`, in process, stock-only binary

Same earlier binary, after the uncorrected candidate build had failed. One process, fixtures interleaved, rounds 0 and 1 discarded, rounds 2–12 kept. The timer is `Instant` around `extract_at_width` only. The padding projection is outside the timer. Binary sha256 `01d87282750c9cec63fdeb845b70ee9c4fced7eb1403e86d82a830ee5098cae8`.

| Stage | Fixture | n | min | q1 | median | q3 | max | iqr | spread |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| stock in-process | asymmetric | 11 | 0.0540 | 0.0553 | 0.0568 | 0.0622 | 0.0718 | 0.0069 | 0.0178 |
| stock in-process | symmetric | 11 | 0.0533 | 0.0537 | 0.0540 | 0.0617 | 0.0782 | 0.0080 | 0.0250 |

#### Library stages from `library.mjs`

This process ran first on the earlier visit, before prepare and cargo. Warm `expandCss` discards 2 rounds. Cold `node expand.mjs` has no warmup: each sample is a new process with the CSS on stdin, which is the parity `load()` command shape, so process start, module import, and `transform()` are all inside the number. Import prep is 11 fresh processes of `import('lightningcss')` only. The single `expand.mjs` import inside the warm process is 3.6255 ms (`modulePrepNanos` 3625476), n=1. These series are not subtracted from each other.

| Stage | Fixture | n | min | q1 | median | q3 | max | iqr | spread |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| library-warm expandCss | asymmetric | 11 | 0.1181 | 0.1223 | 0.1376 | 0.2171 | 0.3460 | 0.0949 | 0.2279 |
| library-warm expandCss | symmetric | 11 | 0.1113 | 0.1219 | 0.1313 | 0.1608 | 0.2168 | 0.0389 | 0.1055 |
| cold node expand.mjs | asymmetric | 11 | 23.7515 | 25.7493 | 26.2433 | 28.3140 | 35.7054 | 2.5647 | 11.9539 |
| cold node expand.mjs | symmetric | 11 | 23.7180 | 24.2849 | 25.9780 | 27.9041 | 29.4818 | 3.6192 | 5.7637 |
| prep import('lightningcss') | both | 11 | 4.2323 | 4.4502 | 4.6181 | 5.1021 | 6.0070 | 0.6519 | 1.7747 |
| prep process wall | both | 11 | 17.5244 | 18.5649 | 19.8011 | 20.6038 | 22.3664 | 2.0389 | 4.8421 |

#### Fresh stock process, earlier dedicated series

11 rounds, no discarded warmup, fixtures interleaved the same even/odd way. Each `once` is a new process. `inner` is that process's `Instant`. This series finished before `paired.mjs`.

| Stage | Fixture | n | min | q1 | median | q3 | max | iqr | spread |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| stock-process wall | asymmetric | 11 | 0.6279 | 0.6667 | 0.7683 | 0.8242 | 1.6064 | 0.1575 | 0.9785 |
| stock-process wall | symmetric | 11 | 0.6393 | 0.7048 | 0.7656 | 0.8181 | 1.1452 | 0.1133 | 0.5059 |
| stock-process inner | asymmetric | 11 | 0.1282 | 0.1401 | 0.1512 | 0.1695 | 0.3476 | 0.0294 | 0.2194 |
| stock-process inner | symmetric | 11 | 0.1267 | 0.1321 | 0.1428 | 0.1684 | 0.2360 | 0.0363 | 0.1093 |

## Code counted

| Piece | Non-empty lines | Added / deleted | Ran |
| --- | --- | --- | --- |
| Stock `shorthand` body | 32 | 0 / 0, candidate copy identical | yes, inside `extract_at_width` |
| `built.rs` patch (`padding_expansion` field, `load(&f.src)` at sheet build, `decide` at `value()`) | net +10 lines | +10 / 0 | yes |
| `lib.rs` `pub mod padding_expand` | net +1 line | +1 / 0 | yes |
| `padding_expand.rs` overlay | 462 (480 with blanks) | copied, not a product edit | `load` body 93 and `decide` body 156 ran on every candidate sample |
| `expand.mjs` | 121 (128 with blanks) | copied snapshot | `expandCss` body 59 ran once per candidate `load` |
| Scratch `Cargo.toml` pins | workspace inheritance rewritten to edition 2024, version 0.2.0, and the parity dependency versions | build adapter | yes |
| Product tree | 0 | 0 / 0 | unchanged |

`shorthand` sha256 `6621e70af680a6873b1a8d8502354b6cbed06f02a2cebabc252924f376fd1aaf`. Overlay sha256 `62511454fa3fc48d1c8cd610e62d845800b5d1e4584de51e3af90d251b015a15`. Pin `style.rs` blob `38e091dad14e045162715b1f482803044afd0293`. Pin `built.rs` blob `03250028a6bf760d31e8fe353f71ea245afb9fdf`. `expand.mjs` sha256 `44ba6558d01501cfb4dee69d8c1942711f0c7e8993ab3ddf69b5d8d3acd88bf5`.

Generated `candidate/src/style.rs` matches stock. Generated `padding_expand.rs` matches the snapshot, which matches `experiments/cascade-padding-parity/scratch-overlay/padding_expand.rs`. `package.json` and `package-lock.json` match the parity copies. The parity directory was not modified.

## Scope

Owner directory only: `experiments/cascade-padding-cost/`. No product edit, merge, commit, or external post. The parity directory was not modified. Re-hash of `expand.mjs`, `package.json`, `package-lock.json`, and `padding_expand.rs` matches the parity sources.

VM checkout `/home/user/dui` HEAD `cde937da2b68b1daffec3ec8e834ea3d30c98aef` was not compiled. `git status --porcelain` before prepare and after the runs is the same two pre-existing untracked directories: `experiments/run39-rule-fixtures/` and `experiments/style-wrapper-round2/`. The pin object was read with `git archive`.

## Host and commands

Boat `bx_8n7e9nby`, inbound boat-only, no published URL. Linux 6.8.0-117-generic x86_64, 4 vCPU, 8 GB, Node v24.22.1, npm 11.19.1, rustc 1.97.1 (`8bab26f4f` 2026-07-14). `CARGO_HOME=/usr/local/cargo`. `CARGO_TARGET_DIR=/tmp/cascade-padding-cost-target` so the snapshot does not keep the target directory.

This run: `evidence/recovered-404/commands.txt`, `summary.json`, `extract-rows.jsonl`, `process-rows.jsonl`, `verify.json`, `models/`.

Earlier run: `evidence/commands.txt`, `evidence/bundle.json`, `evidence/paired-rows.json`, `evidence/summary.json`, and recovered `paired.mjs`.
