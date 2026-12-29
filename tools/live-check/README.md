English | [简体中文](README.zh-CN.md) | [한국어](README.ko.md)

# Adding an expectation

Each of the 18 lines has its own file in `src/seen/`. For example, replace the stub in
`line_06.rs` to implement line 6. Keep helpers and tests for that line in the same file.
All 18 files are registered. No list or shared module needs editing.

1. In `check`, use `check.plan` for the app and `check.baseline(&screens)?` for an exact starting frame. Use `Saved` to restore a file on exit. Save only in the disposable app copy.
2. Start `Trace::new(&frame, now()?)` before writing. Use `check.read(&mut trace)?` to observe every paint and `check.changed` for an exact picture with matching content. A server number or a duration alone proves nothing.
3. Record contradicted clauses in `check.verdict.wrong`, untested ones in `missing` and evidence in `details`. Return an error for unavailable evidence. Use `times` for five release samples under the plan's load limit. Test a case that must fail.
4. Run the selected line from the repo root with the release CLI and viewer built. Set `DUI_CHROMIUM` to the headless shell and `DUI_GPUI_WEB_DIR` to the absolute viewer build directory.

```sh
cargo test --locked -p dui-live-check
cargo run --locked --release -p dui-live-check -- tools/live-check/plans/shadcn-admin.json --dui target/release/dui --app "$APP" --seen 6
```

Omit the line numbers for all 18. Exit 1 includes incomplete checks. Without `--seen` the tool checks server delivery only.

## Check a save and repair

Run the following command with the same environment and a local shadcn-admin checkout with its dependencies installed.

```sh
target/release/dui-live-check tools/live-check/plans/shadcn-admin.json --dui target/release/dui --app "$APP" --seen --saves
```

Each size (390×844 and 1440×920) gets a separate disposable copy. The check saves a unique title, introduces a syntax error and requires a visible failure with the previous picture retained before saving a different title. It compares each exact GPUI paint with the numbered model and rejects the other title, missing or extra paints and transient blanks. This checks viewer reports and model content. It does not compare pixels or judge latency. Use numbered checks separately for shared edits, reloads and bursts.
