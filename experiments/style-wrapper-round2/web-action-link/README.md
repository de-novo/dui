# Action and destination replay

This pilot paints a separate field object for the frozen button and link models. The button and link drawers bypassed the shared registry. Construction uses typed label, enabled, destination, and argument facts, the oracle measurement frame, one physical margin recovered from unresolved declaration text, and a user-agent underline when the author did not set `text-decoration`. Unsupported facts are explicit losses. No selector, path, or fixture-name whitelist is used to paint. Anchors carry `data-destination` and never `href`, so they stay inert outside the test frame. Destinations are resolved only by the local harness. A declared path produced no network request.

Official numbers are from `bx_aej8h4ec`, Chrome/151.0.7922.108, Node v24.22.1. Viewports 390×844 and 1440×920. Channel delta 20. Whole-frame counts are identical at both widths. Chrome repeat and neutral repeat are 0. `results.json` records `errors: []`. Screenshots are taken before the click, so the focus ring is not in the pixel count. No computed style was read while building the HTML.

Raw record: [results.json](evidence/results.json). Geometry and transcripts: [observations.json](evidence/observations.json).

## Button

Authored facts: label `Save`, enabled `false`, action absent. Losses: `action-not-authored`, `selector-unresolved` (`tight`). Nothing was recovered from unresolved style text. The stock document contributes `button{font:inherit}`, read from the drawn card and applied only in the inherit cells.

| Arm | Box | Font | disabled | Clicks | Mismatch vs Chrome |
|---|---|---|---|---:|---:|
| Chrome, repeat | 46.390625×21 | 13.3333px Arial | true | 0 | 0 |
| Neutral, repeat, ua-disabled | 46.390625×21 | 13.3333px Arial | true | 0 | 0 |
| Negative, ua-enabled | 46.390625×21 | 13.3333px Arial | false | 1 | 252 |
| Inherit-disabled | 55.28125×25 | 16px system-ui | true | 0 | 836 |
| Stock, inherit-enabled | 55.28125×25 | 16px system-ui | false | 1 | 960 |

`ua-enabled` versus the negative twin is 0. `inherit-enabled` versus stock is 0. Neutral versus `ua-disabled` is 0. Computed color `rgb(255, 255, 255)`, background `rgb(146, 28, 54)`, and opacity `1` match on every arm. `CSS.supports` recorded no disagreement. Nonblank pixels: Chrome, neutral, negative, and both user-agent cells 955; stock and both inherit cells 1349.

The 2×2 is font against the disabled attribute. User-agent font plus the disabled attribute matches Chrome at 0. Removing only the attribute, at that same 46.390625×21 box, leaves 252 pixels and makes the click fire. `button{font:inherit}` with the attribute present is 836. Inherit plus the omitted attribute is the stock card: 960 pixels, and the click fires. Cause code `activation-follows-disabled-attribute`; stock clicks are 1. The disabled paint is not a fixed overlay: the same attribute on the larger inherited box is 836 pixels, not 252.

## Links

Authored destinations `/inbox` and `/archive`. Arguments are absent (`arguments-not-authored` on both anchors). Both unresolved `marginStart` and `marginEnd` cite `margin-right: 12px;`. The replay applies `margin-right: 12px` once per anchor.

| Arm | First | Second x | margin-right | href | data-destination | Mismatch vs Chrome |
|---|---|---:|---|---|---|---:|
| Chrome | Inbox 43.78125×19 | 55.78125 | 12px | `/inbox`, `/archive` | absent | 0 |
| Neutral | Inbox 43.78125×19 | 55.78125 | 12px | null | `/inbox`, `/archive` | 0 |
| Stock | Inbox 43.78125×19 | 43.78125 | 0px | null | absent | 623 |
| Negative | no anchors (spans) |  |  |  |  | 950 |

Color `rgb(29, 78, 137)`, 16px system-ui, underline, and display `inline-block` match on Chrome, stock, and neutral. Nonblank: Chrome and neutral 855, stock 853, negative 782. The negative twin replaces the anchors with spans, so its probe is empty and its mismatch is 950.

Stock is 623 because the second anchor starts at 43.78125 instead of 55.78125. Neutral recovers the physical margin and the whole-frame count is 0. The href is still absent. No residual pixel remains, including the earlier boundary sample at (43, 14).

### Three channels

Visual agreement is the 0-pixel neutral count above. It does not follow the caption.

Local simulation, both widths, inside the srcdoc frame. Listeners call `preventDefault` and push `data-destination`. One harness pop is the back action. `history.length` stays 2 on the top window and on the frame. Authored captions dispatch Inbox → `/inbox`, then Archive → `/archive`, then back to `/inbox`. Equal captions are both `Same` and dispatch the same two destinations in that order (`captionsEqualDestinationsDiffer`). `href` is null on every dispatch. The only resource entry is the harness `bundle.js`. No requested URL has a declared destination pathname.

Actual browser history is a separate loopback page, `/history.html`, not the srcdoc. `history.pushState` records each declared destination while `location.href` stays on that page. Length goes 2 → 3 (`/inbox`) → 4 (`/archive`). `history.back()` fires `popstate` within 1s. Length stays 4. `history.state` returns to `/inbox`. The href stays `http://127.0.0.1:<port>/history.html`. That length is not the back signal; the popstate state is.

## Provenance

Supplied sheets, source order `early.css` then `late.css`: `.probe { color: #111111 }` then `.probe { color: #222222 }`. The winning declaration is `#222222`.

| `node.style` order | Existing wrapper file | Neutral |
|---|---|---|
| early.css, late.css | early.css, value `#222222` | located, file late.css |
| late.css, early.css | late.css, value `#222222` | located, file late.css |
| node.style cites late.css, supplied sheet is other.css | late.css, value `#222222` | `unknown-origin`: no supplied stylesheet contains the winning declaration |

The wrapper stamps the first `node.style` entry whose file ends in `.css`. Neutral parses the supplied sheets, lets `!important` then source order decide, and ignores `node.style` order. An `!important` `#111111` in the earlier sheet beats the later `#222222` (unit test).

## Captures

Plates crop 360×300 for display. Counts above are the whole frame. Columns on the width plates are Chrome, stock, neutral, repeat, negative, and the diff. The button plates are the 2×2.

- [plate-390.png](evidence/plate-390.png)
- [plate-1440.png](evidence/plate-1440.png)
- [plate-button-390.png](evidence/plate-button-390.png)
- [plate-button-1440.png](evidence/plate-button-1440.png)

Per-arm frames are in [evidence/raw](evidence/raw).

## Run

From this directory, `sh run.sh` runs the unit tests and then the loopback harness. Chrome is `CHROME` or `/usr/bin/google-chrome`. The harness binds `127.0.0.1` only. These Linux counts were copied off the VM before it stopped. The VM `bx_aej8h4ec` is stopped, the stop was not forced, and the newest completed snapshot is `b24cda44-fffa-4846-9737-76d1a6d8ddd3` (2026-11-28T19:22:06Z).

The two-sheet provenance control can also be recomputed with the [PostCSS-backed named-sheet planner](../../wrapper-followup/web/source-sheets.mjs). Its input identifies each archive stylesheet separately. The frozen frames and the original recorded provenance are retained in the results.

Run `experiments/style-wrapper-round2/web-action-link/run.sh` from the checkout with Linux Chrome available. The harness rebuilds the card from the tracked TypeScript and locked esbuild/ajv dependencies, and records the resulting bundle digest.
