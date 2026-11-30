# check:tsx-model corpus versus simplecss 0.2.2 specificity

Pin `0276127126ded559680f2caae34fea582deddc8e` (2026-11-27). Host Linux Boat `bx_8n7e9nby`. rustc 1.97.1, node v24.22.1. The comparison used debug `dui model` binaries and measured serialized output and helper calls.

The named gate exists at the pin and in this worktree:

`tsc --project scripts && cargo build --locked -p dui && node scripts/check-tsx-model.mts`

`scripts/check-tsx-model.mts` blob `8fd2d7050f116ad34c38ebdba3fd36b0e88ca013` is the same at the pin and at worktree HEAD. `git log 0276127..HEAD -- scripts/check-tsx-model.mts` is empty. `built.rs` blob at the pin is `03250028a6bf760d31e8fe353f71ea245afb9fdf`. No later suite was substituted.

## Official denominator

The 57 scripted extractions cover 49 distinct input hashes and 56 distinct combinations of input hash, entry path and CLI flags. Ids 1 and 2 are the same `fixtures/source-model` `src/App.tsx` tree (`inputSha256` prefix `e6ab9a69ff29`) run twice for the script's determinism assert. 14 of the 57 pass `--built-css`. Extraction failures: 0. Byte-identical serialized JSON: 57. Changed: 0. Every stock/candidate sha256 pair is equal. The pairs are in [evidence/hash-pairs.tsv](evidence/hash-pairs.tsv) and [evidence/summary.json](evidence/summary.json). Raw rows are [evidence/official.jsonl](evidence/official.jsonl).

Unmodified `node scripts/check-tsx-model.mts` on the stock debug binary exited 0 and printed `{"screens":2,"components":4,"edges":2,"tokens":4}`. The comparison driver is that same script with its two `execFileSync(cli,` sites replaced by one recorder. The recorder runs stock and candidate on the same argv, then returns stock stdout so the script's assertions still follow the stock contract. That driver also exited 0 with the same summary line.

## Helper executions

A second pair of binaries prepends an untimed append of each `simple_selector_weight` argument to `DUI_SPECIFICITY_COUNT`. Their stdout sha256 matches the uninstrumented stdout on all 57 rows (`instrumentationDisagrees` empty). Stock and candidate call counts match on every row. Total calls: 867 per binary.

The helper runs only from the unknown-selector arm of `apply_property` in `built.rs`, after `selector.subject.excludes` is false and `contextual_specificity` returns neither `Some(None)` nor `Some(Some(weight))` for a certain non-important rule. Built sheets load only when `--built-css` is set. CSS modules go through `style/modules.rs` and do not call this function.

Calls that never enter the edited function:

- `tsc --project scripts` and `cargo build --locked -p dui`.
- Ids 1–43. No `--built-css`. Measured helper calls 0. These are the source-model extract and its repeat, the alias app, themed view, five scale cases, sizes, six grow cases, gaps, the module cascade, three unsupported module fallbacks, paired edges, shorthand, five tracking cases, seven leading cases, flex, and seven border cases.
- Ids 48 and 50–57, which do pass `--built-css` but still measured 0: static rewrite, root attribute night/day/other, no root attribute, viewports 390 and 1440, `tr:last-child td`, and the `#catalog` fragment. Those selectors are settled or rejected before the helper.
- `--verify-render` was not passed. That optional Chromium section does not call the helper.

Calls that enter it, with byte-identical JSON:

- Ids 44–47, the initial Tailwind bundle and viewports 767, 768, and 769. 216 calls each. The multiset is `:after` 92, `:before` 92, `:-moz-ui-invalid` 20, `:host` 8, `[hidden]:where(:not([hidden=until-found]))` 4. simplecss 0.2.2 `Selector::parse` returns `None` for all five, so the candidate takes the same `u32::MAX` fallback as the hand-rolled helper, which also rejects those tokens.
- Id 49, nested selectors. 3 calls, all `.external div`. simplecss specificity `[0, 1, 1]` packs to 1025. The hand-rolled splitter sums `.external` = 1024 and `div` = 1.

Probe output: [evidence/specificity-probe.txt](evidence/specificity-probe.txt).

## Reconstruction

No saved first-party patch was in the tree, branches, or prior session artifacts. The candidate is labelled reconstructed. It is the function in [reconstruction.rs](reconstruction.rs). `crates/dui-lang-typescript/Cargo.toml` gains `simplecss = "=0.2.2"` after `tree-sitter-css.workspace = true`. Lock record: version 0.2.2, checksum `7a9c6883ca9c3c7c90e888de77b7a5c849c779d25d74a1269b0218b14e8b136c`.

The published sibling case checks that reconstruction. Two further controls, not added to the denominator, pin the `<< 10` class shift: a smaller shift would lose the tie, and a larger shift would displace the positive ancestor.

## Controls

Same entry point: `dui model PROJECT App.tsx --built-css built.css`, with `PATH=""` and `DUI_CHROMIUM=/absent`. Rows: [evidence/controls.jsonl](evidence/controls.jsonl). Count-binary stdout matches the uninstrumented stdout on every control.

`control:sibling-padding`. TSX `export function App() { return <div className="card" id="home">Example</div>; }`. CSS `#home {padding: 12px} .missing + .card {padding: 8px}`. Not identical. Helper `.missing + .card` × 4 on both sides. simplecss `[0, 2, 0]` packs to 2048, which does not displace `#home` at 1048576.

- Stock `16196bf889d0bc7ab2e5bdda0ff07d8d6a883468ee641810c957342f70ade2a9`: four unresolved edges, text `padding: 8px`.
- Candidate `dafa15e6c2c839a8feb223bcf51809fdf165bd402e294d1722fc08d2ccee6d5a`: four length 12px edges from `padding: 12px`.

`control:supported-ancestor`. TSX `export function App() { return <section><div className="card">Example</div></section>; }`. CSS order `div .card { padding: 8px }` then `section > .card { padding: 12px }`. Identical `2a8b7b26495a55c9d452b1b985c50fd06ab96b2d48b22745b62e7125001186f9`. Both resolved 12px from `padding: 12px`. Helper `div .card` × 4. Packed weight 1025 ties the certain compound and the earlier unknown rule does not displace it.

`control:supported-ancestor-tie`. Same TSX. CSS order reversed: `section > .card { padding: 8px }` then `div .card { padding: 12px }`. Identical `1ec2ac40b3668efcc5e63d967df811051f7b820080fc37d3419dd5c8ae1810fa`. Both unresolved, text `padding: 12px`. Equal weight 1025, and the later unknown rule wins.

## Reproduction

Scratch clone only. Do not check out or reset the donor `/home/user/dui`. On this run the donor stayed at `cde937da2b68b1daffec3ec8e834ea3d30c98aef`, dirty only by the pre-existing untracked `experiments/run39-rule-fixtures/` and `experiments/style-wrapper-round2/`.

```bash
OUT=/home/user/cascade-tsx-out
SRC=/home/user/cascade-tsx-src
PIN=0276127126ded559680f2caae34fea582deddc8e
git clone /home/user/dui "$SRC"
git -C "$SRC" checkout --detach "$PIN"
cd "$SRC"
mkdir -p "$OUT"
npm ci --ignore-scripts
npm ci --prefix apps/canvas
./node_modules/.bin/tsc --project scripts
export CARGO_BUILD_JOBS=4 CARGO_TERM_COLOR=never
cargo build --locked -p dui
cp -a target/debug/dui "$OUT/stock-dui"
node scripts/check-tsx-model.mts
```

Copy `built.rs`, the crate `Cargo.toml`, and `Cargo.lock`. Replace only the body of `simple_selector_weight` with [reconstruction.rs](reconstruction.rs). Add `simplecss = "=0.2.2"`. `cargo build -p dui` (the lock updates; this one build is not `--locked`). Save `candidate-dui`, the new lock, and the patched manifest. Restore the pin manifest and lock, prepend the counter below to the pin body, and `cargo build --locked -p dui` for `stock-count-dui`. Restore the candidate manifest and lock, prepend the same counter to the reconstructed body, and `cargo build --locked -p dui` for `candidate-count-dui`. Restore the pin sources afterward.

```rust
if let Ok(path) = std::env::var("DUI_SPECIFICITY_COUNT") {
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        use std::io::Write;
        let _ = writeln!(file, "{sel}");
    }
}
```

Run the driver with cwd `$SRC` so `fixtures/`, `schemas/`, and `apps/canvas/.dui-style-*` resolve as the official script does. Set `DUI_STOCK`, `DUI_CANDIDATE`, `DUI_STOCK_COUNT`, `DUI_CANDIDATE_COUNT`, and a count directory. Non-built calls keep `PATH=""` and `DUI_CHROMIUM=/absent`. `readBuilt` keeps `PATH=""` and does not set `DUI_CHROMIUM`, matching the script. Binary hashes: [evidence/binaries.sha256](evidence/binaries.sha256).

The original recorder stayed on the research VM. To reproduce the official byte comparisons independently, run the following in the scratch checkout after building the two uninstrumented binaries. The generated script keeps the gate's arguments, environment and fixture setup. It compares the raw stdout of both binaries on each invocation before returning the stock text to the gate.

```sh
sed 's/execFileSync(cli, /compare(/g' scripts/check-tsx-model.mts > scripts/replay-specificity.mts
cat >> scripts/replay-specificity.mts <<'JS'

function compare(args: string[], options: { encoding: string; env: NodeJS.ProcessEnv }): string {
  const raw = { env: options.env };
  const stock = execFileSync(process.env.DUI_STOCK!, args, raw);
  const candidate = execFileSync(process.env.DUI_CANDIDATE!, args, raw);
  assert.deepEqual(candidate, stock, args.join(" "));
  return stock.toString("utf8");
}
JS
DUI_STOCK="$OUT/stock-dui" DUI_CANDIDATE="$OUT/candidate-dui" node scripts/replay-specificity.mts
```

The three controls are separate `dui model` invocations. They are not inserted into `scripts/check-tsx-model.mts`.

## Coverage gap

The official gate does run at this pin, and its serialized models do not move under this substitution. 52 of 57 extractions never call `simple_selector_weight`. The 5 that call it feed selectors whose simplecss 0.2.2 result is `None` or whose packed weight equals the hand-rolled sum. The published sibling selector `.missing + .card` is outside that corpus. On that input the candidate JSON changes, so the fixtures do not show the substitution is behavior-preserving.
