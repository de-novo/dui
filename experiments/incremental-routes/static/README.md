# Route-scoped static extraction in a mounted card

This experiment applies overlays to a disposable checkout of dui 0234313be1325619abf88a34d38d9b38507963cc. The inputs are its static site and AstroPaper 217c4e3362aa481951a6e1cc8ebde4a468f1074c. Both upstream source trees are restored after each run. AstroPaper requires an existing static dist. The experiment never runs an application host or a browser inside either extractor.

## What is recalculated

The watcher indexes each screen's component and source path. For one changed, owned HTML document it runs the product's document parser and extraction with the project stylesheets, updates that file's hash, components, screen facts, edges, diagnostics and document style, and retains the rest of the v1 model. Stylesheets and the edited document's local image facts are reread on this path. A reported count of one parsed file refers to one extracted route source, not all filesystem reads.

For a directly mapped, unambiguous Astro page the watcher sends a request to a persistent Node process. It uses the pinned production adapter's source-text reconciliation, HTML parser, location calculation and child conversion functions on that route's dist HTML. It replaces the component children, source hash and affected link locations. New files, multi-file updates, unsupported source edits, absent ownership and ambiguous template matches fall back to full extraction. A worker starts on the first eligible Astro edit. The HTML markup-change guard is fixture-scoped. Broader edits, shared templates, other markup grammars and concurrent changes need further equivalence tests.

All routes remain present in memory. Both partial implementations clone the previous model before replacing the changed parts. The output is a normal versioned model and the existing watcher patch. Persistent on-disk per-route files, a complete CSS import cache and cross-process consistency are outside this trial.

## Compared implementations

- **full** uses the pinned watcher's full-project static extraction, normal graph projection and existing client invalidation.
- **route** re-extracts only the owned route and sends the regular v1 patch with its affected screens. The desktop renderer uses per-root memoization tokens. The renderer invocation count is instrumented in the actual canvas hook.
- **graph** additionally retains the server graph for a qualified static text edit when screens, edges and diagnostics are equal. The measured sources have stable markup and static link ownership. If a source location on an edge changes, the normal projection runs.
- **view** additionally preserves client archive identity when the graph is proven stable. This is a negative control: the mobile deck's old comparator can then skip a changed model even though the server has already published it.
- **deck** adds a mobile comparator that includes the component's render token. The stable archive can then coexist with invalidation of an affected mounted card.

## Measurement

One Boat VM ran Linux 6.8.0 x86_64, four vCPUs, 7.8 GiB RAM, Node 24.22.1 and headless Chrome 151.0.7922.108 at DPR 1. Each mode changed the same homepage heading ten times at 1440×920 and ten times at 390×844, with one width mounted at a time. The endpoint is a visible marker in the selected card followed by two animation-frame callbacks. The 66 ms count includes all attempted edits, including timeouts. P95 is nearest rank; with ten observations it is the largest successful latency. Runs with misses have a seven-second deadline, so a successful-only percentile understates all-trial tail latency.

After the timing window each run fetched the watcher's full snapshot at the observed revision. The SHA-256 digests cover the complete serialized v1 model and complete published graph. Each candidate edit is matched with its corresponding independent forced-full edit. An identical model digest alone does not imply that a user saw the update. The browser also checked visibility and recorded actual renderer calls.

See [raw evidence and timing summaries](evidence/summary.json), [desktop comparison](evidence/mounted-1440.png) and [mobile comparison](evidence/mounted-390.png). The screenshot sheets compare the full and server-graph variants after the last save.

## Results

Each cell gives median / p95 save-to-second-frame milliseconds and the count at or under 66 ms. A missed marker contributes a failure to the count. For a mode with any misses the table gives the number observed instead of a misleading successful-only p95.

| Project | Viewport | full | route | graph | view | deck |
|---|---:|---:|---:|---:|---:|---:|
| astro-paper | 1440 | 865.5 / 2033.5 (0/10) | 710.0 / 1916.9 (0/10) | 397.4 / 1589.8 (0/10) | 409.3 / 1972.2 (0/10) | 348.2 / 2339.4 (0/10) |
| astro-paper | 390 | 447.9 / 566.0 (0/10) | 79.6 / 106.4 (0/10) | 53.9 / 86.8 (8/10) | 1/10 visible; 0/10 ≤66 | 52.1 / 102.0 (9/10) |
| dui-site | 1440 | 214.5 / 1103.1 (0/10) | 150.1 / 1206.9 (0/10) | 177.3 / 1408.2 (0/10) | 195.7 / 1006.7 (0/10) | 167.5 / 1099.7 (0/10) |
| dui-site | 390 | 127.5 / 150.3 (0/10) | 94.9 / 116.8 (0/10) | 86.2 / 116.8 (0/10) | 1/10 visible; 0/10 ≤66 | 87.0 / 139.7 (1/10) |

Every completed edit had full model and graph digests equal to its forced-full counterpart, including all 40 edits in the corrected deck variant. Desktop full refresh invoked the actual renderer 45 times per Astro edit and five times per HTML edit. The deck variant invoked it once per edit on both projects at both widths. The stable-archive control still published the correct model while 18 of its 20 mobile markers failed to appear. Preserving screen identity is safe here only with the corresponding mobile render-token check.

Astro desktop median extraction fell from 462.8 to 9.8 ms, while end-to-end latency remained 348.2 ms. On mobile, reducing graph projection (31.3 ms median in full mode) mattered alongside narrowing extraction (367.0 to 8.6 ms). HTML desktop extraction fell from 34.9 to 18.9 ms. These figures are independent medians. The 66 ms target was reached on 10/40 deck saves, all on mobile. Cold worker startup and first-mounted saves remain included.

The SHA-256 of the release binary for full, route, graph and view was `1d275623a3a12970eb9ae02cbe5c05134fb619b506ee1c47bc3149084877f0bf`. After adding the mobile comparator it was `15149947c5738f16f85a3fce37486b3fe4a6566ada692ae10657f9aab1a65e21`.

## Reproduction

Use a disposable Linux workspace `W` containing the public upstream product at `W/checkout`, this research checkout at `W/research`, and fixtures at `W/fixtures/dui-site` and `W/fixtures/astro-paper`. Copy the static site from the pinned product's site directory. In AstroPaper, install with pnpm and build its dist using `pnpm exec astro build`. Install the product's locked npm dependencies in checkout and checkout/apps/canvas. Install Playwright Core 1.65.1 in W, provide Chrome at /usr/bin/google-chrome, and install Python Pillow.

Copy this directory to W/static. Apply the overlays below to the scratch product, with each overlay applied only once.

```sh
cd "$W"
python3 static/install.py checkout
python3 static/graph.py checkout
python3 static/view.py checkout
python3 research/experiments/model-efficiency/trace/instrument.py checkout
python3 research/experiments/incremental-routes/tsx/card-cache.py checkout
(cd checkout && cargo build -p dui --release --locked)
for app in dui-site astro-paper; do
  python3 static/run.py . "$app" full --label=-audit-control
  python3 static/run.py . "$app" shard --label=-audit-route
  DUI_STATIC_GRAPH=1 python3 static/run.py . "$app" shard --label=-audit-graph
  DUI_STATIC_GRAPH=1 DUI_STATIC_GRAPH_VIEW=1 python3 static/run.py . "$app" shard --label=-audit-view
done
python3 research/experiments/incremental-routes/tsx/mobile-view.py checkout
(cd checkout && cargo build -p dui --release --locked)
for app in dui-site astro-paper; do
  DUI_STATIC_GRAPH=1 DUI_STATIC_GRAPH_VIEW=1 python3 static/run.py . "$app" shard --label=-audit-deck
done
python3 static/score.py artifacts static/evidence
```

Use ordinary JSON for the interface. Neither the code nor the evidence requires a schema migration.
