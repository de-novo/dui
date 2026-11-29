# Import-diagnostic replay on pinned shadcn-admin

Measured 2026-11-29 on `bx_8n7e9nby`. The product pin is `0234313be1325619abf88a34d38d9b38507963cc`. The fixture is shadcn-admin `e16c87f213a5ba5e45964e9b67c792105ec74d26`, copied into a scratch archive. The two binaries used the same invalidation policy. This experiment measured model agreement.

The stock arm is the existing release `4917d1acd5f6ddb0148f1838c898a4d2414748df5e6a7418021771e9088efc6c`. Its invalidation overlay is `select_invalidation` in `hot_reload.rs` (`068fd19c80c03d6b9eab896db777e34e403b5c0e88c4084298155ca7cd44e6df`). The replay arm applies [patch.py](patch.py) only to `crates/dui-lang-typescript/src/syntax.rs` in that checkout, then builds `/home/user/h3-invalidation-import-replay/replay-dui` (`f540b5cfe109649c6c684f24b2f067a198076c211251379e9e4104fb67415431`). Resolution still accepts `ts`, `tsx`, and `css`. Both arms serve with `DUI_INVALIDATION_LANE=full`. After the replay build, `syntax.rs` and the release binary were restored to those pre-run hashes. The shared fixture's `forbidden.tsx` and `tsconfig.json` hashes were unchanged.

The patch stores each file's import-scan diagnostics on the parse-cache entry. A reused parse replays that list only when the watcher did not mark resolution inputs changed. A scan replaces the stored list and does not also append it.

Canonical hashes drop nulls and empty containers, then sort object keys. Array order stays. [evidence/result.json](evidence/result.json) is the summary. The ordered diagnostic lists are in [evidence/stock.json](evidence/stock.json) and [evidence/replay.json](evidence/replay.json). No phase failed.

## Title edit

`src/features/errors/forbidden.tsx` changed `>Access Forbidden<` to `>Trace 1440 01<`. Both arms parsed that file and reused 207. `dui model` stayed on the recorded fresh hash `707a6399749af0b3d77e0a0c57a49dc944b38714e7f2206031b788e3fabb654c`.

| Arm | Watcher vs fresh | Diagnostics | Watcher hash |
|---|---|---:|---|
| Stock | differ | 16 vs 20 | `1eb4c93ebbdd52141d5f17c61af28560459b5200308444af6419eac247ef059a` |
| Replay | identical | 20 vs 20 | `707a6399749af0b3d77e0a0c57a49dc944b38714e7f2206031b788e3fabb654c` |

The replayed list matches the fresh list, including the four records at `src/features/chats/index.tsx:31`, `src/features/chats/data/chat-types.ts:1`, and `src/features/auth/sign-in/sign-in-2.tsx:4` and `:5`. A second edit to `>Trace 1440 02<` kept the same reuse counts. Replay matched fresh at `f46ad91ef1d83b8834aff09b2cfb091288ee45b1f850b3818f9ba41012db6322`. Stock stayed at 16 versus 20. Restoring the original title returned the replay watcher to the base hash `1a208fd2e6c4b660d61c85bb7fbc4796151f6f6bf97025c9d84849e56835ceb4`. The stock watcher remained at 16 until a later structure change.

## Negative control

The same watcher then gained `import "./import-replay-absent"` at `src/features/errors/forbidden.tsx:1:8`. The target file did not exist. Replay matched fresh with 21 diagnostics and that message once. Stock had 17 versus 21: the reparsed file emitted the new diagnostic, and the four reused-file diagnostics stayed absent. Neither arm duplicated a diagnostic.

Creating `src/features/errors/import-replay-absent.tsx` with `export {};` resolved the import. Both arms parsed that new file, reused 208, and published the same canonical document `c6cd3ac3171e26a1fad03ecf99901414ccfd2681239d12cf14144473c3634970`. The new message was gone, the four asset and JSON diagnostics were present once at the same locations, and no diagnostic record was repeated. Removing the import returned the replay watcher to the base hash. Deleting the extra file made the stock watcher scan again and return to that same base hash.

## Reproduction

On the prepared host, run `sh drive.sh` with a fresh output directory in `ROOT`. The recorded run used `$ROOT/fixture`. The published driver gives each run a new fixture directory and enables backup restoration only after both pinned files have been copied. The two raw arm files retain the ordered diagnostic lists and the canonical hashes at each step.

## Host

Resume at 2026-11-29T23:21:09Z used `--no-env` and a 2700-second TTL. `nextStartDollars` was 0. Included hours remaining were 295.87, above the 55.56 floor. Start counts before the resume were 0/6/19. Inbound stayed boat-only, and `url` stayed null. Stop `stop_e6ea157d4e873d48` completed unforced at 2026-11-29T23:25:05.814Z. Snapshot status completed, verified at 2026-11-29T23:25:05.706Z. `bx_b2433yv3` was not used. The host record is [evidence/host.json](evidence/host.json).
