# Cascade matcher wasm run

Measurement of the read-only harness in `experiments/cascade-matcher-wasm` on Boat `bx_b2433yv3`. The published harness includes the export-attribute correction used on the VM. The scratch copy lived at `/tmp/cascade-matcher-wasm` on that VM and is not in the snapshot.

## Result

Both feature configurations passed the Node behavior checks.

| Side | Bytes | SHA-256 | Clean release seconds |
| --- | ---: | --- | ---: |
| without-match | 87771 | `956fa37cc23e3abd6cc192a22ca269b4299cebcd03a44ce6da9cf95195fc4c6d` | 6.144397800999968 |
| with-match (`invoke-match`) | 118545 | `6a63c38965f0b637b49bcaaf3632cc29b73101b428aa79a559e6452bcaacd7d4` | 7.985990380999965 |

The increase was 30,774 bytes (35.1% of this control). Build times cover two clean observations per side. Selector evaluation latency was not measured. Issue #404's empty caller was 33609 bytes. This without-match binary still parses the selectors and builds the tree.

Node instantiated both modules with an empty import object. The with-match exports returned 1 for `#home`, 1 for `section > div.card`, and 0 for `.missing + .card`. The without-match exports returned `0x4E4D` (20045) for those four match calls. `tree_len` was 3 and `subject_index` was 2 on both. Each export was called three times and the values did not change. Actual exports on both modules are `memory` plus `child_match`, `id_match`, `matcher_invoked`, `probe`, `sibling_match`, `subject_index`, and `tree_len`. There are no imports.

A reverse build, with-match then without-match, produced the same two sizes and the same two SHA-256 values. Those times were 6.074812931999986 seconds and 5.42196740199995 seconds.

## Measured source

The initial edition 2024 crate failed to compile with bare `#[no_mangle]` attributes. After the seven exported functions used `#[unsafe(no_mangle)]`, both feature configurations passed `cargo check`. The published [lib.rs](../cascade-matcher-wasm/src/lib.rs) matches the measured scratch source SHA-256 `d2893ade5f7d96977b87cb7731501bfb685c121c99df7343a5296cf3df95f046`.

## Reproduce

On a Linux host with rustc 1.97.1, Node 18 or newer, and Python 3, using the published harness:

```sh
rustup target add wasm32-unknown-unknown
cd experiments/cascade-matcher-wasm
CASCADE_MATCHER_MEASURE=1 python3 measure.py
node proof.mjs without evidence/without-match.wasm
node proof.mjs with evidence/with-match.wasm
```

The timed section is `cargo build --release --locked --offline --target wasm32-unknown-unknown` in a fresh `CARGO_TARGET_DIR`, with `CARGO_INCREMENTAL=0` and no `RUSTC_WRAPPER`. The with-match side adds `--features invoke-match`. This run set `CARGO_HOME=/usr/local/cargo` because the image keeps its registry there and `boat exec` does not export `CARGO_HOME`.

## Files

- [manifest.json](manifest.json) records the harness hashes, including the README and measure.py bytes that changed on the shared checkout before upload.
- [measurement.json](measurement.json) is the primary order, proof, tools, and the unpatched compiler error.
- [exports.json](exports.json) is the WebAssembly export section and three live calls.
- [reverse.json](reverse.json) is the reversed build order.
- [cache.json](cache.json) is the registry and target-dir state.
- [host.json](host.json) is the Boat resume, stop, and snapshot.
