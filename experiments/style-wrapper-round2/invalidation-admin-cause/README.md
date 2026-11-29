# Why the shadcn-admin watcher drops four diagnostics

The paired-save run on `bx_8n7e9nby` compared a fresh `dui map` with the watcher snapshot after one text edit of `src/features/errors/forbidden.tsx`. On every shadcn-admin sample the fresh model had 20 diagnostics and the watcher had 16. The four extras were `./data/convo.json`, `./convo.json`, `./assets/dashboard-dark.png`, and `./assets/dashboard-light.png`. Nothing else in the hashed model differed. This note isolates that gap. It does not change the historical measurements or the product source.

The measured binary is the scratch release `4917d1acd5f6ddb0148f1838c898a4d2414748df5e6a7418021771e9088efc6c`, built from dui `0234313be1325619abf88a34d38d9b38507963cc` plus the lane overlay in [invalidation-paired/overlay.py](../invalidation-paired/overlay.py). That overlay replaces the invalidation set. Diagnostics stay on the extract path. The fixture is shadcn-admin `e16c87f213a5ba5e45964e9b67c792105ec74d26`.

## Cause

A text edit of an existing `.tsx` file does not count as a dependency-structure change. `dependency_structure_changed` is true only when a watched path appears or disappears, or when the changed path is `tsconfig.json` or `jsconfig.json` (`crates/dui/src/viewer/hot_reload.rs` at the pin, around the scan comparison). The single-entry watcher then calls `extract_incremental_watched` with that flag still false.

`extract_incremental_watched` passes the flag through as `refresh_imports`. In `load_inner`, `scan_imports` runs only when `refresh_imports || !reused_parse` (`crates/dui-lang-typescript/src/syntax.rs`, the gate after the parse-error push). The text edit reparses `forbidden.tsx` and reuses the other 207 files. Those reused files skip `scan_imports`.

`unresolved-import` diagnostics are created inside `scan_imports`, and the message is the import specifier. They are appended to that extract's diagnostic list. The cached `File` keeps imports and bindings, and the next extract replays those. It has no copy of the diagnostic list. `resolve` keeps only paths whose extension is `ts`, `tsx`, or `css`, so a `.json` or `.png` import is unresolved whenever the scan runs. The four files are on disk. A full scan, including the watcher after the structure refresh below, reports the same four records. The text-edit extract reuses the files that contain them and skips their import scan.

The four records are:

| Code | Message | Location |
|---|---|---|
| `unresolved-import` | `./data/convo.json` | `src/features/chats/index.tsx:31` |
| `unresolved-import` | `./convo.json` | `src/features/chats/data/chat-types.ts:1` |
| `unresolved-import` | `./assets/dashboard-dark.png` | `src/features/auth/sign-in/sign-in-2.tsx:4` |
| `unresolved-import` | `./assets/dashboard-light.png` | `src/features/auth/sign-in/sign-in-2.tsx:5` |

The other 16 diagnostics are produced outside that gate, so the incremental extract still emits them:

| Code | Count | Why it survives a reused parse |
|---|---:|---|
| `parse-error` | 1 | Pushed for every loaded file, including a cache hit (`src/styles/index.css`) |
| `unsupported-stylesheet` | 1 | Rebuilt from the stylesheet pass on every extract |
| `unsupported-table-factory` | 12 | Emitted while rendering `tasks-table.tsx` and `users-table.tsx`. A render that emits diagnostics is not cached, so those files render again |
| `unsupported-font-resource` | 2 | Emitted by the font scan. A scan that adds diagnostics is not stored in the font cache, so the next extract scans again |

`dui model` and `dui map` both call `extract`, which passes `refresh_imports: true`. `tsx_map::publish` writes that model with `to_json`. On this fixture their canonical documents match each other, including the four diagnostics. The drop appears in the watcher snapshot.

## Same-input control

[control.mjs](control.mjs) ran once on `bx_8n7e9nby` against the existing release binary and the existing fixture. It did not run the ten-edit timing cohort. Canonical JSON is the historical hash input: empty arrays, empty objects, and nulls removed, then object keys sorted. The full canonical documents were compared as strings.

The unedited `dui model` stdout and the `dui map` `source-model.json` were the same 1,556,622-byte canonical document, hash `1a208fd2e6c4b660d61c85bb7fbc4796151f6f6bf97025c9d84849e56835ceb4`. The map file sha256 was `01ec99c98adb98d279a0d837b9105e5f9a75ca2359c5fb3c415591da32063fbd`, the historical archive. The watcher's first extract matched that document and stayed at revision 0, with all 20 diagnostics. Forty historical `source-model.json` files under the workloads evidence tree have that same twenty-diagnostic set. They were only read.

One replacement of `>Access Forbidden<` with `>Trace 1440 01<` made the watcher publish revision 1. It parsed only `forbidden.tsx` and reused 207 files. The fresh `dui model` and `dui map` agreed with each other and with the historical fresh hash `707a6399749af0b3d77e0a0c57a49dc944b38714e7f2206031b788e3fabb654c`. The watcher hash was the historical watcher hash `1eb4c93ebbdd52141d5f17c61af28560459b5200308444af6419eac247ef059a`. The only canonical difference was `diagnostics` length 16 versus 20. Removing diagnostics from both sides left one hash, `9f3612580190fa290edb8a0b185f7aa436cd484f381b5a0e719cc7c7b85af3fc`.

The parity intervention rewrote `tsconfig.json` with the same bytes. The watcher recorded `changedFiles: ["tsconfig.json"]`, `parsedFiles: []`, and `reusedFiles: 208`, then set `dependency_structure_changed` because the path is `tsconfig.json`. Revision 2 restored the four `unresolved-import` diagnostics. Its canonical document was byte-identical to the edited `dui model` and the edited `dui map`: 1,556,619 bytes, hash `707a6399749af0b3d77e0a0c57a49dc944b38714e7f2206031b788e3fabb654c`.

`forbidden.tsx` and `tsconfig.json` were restored to their original bytes. The control's full JSON remains on the host at `/home/user/h3-invalidation-admin-cause/evidence/result.json`. The summary copied here is [evidence/result.json](evidence/result.json).
