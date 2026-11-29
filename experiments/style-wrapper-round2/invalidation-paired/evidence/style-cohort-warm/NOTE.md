# Fresh dui-site style controls

Measured on Boat `bx_8n7e9nby` (`dui-render-web`), inbound boat-only, `--no-env --ttl 1800`. Resume logged `2026-11-29T20:46:57Z`. Guest hostname `box-node-dc32ac1c9164536c`. Chrome `151.0.7922.108`. Playwright Core `1.65.1`. Node `v24.22.1`. The release binary stayed `4917d1acd5f6ddb0148f1838c898a4d2414748df5e6a7418021771e9088efc6c`. `boat scp` returned `inbound_closed`. Files moved with `boat exec`. Scratch was `/home/user/h3-style-cohort-warm`. The historical paired and workload trees were not written. The site files were restored to their pre-run bytes. Donor `/home/user/dui` stayed `cde937da2b68b1daffec3ec8e834ea3d30c98aef`.

The runner, scorer, drive config, and four probes are the current repaired copies. Script SHA-256 values: `run.mjs` `2d05c2bce947dc432968f8d236e940d740cd3f3c74e1db393d1cf0e6c24235af`, `score.py` `ebe20e14da850cccb53e0178455aee20992ac6ed91fbb323f93ee1b8251ecc13`, `probes.json` `55d88bb43416fd66946f59a70e5bfeb346a54ad2b8abed53af541c4f1328ec71`. The headless probe self-test passed, including computed-color normalization to `rgb(180, 35, 24)`. Commands are in [commands/style-drive.sh](commands/style-drive.sh). Model dumps stayed on the VM.

The fresh base model matches the historical dui-site identity: canonical hash `0b5c4acee4fe07d1a4c4ec34787b904810367becc12b34f63286d003d0d19a0d`, 4,246,536 bytes. `modelAgrees` is true on all 24 samples. No paint clock was measured. Each group is 0/4 within 66 ms. Warm median and p95 are null because `warmN` is 0. The first sample in each group is a color miss.

| Probe | Samples | Clock | What the DOM showed |
|---|---:|---|---|
| local-style | 6 | miss, `totalMs` null | Home heading computed color `rgb(180, 35, 24)` |
| inherited-style | 6 | miss, `totalMs` null | Four headings computed color `rgb(29, 78, 216)` |
| shared-file | 6 | miss, `totalMs` null | Four headings computed color `rgb(180, 35, 24)` |
| unrelated | 6 | unmeasured, `totalMs` null | Examples heading text contains the sentinel. `homeStable` true. `targetChanged` false |

The color miss is the repaired paint test. `readCards` saw the sentinel computed color, and the 7 second probe still finished as `miss`. On the restored layout, the center of every in-view `h1` hits `DIV.approximate-model-frame` in the document and a `DIV` in the shadow root. That inner node is not the heading and is not inside it, so `paintedNode` never passes. The same shadow hit rejects the examples sentinel at 1440 even though that heading is inside the viewport. At 390 the examples heading center is below the viewport (`y` 1356, 2269, and 3211), so the unrelated target cannot pass the hit test there either. Historical inherited and shared durations were left as they were. These rows do not replace them. Geometry is in [geometry.json](geometry.json).

No render call repeated, and no sample rendered fewer components than its server `affectedComponents` list. Against the server request, the only extra calls were in route and neutral `unrelated` at 1440: the server named `examples.html#document` and `examples.html#dialog-manifest-dialog`, and the page also called `index.html#document`, `architecture.html#document`, and `cli.html#document`. At 390 those two lanes called exactly the two examples components. Against the independent full-control card changes, both selective lanes also called five roots for four changed cards on inherited color at both widths. Selective local calls were only `index.html#document`. Stylesheet edits and the full lane called all five, matching `route-css-global`, `neutral-opaque-stylesheet`, and `full-every-card`.

All 16 scored pairs have `speedClaimReason` `not-measured` and `speedClaimAllowed` false. `mappingKnown` is false in the summary because the scorer stops before the map check when the clock is missing. The samples still record five `{card, renderer}` pairs from the frozen model. At 1440 the mounted card ids use the model `route` (`/`). At 390 they use the stored screen `id` (`route:/`). Those two fields differ on every verified screen. The exported map keeps both.

## Frozen route and component pairs

[route-component-map.json](route-component-map.json) has only `id`, `route`, and `component`. File hashes were computed on the VM from the historical model files. Copies with the same hash agreed.

| Workload | Copies | Pairs | Verified archive | Check |
|---|---:|---:|---|---|
| dui-site | 12 | 5 | file `a34ba41038ff459f0c8ddbe68e48b938c9f456898bb43ec9daf626bb416e5b16` | Canonical hash and 4,246,536 bytes match the historical record. The file hash also matches the pre-edit archive recorded in the [input inventory](../../../invalidation-inputs/README.md). |
| astro-paper | 5 | 45 | `714e13842cacb8b25fe7b2a5a55c8274ce6047e10c70ee1cac0663f84dae55bc` | File hash agrees. Stripped canonical hash agrees with `f5f3abfd…`. |
| shadcn-admin | 6 | 29 | `01ec99c98adb98d279a0d837b9105e5f9a75ca2359c5fb3c415591da32063fbd` | File hash agrees. Stripped canonical hash agrees with `1a208fd2…`. The no-strip hash does not, because the recorded base hash strips empty values. |
| shadcn-store | 4 | 32 | `c808f2435d4162e36e873f152f2bfae33b906a8e3e8c4fd7d76df299e781281a` | File hash agrees. Stripped canonical hash agrees with `01a52e7b…`. |

Unforced stop `stop_22faac422c0ada74` completed `2026-11-29T20:57:51.615Z`. `state=stopped` at `2026-11-29T20:57:51.502Z`. `lastSnapshotStatus=completed`, verified `2026-11-29T20:57:51.424Z`. `url` is null. Inbound stayed boat-only. No sandbox was left running.
