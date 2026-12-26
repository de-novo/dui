# CSS text and fallback controls

Run from the repository root on macOS with the locked dependencies, Chrome for Testing 161.0.8219.4, Arial, Hiragino Sans, English hyphenation data and ffmpeg. The replay uses the existing picture comparator at its ordinary limits. It needs no write to a registered picture set.

```sh
set -eu
export CARGO_BUILD_JOBS=3 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
npm --prefix adapters/render-web run build:validator
npm --prefix adapters/render-web run build
cargo build --locked --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir target
out="$(mktemp -d)/proof"
bash .github/pr-evidence/web-typography-lines/verify.sh "$out" "$PWD/target/debug/draw-models"
```

[The inputs](../../../crates/dui-expand/tests/cascade/typography.tsv) pair a prior declaration with the winner and a wrong value. [The Rust test](../../../crates/dui-expand/tests/cascade/typography.rs) parses each compiled sheet and expands the cascade. Chrome gets the CSS itself. The two model paths get the same expanded declarations. Only the authored declarations replace the content style in the fixture. Removing a winner must reproduce the original browser PNG byte for byte. Limits on manual hyphens and `space-first` after a forced line break should stay unchanged. In Chrome 161, reusing one page across changes to `text-spacing-trim` kept the previous advance for the opening bracket. Each phase therefore gets a fresh page. With `trim-start` the ink begins at x=4 after a forced break, compared with x=16 for `normal` or `space-first`.

At 390×844 and 1440×920, DPR 1, the replay keeps every frame and every renderer diagnostic. The table in `comparisons.tsv` reports the ordinary differing pixels and a separate count where any RGB channel differs by more than two at the same coordinate. A picture with diagnostics is never a clean match. The table in `effects.tsv` records changes against the prior and wrong values. The films show the original, winning and removed hyphenation limit.

The mixed-face cases extend the existing 161 controls with precomposed and decomposed letters, Greek and Latin on a line, and disabled synthesis. Unassigned scalars remain separate from supported fallback. The two machine-dependent families still need portable evidence before registration. The tests make no change to the global column or verdicts.
