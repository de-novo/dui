# Desktop column activation

Checked on Boat `bx_b2433yv3` (`dui-render-forms`, small, owner). Inbound stayed `boat-only`. `url` and `desktopUrl` stayed null. No published port and no secret was sent.

## Gate

Before resume, at 2026-11-29T19:50:17Z, create/fork/resume lines in `~/.t3/handoff/boat-starts.log` were 0 / 1 / 1 against the 8 / 45 / 150 guard. `planIncluded.vmHoursRemaining` was 297.45 of 555.56, above the 10% floor of 55.56. `nextStartDollars` was 0. `canStart` was true. The sandbox was stopped, small, inbound `boat-only`, with the previous stop `stop_be79a9eebfcdbb8a` unforced and its snapshot completed.

## Command

```
boat resume bx_b2433yv3 --no-env --ttl 1800
```

Resume was accepted at 2026-11-29T19:50:27Z and reached `ready` with TTL 1800. The start log records that resume. `boat push` and `boat scp` returned 403 `inbound_closed`, so the sources went through `PUT /sandboxes/bx_b2433yv3/files` (base64, under the 5 MiB decoded limit). The archive was 898,605 bytes and extracted to `/tmp/dui-desktop-activation`, which the snapshot does not keep.

Pinned source: git `1c1d8aa16b2f0959ca1b86abbdca46b783a06e93`, plus the working-tree activation in `experiments/platform-style-rules/` and the one link edit in `experiments/style-wrapper-round2/desktop-precedence/README.md`. The transferred inputs are the registry, `experiments/wrapper-followup`, `experiments/style-wrapper-round2` text sources (its `evidence` directories omitted; the checker skips those), `experiments/run39-rule-fixtures`, and `experiments/model-efficiency/trace`. A 417-entry manifest of file SHA-256 values and symlink targets had 0 mismatches after extract.

```
npm ci --prefix experiments/wrapper-followup/web --ignore-scripts
node --test experiments/platform-style-rules/registry.test.mjs
node --test experiments/platform-style-rules/independence-check.test.mjs
node experiments/platform-style-rules/independence-check.mjs
```

Node v24.22.1 on Linux 6.8.0-117-generic. `npm ci` added 4 packages, audited 5, and reported 0 vulnerabilities.

## Assertions

`node --test registry.test.mjs` passed 7/7. The new test, `the default registry activates desktop columns, unsupported draws, web aliases and CSS declaration boundaries`, asserts:

- `electron`, `gpui`, `gtk`, `tauri`, `winui`, and `wpf` are columns of the default `compile()` registry.
- A web read lowered to each of those six columns keeps the cell draw, or, when the draw is `unsupported`, returns no operation and `unsupported-target-operation` with that cell's loss.
- `electron` and `tauri` cells deep-equal the web cells.
- GPUI `control.edit`, `control.action`, and `navigation.destination`, and GTK `navigation.destination`, draw `unsupported`. Extracting each and lowering to its own platform withholds the operation. Lowering the same fact to web selects the web draw.
- A web `image.fit` fact whose `fit` value is `{property:'object-fit', value:'cover', important:false}` records `cssDeclarationFields: ['fit']`. Lowering to `web`, `electron`, and `tauri` keeps that object and the draw. Lowering to `gpui`, `gtk`, `winui`, and `wpf` returns no operation and `unconverted-css-declaration` for `fit` at the source location.
- The typed value `fit: 'cover'` lowers to GPUI as operation `fit-image`.
- Archived declaration objects on `css-length`, `display:grid`, and `cascade` replay on `electron` and `tauri`. WPF withholds each field and returns no operation.

`node --test independence-check.test.mjs` passed 5/5. The live inventory includes the six active JSON files and no `platforms/next/` path. The same-platform probe treats an `unsupported` draw as a diagnostic with no operation.

`node experiments/platform-style-rules/independence-check.mjs` passed 15/15. `guardOk` was true, with 0 missing files and 0 violations. Counts were 39 reusable-mapping, 8 oracle, 206 generic-fixture, and 5 timing-workload files. The injected sample was rejected in memory.

The transferred tests also asserted the absence of a staging directory. The committed tests retain the positive checks for all six active columns and allow future staged data.

## Stop

`boat stop bx_b2433yv3` requested `stop_edd88907f2df2e58` at 2026-11-29T19:53:24.240Z. It completed unforced at 2026-11-29T19:53:26.490Z. `lastSnapshotStatus` was `completed`, verified at 2026-11-29T19:53:26.417Z, after the stop request. State was `stopped`. Inbound stayed `boat-only`. Wall time from ready to stopped was about 179 seconds. `boat usage` still reports lifetime seconds since 2026-11-28T18:55:23Z, not this slice.

## Verification of the committed inputs

Boat reran the checks against commit `f7c8ae3b8c074dc4e8159d27c2e4cd5618dd3efa` on Linux 6.8.0-117-generic with Node 24.22.1 and npm 11.19.1. The first transfer omitted two tracked timing inputs, `dui-site.json` and `shadcn-admin.json` from `experiments/model-efficiency/trace/evidence/`, and the independence guard failed. After restoring both inputs, all 360 transferred files matched their commit blob IDs. The second run produced the following results.

| Command | Result |
|---|---|
| `node --test experiments/platform-style-rules/registry.test.mjs` | 7 passed |
| `node --test experiments/platform-style-rules/independence-check.test.mjs` | 5 passed |
| `node experiments/platform-style-rules/independence-check.mjs` | 15 probes passed. The inventory included 39 reusable mapping files, with zero missing files or violations. |
| `node experiments/style-wrapper-round2/checklist.mjs --evidence` | The recorded four-platform ledger agreed on all 64 cells, with 33 passes and 31 diagnosed losses. |

The ledger replay used committed evidence records. Native pixel verification for WinUI, WPF, GTK and GPUI remains open. Boat stopped normally at 20:01:58 UTC on November 29. The latest recorded snapshot completed before that stop request. The verification inputs lived under `/tmp`.
