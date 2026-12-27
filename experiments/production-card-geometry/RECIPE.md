> Historical experiment with a retired viewer. Reproduce only at the recorded revision. Use the [current runtime contract](../../docs/en/roadmap.md) for new work.

# Production card geometry recipe (#502)

Scored crops, native references, and the border measurements are in [EVIDENCE.md](EVIDENCE.md).

Synthetic shell geometry is excluded. The shadcn-admin bytes below are the inner control graph. The scored candidate is the source model of the viewer/demo app (`apps/canvas`), which authors the picker and the displayed archive. Do not score `dui serve` of the shadcn-admin archive against the native viewer.

## Outer source model (scored candidate)

- Project: `apps/canvas`
- Entry: `src/preview.tsx` (module bootstrap around the `createRoot` call)
- Command on production main, with no app-specific patch:

```
dui map apps/canvas --entry src/preview.tsx
```

The static-data owner reads a project-local manifest at `apps/canvas/archive/runs.json` (not `{project}/runs.json`). `apps/canvas/index.html` has no `dui-static-archive` meta, so `runsIndexUrl()` is `/archive/runs.json` and that pass strips the leading slash. A meta value of `./archive` is the same file. That pass is not in main `3b2f54fd`. Putting the pinned bytes at `apps/canvas/archive/runs.json` is their compile input. This geometry run records whether main's source model actually mounts the picker. Empty or incomplete scanned content stays empty when that is what the extractor attached. Runtime fetch is not executed to fill it.

Ordinary source mapping and direct-bare mapping were measured separately and not overlaid with a route or fixture. `apps/canvas/src` has one top-level TSX file, so both of these resolve that file without `--entry`:

```
dui map apps/canvas
cd apps/canvas && dui map
```

On main `3b2f54fd` both exited 0 with `sourceEntry` `src/preview.tsx` and the same graph and source-model hashes as the pinned `--entry src/preview.tsx` run below. Screens are `route:/` (Viewer), `route:/?view=diff` (CaptureDiffView), and `route:/?view=model` (ModelView). The mounted card is unresolved placeholder content. A 1:1 crop of that card can be scored numerically and does not pass semantics.

Pinned `--entry` run, not regenerated:

- run `0001795893139455-8GbmjE`
- graph sha256 `533d6d09f1d6e930577f8b19a7bb64b63af4171426dfa836bf3723cdb0338699` (4508 bytes)
- source-model sha256 `200bc90221010dff2b22a1ba20f6c47573679f03a9b4fee91f5787edadd3c82a` (2144802 bytes)
- serve run key `86625539c3ff3c877f18b8556e7d598bbb60f3f3ee1799d85051dc5feded5c46`

## Logical size capture

Public URL `width` and `height` set the model viewport (`selection.height` → `modelHeight` / `viewportHeight`). `view=overview` keeps the screen selected and the inspector closed. The host Chrome window is larger than the card. Mobile emulation stays off for the parity rows so a 390 model still uses the React Flow map. Zoom with the product control `Zoom to 1:1 actual capture size`. Crop the mounted `.approximate-model-content` rect at device pixel ratio 1 and clip scale 1. Do not inject CSS, add a synthetic frame, or resize the PNG.

```
?run=<key>&screen=route%3A%2F&view=overview&width=1440&height=920
?run=<key>&screen=route%3A%2F&view=overview&width=390&height=844
```

Stock `.screen-card.selected { border-width: 2px }` is a 1:1 defect on the expanded model frame: content scale 0.998611 (1438×918.72) at 1440×920 and 0.994872 (388×839.67) at 390×844, with flow scale 1. `.screen-card.selected:has(.model-frame-shell)` keeps the 1px border those metrics reserve, and both model rects are then exactly 1440×920 and 390×844 at scale 1. Other selected cards keep the 2px width. The shadow ring stays. The small-card 10px horizontal chrome in `nodeMetrics` is unchanged. Primary controls stay visible.

The 390×844 mobile deck is a separate UX diagnostic, not parity. It has no 1:1 control. With the inspector closed the model is still scaled to about 0.899519 and the bottom extends past the deck. The deck selected border is already 1px, and that screenshot did not change when the map border changed.

The model shadow has no `@media` rules. On a large host, `matchMedia` stays desktop while the 390 model viewport is mobile. An exact 390×844 viewer matches the model viewport queries. Host `matchMedia("(max-width: 768px)")` is what chooses the deck.

Visibility samples use the #509 observer from commit `44e69f0` at measurement time only. `readableTarget` null would be unknown until the crop confirms paint. On these frames the laid-out placeholder labels were readable, and the closed locale strings had no line boxes.

## Inner control archive

Both workers keep these bytes. Do not regenerate the graph.

## Pins

- dui production main: `3b2f54fd7007e5069e5b13945271a052dddc6c0a`
- runs.json sha256: `6d75a466274a05ead2320955bccf80a4df6f3567a11c649f51518b87f90916e3`
- selected graph sha256: `39e6177c6755d9c1e0b78aaa0f4678a372d437660bfdf6dc9ae77ff21a240cf7`
- audit sha256: `f1393c1b2e74b5c08a672e1f6606e238dada4f497d93ad1fc0f8f4720d6b2126`
- static run key: `shadcn-admin` (index 0 of runs.json)
- screen id: `route:/`
- path: `/`
- graph cell widths: 375 and 1280
- browser frames: 1440×920 and 390×844

## Immutable URLs

- `https://dui.sh/demo/archive/runs.json`
- `https://dui.sh/demo/archive/shadcn-admin/graph.json`
- `https://dui.sh/demo/archive/shadcn-admin/audit.json`
- cell PNGs named by that graph, in the same directory

Verify sha256 before `dui serve`. Refuse a mismatch.

## Map (static-data owner)

Copy the verified `runs.json` bytes to `apps/canvas/archive/runs.json`. Then, from main `3b2f54fd` plus that compile change:

```
dui map apps/canvas --entry src/preview.tsx
```

The modeled default row key stays `shadcn-admin`. The static asset sha256 stays `6d75a466274a05ead2320955bccf80a4df6f3567a11c649f51518b87f90916e3`. A `URLSearchParams` read stays a separate query slot. Do not map satnaing/shadcn-admin into a replacement graph. Do not edit card metrics.

## Serve (inner control only)

One directory containing the verified `graph.json`, `audit.json`, and the cell PNGs:

```
dui serve <dir>
```

`dui serve` does not open a browser. With one directory, the viewer run key is the sha256 of the canonical path, not the static key `shadcn-admin`.

Select only through the product URL and controls:

- 1440×920 browser: `?screen=route%3A%2F&width=1280`, then the 1:1 control (aria-label "Zoom to 1:1 actual capture size", key `0`)
- 390×844 browser: `?screen=route%3A%2F&width=375` (mobile deck)

No CSS or HTML rewrite, reparent, screenshot resize, or hidden product UI. A larger browser is allowed only when the source card itself is exactly 1440×920 or 390×844. Native repeat captures of dui.sh already live in `/Users/denovo/.t3/handoff/dui-502-demo-ref/` and are not repeated here.

Geometry owns card and chrome sizing. Static data owns manifest linkage and does not edit `layout.ts`, `preview.css` card metrics, or React Flow transforms.
