# Registered button and link plans

`control.action` and `navigation.destination` go through `compile().extract()` and `.lower()`. The card paints `plan.operation` and `plan.fields`. Source, captions, and platform residuals are recorded and are not paint inputs.

The finished [web-action-link](../web-action-link/) pilot is unchanged. It still has no import of the platform style registry.

A plan-only edit flips `fields.enabled` or swaps `fields.destination`. The source object and the model bytes stay as they were. Identical link captions stay identical, so the dispatch has to follow the destination field.

## Channels

Local broadcast calls `preventDefault` and reads `data-destination`. `history.length` and `location.href` stay put. One local pop is the back step.

Browser history is a separate page. `pushState` stores the destination while `location.href` stays on that page. Back is the `popstate` state. Length is not the back signal.

Keyboard activation is Enter and Space on a focused control, counted apart from `element.click()`.

URL change is a real same-origin navigation to the lowered destination, then `history.back()`. Declared paths are served only by this loopback process.

The anchor exposure record lists the attribute names, `href`, and `data-destination` after paint. `href` is absent unless the capture asks for it.

## Margin and provenance

Missing `href` and an unresolved physical margin are separate diagnostics. Adding `href` is a pixel arm of its own. A declaration is painted only when named-sheet provenance marks it claimed. `text-decoration` is refused.

Color provenance uses [buildNamedPlan](../../wrapper-followup/web/source-sheets.mjs). Each sheet is supplied as `{file, css}`. The winning color keeps that file. A blank or missing file stays `unknown-origin` and does not inherit `node.style`. A malformed sheet throws the PostCSS `CssSyntaxError` unchanged.

The frozen link rule is an element selector. The shared planner reports `unsupported selector or condition: a` and no margin fact. That location stays unresolved.

## Capture

`sh run.sh` runs the unit tests. `CAPTURE=1` also runs the loopback harness. `ORACLE=1` adds the frozen reference and negative documents. Both viewports are 390×844 and 1440×920. Reference repeats and candidate repeats are separate targets. Counts include the whole frame, the 360×300 crop, and nonblank pixels. Plates are the cropped contact sheets.

An unrelated card that shares node ids and captions is left unchanged.

Official counts are from `bx_aej8h4ec` at 2026-11-28T19:49:27.388Z. [evidence/host.txt](evidence/host.txt) records Chrome/151.0.7922.108 at `/usr/bin/google-chrome`, oracle on, and `errors 0`. `node -v` on that VM was v24.22.1. Channel delta is 20. `evidence/results.json` has `errors: []`. Whole-frame mismatch counts match at both widths. Reference repeats and candidate repeats are 0 on the whole frame and on the crop.

`control.action` versus the oracle, whole frame: stock 960, candidate 836, ua 836, flip 960, ua-flip 960, negative 252. The crop records candidate 836 and negative 252. Nonblank pixels: oracle and oracle-repeat and negative 955; stock, candidate, flip, ua, ua-flip, and candidate-repeat 1349. The named sheet `src/control-action.css` produced no facts. The planner diagnostic is `unsupported selector or condition: button`, so the location stays unresolved. The disabled candidate button exposes `disabled=""`, text `Save`, and a box of 55.28125×25. The plan-only flip removes `disabled` and keeps that text and box. `element.click()` is 0 while disabled and 1 after the flip. Keyboard Enter is 0 on both arms. Space is 0 while disabled and 1 after the flip. The disabled button did not take focus. The flipped button did.

`navigation.destination` versus the oracle, whole frame and crop: stock, candidate, and href are 623. href versus candidate is 0. Negative is 950. Nonblank pixels: oracle and oracle-repeat 855; stock, candidate, href, and candidate-repeat 853; negative and span-negative 782. The named sheet `src/navigation-destination.css` produced no facts. The planner diagnostic is `unsupported selector or condition: a`, and the margin is not claimed. Candidate anchors expose `data-destination` `/inbox` and `/archive`, no `href` attribute, and `href` null. Their boxes are 43.78125×19 and 59.875×19, with the second box starting where the first ends. The href arm adds `href="/inbox"` and `href="/archive"` and does not move those boxes. The exposure document URL is `about:srcdoc` because that probe reads the iframe used to materialize the card.

Local broadcast, both widths: clicks record `/inbox` then `/archive` with `href` null, then one local back to `/inbox`. `history.length` stays 2 and `location.href` stays on the candidate page. The equal-caption arm paints `Inbox` on both anchors and dispatches `/archive` then `/inbox`. Browser history `pushState` leaves `location.href` on `/history.html`. Length goes 2, 3, 4. Back is a `popstate`. After that pop, length is still 4 and the state destination is `/inbox`. Keyboard Enter and Space were sent on the focused href anchor. One click was stored, for `Inbox`, destination `/inbox`, href `/inbox`, and the page URL did not change. The record does not say which of the two keys fired. The URL channel click moves `location` to `http://127.0.0.1:<port>/inbox`. `history.back()` restores the href page. `Page.loadEventFired` for that back wait is `timeout`. Destination requests appear only on the URL channel.

The shared-id check painted the flipped button on the left card only: left `Save` enabled, right `Save` still disabled. Swapped link destinations `/archive` and `/inbox` stayed inside the painted root. The twin root kept no destination. Captions on that check are `Inbox`.

Plates: [evidence/plate-390.png](evidence/plate-390.png), [evidence/plate-1440.png](evidence/plate-1440.png). Raw frames are under [evidence/raw](evidence/raw). Source sha256 values are in `results.json`. Both width files of a stem hashed equal.
