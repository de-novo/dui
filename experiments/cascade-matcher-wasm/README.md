# Cascade matcher wasm probe

Isolated `wasm32-unknown-unknown` experiment for one real Servo selector match. This directory is its own Cargo workspace (`resolver = "3"`). The root workspace members are only `crates/dui-*`, so this probe is outside the product build and outside the product license allowlist.

On the isolated Linux build, enabling the matcher added **30,774 bytes** to the release WASM. Node instantiated both modules with empty imports and confirmed the expected results. [Measured builds, proofs and reverse-order control](../cascade-matcher-wasm-run/README.md)

## Pair

Both release binaries parse the same three selectors and build the same three-node tree. Cargo feature `invoke-match` is the only difference. When it is on, the exports call `selectors::matching::matches_selector_list`. When it is off, those exports still parse and build, then return the sentinel `0x4E4D`.

Release settings are fat LTO, one codegen unit, `opt-level` 3, `panic = "abort"`, stripped symbols, and incremental compilation off. Fat LTO is deliberate: an uncalled matcher is removed. That is how the empty caller in issue #404 shrank. `std::hint::black_box` covers the element, the selector list, and the match bool on the feature side so the live call stays in the result that the export returns.

Issue #404 recorded **33,609** bytes for an empty caller after dead-code elimination. That caller did not exercise a matcher. This control keeps the parser and the tree, so the without-match wasm is a different quantity. The Node assertions check the observable selector results for each module. The artifact size difference is reported independently.

## Pin and later stable

Checked on crates.io on 2026-11-30:

| Crate | Pin | Newest stable that day | Published | License | Checksum |
| --- | --- | --- | --- | --- | --- |
| selectors | `=0.43.0` | 0.43.0 (`max_stable_version` and `newest_version`) | 2026-11-11 | MPL-2.0 | `474a2075f58859e8482495e1a2ae9634754ee383ad09a3c4093b8d9a51910fa3` |
| cssparser | `=0.38.0` | resolved by selectors 0.43.0 | 2026-09-07 | MPL-2.0 | `11119743ad110e8c1bdccd930d7f5c30c99e5fc76a7b63ec9807e84eef0c5f59` |
| precomputed-hash | `=0.1.1` | direct glue dependency | 2017-09-29 | MIT | `925383efa346730478fb4838dbe9137d2a47675ad789c546d150a6e1dd4ab31c` |

The equality pin records the #404 comparison. It does not float. A stable published after 2026-11-30 is out of scope and needs a new lock. The next older selectors stables are 0.42.0 (2026-11-02) and 0.41.0 (2026-09-30). `cssparser` 0.38 `Parser::new` takes `&str`.

## Glue

Published adapters that could be reused do not resolve this pin. `scraper` 0.29.0 (ISC, the newest release as of the #404 notes) and `dom_query` 0.30.0 (MIT) request `selectors ^0.41.0`, which is `>=0.41.0, <0.42.0`. `kuchiki` is on selectors 0.2. The probe uses a first-party `Element` impl of a `Copy` node index. No third-party source is vendored, and no product crate is changed. The temporary scraper patch described on #404 is not used.

The live tree is the #404 one-element case plus a parent and a previous sibling, so a child combinator and an adjacent-sibling combinator both walk nodes. Each export leaks one copy of the tree with `Box::leak`. `wasm32-unknown-unknown` has no thread parker, so the fixture does not use a lock. The proof calls each export a handful of times.

| Index | Node | Links |
| --- | --- | --- |
| 0 | `section` | root, first child 1 |
| 1 | `p.other` | parent 0, next 2 |
| 2 | `div#home.card` | parent 0, previous 1, subject |

| Export | Selector on the subject | Feature on | Feature off |
| --- | --- | --- | --- |
| `id_match` | `#home` | 1 | `0x4E4D` |
| `child_match` | `section > div.card` | 1 | `0x4E4D` |
| `sibling_match` | `.missing + .card` | 0 | `0x4E4D` |
| `probe` | all three | 1, or 2 if they disagree | `0x4E4D` |
| `matcher_invoked` |  | 1 | 0 |
| `tree_len` |  | 3 | 3 |
| `subject_index` |  | 2 | 2 |

A parse failure returns `-1`. The extra nodes give `.missing + .card` a real previous sibling (`p.other`) to reject. The negative result is the same outcome #404 recorded for that selector against an element that has id `home` and class `card`.

`matcher_invoked` is the compile-time feature flag. The behavioral proof is the three match exports. `proof.mjs` instantiates the raw wasm with an empty import object and requires every export above.

```sh
node proof.mjs with evidence/with-match.wasm
node proof.mjs without evidence/without-match.wasm
```

Node 18 or newer. There is no wasm-bindgen, no wasm-opt, and no browser.

## Cache protocol

`measure.py` refuses to build unless `CASCADE_MATCHER_MEASURE=1`.

1. Untimed prerequisite, before the script: `rustup target add wasm32-unknown-unknown`.
2. Untimed registry warm, inside the script: `cargo fetch --locked --target wasm32-unknown-unknown`. `CARGO_NET_OFFLINE` is cleared for this step only.
3. Timed side `without-match`: `cargo build --release --locked --offline --target wasm32-unknown-unknown` with a fresh empty `CARGO_TARGET_DIR`, `CARGO_INCREMENTAL=0`, and `RUSTC_WRAPPER` / `CARGO_BUILD_RUSTC_WRAPPER` removed. Copy `cascade_matcher_wasm.wasm` to `evidence/without-match.wasm`, record bytes and sha256, delete the target directory.
4. Timed side `with-match`: the same command plus `--features invoke-match`, in a second empty target directory. Copy to `evidence/with-match.wasm` and delete the target directory.
5. `node proof.mjs` for `without`, then `with`.
6. Write `evidence/result.json`.

Order is without, then with. Exit 0 only when `status` is `measured`. A failed proof exits 1. `evidence/result.json` and the two wasm files are gitignored. The recorded run and dependency inventory are linked above.

## Host requirements

The measured host ran Linux x86-64.

- rustc and cargo **1.93 or newer**. This lock was generated by cargo 1.93.1 / rustc 1.93.1 (2026-02-11). Cargo reported locking 36 packages to the latest versions compatible with Rust 1.93.1. The highest `rust-version` declared by a locked crate is 1.85 (`cssparser`, `hashbrown`, `phf`). A toolchain that only meets 1.85 can still fail on a locked proc-macro. rustc 1.97 is enough when a free host already has it.
- The `wasm32-unknown-unknown` rustup target.
- Node.js 18 or newer, Python 3.
- Network for the untimed fetch, or a cargo registry that already contains the locked crates. The timed builds are `--offline`.
- Disk for two fat-LTO target directories. The script deletes each one after copying the wasm.
- No browser, wasm-opt, or wasm-bindgen.


```sh
cd experiments/cascade-matcher-wasm
CASCADE_MATCHER_MEASURE=1 python3 measure.py
```

## Licenses

Direct dependencies are `selectors` 0.43.0 (MPL-2.0), `cssparser` 0.38.0 (MPL-2.0), and `precomputed-hash` 0.1.1 (MIT). This probe crate is Apache-2.0 and `publish = false`.

Other MPL-2.0 crates in the lock: `cssparser-macros` 0.7.1 and `dtoa-short` 0.3.5.

`unicode-ident` 1.0.27 is `(MIT OR Apache-2.0) AND Unicode-3.0`. It arrives through proc-macro crates. `foldhash` 0.2.0 is Zlib and is what `hashbrown` 0.17.2 hashes with. The lock contains no `getrandom` and no `wasm-bindgen`. `fastrand` is a host-side dependency of `phf_generator`. `phf` 0.14.0 lists `serde` in the lock. Both sides share that graph, because `invoke-match` adds no Cargo dependencies.

The full crates.io license, `rust-version`, checksum, and yanked flag for all 37 lock entries is [evidence/dependencies.json](evidence/dependencies.json). None of those versions were yanked on 2026-11-30.
