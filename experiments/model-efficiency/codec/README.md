## Model serialization and single-edit patches

Four production v1 models came from bare `dui map PROJECT` on product revision `0234313be1325619abf88a34d38d9b38507963cc`. Pinned public inputs were [shadcn-admin](https://github.com/satnaing/shadcn-admin/tree/e16c87f213a5ba5e45964e9b67c792105ec74d26), [shadcn-store](https://github.com/shadcnstore/shadcn-dashboard-landing-template/tree/148234476980e909d85cd857f4e25ad3407c01bc), [AstroPaper](https://github.com/satnaing/astro-paper/tree/217c4e3362aa481951a6e1cc8ebde4a468f1074c) and the [dui site](https://github.com/de-novo/dui/tree/0234313be1325619abf88a34d38d9b38507963cc/site). The Astro adapter consumed the upstream static build. All measurements ran on Boat Linux x86_64. The other three inputs used clean source without app dependency installation. Each artifact is a project-level model containing multiple screens. Screen attachment and pixel fidelity require separate checks.

Compact JSON remains a suitable full-snapshot format for this Node consumer. MessagePack encoded faster in all four warm median comparisons, but its median decode took longer in all four. With gzip, MessagePack increased wire size on three projects. For repeated small text changes a retained model and a validated patch have a larger potential benefit. The benchmark generated those patches by comparing two complete, independently regenerated models; obtaining them this way still requires re-extraction, and a producer must manage base revisions and resynchronization to use them live.

### Model and wire size

| Project | Screens / components | Archive bytes (formatted JSON) | Compact JSON bytes / gzip | MessagePack bytes / gzip | Retained JS heap bytes |
|---|---|---|---|---|---|
| shadcn-admin | 29 / 290 | 3771971 | 1556814 / 163855 | 1299151 / 168715 | 10306344 |
| shadcn-store | 32 / 499 | 7581348 | 2964818 / 346155 | 2440037 / 351859 | 20441432 |
| astro-paper | 45 / 45 | 15642613 | 4860153 / 418375 | 4018784 / 422994 | 39528736 |
| dui-site | 5 / 5 | 4246536 | 1153690 / 76730 | 893748 / 75494 | 10693680 |

Only the model file is counted. Archives can separately contain font and image assets. gzip used Node zlib defaults. Retained JS heap is the change in heapUsed after loading the original archive into an otherwise fresh worker and forcing GC. RSS delta and process high-water marks are in the raw evidence. These memory measures vary with V8 allocation and garbage collection.

### Warm encode and decode, median / p95 milliseconds

| Project | UTF-8 JSON encode | UTF-8 JSON decode | MessagePack encode | MessagePack decode |
|---|---|---|---|---|
| shadcn-admin | 15.802 / 17.358 | 10.530 / 26.775 | 10.109 / 13.060 | 17.719 / 37.531 |
| shadcn-store | 23.473 / 25.957 | 20.216 / 44.260 | 20.295 / 26.001 | 32.347 / 52.709 |
| astro-paper | 35.551 / 42.213 | 21.435 / 51.063 | 29.883 / 36.089 | 39.563 / 59.676 |
| dui-site | 11.287 / 16.308 | 8.591 / 22.599 | 7.496 / 9.161 | 11.022 / 17.977 |

Node v24.22.1, three warmups and 25 measured iterations per operation, sequential apps and a fresh worker per app and mode. Encoding includes UTF-8 byte construction for JSON; decoding starts from those bytes. Both decode results were deep-compared with the exact input object. MessagePack used @msgpack/msgpack 3.1.3. These are Node client costs; the Rust publisher and mounted viewer have different costs. Background tasks on the VM may affect individual timings.

### Actual source edit and regeneration

| Project | Initial bare map ms | Edited bare map ms | Edited map peak RSS KiB | Patch ops / bytes | Diff median / p95 ms | Apply median / p95 ms |
|---|---|---|---|---|---|---|
| shadcn-admin | 1212.62 | 1088.298 | 38200 | 2 / 241 | 5.535 / 8.999 | 0.040 / 0.058 |
| shadcn-store | 5970.423 | 9993.745 | 62840 | 2 / 203 | 14.313 / 23.882 | 0.037 / 0.097 |
| astro-paper | 2927.359 | 1817.743 | 134720 | 3 / 359 | 21.419 / 22.132 | 0.050 / 0.064 |
| dui-site | 137.28 | 112.581 | 17900 | 2 / 296 | 5.619 / 6.155 | 0.052 / 0.114 |

Each edited run changed one literal in the actual source while retaining its byte length. These single-sample map timings cover process startup through archive publication. AstroPaper additionally needed 7,250.982 ms for its upstream rebuild in the edited acquisition. The warm patch microbenchmark used fast-json-patch 3.1.2 on the decoded before/after snapshots, checked application on a copy against the full edited model, and excluded fixture cloning from apply timing. No live network or patch transport, Rust incremental extraction, browser storage or frame presentation is measured here. Structural edits, layout changes and conflicting clients need independent trials.

### Reproduction

On the Linux worker use a disposable workspace, Node 24, pnpm, GNU time, Python 3 and the pinned release binary. From the product checkout install the locked dependencies at root and apps/canvas, then build the binary with `cargo build -p dui --release --locked`. Clone each upstream checkout at its link above into the matching fixture subdirectory. Copy the pinned product's site directory to fixtures/dui-site. For AstroPaper, run `pnpm install --frozen-lockfile --ignore-scripts` then `pnpm exec astro build` in its fixture directory before acquisition. Keep the two fixture applications that use TSX free of node_modules for equivalence. Acquire.py restores each edited source file and rebuilds the restored Astro dist.

```sh
npm ci --ignore-scripts --prefix codec
for app in dui-site shadcn-store shadcn-admin astro-paper; do
  python3 codec/acquire.py checkout/target/release/dui fixtures datasets "$app"
done
for app in dui-site shadcn-admin shadcn-store astro-paper; do
  node codec/bench.mjs "$app" datasets
done
```

The evidence directory contains the archive SHA-256, raw bytes, screen/component counts, before/after source edit and timings per app, plus per-codec and patch results. Generated model payloads can be rebuilt from the upstream pins. Archive paths in the acquisition files identify the disposable measurement run.
