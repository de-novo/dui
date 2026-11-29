# Paired invalidation run

Same extractor and renderer, three invalidation lanes, on one host. The lanes are `full` (every mounted card), `route` (the pinned file closure, CSS edits global), and `neutral` (changed component facts, inherited descendants when a style declaration changed, and shared importers). A stylesheet edit stays conservative: schema v1 does not name the consuming card.

The route lane is that pinned policy. It is not a replay of the later shard extractor in `experiments/incremental-routes`. Historical 45/80 numbers are a different binary and are not the other arm of this pair.

Text edits are the original ten non-stacked replacements of the dui.sh heading at 1440×920 and 390×844. Style controls are a separate population: local inline color, inherited `body` color, shared `--fg`, and an unrelated examples-page edit. The clock is the synchronous write return through the second animation frame after the selected card shows the marker or the sentinel color. A fresh `dui map` hash is compared after that window. Hash agreement alone is not the behavior result.

`drive.sh` is the VM entry. It does not build and it does not touch a donor checkout.

## First workload

The dui-site heading supplied 20 paired edits, ten per viewport, each measured in three lanes. The observer saw the changed marker and the watcher model matched a fresh extraction on all 60 attempts. Full invalidation redrew five mounted cards. Route and neutral each redrew the home card and still parsed five files.

| Viewport | Full ≤66 ms | Route ≤66 ms | Neutral ≤66 ms |
|---|---:|---:|---:|
| 1440×920 | 0/10 | 0/10 | 0/10 |
| 390×844 | 2/10 | 4/10 | 5/10 |

The mobile threshold counts differ by one between route and neutral even though both rendered the same card. The experiment supplies no evidence of a smaller neutral redraw set on these text edits. The [per-save measurements](evidence/text/) and [host record](evidence/HOST.md) identify the binary and workload.

In the separate style controls, a local color edit reached the expected computed color but the observer expected hexadecimal text, so its duration is missing. Both policies redrew every card on a stylesheet edit. An edit to the examples page changed two cards, but route and neutral each redrew all five at 1440. The initial scorer compares changed card IDs and can miss those extra calls. Its per-sample speed flag is insufficient evidence of correct invalidation. [Raw style runs](evidence/style/)

On the inherited-color control, full rendering found four changed cards, while the selective lanes requested and rendered all five. A comparison between server requests and renderer calls therefore agrees even with one unnecessary redraw. To score selective rendering, use the changed cards from the full control and map their card IDs to renderer root IDs independently. The historical local-color and unrelated controls have no recorded paint time.

## Re-scoring the original runs

The scorer now pairs samples by identity, checks the full control, and reports the first save separately from the warm median and p95. New samples record card-to-renderer identities from the frozen model. An independently verified mapping is required to compare selective calls with changed mounted cards. The original rows lack this field. Re-scoring those unchanged inputs withheld all 40 text comparisons and all 16 style comparisons from speed claims. Eight style comparisons also lack measured clocks. The runner now normalizes CSS colors in the browser and checks paint visibility at the target.

On the separate Boat verification host, 11 scoring tests and the Chrome observer probe passed. That host lacked the pinned release binary and did not produce new timings. [Verification host](evidence/style-cohort/host.json)

A [separate warm-host run](evidence/style-cohort-warm/NOTE.md) repeated all four style controls at both widths in all three lanes. All 24 models agreed. The observer recorded no paint times. The 18 color edits reached the expected computed color, but the hit test returned a shadow-tree div. The six unrelated edits changed the examples text and kept the home heading stable. At 390 the examples heading was outside the viewport.

### Meaning of the renderer counter

The [overlay](overlay.py) appends the component ID after checking that the renderer, model and component ID exist, immediately before the call to `renderer.render` in the memo callback. The hook therefore records an attempted invocation at the call site. The callback catches exceptions, and the counter has no return or paint event. Repeated IDs count as repeated attempts. A visible marker on the selected card establishes a separate observation about that card.
