# Web viewer architecture

English | [简体中文](../zh-CN/web-viewer.md) | [한국어](../ko/web-viewer.md)

## 1. Scope and entry points

When available, `dui expand` reports `execution.evidence.timing`. Compare `selectedMs` with `settleMs` and inspect `pendingRequests`, `scriptAnimations` and `drain` before treating a frame as final. The 8 offered times include the final deadline when all scheduled work finishes within the observation window. A capped list can still omit intermediate states. Missing resource responses and unverified animation samples remain gaps.

The desktop viewer restores recorded screen links when a saved run has only an archive graph. Model cards use the 390×844 and 1440×920 viewer presets. An image request stops counting as pending when the last image using it switches sources. Missing responses stay pending unless the selected state provides an outcome. Script reads of computed opacity can sample linear replacement tracks with explicit endpoints. The last active replacement wins. A delayed track outside its fill interval leaves an earlier active value in place. For six significant digits and exact stops the comparison follows the Chromium profile. Engine differences and unsupported effects retain `script-animation-unverified`.

The bounded worker uses [Rust rules](../../adapters/browserless-execute/rules/lib.rs) for opacity samples, deadline selection and Canvas argument checks. The Node host passes live CSSOM, clock and object identity observations through TypeScript. The embedded module requires no additional process or runtime download. To change it, install the pinned compiler and regenerate the module. CI verifies the bytes against the Rust source.

The [URL parameter rule](../../adapters/browserless-execute/rules/params.rs) selects the [Web IDL conversion](https://webidl.spec.whatwg.org/#create-sequence-from-iterable) steps for `new URLSearchParams(input)`. It checks [pair lengths](https://url.spec.whatwg.org/#urlsearchparams-initialize) after converting all entries. The [Window binding](../../adapters/browserless-execute/host/parameters.mts) keeps iterators, getters and exception objects in JavaScript. Each Window supplies its own intrinsic `TypeError`. Exceptions from the application pass through unchanged.

The host supplies converted strings and ordered pairs to the existing `whatwg-url` binding once. A getter can replace `window.String` without changing earlier values. For iterator results, the Rust rule checks `done` before requesting `value`. WebKit and Firefox followed that order in the terminal getter test. Chromium read `value` first.

An exotic `newTarget` whose prototype is a primitive still falls back to its Window's `Object.prototype` in this host and Chromium. [Web IDL](https://webidl.spec.whatwg.org/#internally-create-a-new-object-implementing-the-interface), WebKit and Firefox use that Window's interface prototype. This remains an open difference.

Run the [regression](../../crates/dui-render-browserless/tests/url_parameters.rs) and compare [`params.pair-realm`](platform-inventory.md#web-api) independently. The binding reads a custom constructor's prototype once before consuming the argument, as observed in Chromium and Firefox. WebKit can read it later. The engines also disagree on a null iterator method and cleanup after failed conversions. Window results give no evidence for dedicated workers or other APIs.

In each Window, an HTML element's [`hidden`](https://html.spec.whatwg.org/multipage/interaction.html#dom-hidden) getter returns `false` when the attribute is absent, `"until-found"` for that exact ASCII case-insensitive keyword and `true` for any other present value, including an empty attribute. Assigning the empty string removes the attribute. [`inert`](https://html.spec.whatwg.org/multipage/interaction.html#the-inert-attribute) reflects only the element's own attribute. For example, assigning `"false"` to `inert` sets an empty attribute because the string is nonempty. The [Rust rule](../../adapters/browserless-execute/rules/reflection.rs) decides the conversion and mutation. The host checks the receiver and transfers live exceptions, string conversion and custom element reactions.

Compare [`html.hidden-until-found` and `html.inert-reflection`](../../fixtures/web-api/cases.json) and run the [Window tests](../../crates/dui-render-browserless/tests/html_reflection.rs). These observations do not establish inherited inertness, focus, hit testing, accessibility, find-in-page, ancestor reveal or painting. Track those effects separately under [#2047](https://github.com/de-novo/dui/issues/2047).

When a document runs under `--execute-site-prefix`, compare each original element’s `hidden`, `inert` and `aria-hidden` states separately before and after execution. Exchanging `hidden` for `inert` invalidates the [document binding](../../crates/dui/tests/browserless_expand_cli/served_documents.rs), even if another flag stays set.

For audio or video with no source, no provider and a confirmed initial state, each read of `buffered`, `played` or `seekable` creates a new empty [TimeRanges](https://html.spec.whatwg.org/multipage/media.html#time-ranges) snapshot. For example, `video.buffered.start(0)` throws `IndexSizeError`. The [Rust rule](../../adapters/browserless-execute/rules/media.rs) checks the media facts, converts the numeric index to an unsigned long and checks the bounds of each pair. The [Window tests](../../crates/dui-render-browserless/tests/media_ranges.rs) cover argument conversion and borrowed methods. A page also finds `MediaError` with its four codes, because a player can read them while its module loads. No element has such an error: dui plays nothing.

When the timeline is unknown, inspect `missingBrowserApis` for the corresponding `HTMLMediaElement` getter. Reading that snapshot’s length or endpoints raises `NotSupportedError`. A previously acquired empty snapshot stays empty. Compare [`media.empty-buffered-start`](../../fixtures/web-api/cases.json) with the [CLI example](../../crates/dui/tests/browserless_expand_cli/media_ranges.rs). Decoding, playback and nonempty ranges still need runtime evidence.

The [IntersectionObserver constructor](https://w3c.github.io/IntersectionObserver/#initialize-new-intersection-observer) validates options before registering a target. For example, `rootMargin: '1em'` throws `SyntaxError`, while `'10% 2px'` becomes `10% 2px 10% 2px`. The [Rust rules](../../adapters/browserless-execute/rules/intersection.rs) preserve duplicate thresholds, sort them and resolve percentages against the width of the measured root. A scrollable root can use both `rootMargin` and `scrollMargin`. An unmeasured clip, missing box, positive `delay` or `trackVisibility` request leaves the corresponding check unknown. The [examples](../../crates/dui-render-browserless/tests/intersection_options.rs) cover conversion, cancellation and threshold crossings. Repeated layout and visibility over time remain open under [#1203](https://github.com/de-novo/dui/issues/1203).

When a [DOM node](https://dom.spec.whatwg.org/#node) supplies its own `nodeType`, the page still reads that property. The host reads the underlying node kind for [Rust](../../adapters/browserless-execute/rules/document.rs) when the worker inspects the mounted document, records paths, measures content and serializes the tree. For example, an element whose getter returns `"panel"` remains an element. If its callback hides shipped content without proving a new mount, the viewer keeps the labelled static result. The [built-page tests](../../crates/dui/tests/browserless_expand_cli/dom_node_identity.rs) compare the live document, serialized nodes and materialized model separately. [Worker tests](../../crates/dui-render-browserless/tests/dom_node_identity.rs) cover clones, shadow content, measurements and effects. Direct access to named form properties still needs separate verification.

The [same Rust rules](../../adapters/browserless-execute/rules/document) run in native tests and as WebAssembly in the worker. They check the original nodes in order, compare text and visibility, assign sibling positions, count mutations and decide how the page selected its route. For example, inspecting a link uses the captured address and leaves `addressReads.pathname` unchanged. Only a page read supplies that observation. The [generator](../../tools/check/examples/worker-rules.rs) produces the module and its TypeScript declarations together. Node and jsdom still run the built application and hold live objects. Removing that dependency is tracked in [#2037](https://github.com/de-novo/dui/issues/2037).

The [Rust image rules](../../adapters/browserless-execute/rules/image.rs) select a `srcset` candidate from the observed viewport, density and `sizes`. The host retains the live element and response bytes. The [CLI example](../../crates/dui/tests/browserless_expand_cli/image_selection.rs) checks the selected URL, load and error events, the expanded asset and its density-corrected dimensions. An undecidable source size, a width candidate inside a frame or a preceding `picture` source with `srcset` leaves `srcset-selection-unknown`. No candidate is fetched in that state.

A response in `network.answered` can still produce an image error. Rust reads PNG, JPEG, GIF and WebP headers and bounded SVG root attributes. A broken raster header can reject `decode()` with `EncodingError`. A readable header does not prove pixel decoding. In the [responsive image](https://html.spec.whatwg.org/multipage/images.html#selecting-an-image-source) checks, Chromium sometimes chose a different data URL from Firefox, WebKit and dui. Check `currentSrc` separately from `naturalWidth` and `naturalHeight`. The model keeps a selected candidate’s measured CSS size when copying its bytes. For a 37×23 image at 2×, dui, Chromium and WebKit reported 18×11. Firefox reported 19×12.

A running server can answer a picture from an address that names no file, such as `/_image?href=…`. dui [keeps the bytes that the page received](../../crates/dui/src/browserless_expand/served_pictures.rs) under their SHA-256 digest and draws those. It asks for nothing again and follows no address in a query. The store of these pictures and of the files of other hosts holds 512 MiB. A new file takes the place of those that were not used for the longest time, but never of one that was used within the last hour. A picture above 8 MiB is not kept, nor is one that finds no room. The element then carries the reason in `data-dui-image-not-kept`, and dui looks for a file of the project. CSS background images with such an address are not covered.

For SVG images, dui applies candidate density to absolute lengths before deriving a missing side from the `viewBox` ratio. A ratio alone fits inside 300×150 CSS pixels. With `viewBox="0 0 48 32"`, dui, Chromium and WebKit returned 225×150, while Firefox returned 300×200. An `em` length without a known font size leaves `loaded-dimensions-unknown`. Rounding and `preserveAspectRatio="none"` can still differ across engines.

The [month input](https://html.spec.whatwg.org/multipage/input.html#month-state-(type=month)) uses January 1970 as offset zero. [Rust](../../adapters/browserless-execute/rules/month.rs) converts signed month offsets across year boundaries. Writing `-1` to `valueAsNumber` selects `1969-12`. A later step and the submitted value must use that same month. Compare the [Window and frame tests](../../crates/dui-render-browserless/tests/month_value.rs) and the [built form](../../crates/dui/tests/browserless_expand_cli/month_value.rs) at 390×844 and 1440×920. Check fractional offsets and year limits separately from integer offsets.

[HTML email inputs](https://html.spec.whatwg.org/multipage/input.html#email-state-(type%3Demail)) pass UTF-16 values to Rust for line break removal, ASCII whitespace trimming and address validation. For `multiple`, the [Rust rules](../../adapters/browserless-execute/rules/email_input.rs) preserve a final comma and flag its missing address as `typeMismatch`. This follows the observed Chromium, Firefox and WebKit behavior. [Infra’s comma split](https://infra.spec.whatwg.org/#split-on-commas) ends after that separator without adding a final token. An entirely empty value remains subject to `required`.

Changing `multiple` re-sanitizes the current value without marking it as a script edit. A later `defaultValue` write still updates an untouched control and its untouched clone, regardless of the order of `type`, `value` and `multiple` in markup. This follows the [HTML input attribute change steps](https://html.spec.whatwg.org/multipage/input.html#the-input-element) and our Firefox observations. Chromium and WebKit retained the prior value in the same six orderings.

Compare [`input.email-trailing-comma`](../../fixtures/web-api/cases.json), the [live control tests](../../crates/dui-render-browserless/tests/email_input.rs) and the [executed form](../../crates/dui/tests/browserless_expand_cli/email_input.rs) at 390×844 and 1440×920. Check the stored value, the same `ValidityState` object, form validity and the entry list. Trusted editing and navigation require separate evidence.

For `new FormData(form, submitter)`, the [Rust construction rules](../../adapters/browserless-execute/rules/form_data.rs) check the submitter and guard against reentry on that form. A bubbling `formdata` event exposes the live entries. Listener edits reach the returned list. Further changes to either list stay local to that list. Constructing the object does not submit the form. [Attribute handling](../../adapters/browserless-execute/rules/document/handlers.rs) leaves `onformdata` with the native handler slot. Inserting a form or dispatching a synthetic event must preserve a later replacement or removal.

Compare [`formdata.construct-event`](../../fixtures/web-api/cases.json), the [Window and frame cases](../../crates/dui-render-browserless/tests/form_data.rs) and the [executed component](../../crates/dui/tests/browserless_expand_cli/form_data.rs). Check duplicate fields, the selected button, entry order and the network report at 390×844 and 1440×920. A native submission or navigation requires separate evidence.

The [Rust range rules](../../adapters/browserless-execute/rules/range_input.rs) select a live value from the bounds, step and step base. In [`input.range-step`](../../fixtures/web-api/cases.json), `min=0`, `max=10`, `step=2` and `value=3` select `4`. A midpoint tie goes to the larger value. The `value` attribute retains `3`. After a property write, later constraint changes use the live value until the form resets.

Compare the [Window cases](../../crates/dui-render-browserless/tests/range_input.rs) with the [expanded model](../../crates/dui/tests/browserless_expand_cli/range_input.rs) at 390×844 and 1440×920. Check `data-dui-control-value` and `data-dui-control-value-source` alongside `valueAsNumber`, validity and form entries. Scripted `stepUp()` and `stepDown()` throw `InvalidStateError` for `step=any`. Trusted arrow keys and pointer input need independent evidence.

[Mutation delivery](https://dom.spec.whatwg.org/#queue-a-mutation-record) follows the page’s own registrations. A write outside every matching target or filter leaves the next Promise reaction in place. The [Rust rules](../../adapters/browserless-execute/rules/observers.rs) match ancestors, retain transient subtree observations through removal, merge old-value requests and reserve delivery in creation order. Host monitors record execution separately. The [CLI example](../../crates/dui/tests/browserless_expand_cli/observer_delivery.rs) checks `before/first/after/nested` in the model. [Runtime tests](../../crates/dui-render-browserless/tests/observer_order.rs) cover frames, pending notifications, slots and writes during delivery. [Callback tests](../../crates/dui-render-browserless/tests/observer_order/realms.rs) check which window receives errors after a function’s prototype changes. Cross-window proxies and nonconstructible callbacks with altered prototypes still have gaps.

To replay [one built screen](../../crates/dui/tests/browserless_expand_cli/request_recovery.rs) at 390×844 and 1440×920, run `cargo test --locked -p dui --test browserless_expand_cli request_recovery:: -- --nocapture`. Both `written-empty` and `default@empty` display `Empty`. In `mockValues`, the first records the supplied response and the second names [the rule that emptied its lists](../../crates/dui-core/src/page_requests/empty.rs) and the original source. The same client shows loading, a failed request, a `503` response and an automatic retry that returns `Plum`. The client returns to `Guest` after the supplied `fixture-user` state. Run `cargo test --locked -p dui --test browserless_expand_cli session_samples::generated_session_and_empty_orders_keep_their_separate_origins` for the [generated session](../../crates/dui/tests/browserless_expand_cli/session_samples.rs). In `default@session@empty`, the account keeps its sample label and the orders keep their `catalog schema` source. A response’s own source takes precedence over `provenance.execution.resources`. This case checks executed text and request history. Click replay and viewer paint need separate evidence.

<a id="replay-example"></a>
**Replay the next action**

Run `cargo test --locked -p dui --test browserless_expand_cli action_replay:: -- --nocapture` to exercise [the built retry screen](../../crates/dui/tests/browserless_expand_cli/action_replay.rs) at 390×844 and 1440×920. To supply the same sequence to `dui expand --execute`, set `states.<name>.execution.replay` in the selected inputs file to the object below. Use synthetic samples only. A page can display a value, save it or send it in a request.

```json
{
  "id": "find-orders",
  "steps": [
    { "kind": "click", "targetId": "retry" },
    { "kind": "focus", "targetId": "query" },
    { "kind": "input", "targetId": "query", "sampleId": "fruit", "value": "pear" },
    { "kind": "click", "targetId": "retry" },
    { "kind": "click", "targetId": "retry" }
  ]
}
```

The first click reaches a disabled button. Focusing the query and replacing its text enables retry. The next click leaves both states showing `Busy` after a controlled 503 response. The last click fetches `/items?retry=1` and shows `Plum` only in `member`. The `guest` state still shows `Busy`. Compare [the ordered observations](source-model.md#action-replay) with the execution report’s request history. Never merge states solely because their markup matches.

Each step looks up a literal document ID again and settles in the same bounded worker. Text replacement uses the platform setter and dispatches `input` and `change`. The fixture uses DOM `focus()` and `click()`. Pointer hit testing, trusted keyboard events, shadow trees, viewer paint and the effects of a save need separate checks. Interaction coverage stays unverified until the [matrix](support-matrix.md) has a generated comparison for it.

When execution chooses a sample session, `initialState` identifies that session and preserves an explicit response variant. Earlier dispatched actions end at the point where the next one can run. The final action is compared at the selected report time. For example, `--execute-time-ms settle` can still show `Busy` before a request scheduled at 1000 ms. A followed case requires a fresh execution after a server edit. Even a message with no visible change triggers a bounded check because a handler can change on its own. The [server test](../../crates/dui/tests/followed_page/action_replay.rs) reads a prepared `source-inputs.json` from the run.

Each attempt starts a new quiet period on the current virtual clock, including an attempt that finds a missing or disabled control. If the first click sets a private flag after 1000 ms and a second click reads it, the earliest settlement of that second click is 1500 ms. Requesting 500 ms for the full sequence returns `time-before-settle`. Use a shorter plan to inspect an earlier step. The repeat run compares the recorded request history and selected time as well as the outcomes, URL and document tree.

The [Rust font rules](../../adapters/browserless-execute/rules/font.rs) select faces for each requested family by width, style and weight before testing the sample text. `FontFaceSet.check()` inspects loaded state without starting a fetch. `load()` returns live objects. The [CLI example](../../crates/dui/tests/browserless_expand_cli/font_selection.rs) changes a descriptor and removes a face between requests. The host reads the CSS grammar and keeps DOM identities. The worker and layout share the [descriptor matching rules](../../crates/dui-core/src/font_matching.rs) and [Unicode range parser](../../crates/dui-core/src/font_unicode.rs). An omitted oblique angle means `14deg`. The worker compares family names using [default case folding](https://drafts.csswg.org/css-fonts-4/#localized-name-matching) without normalization. `Straße` matches `STRASSE`.

[Font loading](../../adapters/browserless-execute/rules/font/loading.rs) in Rust orders face and set transitions, selects confined or recorded sources and bounds the evidence. The [binary reader](../../adapters/browserless-execute/rules/font/binary.rs) checks SFNT, WOFF and WOFF2 directories and decoded metrics. The host connects the CSS grammar, byte codecs, live objects, promises and events. A pending recorded response stops fallback. [Worker tests](../../crates/dui-render-browserless/src/tests/fonts.rs) check failure evidence and compressed sources.

[Popover rules](../../adapters/browserless-execute/rules/popover.rs) keep each document’s top layer, validate show and hide requests and decide focus, selector traversal and queued toggle transitions. The host resolves live node handles, runs the realm’s selector matcher for ordinary conditions, dispatches events and rechecks the document after callbacks. [Bundled worker tests](../../crates/dui-render-browserless/src/tests/popover.rs) check selector and style changes, serialized visibility, nested hints, cancellation, focus restoration and event order.

The [diagnostic example](../../crates/dui-render-browserless/examples/execute-browserless/runner.rs) replaces the experimental standalone script. Run `cargo run --locked -p dui-render-browserless --example execute-browserless -- --html dist/index.html --root dist --out report.json`. It uses the bundled worker and its process limits. Optional inputs are `--module`, `--state-json`, `--bootstrap-js`, `--base-url`, `--width`, `--height`, `--fixed-now` and `--seed`. The example derives `elements` from the observed tree, keeps `debugY` when provided, and reports the worker’s quiet state as `workerSettled`. Module failure keeps `settled` false. Requests include resolved URLs and evidence. [Regression cases](../../crates/dui-render-browserless/tests/experimental_runner.rs) cover inputs, callback order, errors and missing responses.

[Window rules](../../adapters/browserless-execute/rules/document/window.rs) decide which globals a frame inherits and when to release or attach a realm. A mapped dialog needs a matching source digest, unique control and target, and an observed modal opening. The host dispatches events and reads live nodes again after callbacks. [Worker tests](../../crates/dui-render-browserless/src/tests/windows.rs) cover frame isolation, cancellation, focus restoration and stale bindings. This does not establish full focus traversal or compositing.

[Rendered text rules](../../adapters/browserless-execute/rules/document/rendered_text.rs) split UTF-16 input for `innerText` and `outerText` without rewriting lone surrogates. Each CR, LF or CRLF produces one break. For elements with children, only disconnection, a document without a window or a hidden measurement proves that descendant text can be returned. [Worker tests](../../crates/dui-render-browserless/src/tests/rendered_text.rs) check node order and unresolved reads.

The worker [checks the nearest live descriptor](../../adapters/browserless-execute/rules/document/accessors.rs) before observing a missing write. A real setter or data property wins. [Recorded response rules](../../adapters/browserless-execute/rules/document/remote.rs) distinguish unavailable input, an opaque response, refusal and an unproven stylesheet type. The host decodes recorded bytes and supplies live objects. [Body tests](../../crates/dui-render-browserless/src/tests/bodies.rs) check streaming, multipart boundaries and object identity in the document.

For `u+4?, U+0041`, the page reads `U+40-4F, U+41` while the execution report retains the input spelling. A rejected setter leaves the prior value intact. Failed construction excludes a face from matching. A later decoding error keeps a matching face in the set, so `check()` returns `false` and `load()` rejects for covered text. The [matching procedure](https://drafts.csswg.org/css-font-loading/#find-the-matching-font-faces) is sensitive to family order. Compare the returned objects and their order separately. The reference engines differed on repeated families, oblique styles, family names with non-ASCII letters and failed constructors. Repeated WebKit runs also differed in order. Keep these differences open.

A page can start a [dedicated worker](https://html.spec.whatwg.org/multipage/workers.html#dedicated-workers-and-the-worker-interface) from a same-origin JavaScript file in the selected build. Classic scripts can call `importScripts`. Module scripts have a separate module map. Each worker has its own global object and no document. The host runs the application in the same bounded job with the fixed clock, seeded randomness and virtual task queue. No live request, browser or extra process is needed. The [Rust lifecycle](../../adapters/browserless-execute/rules/dedicated.rs) admits at most 32 workers per job, queues early messages and keeps `close()` distinct from `terminate()`. The [message rules](../../adapters/browserless-execute/rules/messages.rs) choose conversions and transfer checks. The binding holds the live VM, DOM objects, callbacks and buffers.

Check `network.workers` in the execution report for each script URL, state and delivery counts. A ready script with no reply gives no response evidence. Script and import hashes identify the local bytes. Missing files report a load error. An unsupplied source remains unresolved. Nested workers, `SharedWorker` and unrestricted network access are unavailable here. The [CLI regression](../../crates/dui/tests/browserless_expand_cli/dedicated_workers.rs) changes only an imported file and checks the new value in the model. Compare [worker tests](platform-inventory.md#web-api) independently.

[Object URLs](https://w3c.github.io/FileAPI/#url) live in one bounded execution. The [Rust registry](../../adapters/browserless-execute/rules/blob_urls.rs) checks the creator’s storage key, byte budgets and single ranges. The host retains the actual Blob bytes and Request handles. A request acquired before `URL.revokeObjectURL()` can finish. A new lookup fails. Closing a frame or worker removes its live names. The [CLI example](../../crates/dui/tests/browserless_expand_cli/blob_urls.rs) checks the bytes, media type and failure in the model and report. [Worker tests](../../crates/dui-render-browserless/tests/blob_urls/workers.rs) cover classic and module scripts. Document scripts, images, XMLHttpRequest and integrity checks on object URLs remain unresolved. A missing entry never falls through to a file, a supplied response or the network.

For `new Request(url, { method: "POST", body: form })` and `new Response(form)`, the [Rust multipart encoder](../../adapters/browserless-execute/rules/multipart.rs) preserves duplicate entries and file bytes, normalizes line breaks in text and chooses a deterministic boundary absent from the parts. The [request tests](../../crates/dui-render-browserless/tests/blob_urls/requests.rs) also check relative referrers, borrowed methods across frames and immutable headers after cloning. Constructing a Request with a body does not enable POST reads of an object URL.

A classic script that cannot load or parse has no handler to receive a queued message. A script that throws after installing a handler can still reply. Inspect `status`, `errors`, `sent` and the page output together. A failed clone leaves transferred buffers attached. Removing a frame terminates its workers and its descendants’ workers. The [rejection tests](../../crates/dui-render-browserless/tests/worker_rejections.rs) check when a promise gains a handler and which listeners run between microtasks. Compare exception text, locations, cancelability and event trust separately across engines. They can differ even when the message sequence agrees.

```sh
cargo test --locked -p dui-render-browserless --test dedicated_workers --test worker_graph --test worker_rejections
cargo test --locked -p dui --test browserless_expand_cli dedicated_workers::
```

```sh
rustup toolchain install 1.100.1 --profile minimal --target wasm32-unknown-unknown
cargo run --locked -p dui-check --example worker-rules -- --write
cargo run --locked -p dui-check --example worker-rules
cargo test --locked -p dui-render-browserless --test url_parameters
cargo test --locked -p dui-render-browserless
```

For a web project with `viewportModels`, the viewer requests the 390×844 model first below 760 CSS pixels and 1440×920 otherwise. Switching projects keeps the selected viewport. The other model loads on demand and stays available while the project is cached. A late response cannot replace a newer selection.

Each web project viewport may declare `stateModels` entries with `state`, `screenId`, `expandedModel` and `sha256`. Selecting a declared nondefault state fetches its single-screen model on demand. Before changing that card, the viewer verifies the file digest, executed DOM evidence, screen ID, route and component. Other cards stay in place. Returning to the default uses the original expansion. Switching viewport resets these cards to their default state.

The [GPUI viewer](render-gpui.md#one-card-for-every-viewer) paints the versioned model at `dui-layout` geometry on desktop and in WebAssembly. Captured PNGs are optional verification evidence.

<a id="github-pages-demo"></a>
### GitHub Pages demo

The site is an [Astro](https://astro.build) project in `site/`. The landing page lives in `site/src/`: copy in `components/`, shared facts and metadata in `site.ts`, and the scroll story in `landing/`, where `timeline.ts` sets the pacing. The other pages are static files in `site/public/` and keep their addresses. `npm run build:site` writes `site/dist/`, and `npm run dev --prefix site` serves the page while you edit.

The static landing page (`site/src/pages/index.astro`) displays real GPUI captures and links to [the GPUI demo](https://dui.sh/demo/) with `./demo/`. The demo runs the single-threaded GPUI WebAssembly viewer (`adapters/render-gpui`), reads `./archive/runs.json`, and starts with Workspace. Select a project by key with `?project=dispatch` or the existing `?run=dispatch` links. Add `?view=compare` (for example `?run=workspace&view=compare`) to open the first screen on the Diff tab. The demo is read-only. It sends no `/api` request and never polls ([deep links](render-gpui.md#deep-links-and-live-comments)). The project bar switches to Previous and Next when the list is long. Press P to cycle projects, / to search, the arrow keys to select a screen and 1, 2 or 3 to inspect the screen, diff or comments.

The [Pages build](../../scripts/build-pages-demo.mts) maps the TSX Workspace, HTML Dispatch, the pinned web showcase repositories and the site sources. It exports both model files (`source-model.json` and `expanded-model.json`) and the graph. Workspace also carries declared inputs. The two examples use the reviewed diff and comment fixtures. Runs that also capture browser evidence keep their independent capture IDs in `capture.json` and their model graphs in `graph.json`. The site diff is computed from the captures. Both comparison-only packs (`comparisonOnly: true`) and capture-only archives without a v1 source model (`captureOnly: true`) are skipped in the GPUI project switcher while their archive files remain available for the static gallery. Non-active manifest projects load on demand when selected. A screen without a matching model shows `unverified · not-rendered`. Captured PNGs never supply GPUI cards. See [archive selection and build commands](render-gpui.md#pages-and-local-archives).

<a id="local-viewer"></a>
### Local viewer

`dui open [RUN_DIR...]` serves saved runs on loopback HTTP. Without paths it lists the local archive. Use `--no-browser` (also `--no-open`) or `dui serve` to print the URL without opening a browser. The server starts no renderer. The viewer runs in the browser that visits the URL.

Use `--viewer gpui`. The flag overrides `DUI_VIEWER`. GPUI selection checks `DUI_GPUI_WEB_DIR`, then `gpui-web` beside the executable, then `adapters/render-gpui/target/web` for a binary under the checkout’s `target/<profile>`, then the embedded GPUI bundle. A runtime bundle needs `index.html` and a top-level `.wasm` file. Use a trusted build directory because its scripts run with access to the local viewer APIs. The server rejects traversal and symlinks outside that directory. It serves HTML with `Cache-Control: no-store` and WebAssembly with `application/wasm`. Release builds (`DUI_EMBED_GPUI_WASM=1`) embed the GPUI WebAssembly viewer. `apps/canvas` has been removed, so no build embeds a Canvas viewer: `--viewer canvas` returns an error, and a build with no embedded or discovered GPUI bundle reports that no viewer assets are available until `DUI_GPUI_WEB_DIR` points to a built bundle. See the [GPUI build instructions](render-gpui.md#serve-a-saved-run).

On desktop, `dui desktop` (`apps/desktop`) draws `expanded-model.json` through the same GPUI [card](render-gpui.md#one-card-for-every-viewer) as the map viewer and `draw-models`, falling back to `source-model.json` when an expanded model is absent. Only the cards inside the window are built. The window opens before it reads the saved map. It reads the map on another thread and then draws the cards one after the other in short steps, the selected one first and then in the order of the map. Until then a card is grey and says that dui reads the saved map or that the card waits to be drawn. A line at the top of the window says the same for all cards, because many are too small for words. `--snapshot-out` waits for every card in the window and ends with an error that names the screen if one is not drawn within two minutes. Captured PNGs stay optional verification evidence only.

**Opening a local Web build.** Run `dui map "$PROJECT"` after building the app. Open the saved run with `dui serve "$RUN_DIR"` or `dui open "$RUN_DIR"`. For the same desktop run, use `dui desktop --run "$RUN_ID"`. The saved preview appears first. For an attached local HTML or TypeScript project, the viewer asks for the selected screen at its current size. The execution service runs the built client offline, without starting a development server. The WebAssembly viewer can request a declared state, including one that supplies only execution inputs. Desktop requests the saved default. GPUI draws the resulting model at the shared layout positions.

The local manifest sets `builtExecution` for an attached run. `/api/live` reports loading, failure, an outdated build or a numbered result. `/api/live/model` checks that the result still belongs to that generation and that its inputs and build files have not changed. Selecting a different state or viewport, or returning to a cached project, starts from the saved preview. Local edits to slot or list controls keep their preview. In a linked Git worktree, dui reads the build from the worktree that produced the run. If execution fails, the build is out of date or the checkout is disconnected, both viewers restore the saved preview, show the reason and clear the previous execution number. Once the inputs are valid again, the viewer can show the next result. Run `dui map` again after a new build. Detached copies cannot start local execution. Use `--no-execute` with any of the three viewer commands for a static preview. Combining it with `--server` returns exit code 2.

**Several saves in a row.** With `--server`, the open page processes its server messages in order. If another message has arrived by the time dui is ready to publish a picture, dui holds that picture. The next change replaces it. A message that leaves the page unchanged can confirm the held picture from the same page. Reopening the page discards that confirmation history. When saves keep coming faster than dui can draw, it does not hold pictures back for ever. Once results have been held for 3 s, it shows the newest finished one and keeps it marked as old. The time counts from the first held result and does not start again with a save. The `updates` in the `times` of a picture name the last server message that it shows, counted since the page opened, and how many came after it. dui does not accept what such a picture was made of, so nothing becomes current through it. It never does this for a page that had a file refused, because such a page can mix two saves. A page that computes for more than two seconds while it opens ends when a newer save comes. The next one then goes on to its end, so that saves every few seconds do not end each page before it draws. Its picture is shown as an old one, but only when all of its files can be of one save: dui compares what the page loaded with what the server answered before it opened and after it drew. A save can also fall between the loading of a file and the moment the page listens, and the page is not told of it. The page then stays open, marked as old, and is current once it has read each such file in another version. A file or document that differs only in the versions of the scripts and stylesheets it names is no such file. When nothing comes for two seconds, dui opens a fresh page. The last good picture stays visible if an update fails. The desktop viewer records a paint only when GPUI paints the selected card for the current run and viewport.

**A server that repeats itself.** To find out which other screens a message of the server changes, dui asks the server for what they loaded. Many servers speak of such a question to every open page: `next dev` names the documents that it rendered, and Vite sends the error of a file that does not compile again. A message that holds only values which the same open page had before, in any selection and order, and that leaves the page unchanged, starts no other check at once and holds no screen back. dui checks all screens once more within about 5 s, because a server can use the same words for a save. A message with a value that the page has not had before starts a check at once. A WebSocket that cannot connect is a fact of the environment and no fault of the page. The page hears of the failure. When it then tries the same address again, dui waits 1 s, and twice as long after each further failure, up to 4 s. A backend that starts later is found within that time. The connection counts as still connecting until then. The page is at rest meanwhile, and the other screens load.

**A document that the server writes anew for each request**, such as one with an id or a time in it. dui asks for a changed document twice. When both answers have the same shape, the words that differ belong to the request. The other words are compared with the document that a screen loaded. After a save, a screen that is not open and differs in one of them is drawn again. When the answers have different shapes, or a word in the place of the request is of another kind, the card says `Maybe old: source is newer` with the reason, and the screen is drawn again once. Without a save, a difference in such a document draws nothing. A number that grew in an inline script beside a word of the request, with the same name and value in every such document, is a count of the server and no change. `next dev` counts its saves like that. Two cases stay unseen: a word of the source replaced by one of the same kind in the very place where the server writes its own for each request, and a source number that grew and stands only in an inline script of all pages, such as a value that a client component shows only after a click. dui learns of a save from the files of the project's git repository, so a project without one keeps the old picture.

**When nothing changes.** Once all cards are at rest, dui sends the server no request until the server sends a message, a source file is saved or you choose "Try again". There is one exception: when the open page has ended and could not be kept, dui asks the server every second whether it has another version. The rule also holds for a card whose page the server refused. Each message or saved file gives that card another try. A connection of the page that the server refuses is no message. Some servers repeat a message for each request. In a git repository, dui sees saved files itself, so a message that only repeats an earlier one while dui is asking, or within one second after that, makes it look at the screens only once more. Elsewhere such a message can be a save, and dui looks at the screens again.

**A server that keeps an update only for a short time.** `ng serve` keeps the new template of a saved component until anybody asks it for a document, and answers with nothing after that. The developer's browser would then miss the save as well. When the project folder or one above it has an `angular.json`, or a page has loaded an address `/@ng/component`, dui therefore asks for no document until the server has been silent for one second. It also asks for none between a saved source file and the next message of the server, for at most 10 seconds, which a longer build can exceed. The processes of the pages do not ask for documents themselves then. They get the one that dui just read. The other screens say `loading` during that time and follow after it. If a save was announced and the open page stayed the same, its update may have been gone already. The screen then says `loading`, and dui opens the page once more to see what the server has.

**What a followed page asks for itself.** The application's own `fetch` and `XMLHttpRequest` calls do not go to the running server, because it may hand them to a real backend. Only what a page asks for while it takes in an update of that server goes there. A `GET` for a file in the `public` folder of the application, such as its translations, is answered from that file on the disk. Every other request waits, so the screen shows what it draws while it waits for its backend. A public folder with another name and an application below a base path are not known yet: their requests wait as well.

Both viewers report `paintSequence` per followed screen. The first complete picture counts as one. Each switch to a different complete picture number adds one, including a switch back to an older number. Repainting the same number after it leaves the window keeps the count. Clearing the screen’s live record resets it. Compare the count with `painted` and the numbered model to detect pictures shown between samples.

For a followed run, `dui desktop --snapshot-out` includes `liveCard` in each `pictures` entry. It describes the selected card drawn in that frame. Match its `screen`, `number`, `condition` and `paintSequence` with the `live` row and check that `painted` equals `number`. A failed update can leave an older card visible. Use its `viewport`, `model`, `report` and `unverified` to inspect that paint. A preview, a hidden or replaced card, or a missing report gives `liveCard: null`. This supplies no evidence of a clean draw. `summary.modelCards` continues to describe the saved models.

For an offline check, run `dui desktop --draw-cards LIST`. Each line is `MODEL<TAB>OUT.png<TAB>WIDTH<TAB>HEIGHT` with literal tabs. The reader validates the complete model, then draws its first component using the first screen that names it. If no screen names it, a temporary lookup entry lets the desktop draw that component without changing the model. Check every `OUT.png.json` for an `error` even when the command succeeds. A successful draw tests the desktop card path. Verify the saved run and the WebAssembly viewer separately.

`dui desktop --server ORIGIN` shows the newest saved run (or the one that `--run` or `--project` names) as the project's running local server has it, as `dui open --server` does in the browser. The command follows the server and the window asks it over `/api/live`, through the same code as the map viewer (`viewer/live` in `adapters/render-gpui`). A changed picture replaces only its own card. When a change does not show, the last picture stays with the reason over it.

**A screen over the time limit.** The page of a followed screen may use 10 seconds of processor time. A page can need more on a slow or busy computer, and a script that never ends always does. dui cannot tell the two apart. The card then says `Over time limit: try again` and names both causes. The last picture or the saved preview stays, and the first line of the reason says which: `Old picture, from an earlier run.` or `Saved preview, not the running page.` When only the picture without all sizes was there, that line is `Not final: a part is missing.` The details of the screen have a `Try again` button, which opens the page once more with the same limit. Selecting another screen that reached the limit opens it again as well. `/api/live` gives the reached limit of a failed screen as `timeLimitMs`, and `tries=N` in its query, one more than before, asks for another try.

**A screen whose address has a parameter.** With `--server`, dui opens such a screen at the address that the selected state gives for it. Without one it fills each parameter with `mock`: `/tag/:tag` is opened as `/tag/mock`. The caption in the browser viewer then says `mock data`, and its Inspect tab names the address. In `dui desktop` the badge on the card says `Mock data`. An address that ends in any number of segments gets one `mock` segment when it needs at least one: a Next.js page `[...slug]` below `/docs` is opened as `/docs/mock`. Where that part may be empty, dui leaves it out and nothing is mock data, unless another screen has the shorter address.

**A page that the server does not have.** When the server answers with status 404 and an HTML page, dui draws that page, as a browser does. The caption in the browser viewer then says `not found`, the badge in `dui desktop` says `Not found`, and the inspector of both names the address and the status. For the application's own `/404` screen or a route such as `/dashboard/*not-found` this is the right page. For a content route such as `/tag/:tag` it is not the screen of that route. While the page is shown, dui asks for it again for about a minute, less and less often, and opens the real one as soon as the server has it. After that it asks again only after a save, a message of the server or a new selection of the screen. A message that comes while dui asks for the page or within a second after that counts as an answer to dui and does not make it ask for another minute. A 404 without an HTML page and any other error status, such as 500, still give no picture. A server can also send its "not found" page with status 200. dui cannot tell that page from another one, so the card does not say `not found`.

**A server that dui cannot follow.** dui needs to know which files of the project lead to its screens. When it finds no entry file in the project, or the project folder is gone, both viewers keep the saved preview, say so with the reason over every card and do not ask for a current page. As with every notice, a card that is too small for text shows it once it is enlarged. In the run list of `dui serve`, such a run has `cannotFollow` with the reason, `liveAvailable` is `false` and `followsServer` is absent. The map of an Angular project names routes and no entry file. dui then reads the routes again after a save and opens each one on the server, so a new route gets a card.

**Time zone.** With `--server`, a page has the time zone of the computer, as its server and the browser do, and the result records it. An open page keeps the zone that it started with. After a change of the computer's zone, start `dui` again. Without `--server`, pages run in UTC.

**Next.js without a build.** With `--server`, each page comes from the running server alone, so the app needs no production build. A Next.js app that only runs `next dev` shows its screens, and one with an older build shows what the server has. Without `--server`, dui draws what `next build` made.

**Fonts that are built after `dui map`.** A development server can write the font files of an app only when somebody asks for a page. The saved run then has no copy of them. With `--server`, dui reads such a font from the project, at the path that the built stylesheet names, and checks its size and SHA-256. It measures the text of the page with it and gives the file to both viewers. The saved run does not change. A font that is in no file of the project, because only the server has it, is not read.

**A server that tells its pages nothing**, such as one of the files that a build watch writes. The page of the shown screen ends once it is drawn, and its picture stays. dui asks the server once a second for the document and, at up to eight files a second but at least every five seconds, for everything else that the page loaded. It opens the page afresh when an answer has changed. The other screens are looked at then as after every other change.

**A save that breaks a screen while it runs.** An error in a timer or an event and a promise that nobody handles leave the drawn page as it is, as in a browser. The caption then says `page error`, and the Inspect tab lists the error under **Page errors** with its file and line in the source, together with errors that the page caught and gave to the console. When a part of the application draws its own error screen, that is the picture. When nothing is drawn, the last picture stays with the error, its file and line over it. The other screens go on. A message of the development server that covers the page is a reason too, not a picture: a text put there by a script that opened a connection to the server and is not a file of the project, and that repeats what the server sent or what failed in the page. Any other text that such a script puts over the page is drawn, with `unverified` in the caption and a note in the Inspect tab. A dialog of a script in the project is part of the application. A page that worked before the save stays open, takes in the repair and keeps its state, as an open tab of a browser does. A page that was broken when it opened can keep its own error screen after the repair, so dui opens it afresh when a save changes a script that the error came from. When nothing was drawn, any save that builds does it. An error that the fresh page has again was not helped by that: from then on a save opens the page afresh for it only when the page shows nothing of the save. All other saves leave a page alone that raises an error at every opening and is whole all the same. A page that draws nothing but listens to its server stays open and hears of the repair. One that broke before it listened is not told, so dui asks the server: for the scripts that the error came from four times a second at first and every two seconds later, and for everything else that the page loaded every two to five seconds. A server can tell every open page of a file that does not compile each time somebody asks for it. A word that brought nothing new for any screen is therefore followed by a pause, up to one second, before dui looks at all screens again.

**A save after which a screen never comes to rest.** Each piece of work that a message of the server starts in an open page may use as much computing time as opening the page may (10 seconds). Waiting and a busy computer do not count. When a page is past it, or past its memory limit, dui ends its process. The last good picture stays, marked as old, and the reason ends with "the page did not come to rest after a change". dui then opens the page afresh once, because a new page can do better than one that was changed step by step. When that one hangs with the same files, nothing is started until the server has another version of a file that the page loaded. A repair that is saved while the new page still computes ends it at once. A changed page that computes for more than two seconds is ended as soon as the server has another version of a file that came with the change: the page cannot take in the repair, and a new one can. dui asks for those files only while the page computes, and a page that comes to rest keeps its state.

The pages of the followed server end some time after nobody looks at them. Up to three window sizes are drawn side by side, and one of them ends a minute after its last window closed when another is still open. Five minutes after the last window closed, all of them end: the processes that run the pages, their connections to the server and the watch over the project's files. A window that opens later has them drawn again. When dui itself is interrupted (Ctrl+C, `kill`, a closed terminal), it ends these processes and removes its temporary files first. All of those lie in one folder, `dui-…` in the computer's temporary folder. After a kill that nothing can answer, or a crash, the next start of dui removes that folder. It does so only when it gets the lock on the file `owner` in it, which the owner holds as long as it lives.

Without `--server`, the local viewer can execute the saved run’s attached build. It checks the modification times of project files. A source saved after the last build, or a build made after the picture, puts "Maybe old: source is newer" over the screens of the run, with the names of the files saved last. File times cannot show which sources a build read or which screens use a file, so the label says "maybe" and stands over all screens until the app is built and mapped again.

**What a followed screen sends.** `/api/live/model` answers with `{"model": …, "sharedStyles": {"declarations": […], "lists": [[…]]}}`. Each distinct style declaration, with its origin, stands once in `declarations`. A list names declarations by their number, and an element names its list with `styleList` in place of `style`. The reader puts the declarations back, so the inspector shows the same origins as from the full model; only `builtCssCascade` is left out. This is the form on the wire between one dui and its own viewer. Saved archives and the [source model](source-model.md) keep `style` on every element.

**Memory of the viewer.** A picture needs far more memory than its model, so the viewer counts what it holds and draws a further screen only below 1 GB (`frames.rs` in `adapters/render-gpui/src/viewer/archive`). The selected screen comes first, then the screens in view, then the others. A drawn screen from a followed server keeps its picture and a compressed copy of its model. A screen that has no picture says on its card that it waits, or that the screens in view fill the memory. `tests/live_memory.rs` holds 100 large screens to the limit. In the browser, opening a run reads only its index. The model file of a screen is read when the screen is in view, one file at a time, each drawn before the next one is read. While at least half of the memory is free, the files of screens up to half a window outside the view follow. Until then a card has its name, route and links from the index and says that it waits. The screen's states, slots and lists come with its file (`unread.rs`).

The desktop title bar shows only what fits the window. It gives up controls in a fixed order, and every control it leaves out is in **Map options**. In a narrow window the open rail lies over the map as a drawer. The map keeps its cards apart at every zoom, and a card too small for a readable name shows its picture alone. [layout_tests.rs](../../apps/desktop/src/view/layout_tests.rs) draws each view in all three languages from 390×844 to 1440×920. It fails when a control leaves the window or its container, when cards overlap, or when two labels share one ID.

<a id="plain-archive-memory"></a>

**Memory for plain archives.** After loading images and fonts, the viewer checks how much memory it holds before laying out the archive. Above half of the 1 GiB limit, it compresses each available component separately for every viewport. It keeps the validated document metadata, source links and controls. Selecting a screen reopens just its component for the chosen viewport and gives it priority over older pictures. If compression fails, the original component stays in memory. Missing components stay missing. Archives with shared styles keep their existing compressed document.

A viewport change can leave the previous picture visible while the next one is being drawn. The demo check waits for `selection.waiting` to be `false` before it counts the selected screen. [The memory test](../../adapters/render-gpui/tests/plain_memory.rs) compares each reopened layout with a fresh read.

The GPUI client reads the array at `/archive/runs.json`. Each entry has a stable run key, project, version and relative `archive` path of `<key>/graph.json`. The graph’s `expandedModel`, `sourceModel` and optional `sourceInputs` resolve under `/archive/<key>/`. The existing `?run=<key>` and `/archive/r/<key>/` archive routes remain available.

To keep initial archive loads compact, `dui open` omits bulky inline `renderTree` arrays from `cells[]` in the served `graph.json`, keeps link-anchor geometry inline under `linkAnchors` (`href` and `rect`), and records `renderTreePath` (`render-trees/<index>.json`) and `renderTreeCount` on each cell that has a render tree. The server exposes each tree at `/archive/<key>/render-trees/<index>.json`, `/archive/r/<key>/render-trees/<index>.json`, `/archive/render-trees/<index>.json`. Explicit run keys allow immutable caching. The default run can change, so its alias uses `Cache-Control: no-store`. GPUI does not yet fetch these trees. First-card timing remains unmeasured. When a client advertises `gzip` in `Accept-Encoding` (and does not reject it with `q=0`), the viewer compresses JSON, HTML, JavaScript, CSS, WebAssembly and SVG responses of at least 512 bytes with `Content-Encoding: gzip` and `Vary: Accept-Encoding`. Static Pages archives that keep inline `renderTree` entries remain compatible.

For saved projects the manifest’s `comments` member resolves to `<key>/comments.json`. When timestamped reports share a project, `diffWith` names the immediately preceding report’s key. The server redirects these relative review members to `/api/comments?run=<key>` and `/api/diff?before=<before>&after=<key>&pixels=0`. The inspector reads both as optional evidence. Static Pages reads exported files and requires no loopback API. The same entries carry `"writableComments": true`. For those runs only, the GPUI Comments tab adds a native comment box with resolve and reopen through `POST /api/comments`. The viewer polls `/archive/runs.json` and the active run's comments while visible, and offers `Archive updated · Reload` when the run list changes. `?compare=<beforeKey>` fetches `/api/diff?before=<beforeKey>&after=<activeKey>&pixels=0` and opens the Diff tab ([contract](render-gpui.md#deep-links-and-live-comments)).

### Shared screen maps

**Maps start no browser by default (decided 2026-11-27, replacing the earlier capture-by-default decision; see [Never](../../AGENTS.md#never)).** `dui map` plans screens, states and widths without capturing: each cell stays `unverified` with reason `not-rendered`, and coverage counts no capture. Reports state `planned`, `captured` and `verified` counts. Verification coverage uses `capturedRenderable`—captured cells that are renderable—as its denominator; `renderable` remains the legacy count of all planned renderable cells, and `attempted` remains the legacy alias of `captured`. The CLI summary and audit output label the denominator as captured renderable. **The viewer does not show coverage percentages or the coverage goal (decided 2026-12-05):** they are agent-facing numbers in `dui audit`, MCP `audit` and `/api/audit`; the viewer surfaces only open review comments. The viewer separates **Not captured** from **Unverified after capture** on cards and in cell status. Link discovery reads the HTML that the app's server sends for each reachable page once, without running scripts. Static output is served by dui's temporary in-process loopback file server, and `--url` must already be running; the default map does not start an application command or dev server. Links that only scripts add are missing, and `screenDiscovery.limitations` says so. A Vite app's screens come from its router. `--no-capture` states the default. `dui map . --capture` captures every planned cell for pixel verification, so the viewer draws saved PNGs and HTML snapshots with the viewing browser and needs no running app. Rendering from source in the running app happens only when asked: a card without a capture offers **Render from source**, and Width preview and Responsive preview render while they are open. A render owner stays up for 20 seconds after its last session. `dui run` and explicit MCP map calls with `capture: true` capture every planned cell; the capture cache keeps unchanged cells free.

Run `dui map . --entry src/App.tsx` to archive screens and navigation from the TSX source model. The run stores `source-model.json` and a viewer graph, with source locations and unresolved navigation recorded separately. It needs no server or browser. For React Router projects, dui also bundles the router/module graph with the project-installed build tool and executes that temporary bundle in the confined browserless worker. Routes registered while the executed router renders become screens or route templates; deterministic navigation inputs enumerate nested runtime registrations, and generated parameter values are recorded with `mock:` provenance. A generator that cannot be enumerated deterministically is reported as an unsupported dynamic route generator with its reason rather than dropped or guessed. Without a `dui.json` profile, a single conventional `src/App.tsx` or `App.tsx` is selected automatically. Otherwise a sole TSX module at the project root or directly under `src/` is selected. Use `dui map . --capture` on the runnable application for pixel evidence. `source-model.json`, `expanded-model.json`, `source-inputs.json`, `graph.json` and `report.json` are compact JSON; `dui show RUN_DIR FILE` prints any of them in human-readable form.

For a reproducible route check, run `npm ci --prefix fixtures/large-router` and `dui map fixtures/large-router`. Inspect `screenDiscovery.routeExecution`, the source locations in `source-model.json` and the inputs in `source-inputs.json`. A missing build tool or an interrupted build keeps the static result and a reason. A successful build alone supplies no pixel evidence. In the viewer, a map without screens gives this reason. A screen with an address whose component was not found gives its reason on the card. A TanStack Router app without its generated `routeTree.gen.ts`, such as a fresh clone, has no screens: dui reads the routes from that file and writes nothing into the project. Run the project's build or development server once, then map again.

Rust plans the entry and router bindings. Between two builds in the same Vite instance, a helper in the same `dui` binary reads the discovery bundle’s `.js.map` files through four directory levels. It selects canonical project modules outside `node_modules` and preserves registration order for shared component identities. The Rust WebAssembly bridge calls the project’s installed Vite, sorts labels with the host locale, and tracks live component identities, lazy loaders, registrations, navigation and failures. Generated ECMAScript modules pass imports and the JavaScript caller stack across that boundary so the source location still points to the project. The existing package resolver remains a TypeScript dependency of this build path. Only the completed second bundle runs in the confined worker. Both builds and the scanner share a 120 s CPU budget and a 180 s wall limit. A compiler among the plugins needs most of it: on a server with eight cores both builds of memos took 74 and 84 s of CPU time in two runs and 37 and 40 s in all, those of frigate 50 and 17 s. The wall limit is above the CPU budget because a computer with one free core needs as long as that. Both limits are only for finding the screens. A run of a screen keeps its own 10 s of CPU time and 60 s in all. The scan allows 32 MiB per map, 128 MiB in total, 100,000 entries, 100,000 sources and an 8 MiB registration list. Exceeding a limit discards the plan.

The route probe, framework inventory and GraphQL shape helper share the same bounded process runner. It drains both output pipes until they close or the wall limit expires. Standard output above 64 MiB rejects the result with `output-size-cap-exceeded`. For standard error above 1 MiB it keeps the first and last 512 KiB with a truncation notice between them, so the last build error remains available.

The route probe builds in the project's folder, as `vite build` does, because plugins such as Tailwind CSS 3 look for their configuration in the working directory. The build leaves nothing in the project: a write by a plugin through `node:fs`, also from a child Node process or a worker, goes to the temporary folder of the probe, and a later read of the same path finds it. An import of a source that only the build generates finds it there too. Some limits remain. A native program that a plugin starts is not covered. `import.meta.glob` does not find a source that only the build generates. The static read of the sources does not see it either, so a map without its generated route tree has no routes. The map then names the file and asks to run the project's own build or development server once. Vite itself puts its bundled configuration into `node_modules/.vite-temp` and removes it.

Check the embedded route bridge with Rust `1.100.1`, the `wasm32-unknown-unknown` target, `wasm-bindgen-cli 0.2.130` and Node `26`. Run `cargo run --locked -p dui-check --example route-bridge` to compare the generated binding and module byte for byte. Add `-- --test` to run the Rust cases in fresh Node processes. Use `-- --write` only to update the generated file after changing the bridge.

Saved source-model archives also emit an additive, schema-v1-validated `expanded-model.json` beside `source-model.json` using `dui-expand` (without starting a browser). Top-level `graph.sourceModel` and `report.sourceModel` continue to reference `source-model.json` for interactive state selection and hot reload, while `graph.expandedModel`, `report.expandedModel`, and each expanded screen node's `expandedModel` / `sourceModel` reference `expanded-model.json`. Model-only GPUI desktop and WebAssembly viewers can therefore lay out and paint multi-component React, Vue, and Astro screens directly from a saved archive without re-running the CLI, while preserving unresolved placeholders and `unknown`, `unverified`, and `unrenderable` semantics ([#1611](https://github.com/de-novo/dui/issues/1611), [#1494](https://github.com/de-novo/dui/issues/1494)).

<a id="interactive-canvas-toggles"></a>
### Interactive canvas toggles and saved value sets

In the single GPUI viewer (native desktop and browser WebAssembly), selecting a screen opens interactive controls in the **Inspect** tab that re-project and re-layout the selected screen synchronously in memory with zero network calls and zero application handler execution ([#359](https://github.com/de-novo/dui/issues/359)):

- **Keyboard**: Tab and Shift+Tab move through the selected screen’s inspector controls. Enter or Space activates the focused control. Escape closes the inspector. Arrow keys still navigate screens.
- **Declared states & overlays**: switch any declared `source-inputs.json` state or declared `<dialog>` / overlay on the selected screen without inventing states on screens that declare none.
- **Slots & declared state toggles**: toggle proven boolean states (such as `isOpen` or `showFilter`), declared enum values, branch-backed scalar values, and `Node` / `Outlet` slot presence (`present` renders an explicit placeholder; `empty` omits it). Unknown or unproven types never receive invented values and stay explicit placeholders.
- **Mock data**: a card whose picture needs data that no server gave says `mock data` beside its route. When only the application's own sign-in form stored that data, it says `signed in by the app's own form`, or `own sign-in` where that does not fit. The Inspect tab lists each value under **Mock data**: the request, storage key or state, and where the value is from.
- **Another state than the default**: when the default state of a screen draws nothing, its card shows the first other state that draws and says its name, such as `default@error`, beside the route. The Inspect tab gives the reason under **Mock data**. See [`shownState`](source-model.md#shown-state).
- **Screens that end elsewhere**: a card that shows the page of another address says `ends at <route>` beside its own route. A narrow card says `<own route> → <route>` instead. When that address is a screen of the map, an arrow leads to it. See [`endsAt`](source-model.md#screen-end).
- **List counts (`0`, `1`, `many`)**: for each `Node::List` on the selected screen, toggle between `0` (empty), `1` (single), and `many` (3 items). When the list's item type or referenced `ItemSchema` is known, deterministic mock items are synthesized strictly from the declared field types; unknown item types and unknown fields stay explicit placeholders.
- **Saved value sets**: save, reapply, and delete named combinations of declared state, overlay, slot values, and list counts per `(project, route)`. Only explicitly chosen list counts override source data. Applying a preset without an override restores the source array, including its original length and values. Manifest projects use their declared keys. Standalone archives use a separate scope derived from their canonical native file path or resolved web URL excluding the fragment. Moving an archive changes this scope. The viewer leaves unreadable or unsupported stores untouched and reports storage errors in Inspect. Saved value sets persist locally in browser `localStorage` (`dui.gpui.valueSets.v1`) on WebAssembly and in a local JSON file (`DUI_VIEWER_VALUE_SETS_PATH`, defaulting to `~/.dui/viewer-value-sets.json`) on native desktop, and are exposed in `data-dui-gpui` status (`slotDetails`, `lists`, `savedValueSets`, `activeValueSet`) for deterministic verification.

For a static HTML site, `dui map .` follows literal links first. If the root `index.html` identifies its own public root URL in a canonical link or `og:url`, dui also checks unlinked directory indexes. Every such declaration directly in the document head must agree on the same HTTP(S) origin and match the local directory path, allowing an optional trailing slash. This adds static documents without inferring navigation, deployment or pixels. Explicit framework entry lists keep their own scope. During browserless execution, a unique directory route backed by its matching `index.html` retains its trailing slash so relative assets resolve inside the directory.

The additional scan skips hidden directories, dependency directories, symlinks and path segments outside ASCII letters, digits, dots, hyphens and underscores. It skips candidate files over 1 MiB. If it exceeds 16,384 directory entries or reads more than 16 MiB of candidate HTML, dui keeps the original link crawl and reports `static-page-inventory-limit`.

The same automatic scan can read a local root `sitemap.xml` URL set up to 1 MiB and 65,536 XML nodes. It must list the root and use the origin identified by the entry. dui never requests URLs or follows sitemap indexes. It disables DTD processing and rejects ambiguous paths, conflicting canonical URLs and refresh redirects. A listed `/a/` can identify `a/index.html`, and `/a.html` can identify `a.html`. A clean `/a` can identify `a.html` only if no file, directory or link occupies `a`. A shared root `og:url` alone cannot identify a page. The `static-sitemap-documents` diagnostic counts added documents. Their routes follow local files, with no new public aliases or navigation edges.

When implied HTML elements share a byte offset, repeated node identifiers receive a deterministic suffix. Source locations keep the original offsets, and links refer to the corresponding element identifier.

Built client modules see a web URL in `import.meta.url`. Inline modules use the document base. A dynamic import of a same-origin chunk can use a local build file within the artifact root. This starts no network request. CSS image URLs preserve case-sensitive names. Unsupported image references, including `file:` URLs, remain unresolved within the declaration and do not invalidate the screen.

A resource retry starts from the original requested route when the previous round automatically selected hash routing. New inputs can change the result. Each resource round records `automaticHashRoute` and `observedRoutingMode` separately. Earlier observations do not verify the final destination. An explicit base URL or declared routing mode keeps precedence.

A SvelteKit serving manifest can omit pages emitted as static HTML. For paths in `prerendered_routes`, the confined worker also reads the adjacent `manifest-full.js`. Both manifests must name the same client `start` and `app` entries. Only a unique static page with a leaf index can supplement the inventory. Existing server pages take precedence. Endpoints and ambiguous or parameterized matches remain unresolved. `screenDiscovery.prerendered` records the evidence, additions and gaps. Discovery alone does not verify rendering.

For a recovered static route, the map archives the unique HTML file under the declared build pages directory. It accepts `index.html` at the root, or exactly one of `path.html` and `path/index.html` elsewhere. The limits are 8 MiB per document and 64 MiB per map. `documentSha256` binds the route to its archived bytes. Missing, ambiguous, oversized, linked or changed documents leave execution unverified. The default replay never substitutes the home page or a server response for that route.

Unless an entry is explicitly supplied, the archived HTML selects the client scripts. A shared manifest or a lone JavaScript file cannot override the document. When a digest-checked document starts a client from an inline classic script, observation begins before that script runs. A new content element in an otherwise script-only container must survive under the same parent. A fragment listener alone cannot override a confirmed path when the client uses path history, retains the exact URL and makes no observed fragment change or hash-route history call. Actual redirects and conflicting component markers still fail verification. An inline prelude before a separate module entry does not count as a client mount.

Overlapping module graphs share a linking queue inside one worker. Evaluation stays outside that queue so an entry can await another import. SVG roots can create detached points and matrices for 2D coordinate arithmetic. These operations do not measure the document or verify pixel positions.

For an initial inline `@font-face`, execution can confirm the owner from an unchanged document and a unique style block. The document digest, exact rule byte range, descriptors and ordered local font hashes must agree. Relative URLs use the unchanged document URL and root-relative URLs use the served artifact directory. Changed bases, missing assets and paths escaping that directory supply no proof. The settled sheet must still apply to the screen at the requested viewport.

An executed screen can recover a remote `@font-face` missing from its map. The owner must be a readable, active link or a leading unconditional `@import` with an absolute HTTPS URL in an active sheet. The shell checks the stylesheet digest, resolves the single source against the final stylesheet URL and requires a recorded HTTPS response with anonymous cross-origin access, a supported media type and matching font signature. It verifies the content address before serving a local asset. Disabled sheets, conditional imports and ambiguous source lists provide no such proof. This adds no network requests. A recognized container does not guarantee glyph coverage or exact text metrics.

Run `dui map .` without `--capture` in a SvelteKit or Angular project to archive its framework route inventory as `source-model.json`. SvelteKit inventory evaluates the generated route manifest left by the project's completed build in the confined browserless worker; Angular inventory bundles the router configuration with the project-installed build toolchain in a bounded child process and executes the bundle in the same confined worker. Neither path starts a browser, application server or dev server, and evaluated project code cannot write to the host filesystem or reach the network. Exact routes stay routes, parameterized routes stay templates, provable leaf and layout components point at their sources, unresolved components keep reasons, declared redirects are redirect edges, and wildcard routes are diagnostics; neither is a screen. The map draws no card for a redirect source: the card of the screen a declared redirect chain reaches lists the source routes as "Declared redirect from …", and an unresolved chain stays a model diagnostic. Provable static framework navigation declarations—SvelteKit literal internal `<a href="/...">` anchors and Angular static `routerLink` / `[routerLink]` literals, static literal arrays, and literal internal `<a href="/...">` anchors across inline templates and `templateUrl` files—become schema-v1 `edges` with source locations and project to graph `linksTo` edges (including edges from `layoutChain` components on every wrapped screen). Dynamic bindings, parameterized targets, relative paths, and script-only imperative calls (`goto(...)`, `router.navigate(...)`, `router.navigateByUrl(...)`) stay explicitly unresolved in `screenDiscovery.unresolvedRelations` and `screenDiscovery.navigation` counts rather than invented. Component templates remain placeholders until Svelte and Angular language adapters exist. The inventory run also opens the project root `tsconfig.json` with the project-installed official TypeScript compiler, resolves any extended framework-generated configuration through that compiler, and scans only the TypeScript source files selected by the program; it never parses non-TypeScript component markup or handwrites ambient declarations. These program facts follow the session and fetch proof rules in the source model. A missing or unusable tsconfig or TypeScript installation records a precise `compiler-oracle-unavailable` diagnostic rather than invented facts. An explicit `dui.json` profile, `--url`, `--build-dir` or `--capture` keeps its existing host, entry path, scenario, width, and capture contract while reusing the framework route inventory's concrete routes instead of falling back to a root-only HTML link crawl (`screenDiscovery.mode: "route-inventory+links"`), and attaches `source-model.json`, template screen nodes, provable `linksTo`/`redirectsTo` edges, and `unresolvedRelations` to the runtime archive; parameterized `routeTemplate` entries and redirect sources are never fabricated as runtime capture paths, and missing framework route artifacts never break explicit `--url`, `--build-dir`, or `dui.json` runs.

Each capture also gets a thumbnail, `thumb-IMAGE`: a copy 200 px wide, written after capture and again whenever it is missing. A map card at most 200 device pixels wide on screen draws the thumbnail, and a wider card draws the PNG, so a zoomed-out map of hundreds of screens does not load every full-size capture. Cards load their images only when they come near the viewport. The PNG stays the verification evidence.

Run `dui map . --url http://localhost:4200/` to map a running local web app. dui starts at that address and follows same-origin links in the HTML it serves. With `--capture` it renders each page in Chromium, follows the links on the rendered page and runs the layout checks. This works across web frameworks, including Angular. In a Vite project dui also reads the router first, so routes that no link reaches are mapped too, and `screenDiscovery.mode` is `router+links`. Use this for an app that needs its dev server, such as `configureServer` middleware or `server.proxy`. When the built-in host renders such an app blank, the report says so in `screenDiscovery.devServerHint`. Source analysis of framework-specific routes, guards, component inputs and states requires rules for the project's compiler and router.

Run `dui map . --build-dir dist` after building a static deployment. dui serves that directory on a temporary loopback port and maps the reachable pages at 375 and 1280 px by default, capturing them with `--capture`. Set `path` in `dui.json` for a different HTML entry and `spaFallback: true` for a history router served from `index.html`. Vue Router, SvelteKit with adapter-static, Astro static output and Preact with preact-iso share this path. Use `--url` for a deployment that requires a running application server. Pages behind authentication or without a reachable link need project-supplied entry points or session data.

Run `dui map PATH` on a React Navigation, Expo Router or Flutter app package to map its route declarations without a device. React Navigation and Expo Router use the project's TypeScript installation. Flutter uses the Dart SDK and a locked analyzer package which dui prepares in its own cache on first use. Point at the app package within a monorepo or select it with `appRoot` in `dui.json`.

Open the resulting archive with `dui open`. Source cards identify the declaration and its file and line. Named registrations can have a navigation key instead of a URL. Conditional and parameterized routes keep their expressions or patterns. Unresolved declarations appear in the discovery limitations. Source-only maps have zero planned cells, zero captured cells and zero attempted captures. Native appearance, transitions and runtime coverage require capture evidence.

When a recorder has opened a native route, save its PNG and write the following JSON alongside it. Copy the snapshot ID and the matching declaration ID from the source run that corresponds to the recorded build. The recorder supplies the actual route and logical viewport width. `runtime` accepts `android`, `ios`, `web` and `desktop`.

```json
{
  "sourceSnapshot": "<snapshot.id>",
  "captures": [{
    "screenId": "<graph.nodes[].id>",
    "runtime": "android",
    "observedPath": "/settings",
    "width": 393,
    "image": "settings.png"
  }]
}
```

Run `dui map attach SOURCE_RUN recordings.json` against the original local source archive, then open the new output with `dui open`. Each attached card keeps its source location and shows the recorded image. The archive records the PNG dimensions, runtime and observed route. An imported image is marked `unverified` because its association comes from the recorder. Audits report these cells separately under `importedRecordings`; they are evidence attachments outside the automated captured-renderable denominator. Use one capture per declaration, runtime and width in a recording set.

For iOS evidence, install the app’s simulator build on an iPhone simulator and capture a route after checking that its expected content is visible. Record the logical width, PNG dimensions, route and app revision. The simulator checks use public sample data. A standard run verifies the images on the runner. Explicitly requested fixture exports contain PNGs and expire after one day.

### Following links in a card

A link in the selected card leads to its screen on the map. The browser viewer and `dui desktop` share the [rules](../../adapters/render-gpui/src/viewer/links.rs) and have their own controls ([browser](../../adapters/render-gpui/src/viewer/travel.rs), [desktop](../../apps/desktop/src/view/travel.rs)).

| Input | Effect |
|---|---|
| First click or tap on a card | Selects the card |
| Click or tap on a link in the selected card | Moves to the screen and selects it |
| Alt+click on a link | Inspects the link |
| **Click: go** or **Tap: go** in the bar | Switches to **inspect**, so a click or tap inspects. A phone needs no Alt key |
| `L`, `Shift+L` | Chooses the next or previous link and brings it into view |
| `Enter`, **Go** | Follows the chosen link |
| `Backspace`, **Back** | Returns to the previous screen with its state, its chosen element and the position of the map |
| `Shift+Backspace`, **Forward** | Repeats a move that Back undid. A new move clears these steps |

The keys do nothing special while a text field has the focus. A drag still moves the map. The history keeps 100 steps and skips screens that are gone. The box in front takes the click, in the order the page is painted. The model has no `pointer-events` yet, so a box that lets clicks through on the real page still takes them here.

The bar below the selected card describes the link under the pointer, which has a thin outline, or the chosen one, which has a thick outline:

| Text | Meaning |
|---|---|
| `<route> · Discovered` | The model declares the link. Its line on the map is dashed |
| `<route> · Observed` | A run made this transition. Its line is solid |
| `Stays on this screen` | The address is the card's own route, also with another query or fragment |
| `Unresolved, no screen · <address>` | No screen of the map has this address |
| `Unresolved, several screens match · <address>` | A replay came to this address and several screens match it |
| `Unresolved · address computed at run time` | The model has no literal address |
| `External, not opened · <address>` | The viewer never opens or requests it |

An address must match a route of the map. The viewer resolves a relative address against the card's route. It compares the whole address first, then without the fragment, then without the query. A trailing slash does not matter. Case does. A base path stays part of the address, `<base href>` is not read and every absolute URL is external. The viewer matches no route pattern: a link to `/orders/1` stays unresolved when the map only has `/orders/:id`. If several screens have the address, the first in map order is used and the bar says `first of <N> screens`. If an edge of the model and the address of the element disagree, the edge wins and **Inspect** shows both.

**The notice on a card.** When a picture is old, still computing or missing, words over the card say so with up to eight lines of the reason. They stand at the top of the card. When that would hide something and the same room at the bottom is free, they stand at the bottom, so a short page stays visible. A small card shows fewer lines when only those fit beside its page. A chosen link always stays in sight. The **Inspect** tab, and the panel of `dui desktop`, has the whole reason in full lines. In a narrow window of the Web viewer, tap the card and then **Inspect**, or press Enter and `i`. `Current page not drawn` means that there is no picture of what the server has now; the reason says why. A page whose scripts ask for sizes that are not known yet, such as a chart, runs again once they are. On its first opening the card shows the page as it is before that, with `Not final, still measuring`. The final picture takes its place by itself. If none comes, the label becomes `Not final: a part is missing`, with the reason. A card that is too narrow for either says `Not final` in smaller letters, and one that has no room for that keeps the colored line of the notice. After a save the last complete picture stays until the next complete one. It also stays, marked as old, when an open page draws itself again and gets no answer about a size; a fresh page is opened then. The `times` of such a picture have `partial: true`, and its condition is never `current`. Whatever else is said about the page, such as that it computes for long, the card says `Not final`.

A [step that left the screen](state-machine.md#replay-departure) in a replay decides before the edges of the model and the address of its element, and is observed when it was seen in the state that the card shows. The viewer reads it from the executed model of that screen, or from [`departures`](state-machine.md#saved-departures) in a saved map of all screens. A step seen in another state leaves the link as it is, and the details name that state. A saved map from before that list keeps only a diagnostic, so its links are `Discovered`. A step whose target is a tree address (`scoped`) is tied to no element. In a narrow `dui desktop` window the inspector covers the map until a link is chosen or followed. A tap on the card beside its links opens the inspector again. Screen readers do not hear the text of the bar.

### Read-only viewer coverage

Use an existing built project and save the following as `viewer.json` outside the project being inspected. Run the commands from the repository root with the specification and reports there, or adjust the paths. Set `DUI_BIN` to the same executable used for mapping (default `target/debug/dui`). Only the replay runs the built client. Each execution uses an isolated temporary home with `DUI_OFFLINE=1`. Source files and archives stay unchanged.

```json
{
  "viewports": [[390, 844], [1440, 920]],
  "apps": [{
    "id": "products",
    "map": "products-map.json",
    "language": "en",
    "expect": {
      "/en/products/tea": {"locale": "en", "heading": "Green tea", "links": ["/ko/products/rice"]},
      "/ko/products/rice": {"locale": "ko", "heading": "이천 쌀", "links": ["/en/products/tea"]}
    }
  }]
}
```

```sh
dui map examples/locale-products > products-map.json
npm run --silent check:viewer-coverage -- viewer.json > coverage.json
npm run --silent check:viewer-coverage -- viewer.json --app=products --route=/ko/products/rice > one.json
npm run --silent check:viewer-coverage -- viewer.json --jobs=2 --reuse=coverage.json > next.json
npm run --silent check:viewer-coverage -- --summary coverage.json
```

Use `--jobs=2` or `--jobs=3` only when memory permits. The default is one job. Each job expands a private copy of the model with a temporary home, an offline flag and no inherited application credentials. An app may specify an HTTP(S) `origin` without a path and a local `inputs` file relative to the specification to replay an explicitly selected environment. Supply only trusted, sanitized inputs. The runner appends the mapped route, checks the initial URL and records hashes of these settings.

`--reuse=coverage.json` accepts a trusted local report for exploratory iterations. Matching executed cases retain their original diagnostics and timing. Blocked cases run again when possible. Filters never fill excluded cases from a previous run. The key covers the tools, build, model, archived assets, selected inputs, route inventory and expectations. A report written by another build of the tools, including the earlier TypeScript ones, is not reused. Checksums detect accidental changes. Use a fresh run without reuse for release evidence and whenever external context changes. Never overwrite the input report via shell redirection.

`summary.projects` separates routes from cases. `missingScreenChecks` counts cases without an executed heading, control or link check, including source-only checks. `matchedScreenChecks` requires all declared expectations on such a case to match. Check `withBlockers` separately. `freshElapsedMs` sums new execution times, which can overlap across workers.

A blocked replay can include an `executionCause`. The summary groups it under `execution:` while keeping the original failure reason. The groups distinguish incomplete HTML parsing, script origin, file availability, execution order, import maps, script execution, boot data, document changes and component provenance. Only the first recognized leading diagnostic is classified. The category contains no script URL or path and grants no execution credit.

For static documents, the CLI also emits a bounded `scriptBlockers` set for rejected classic scripts and import maps. Each case with valid structured evidence contributes once to `scriptGroups` under the sorted combination of classes. An absent set means the combination is unknown. These groups do not change the primary cause or scores.

For a blocked `unproven-document-mutation` replay, `mutationPattern` describes the structures observed together in the selected snapshot and its mutation history. `mutationGroups` counts one sorted combination per case. The readiness report includes only matching planned cases. The labels distinguish scripts, styles, links, controls, graphics, fallback markup, other elements, cloning, fragment insertion, detachment, removal, reinsertion and shadow hosts. They omit application text, URLs, paths and custom names. They do not establish causality or change the execution result. Older reports, incomplete trees, inconsistent counts and trees above 250,000 nodes have no group. This diagnostic bound does not limit execution or rendering.

For a blocked `script-execution` case, `rectangleGroups` counts one sorted combination of nonzero live lookup misses per case. The categories are `layoutLimit`, `missingBox` and `noReply`. Repeated calls do not inflate the case count. The readiness report includes only matching planned cases. Missing, malformed or all-zero counters contribute no group. See [live layout evidence](source-model.md) for the distinction between snapshots and calls.

For each execution, `timeEvidence` records the settle time, the worker bounds (8 states and 10000 ms after settle) and both truncation flags. The first entry of `offeredTimes` must equal the settle time. Later entries must increase within the horizon. A selected time must be offered. Coverage and readiness report `timeGroups` as `count`, `horizon`, `count+horizon` or `missing`, counting each affected execution once. Readiness counts only fresh executions matching the plan. Missing or contradictory evidence, including older reports without the flags, adds `time-evidence-missing` and prevents a clean replay. A confirmed limit still adds `truncated-states`.

When the local loader confirms an absent module, `missing-module-entry` identifies the client entry and `missing-module-dependency` identifies an import, including a dynamic import. For a missing entry, select the matching compiled output directory. For a missing import, check that the full build was copied. Application error messages, unavailable paths and older reports without loader evidence cannot establish either cause. The original failure status and labelled static fallback remain in place.

**A page that ships no markup.** A page whose body has no element is executed when a script in it runs, also a script in the head. Without markup and without a script nothing is executed, and the card says `execution-input-missing`.

**A page that draws nothing.** When a page has run and nothing in its body can be seen, its card says `execution-mount-unproven` with the reason that it draws nothing, for a page of a build and of a running server. The card keeps the labelled static preview, which can show a text that the scripts took away. `dui expand --execute` of a build keeps the status `executed`, because it returns the measured model and not a picture, and has the same reason in `execution.evidence.drawsNothing`. An empty page inside a frame is a part of the picture around it. See [what counts as nothing](source-model.md#shown-state).

Use `heading` for one required `h1`, or `headings` for a nonempty list of all expected `h1` texts in document order. The list preserves repeated headings and joins inline text before normalizing whitespace. A missing, extra or reordered heading fails the check. Both forms exclude hidden subtrees using the same content filter. Neither establishes pixel visibility.

For responsive controls, add `"controlsByViewport": {"390x844": ["contenteditable"], "1440x920": ["textarea"]}` to a route expectation. Each exact size must be present in the coverage specification. Its controls are required together with any common `controls` at every selected time. Other sizes inherit only the common checks. The `contenteditable` marker requires an explicit empty, `true` or `plaintext-only` declaration on a non-native element in the filtered tree. A role alone does not count. This checks markup only. It does not test editing or visibility.

Each app uses the JSON output of `dui map`. Paths are relative to the specification. For a separate static build, supply `root` pointing to the served directory. The default is the archive’s `browserless-next`. The report records SHA-256 digests of the model and build. Set `build` to the recorded build digest to require a match. Add `times: [500]` to replay an offered time in milliseconds alongside the combined state. Mapped cell locales take precedence over `language`. Expectations may also specify a source file (`source`) and required element names (`controls`).

For a multilingual archive without cells, set `routeLocales` on the coverage app, for example `{"/ko/": "ko-KR"}`. It selects the input language for an exact local pathname. A trailing slash matters. Bindings never add routes. Conflicting or multiple mapped languages block replay with `ambiguous-locale`. With neither a binding nor a mapped language, replay uses `language`. The `locale` in `expect` only checks the observed document language.

The report separates screen and component inventory, local slots, settled text or controls, links to mapped paths, locale, time selection, missing resources and layout reads. A declared link does not prove a click. Pixels, authentication and interactions stay untested. Content signatures flag possible repeated shells. They cannot establish visibility or rendering fidelity. A preceding measurement and a non-finite write show order only. Blocker counts overlap. Filtered runs retain the other runnable cases as untested. Use `--summary` on a saved report for analysis without execution. Reports contain project paths and diagnostic evidence. Keep them local.

`layout.intersections` retains the selected checkpoint’s observer totals, including checks beyond the sample limit. Missing totals remain `null`. Unresolved checks add `intersection-unknown` to the case. The report also records `intersection-layout-limit` and `intersection-attempt-limit` when those limits prevented answers. A withheld notification can leave content hidden even when a heading matches. These blockers do not change execution, expectation matches or numeric layout diagnostics.

`layout.pendingResizeGroups` counts pending registrations by the first layout proof failure in the final round, including unresolved styles and containment. Missing targets, discarded delivery snapshots or replacement registrations after a callback (`delivery-invalidated`), other unproven live deliveries and truncated reads have separate groups. The summary counts affected cases once per reason. These groups do not attribute a numeric write to an observer.

When a live resize snapshot exceeds a budget, `pendingReason` and `layout.pendingResizeGroups` identify the first limit reached. The limits are 256 queued registrations (`delivery-registration-limit`), 16,384 document elements (`delivery-element-limit`), 524,288 HTML code units (`delivery-html-limit`) and 1 MiB each for UTF-8 HTML and the wire request, with an 8 MiB decoded request cap (`delivery-byte-limit`). Missing targets take precedence in the summary. An unknown live delivery without a specific reason still appears as `delivery-unproven`.

For browserless layout reads, a spec-inert unmodeled declaration does not by itself block a measurement. The clean-room effect table can prove a property paint-only, prove that one winning stylesheet declaration is exactly the spec initial literal (with literal zero lengths equal across length units), or prove that the property's display applicability excludes the element's proven display type. The model keeps the original style diagnostic. Non-initial values, `var()` or substituted text, CSS-wide keywords, multi-token values, duplicate or ambiguous winners, element-attached declarations whose competition cannot be reconstructed, undecided display types, other layout uncertainties, and an inherited non-initial value on an ancestor with element descendants still block the affected measurements.

Animation declarations are scoped by the effect their keyframes can have ([layout](layout.md)). A paint-only animation never blocks a measurement. A transform-family animation leaves box layout unchanged, so the element's untransformed metrics and the geometry of siblings and ancestors can still be proven, while the element's transformed visual rectangle and affected scroll sizes stay unknown; the bridge answers such a box's untransformed metrics only when the worker still measures visual rectangles for it (`visualRectRequired` in the measurement protocol). An animation proven finished inside the quiet window before the measured state, with no retained fill, has no effect. Layout-affecting or unknown keyframes, infinite or paused animations, unresolved `var()` names and ambiguous inline animation evidence keep the broad guard.

Browserless reads answer a clipped vertical `display: -webkit-box` clamp from `dui-layout` once expansion has mapped it to `maxLines` ([source model](source-model.md)). This covers truncated text as well as text that fits. The line count includes inline objects and forced breaks such as `<br>`. Scroll extents of a clamped box stay unknown, because Chrome counts the suppressed lines in `scrollHeight` while the specification does not. Clamps across block children, inline-level clamps, visible block-axis overflow and every other legacy box stay unverified.

### Read-only viewer release criteria

Review the original projects before running discovery. Freeze the expected routes, locales, states and screen IDs independently of the map. Use one stable ID per screen across variants. Run fresh viewer coverage at 390×844, 768×1024 and 1440×920. Keep the reports local. Supply all report paths relative to the inventory, the SHA-256 of the exact dui executable, upstream commit and build and model hashes. Include `inputsHash` and `originHash` when used. Reused rows and legacy reports without executable identity cannot establish readiness.

Coverage rows for recovered sessions retain only the source category and mock flag in `sessionEvidence`. Their `stateMatch` is `unverified` and they carry `mocked-session` or `session-unverified`. A successful retry demonstrates execution under the fixture. It cannot verify the default state or authentication.

Coverage records `mockedResources` from answered requests and the selected stylesheets. Declared responses, including image and stylesheet fixtures, add `mocked-resource` and leave `stateMatch` unverified. Coverage keeps no response bodies, request URLs or headers from these records. If the evidence is missing, including in older reports, `resource-evidence-missing` prevents a clean replay. Run fresh coverage for release assessment.

The `dui expand --out` summary and executed coverage rows include `unknownSheetCount`. This counts unreadable sheets and incomplete imports that could apply to the selected screen. Media conditions proven false are excluded. A positive count adds `unreadable-stylesheet`. Missing or invalid counts, including older reports, add `stylesheet-evidence-missing`. Execution can succeed with either diagnostic, but the replay cannot count as clean. Coverage omits URLs and CSS text.

Coverage reports use `inputEvidenceVersion: 1` by default. Pin `inputsHash` to the SHA-256 of the explicit input file or, if omitted, the model's sibling `source-inputs.json`. For file-backed assets also pin `inputAssetsHash`, the SHA-256 of the JSON encoding of unique `[relativeFile, sha256]` pairs sorted by file name in JavaScript string order. Use `npm run --silent digest:viewer -- inputs FILE` to calculate both from the reviewed files. Omit a digest only when its input is absent. Older reports cannot distinguish absent inputs from automatic selection and require a fresh run.

Offline coverage uses `dui expand --execute --out FILE --omit-expansion-report --omit-static-fallback`. Use separate paths for the model and execution report. The last option is incompatible with `--cascade-report`. On execution failure the command returns a JSON summary with `status: "execution-failed"`, `output: null` and `execution.fallback: "omitted"`. It keeps available execution diagnostics and skips writing the substitute model. Check the status before reading an existing output file. Normal expansion and the viewer keep the labelled static fallback.

For an offline replay with remote resources, set the project’s `stylesheetCache` to a dedicated directory relative to the coverage specification. Use only the `entries/` and `blobs/` of a v1 remote cache, with at least one entry and up to 64 KiB of metadata each. Each entry falls into one of three kinds:

- **Stylesheets:** a `200` `text/css` response; at most 32, 1 MiB each.
- **Fonts:** a `200` response with a font content type and a matching signature, from a direct HTTPS URL that answered without a redirect and with `Access-Control-Allow-Origin: *`; at most 96, 4 MiB each and 24 MiB in total.
- **Runtime resources:** every other `2xx` response, which execution read (images, SVG, script reads); the CLI runtime loader budgets apply: at most 96, 8 MiB each and 32 MiB in total.

Each URL counts against its budget even when URLs share a blob. Every blob must match its hash and recorded size, and no blob may be unreferenced. Unrelated files and symlinks are rejected. Pin `stylesheetCacheHash` in the independent inventory using `npm run --silent digest:viewer -- stylesheets FOLDER`. The report uses `inputEvidenceVersion: 2` and records the digest. Each job gets its own copy. Changed bytes invalidate reuse. Without this option the cache stays empty. Missing fonts and unmeasured pixels remain unverified.

The same cache can include up to 96 optional font responses alongside the CSS. Each recorded request must use a direct HTTPS URL without credentials, fragments or redirects, return status 200 and allow anonymous cross-origin access with `Access-Control-Allow-Origin: *`. The byte count, SHA-256 and signature must match the recorded `font/woff`, `font/woff2`, `font/ttf` or `font/otf` response. Allow at most 4 MiB per font and 24 MiB total, counting each URL even for shared bytes. The snapshot digest covers all entries and blobs. A matching signature alone cannot establish decoding or glyph use.

For a build whose public assets live in a subdirectory, use `dui expand --execute --execute-asset-prefix /site/v1/` with the selected build root. This binds `/site/v1/assets/page.js` to `assets/page.js` under that root and keeps the page URL, route and component proof unchanged. Use a single absolute directory of unescaped ASCII segments with a trailing slash. The document must own its scripts. A second directory at the same prefix inside the build or a separate module override prevents execution. Only same-origin files within the prefix can supply local modules, stylesheets and images. Remote intake is disabled for this mode. Unresolved bindings stay unverified. Static discovery is unchanged.

Set `assetPrefix` on the coverage project and pin the SHA-256 of its exact UTF-8 value as `assetPrefixHash` in the independent inventory. Omit both for a root deployment. Coverage checks the executor's prefix and separates cached results by prefix. A different or missing binding cannot supply release evidence.

When the same directory serves the HTML page and its assets, use `--execute-site-prefix /site/v1/`. The viewer resolves relative scripts from the deployed page URL before checking local files. The page needs one screen, one route, a unique HTML digest and matching file bytes under the mapped build root. A copied root or a second route for the same file cannot establish the binding.

For `sitePrefix`, coverage reads `projectRoot` and `app` from the model’s adjacent `snapshot.json`. The selected build must resolve to that application directory before preflight, reuse or execution, and still resolve there afterward. A byte-identical copy requires its own map. An asset-only `assetPrefix` does not assert ownership of the HTML directory.

A static route `/guide/` backed by `guide/index.html` runs at `/site/v1/guide/`. The selected body must retain every original element and text node object in its original document order, with the same text and hidden, inert and accessibility flags. Generated nodes are ignored for this comparison and must independently satisfy the static-document mutation proof, so a generated wrapper can enclose original markup; reordering or replacing original nodes still invalidates the binding. Attribute changes still pass through the usual mutation and style checks. For a client module page such as `/guide/page.html`, the original `main`, its heading and their text must survive successful hydration. If there are several `h1` elements, exactly one must be outside nested `article` elements. Each heading must retain its identity, title and order, and each article heading must keep the same owning article. Empty or explicitly hidden headings cannot supply this proof. A directory index cannot establish this module proof. A fragment listener alone cannot displace the binding. A changed fragment, a history write, a replaced body or a different document invalidates it. Component, resource and layout checks still apply. For coverage use only `sitePrefix` and pin its SHA-256 as `sitePrefixHash`. Site and asset bindings are separate evidence.

A blocked coverage row can include `observedNavigation` when a settled same-origin path or hash changed in the selected state. It compares the destination with the project’s `expect` keys, reports `exact`, `trailing-slash-difference` or `unlisted`, and records the document language when available. Only reviewed paths are shown. Query-bearing destinations are omitted. This observation applies to that run alone. It cannot establish a route registration, alias, unconditional redirect, authenticated session or verified screen. The failure and the independent inventory stay unchanged.

Before collecting reports, optionally run `--preflight` on the independent inventory. It reads no reports or measurements. It lists routes and locales missing `probes` or `dynamic`, counts affected cases across times and viewports, and checks for 30 projects, 2 primary languages and at least one applicable case per interaction. An explicit `dynamic: []` records no applicable interactions for that screen. Exit 1 indicates gaps. Exit 0 means the scope is complete. Only the separate assessment below can decide readiness.

To check the actual local inputs before replay, add one `--coverage=SPEC.json` per coverage specification after `--preflight`. Select the intended CLI with `DUI_BIN`. This reads the maps and hashes the artifacts without starting the app or the CLI. It applies the scorer’s project identity checks and checks the route, locale, state and viewport of every planned case. A mismatch yields `inputsMatch: false` and exit 1. Invalid or changed artifacts can raise an error. A matching plan can still contain blocked or missing screens. This mode produces no execution or release evidence.

```sh
npm run --silent check:viewer-readiness -- inventory.json --preflight > scope.json
```

Use `--collect` to run only the independently planned cases. Set `DUI_BIN` to the pinned CLI. Pass all coverage specifications together, one `--coverage` per file. Inputs and case identities must match before execution and in the resulting report. Discovery and link checks still see all mapped routes. Runnable cases outside the plan stay untested. Missing routes remain blocked. Point the inventory’s `reports` at the combined report for the separate assessment.

```sh
npm run --silent check:viewer-readiness -- inventory.json --collect --coverage=spec.json --jobs=2 > coverage.json
```

```sh
npm run --silent check:viewer-readiness -- inventory.json > assessment.json
npm run --silent check:viewer-readiness -- inventory.json --proof=proof.json > decision.json
```

Pass multiple `--proof` files to combine independent measurements without editing them. Every file must use the same `campaign`. Within one file, each `evidenceKey` occurs once. Across files, each field and each interaction for that key may be reported only once. Keep `probes` with `geometryErrorsPx`. Only one file may supply the benchmark, with its matching `workload.binaryHash` if a workload is included. Missing observations stay unmeasured. Pixel comparison alone cannot establish that the expected content appeared.

```sh
npm run --silent check:viewer-readiness -- inventory.json --proof=load.json --proof=pixels.json --proof=observations.json > decision.json
```

The first command produces a `campaign` digest over the inventory and reports. The second consumes independent measurements from the same run. Exit 1 means failed or unmeasured criteria. Invalid evidence raises an error. Exit 0 requires a complete passing decision. These checks rely on trusted local measurements. Hashes detect mismatches and do not authenticate the producer. The following fragments illustrate the format.

```json
{
  "version": 1,
  "binaryHash": "<sha256>",
  "reports": ["coverage.json"],
  "projects": [{
    "app": "shop",
    "repository": "owner/repository",
    "revision": "<commit>",
    "build": "<sha256>",
    "modelHash": "<sha256>",
    "screens": [{"id": "checkout", "route": "/en/checkout", "locale": "en", "times": [500], "probes": ["title", "toolbar", "total"], "dynamic": ["lazyLoad", "scroll", "stateChange"]}]
  }]
}
```

```json
{
  "version": 1,
  "campaign": "<assessment.campaign>",
  "cases": [{
    "evidenceKey": "<assessment.cases[i].evidenceKey>",
    "rendered": true,
    "ssim": 0.96,
    "probes": ["title", "toolbar", "total"],
    "geometryErrorsPx": [1, 3, null],
    "criticalMissing": 0,
    "falseVerified": 0,
    "localeMatched": true,
    "dynamic": {"lazyLoad": true, "scroll": true, "stateChange": true}
  }],
  "benchmark": {"machine": "<machine>", "platform": "<platform>"}
}
```

Declare ordered `probes` and applicable `dynamic` checks on each inventory screen before measurement. Use `[]` for no applicable interactions. Each required interaction needs a clean replay and a positive observation for every planned variant. An omitted scope or a capability with no applicable case stays unmeasured. Unplanned probes earn no credit. A `null` probe is a known failure. Each of the two required languages must independently meet 99% locale correspondence. A planned locale alone earns no credit. A geometry probe must intersect the viewport on both sides. A box entirely outside it counts as missing.

Every case needs independent render, language, critical-content and verification checks. Record the absolute maximum error across x, y, width and height for each preselected key element. Use `null` for a missing probe. Collect SSIM from aligned reference and viewer images. A screen passes each screen-level check only when every required variant passes. Blocked cases stay in the denominator. Execution and matched headings alone cannot establish visibility.

To calculate pixel and geometry evidence offline, add an ordered list such as `"probes": ["title", "toolbar"]` to each relevant inventory screen before assessment. Capture both sides independently at the same route, state, locale, time and viewport, with one pixel per CSS pixel. Supply opaque 8-bit RGB or RGBA PNGs up to 16 MiB each inside the pairs directory. Record viewport-relative boxes in CSS pixels.

```sh
npm run --silent measure:viewer -- assessment.json pairs.json > pixels.json
```

```json
{
  "version": 1,
  "campaign": "<assessment.campaign>",
  "cases": [{
    "evidenceKey": "<assessment.cases[i].evidenceKey>",
    "reference": {
      "image": "reference.png", "sha256": "<reference SHA-256>",
      "boxes": [{"id": "title", "x": 32, "y": 20, "width": 240, "height": 48}]
    },
    "viewer": {
      "image": "viewer.png", "sha256": "<viewer SHA-256>",
      "boxes": [{"id": "title", "x": 33, "y": 22, "width": 240, "height": 48}]
    }
  }]
}
```

The tool checks image hashes and dimensions, rejects uniform images and never launches a browser. It averages luminance SSIM over valid 11×11 Gaussian windows (σ = 1.5, RGB weights 0.299/0.587/0.114, population moments, constants 2.55² and 7.65²) and clamps the result to [0, 1]. This does not detect every color difference. Missing, ambiguous or invalid boxes produce `null` in inventory order. Merge the resulting fields into the corresponding proof cases by `evidenceKey`. Supply `rendered` and other independent observations separately. The tool cannot confirm capture origin, state or semantic alignment.

There is no minimum screen count. `replay.screens` reports unique screens. Every planned screen still counts toward quality rates. `replay.impact` ranks problems by affected repositories, then unique screens and replay cases. A known execution cause refines a blocked case in this ranking. The original `replay.causes` counts are unchanged. A case can have several problems. Use `replay.byProject` to inspect execution outcomes per repository. The `observations` counters report only independent measurements. A blocked case can prevent a release without proving an image or language mismatch.

Require at least 30 independent open-source repositories, at least two languages, 99% discovery, 99% successful rendering, 99% locale correspondence, 98% of geometry probes within 4 px and 95% of screens with SSIM ≥ 0.95. Require zero missing critical items or false verifications and passing evidence for lazy loading, scrolling and state changes.

In `benchmark`, record millisecond arrays for first map, analysis of 100 screens, switching and reload. Maximums for `firstMapMs`, `hundredScreensMs` and `switchMs` are 3,000, 30,000 and 100. The nearest-rank p95 of `reloadMs` must be ≤ 500 with zero `missedUpdates`. Require `panZoomFps` ≥ 60, `normalPeakBytes` ≤ 1 GB and `largePeakBytes` ≤ 3 GB in decimal units. Require `largeProjectScreens` ≥ 1,000, `elementsOnScreen` ≥ 10,000 and `runs` ≥ 1,000. Record zero `crashes`, `sourceWrites`, `unauthorizedRequests`, `sensitiveDataLeaks` and `defaultBrowserLaunches`. Record only observed counts. Leave missing measurements absent.

Run the optional CLI and server load check with the same executable as the reports. It writes a partial proof for this campaign and never changes the reviewed projects. It checks the first map of 10 generated HTML pages and a copied TSX fixture, 100 and 1,000 pages, and 10,000 ordered list items on one page. The reload timer runs from each of 30 completed fixture writes until the server returns a patch containing the new literal. Stability covers 1,000 separate two-page map processes, each with a different title verified in the model. A crash, missed change, stale output or binary mismatch aborts collection. The output leaves browser paint, switching, frame rate, peak memory, safety monitoring and independent case observations unmeasured. Keep any existing measurements in a separate file.

```sh
npm run --silent measure:viewer-load -- inventory.json /path/to/dui > load.json
npm run --silent check:viewer-readiness -- inventory.json --proof=load.json > load-decision.json
```

The load check rejects a different report inventory before starting. It compares file contents and metadata around each map and checks the copied project throughout reloads, allowing only the intended fixture edits. These comparisons run outside the latency timers and can warm the filesystem cache. `workload.checkedMaps` counts completed map comparisons. They cannot rule out transient writes, so `sourceWrites` remains unmeasured.

Add `--observe-inputs` to watch generated input directories recursively during map batches and reload. This option uses inotify on Linux and kqueue on macOS. Each window must detect a short-lived file in a sibling directory before and after the workload. A watcher error, an unexpected path or a missing probe or expected edit stops collection. Only the repeated page and reload source may receive harness edits during their respective windows. File snapshots still apply. `workload.inputWatch` reports `observedWindows` and `transientProbes`. Filesystem notifications can be delayed, combined or dropped and cannot identify the writer. Keep `sourceWrites` unmeasured without separate evidence.

Append `--map-rss` after the binary path to run four additional maps on fresh inputs. `workload.mapRssBytes` reports peak resident bytes for 10, 100 and 1,000 pages and one page with 10,000 items, using `/usr/bin/time` on macOS or GNU time on Linux. Missing or invalid readings abort this option. The peaks cover individual map commands. They exclude the open viewer and cannot establish `normalPeakBytes` or `largePeakBytes`.

No tool currently measures card switching, frame rate or the memory of an open viewer. The former `--viewer-session` option drove the React viewer removed on 2026-12-21. Leave `switchMs`, `panZoomFps`, `normalPeakBytes` and `largePeakBytes` absent until a check of the GPUI viewer supplies them. The release decision reports each of them as unmeasured. Keep a single benchmark file per campaign.

### Plan languages by path

In a web manifest (`dui.json`), root-level `routeLocales` selects one language per exact pathname. It creates no routes. Query strings and fragments do not change the binding. Each value must be a language tag in `locales` if that list is nonempty. Unbound paths retain the usual language choices.

```json
{
  "path": "/en/products/tea",
  "scenarios": [{ "path": "/ko/products/rice" }],
  "locales": ["en", "ko"],
  "routeLocales": { "/en/products/tea": "en", "/ko/products/rice": "ko" }
}
```

For Next.js App Router, automatic discovery checks the selected app's `.next/app-path-routes-manifest.json`, version 4 `.next/prerender-manifest.json` and matching nonempty HTML under `.next/server/app`. Only uniquely owned, single-segment parameters with unescaped ASCII values qualify. Manifests are limited to 8 MiB each. Automatic expansion admits up to 4,096 proven paths and 8 MiB of encoded route records in total. Exceeding either budget retains the templates and reports a route-state diagnostic without publishing a partial list. Planning shares the route and locale tables across cases. The existing execution archive byte limits still apply. Static paths take priority under `maxRoutes`. An explicit `path` or `scenarios` prevents automatic additions from dynamic templates.

A single `locale` or `lang` parameter can bind a path when its value matches `locales` or a catalog name under the app's `locales/` or `messages/` directory (`localesDir` overrides the directory). Automatic catalog discovery accepts JSON objects up to 2 MiB. Explicit bindings take priority. A planned language does not verify a translation, cookie or server response. Use the browserless execution result to check the selected document. See [state candidates](source-model.md).

Run the [bilingual example](../../examples/locale-products) locally to inspect both routes. Each prerendered screen uses its concrete path as the card title. The public demo excludes this regression fixture.

### HTML cards

For source-model previews, the selected component’s root `html` supplies its resolved `lang` and `dir` to the isolated document or the body wrapper inside that card. Nested elements can override them. SVG `title` and `desc` directly inside a modeled graphic keep plain text as metadata. The renderer omits unsupported markup there and records uncertainty. These attributes alone do not verify that a translation is correct.

A web capture saves `HASH-WIDTH.html` next to its PNG and records it in `observation.htmlSnapshot`: `file`, `bytes`, `fidelity` (the share of pixels that differ when the snapshot is rendered back at the capture width; measured after capture, in the capture browsers, and reused while the snapshot and PNG are unchanged), `omitted` (resources that could not be inlined, such as cross-origin images or a canvas the browser refuses to read) and `assets`. A font or image of at least 8 KiB is stored once per run as `asset-SHA256.EXT` next to the snapshots, and the snapshot refers to it by that name, so screens that share a font do not each carry a copy. `assets` lists the names a snapshot uses. The snapshot has no scripts. Inputs keep their values, open dialogs stay open, and animations show the state they had when the PNG was taken.

The map draws a card from its snapshot when the card is at least 320 CSS px wide on screen and `fidelity` is at most 0.5 %. Otherwise it draws the PNG. At most 12 snapshot frames are mounted at once; cards outside the viewport go back to their PNG. A frame is sandboxed without scripts or same-origin access, and the viewer serves snapshots with a content security policy that allows only inline styles and images and fonts from `data:` or the run's shared assets on the viewer. Snapshots are served with a `<base>` under `/archive/r/RUN/`, so asset names resolve within their run. The PNG remains the verification evidence, and the inspector says which of the two a card is showing.


### Width preview

In the inspector, **Width preview** shows the selected screen at any width from 320 CSS px.

When the project can run (the same conditions as **Responsive preview**), the screen is rendered from its source at that width in the running app, through the live session, scripts included. The frame follows the width as it changes. It is not recorded as a capture and does not count toward coverage.

Otherwise, for example for an archive opened away from its project, the capture's HTML snapshot is laid out at that width instead, starting from the captured width nearest the chosen one. A snapshot keeps the page's style sheets with their media queries, but layout that scripts choose at another width (for example a component that renders a different menu below a breakpoint) is not in it. A captured width is labelled as captured; any other width is labelled as an unverified CSS reflow preview. If the live session cannot be opened, the dialog says why and shows the snapshot.

To say how far a snapshot can be trusted at other widths, a run with `"htmlReflow": true` in its manifest renders every screen's snapshot at that screen's other captured widths (same state, scenario and locale) and compares it with the PNG taken at that width. `report.json` records each pair in `htmlReflow.pairs` with `path`, `from`, `to` and `mismatch`, plus `measured`, `reused` and `ms`. Snapshot and PNG names are hashes of their content, so a pair measured before with the same dui and Chromium build is read back from `~/.dui/reflow` instead of rendered again; a run whose captures all come from the cache measures nothing. The snapshot preview lists these results and, when any pair of the screen differs by more than 0.5 %, warns that scripts also change the layout.

### Canvas validation

Run the [GPUI viewer checks](../../.github/workflows/gpui-viewer.yml) against a [local bundle](render-gpui.md#serve-a-saved-run).

Verified with the npmgraph archive: two screen nodes, one discovered link with its origin and selector evidence (marked not replay-verified), and four images at 375 and 1280 px. Chrome checks covered expanding states and widths, opening a live session from the selected screen, editing boolean and enum controls on the two-control inspect fixture, saving a verified revision, returning to overview with the selected screen preserved, keyboard focus return, reload and Back. The installed CLI still opens the standalone gallery.

For new maps, a directed link joins two captured screens when the source DOM contains a same-origin anchor to the target URL. Repeated anchors produce one edge. The viewer shows the edge at the widths where the anchor was observed. This records a navigation option; confirming that it works requires replay.

A link edge starts at the anchor that leads to its target on the card, not at the card border. On a captured card the viewer reads the anchor from the capture's recorded element tree: an `a` element with an `href` that resolves to the target path and a non-empty rectangle. On a model-rendered card the viewer measures the elements already laid out by the approximate model renderer for that card. An element qualifies when the source model records the link edge at that model node and resolves it to the target screen, or when it is an `a` element with an `href` that resolves to the target path. This measurement uses no capture. When several anchors lead to the same screen, the edge starts at the first in document order; selecting the card outlines the others too. The edge leaves the card straight through the nearer of its top and bottom borders, and edges leaving one card are staggered so they do not cross. On a capture the point is placed by the capture's own coordinates, so it is the same on the PNG and on the HTML snapshot; on a model card it is placed in the model viewport's own coordinates. An edge without a visible anchor at the shown width, such as a dialog edge or a link inside a collapsed menu, starts at the card border. An anchor that wraps across lines is recorded as one rectangle around its fragments, so its edge starts at the top or bottom centre of that rectangle rather than on the text. To compare, set **Map options** › **Links start at** to **Card border** (URL key `edges=card`); every edge then starts at the card border as before, and **Link element** returns to anchors.

The preview accepts one or more run directories. With no arguments it lists saved screen maps under `~/.dui/projects`. Use **Select workspace** to choose a project, recorded branch and version. The rail always contains workspace selection, theme and collapse in that order. **Map options** contains screen lookup, link mode, where links start and capture width. Selecting a card opens its details with its states, widths, verification results, missing-image reasons, observed link evidence and **Open live session**. Returning to the overview preserves the selected screen. Cards separately count not captured cells, cells unverified after capture, and unrenderable cells across the available states and widths. Source-model cards with archived input states carry a searchable **State** control, also shown in screen details. It lists the declared default first, other declared states, and type-derived mock states grouped by the inputs reachable from that screen. The URL `state` parameter remains the deep link and selected mock states show a compact `mock` marker with type and source-location provenance; finite runtime-measurement states use a distinct `measured` marker and the same provenance tooltip. Use **Hide unresolved markers** in **Map options → All map cards** for a reversible marker-free comparison. It hides the unresolved-count badges on source-model cards while preserving card and model geometry; the underlying unresolved facts remain in the archive. Screen-scoped incomplete style evidence uses the same unresolved-evidence treatment: when `documentStyle.styleEvidence` lists an unreadable initial stylesheet for the card's screen, the card includes the href and reason in its unresolved facts instead of hiding the gap. Missing style evidence is already expanded into unresolved declarations and therefore appears in the same count; neither state is drawn as verified browser-default fact.

The native desktop overview draws a spanning tree for each connected group of screens. Selecting a screen highlights all recorded incoming and outgoing connections, including links outside that tree. Arrows retain their recorded direction and evidence type. Hover previews these connections when no screen is selected.

Use one display name per project ID across branches, worktrees and versions. The first successful capture records the primary project’s `package.json` name, falling back to its root folder name. `dui history` registers names for older local archives.

Use **Find screen** or `Cmd+K` / `Ctrl+K` to filter captured routes. The arrow keys move through matches and Enter opens the selected screen. The native desktop map also supports route and display-name search. Escape returns keyboard focus to Find screen. The desktop map controls also toggle a minimap. When a successful same-origin document at `/` changes its route during mounting, the inspector shows the requested path and the observed destination.

New Chromium captures include `screenEvidence` in CLI and MCP `inspect` and in both inspectors. Capture status records the capture checks. Screen verification additionally requires a successful document response, the requested route (or an accepted entry redirect), a settled page, and screen identity evidence. A project-configured `readySelector` remains explicit evidence. Without one, dui derives an exact assertion from the source model: unconditional literal text or a literal `id`, `data-testid`, `aria-label` or `alt` attribute rendered by the route component chain. Conditional, list, opaque and runtime values never qualify. Unique facts are preferred; a shared exact fact is fallback evidence only together with the strict route match. If no fact is derivable the cell remains `unverified` with `missing-screen-assertion`. Static router redirects and router-only layouts are reported in `screenDiscovery` rather than treated as screen content; a runtime redirect is reported as `redirected` and never counts as verified. A unique same-origin canonical link is automatically compared with the observed route. The observed heading is evidence the reviewer can read. Tracked runtime API calls across `mock`, `hybrid`, and `live` modes also record `observation.apiResponses` entries with `status`, `provenance`, and optional `sha256` (lowercase hex SHA-256 of exact observed response body bytes) and `bytes` (byte length) whenever the response body is available; unavailable bodies omit `sha256` and `bytes` cleanly, and raw response bodies are never persisted. Older archives retain their recorded evidence.

In the web viewer’s **Element inspector**, turn on **Element frames** to outline the rectangles recorded in the capture. **Alignment guides** shows the selected element’s edges or the measured offset between two controls. The switches work independently and start off. To find alignment changes, the viewer compares identifiable peer controls on the same screen, scenario, state and locale with their nearest narrower and wider captures. If an edge or centerline agreed at both reference widths (within 1 CSS pixel) and no shared alignment holds at the selected width, the inspector shows the pair, the offset and the reference widths. Intentional reflow can also appear here. With insufficient comparison evidence, you can still inspect recorded edges manually. For full-page Chromium captures, dui preserves the occupied vertical scrollbar gutter while taking the screenshot. Older archives can contain rectangles measured before the browser changed the layout for painting. Recapture the page if its PNG and frames disagree.

In **Map options → All map cards**, switch **Element frames** and **Alignment guides** on or off independently. Each card uses the coordinates recorded for the image it displays. Guides mark the largest measured responsive alignment change on that card. When no such change is available, they mark the row and column shared by the most non-overlapping sibling controls in the capture. A missing or ambiguous capture has no overlay.

From the project directory, run `dui recheck RUN` to retry cells whose capture was unverified or unrenderable, or whose recorded screen verification failed. Each retry uses the archived path, state inputs, width and locale with the current project and fresh rendering. Pass `dui recheck RUN PROJECT MANIFEST` for a custom manifest. The MCP tool `recheck` takes `run`, `project` and an optional `manifest`. A new archive contains only the selected cells, links back to the source in `recheck.source`, and reports `selected`, `skipped`, `resolved` and `remaining`. The CLI exits with `5` if a target still lacks evidence. When all source cells passed, it exits with `0` without launching a renderer or creating an archive.

For PR review, capture both branches and run `dui diff --base main --regressions-only --markdown`. The comparison uses the latest archived captures for the app on each branch, skipping selective rechecks and live edits. To pin the exact runs, use `dui diff BEFORE AFTER --regressions-only`. Capture and screen verification are compared independently for the same route, scenario, state, width and locale. A check counts as a regression only when it was verified on the base and has a recorded unsuccessful verdict on the head. The JSON lists affected cells under `verification.regressions` and counts compared checks and unmatched cells. Missing evidence stays unknown. The CLI exits with `5` for confirmed regressions and `0` for a completed comparison with none. If no checks can be compared, the verdict is `inconclusive` and the regression-only CLI exits with `2`. MCP `diff` accepts `regressionsOnly: true` and returns the same verdict as data.

The **Compare base and head captures** GitHub check runs when a PR opens or updates. It checks out both event commit SHAs, builds one dui binary from the base, and captures each shared web project in a fresh archive on each side. It discovers projects from tracked `index.html` files or a `dui.json` next to a `package.json`. Nested static pages belong to their enclosing project. npm apps install their locked dependencies. If the selected profile declares a local command without a URL, each checkout runs its npm build script, when present, before route discovery. Build failures make the comparison inconclusive. An optional `dui.capture.json` supplies the runnable capture profile when it differs from the default source-map discovery. A project whose capture host cannot start makes the comparison inconclusive; the check never substitutes another host. Routes, state inputs, widths, locales and readiness checks come from each revision’s project and dui discovery. The job summary includes both SHAs, unmatched projects or cells, and recorded evidence for each new failure. A regression or an inconclusive comparison fails the check. A repair commit triggers fresh captures. PR edits (including base-branch retargeting) also re-run the check; see [Workflow §7](workflow.md#7-pull-requests) for the safe editing practice that avoids unnecessary restarts.

The map initially estimates each frame from the capture. Once rendered, measured card heights, including captions, determine row placement and link clearance. Image loads and subsequent size changes update those measurements.

A source-model render may use settled data only when the model proves it without executing the application, such as immutable static JSON through the bounded pure subset or a project-declared file-backed state. Runtime caches, layout-effect measurements, resize observers and DOM queries remain unknown to the first render even when a browser would later assign them synchronously or immediately after mount. A project that needs those values in a portable source map declares them explicitly; the viewer must not invent them. Since the 2026-12-04 execution decision ([#762](https://github.com/de-novo/dui/issues/762)), settled values for a selected state come from executing the built JS in dui's browserless runtime where that runtime is available. This paragraph governs the static fallback.

Since the 2026-12-05 default-swap decision ([#795](https://github.com/de-novo/dui/issues/795)), a source-model card first paints that static expansion. The embedded viewer queues browserless execution in the background, at most two executions at a time, keyed by screen component, state, viewport and hot source-model revision. A successful response replaces the card's model with the executed expansion. When that execution handed application code a layout answer it could not prove, the response carries `verification: unverified (layout-read-unknown)` and the card is labelled `Executed — unverified (layout-read-unknown)`; the approximate renderer still draws the executed styles and adds one whole-screen marker with the same reason (see [Source model](source-model.md)). A failure response keeps the static expansion and labels it `execution-failed (reason)`; pending, disabled and unavailable states are also labelled as static rather than silently mixed. Card metadata carries the result, reason, language and language-source provenance. A hot-reload revision invalidates stale responses and cancellation reaches the sandboxed worker while it is still executing. `dui open --no-execute` and `dui serve --no-execute` keep the static-only path. This behavior starts no browser, emulator, network or app server.

Unresolved positioning is element-scoped evidence rather than a capture-wide verdict. If the winning `position` is unknown, neither CSS initial `static` nor inset `auto` is treated as proof; the source-model preview keeps the box in normal flow only as an unverified approximation and includes that reason in the card's unresolved facts. If a non-`static` scheme is proven but one of its insets is unknown, the preview and renderer preserve that proven scheme and any proven insets so independent layout does not move, leave the unknown inset unset, and label the painted position as only a `proven-scheme` approximation. The render-web verification renderer labels the element `!position unknown (<approximation> approximation)`, keeps the detailed reason in the marker and box metadata, and geometry comparison excludes the box plus descendants treated as position-dependent with the same reason from page-coordinate measurement. A descendant whose own positioning is proven is additionally emitted as a separate relative-geometry row against its nearest position-uncertain ancestor when the root has both a renderer box and a paired Chrome box; these rows never enter the page-coordinate counts. If that root has no Chrome pair, its subtree stays excluded with the reason. An unresolved inset on a proven `static` box is irrelevant because CSS insets apply only to positioned elements.

The `chrome-oracle geometry` report stores each model element with unverified renderer positioning once in `positioningSources`, keyed by node ID. Each record contains `reason`, `approximation`, `properties` and `parentSourceNodeId`. Start with `sourceNodeId` in `positioningExclusions` or `rows[].positionUncertainty` and follow `parentSourceNodeId` until `null`. This lists uncertain elements nearest first, starting with the affected element itself when applicable and including ancestors without a Chrome pair. In `relativeRows` and `relativeExclusions`, `rootNodeId` points to that same nearest source.

A count grouped by nearest source tells how many rows point to it. If another source remains on a path, clearing the nearest one alone leaves that row excluded from page measurement. Even clearing the last source cannot establish that a box is correct. Rerun the comparison to measure it.

An unreadable stylesheet can leave the `display` of any element unresolved. Layout then uses the default of the [HTML Standard §15.3.1](https://html.spec.whatwg.org/multipage/rendering.html#hidden-elements) for elements that HTML hides, such as `head`, `style`, `script`, `title` and `template`, so their source text is not drawn. This is no proof: the value stays unresolved, the sheet stays reported and the source text stays in the model. A proven `display`, as in `style { display: block }`, still shows the element. An element that HTML does not hide keeps its box.

### Reference comparison provenance

Before using `chrome-oracle audit` or `chrome-oracle geometry` as regression evidence, check the report’s `provenance`. Both tools accept the same optional evidence without changing scores or exclusions. Run the style audit with:

```sh
cargo run --locked -p dui-check --example chrome-oracle -- audit \
  --model expanded.json --component COMPONENT --chrome chrome.json \
  --out report.json --fail-on-wrong
```

Compare boxes with the same reference using the following command. `--boxes` is required.

```sh
cargo run --locked -p dui-check --example chrome-oracle -- geometry \
  --model expanded.json --component COMPONENT --chrome chrome.json \
  --boxes boxes.json --out geometry.json
```

`dui layout-boxes` makes these boxes without a browser. Give it the viewport and the `scroll` position of the reference:

```sh
dui layout-boxes expanded.json --component COMPONENT --width PX --height PX \
  --scroll-x PX --scroll-y PX --tree-out tree.json --out boxes.json
```

With `--scroll-x` or `--scroll-y`, the boxes in `--out` are where the scrolled page shows them, after transforms, as `getBoundingClientRect()` gives them. Without these options they stay in layout coordinates. Fixed boxes keep their place, sticky boxes stay in view, and the position stops at the end of the content. The options serve this comparison only. The viewers move their pages themselves.

The comparison reads what these boxes leave open from the model: uncertain positions, font faces of unknown applicability and placeholders. It compares a background only when the model has a plain resolved color. The report names every other background as not comparable: images, gradients, unresolved values and the browser’s own background of a control. These differences from the boxes of the web renderer remain:

- Content that a scroll container inside an inline-level box hides still counts for the length of the page.
- A fixed or sticky box inside an inline-level box that is laid out on its own moves with that box.
- The scrollbars of the viewport take no room, and a right-to-left page does not scroll to negative positions.
- A box with an unresolved transform has no place. The report keeps it as unverified.
- Text in a font that the page does not bring, such as `system-ui`, is measured with the fonts of the viewer, as our viewers draw it. Chrome takes the font of the machine. The rows stay in the comparison, and the report names the fonts in `machineFonts`, because such a difference can come from the font and not from the layout.

1. Freeze the complete production output used for expansion and the output served during reference capture. Record each immutable archive’s SHA-256 at collection time and pass the two digests as `--model-build-sha256 HEX --chrome-build-sha256 HEX`. The tools trust these records. Leave unknown digests out. A source revision, a stylesheet hash or a shared directory name cannot identify both builds.
2. Pass the recorded expansion size as `--model-width PX --model-height PX`. Confirm that the boxes came from that same expansion and viewport. The Chrome dump supplies `viewport` and final `url`. Check the final route against `executedDocument.url` or the component’s unique screen route. Query and fragment differences count.
3. Compare the same phase. For a reference with `settle.settled: true`, select the settled state with `dui expand --execute --execute-time-ms settle` and check `executedDocument.time.selection`. An initial HTML document precedes script effects. Combined execution does not prove an exact phase.

Only `matched` establishes agreement on these fields. Check reference validity and existing verification exclusions before attributing a changed row to a regression. For `inconsistent` or `insufficient`, use the raw rows for exploration only. Review `conflicts` and `missing`, then recollect compatible evidence. Treat older reports without `provenance` as exploratory too.

For an opt-in Chrome geometry dump, build the web renderer and import `settleStyleAnimations` from `adapters/render-web/dist/style-animations.js`. After the page settles and immediately before measuring, store `dump.settle.styleAnimations = await page.evaluate(settleStyleAnimations)`. The renderer uses the same routine. It finishes running finite CSS animations and transitions, holds infinite CSS animations at time zero, and leaves scroll timelines and script animations alone. Reference mode adds no owner attributes.

Both reports retain the mode and counts in `provenance.chrome.styleAnimations`. Check that `failed` and `running` are both zero. A held loop has no settled end state. A zero-scale frame can have no visible box, so compare denominators as well as error counts. Older dumps lack this evidence. Animation timing does not change the provenance verdict, exclusions or scoring rules.

Opt-in Chrome oracle references captured for comparison must share the browserless executor's deterministic environment (`cargo run --locked -p dui-check --example capture-chrome-reference -- --capture`, [#998](https://github.com/de-novo/dui/issues/998)). Before navigation, the capture helper sets `Accept-Language`, `Emulation.setLocaleOverride`, `Emulation.setTimezoneOverride` (`UTC` by default), and `Page.addScriptToEvaluateOnNewDocument` injecting the executor's `Date` (`fixedNow`, default `1735689600000`), `performance.now()`/`timeOrigin`, seeded `Math.random()`, `crypto.getRandomValues()`/`crypto.randomUUID()` (`seed`, default `0x762762`), `navigator.language`/`languages` and `navigator.hardwareConcurrency` (8). Reference JSON files record those inputs in `determinism` (`schemaVersion`, `fixedNow`, `seed`, `locale`, `timezone`, `acceptLanguage`, plus the capture browser's `uiLanguage` and effective `fontMinimums`). When expanding a model against a reference, derive `dui expand` language and `fontMinimums` from `determinism.uiLanguage` / `determinism.fontMinimums` rather than the document's `lang` attribute.

`chrome-oracle audit` and `chrome-oracle geometry` validate `determinism` inputs across model and reference:

- A reference with matching `fixedNow`, `seed`, `locale` and `timezone` reports `provenance.determinism.status: "matched"` and compares every row normally.
- Conflicting recorded values mark `provenance.determinism.status: "mismatched"` and `provenance.status: "inconsistent"` (`exploratory: true`).
- A legacy reference without valid `determinism` metadata is marked explicitly as `legacy-unseeded` (`referenceDeterminism.legacy: true`). Rows backed by observed clock or randomness dependency (`executedDocument.determinism.clockReads` / `randomReads` or explicit per-element determinism markers) are excluded from `wrong` and `match` as `unverified` with `exclusion: "legacy-unseeded-reference"`, preserving `outcomeIfVerified` and counting them explicitly in `unverifiedLegacyUnseededReference` rather than faking them as passing.

Use the following command for an explicit capture. For a local build, replace `--url URL` with `--html dist/index.html --root dist`. Keep the entry and its files inside the serving root. The tool prints the running browser version and the UA baseline version separately on stderr. The baseline supplies font minimums when no explicit pair is supplied. Run `npm run test:oracle-alignment` to compare the worker and Chrome in `en-US` and `ko-KR`. A skipped browser check leaves parity unverified.

```sh
cargo run --locked -p dui-check --example capture-chrome-reference -- --capture \
  --url "http://127.0.0.1:PORT/route" \
  --width 1440 --height 920 \
  --locale en-US --timezone UTC \
  --out reference.json
```

### Viewer design system

Apply the saved theme before the first viewer paint. With the system setting, follow device appearance changes even while the archive is loading.

Use the [shared palette](../../apps/desktop/src/tokens.rs) and GPUI controls. Give icon buttons accessible names and preserve keyboard focus when closing details. Check both themes at 390×844 and 1440×920. Verify navigation, readable labels, unobstructed controls and links between screens.

<a id="document-preview-scheme"></a>

### Document colors when reopening a screen

Each card opens with the [document scheme](source-model.md) saved in `documentStyle.colorScheme`. With no proven scheme, the card uses light colors and reports `colorScheme` as unresolved. The initial viewer theme supplies no evidence about the document. Selecting a theme in the WebAssembly viewer overrides the preview until the viewer closes. Selecting light again keeps that explicit choice. The saved model stays unchanged.

After `npm ci`, point `DUI_GPUI_WEB_DIR` to a built viewer. Use the [catalog](state-machine.md) with a [compiled rule](../../fixtures/state-replay/scheme.built.css) that leaves the scheme open.

```sh
cargo build --locked -p dui
app=$(mktemp -d)
cp fixtures/state-replay/index.html "$app/"
cat fixtures/state-replay/catalog.built.css fixtures/state-replay/scheme.built.css > "$app/catalog.built.css"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/client.ts
home=$(mktemp -d)
run=$(HOME="$home" target/debug/dui --offline map "$app" | jq -r .output)
HOME="$home" target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --inputs fixtures/state-replay/inputs.json --execute --width 390 --height 844 --out "$run/expanded-model.json"
jq '.documentStyle | {rootFontSize, colorScheme}' "$run/expanded-model.json"
cp "$run/expanded-model.json" "$home/before.json"
HOME="$home" target/debug/dui --offline serve "$run" --port 0 --viewer gpui --no-execute
```

Open the printed address with `?reports=all`. Check 390×844 and repeat at 1440×920. In both viewers, the compiled catalog proves `rootFontSize` is 16px. Only `colorScheme` remains unresolved. Focus the Web viewer’s theme button, press Enter, then click it. Each choice leaves 0 unresolved items. After stopping the server, run `cmp "$home/before.json" "$run/expanded-model.json"` to check that the model stayed unchanged.

For the control, use only `catalog.built.css`. It specifies light, so both viewers start with 0 unresolved items. Older recordings can lack the root font size. Compare `colorScheme` in the [two viewer reports](https://github.com/de-novo/dui/issues/2320) separately from any other missing evidence.

The 0 counts above refer to `unresolved`. For this catalog, GPUI Web also records the `system-ui` substitution under `unrenderable`. Check the [line break](#system-ui-line-break) and that separate entry together.

<a id="system-ui-line-break"></a>

### Check where a system font breaks a line

Use the [catalog above](#document-preview-scheme). After compiling the client and before mapping, replace the stylesheet with the [narrow example](../../fixtures/state-replay/narrow.built.css). Map and expand at 390×844 and 1440×920. Open each saved model in both viewers. Compare the row of **Search** and **Retry** with the same build in a browser on that machine.

```sh
f=fixtures/state-replay
cat "$f/catalog.built.css" "$f/narrow.built.css" > "$app/catalog.built.css"
cargo test --locked --manifest-path adapters/render-gpui/Cargo.toml --lib shared::system_ui::
```

Repeat with the [page font](../../fixtures/state-replay/page-face.built.css) on the buttons. Use the regular face already pinned for the viewer.

```sh
manifest=$(cargo metadata --locked --manifest-path adapters/render-gpui/Cargo.toml --format-version 1 |
  jq -r '.packages[] | select(.name == "damascene-fonts-roboto") | .manifest_path')
cp "$(dirname "$manifest")/fonts/Roboto-Regular.ttf" "$app/control.ttf"
cat "$f/page-face.built.css" >> "$app/catalog.built.css"
```

In [the macOS comparison](https://github.com/de-novo/dui/issues/2371), **Retry** wraps at 167px with `system-ui`. Both buttons fit on one line with the page font. Other systems can have different metrics.

When the unquoted `system-ui` selects packaged Roboto, GPUI Web uses the host’s measured width for ordinary text runs whose glyph boundaries it can verify. It keeps the page font wherever that face supplied the glyphs. The Web report marks `fontFamily` as `unrenderable` because the outlines and vertical metrics still come from Roboto. It also says when the viewer must keep the packaged width, for example when the host cannot measure a run or the style specifies a variation axis explicitly. A heading or field can still use the generic even if both buttons use the page font. The macOS system font spaces its letters differently at each size. On a zoomed card both viewers therefore place the letters as at the size of the page and scale the places, so the text keeps its share of the card. The desktop viewer keeps its own font selection. This comparison does not change the [support matrix](support-matrix.md).

Within a measured span the viewer adjusts the positions of whole glyph clusters to fit that width. It preserves marks attached to each base and keeps packaged advances if it cannot establish a safe boundary.

<a id="portable-source-map"></a>

### Review a portable component on the map

In a trusted local project, declare self-contained SwiftUI or Compose source entries in `dui.json`. Paths are relative to that file.

```json
{
  "sourcePreviews": [
    { "source": "ios/Settings.swift", "entry": "Settings" },
    { "source": "android/Settings.kt", "entry": "example.Settings" }
  ]
}
```

Run `dui map .`, then `dui open`. Cards show the source declaration and stay unverified. `dui map` compiles the component and stores its layout primitives and observed transitions with the source SHA-256. The viewer does not show that preview or its switches yet ([#2781](https://github.com/de-novo/dui/issues/2781)). Mapping needs Swift 6 or Kotlin 2 with a JDK. Opening the saved map only needs the viewer. The stored preview is not the native iOS or Android screen. Show a native screen on the card by attaching a simulator or device recording with `dui map attach`.

Each card is scoped to its project, source file and qualified entry. For a missing source or unsupported call the archive stores the reason, which the viewer does not show yet either. Opening the archive from the corresponding local project also checks the current declarations and source digests. Run `dui map .` again after changes. Previews contribute zero native capture attempts or verifications. A native recording uses the existing `dui map attach` workflow with the exact snapshot and screen IDs. A native source card without a capture at the selected width shows its recording at the recording's own width. The repository fixture shows this. The **Source preview native captures** workflow builds `fixtures/source-preview/Settings.swift` with SwiftUI and `Settings.kt` with Jetpack Compose, both unchanged. It captures them on an iPhone simulator and an Android emulator. Each image is stored in `fixtures/source-preview-native/recordings/` with its source, host and image SHA-256, device, OS and workflow run. The Pages demo attaches them and fails if a source changed after its capture.

## 2. Modules and dependencies

The web viewer loads the GPUI WebAssembly bundle. Desktop uses the native GPUI entry. Both consume model geometry from `dui-layout`. Verify each entry independently. See the [runtime contract](roadmap.md).

## 3. Data and navigation

Use the public JSON Schemas in `packages/schemas` as the wire contract. Validate Rust output against them and derive TypeScript wire types from them. Decode external JSON once into the viewer model. Accept additive fields. Read today's unversioned archives through a legacy decoder. Record a schema version on new archives. An unsupported version or invalid required field produces a data error for that run and leaves other runs available.

Treat a saved run as immutable. Read identity and Git metadata from `snapshot.json`, cell evidence from `report.json`, and topology from `graph.json`. Resolve opaque IDs within the selected run. Use branch and worktree as history filters. The route is `/projects/$project/runs/$run` with validated search keys `screen`, `state`, `width` and `view`. Optional keys allow a screen overview. Use the same selection for list, map and inspector. Back, reload and keyboard return restore that selection. A missing cell stays visibly unavailable.

The Rust listener binds to loopback. Serve finished runs under `/api/runs/$project/$run`, referenced images through lookup inside that run, and the static shell for viewer navigation. Missing API records and assets return their own errors. Scope live mutations to the owning local session. Keep control credentials and filesystem paths out of navigation URLs.

A browser page cannot read the fonts installed on the computer. When the GPUI viewer meets characters that neither the page's fonts nor its own have, it asks the server that opened it: `/api/glyph-fonts?text=<characters>[&monospace=1]`. The run list announces this address with `"glyphFonts": true`. The request names characters, never a font or a path. The server answers with an installed font file of at most 16 MiB that draws all of them, or `404`. The address accepts only `GET`, a loopback `Host` and the same origin. The file is never written into an archive, an export or a static site, so a static site keeps the empty box for such characters. The open cards are redrawn once when the font arrives. It need not be the font that a browser on the same computer picks, so such a character can differ in size.

### Inspect captured state

Choose `state` and `width` from one cell in the run’s `report.json`.

```sh
dui inspect RUN_DIRECTORY '{"state":"STATE_ID","width":768}'
```

The MCP tool `inspect` accepts `directory` and the same `selection` object. Each control identifies its source, owner, instance, compiler type and captured value when available. Instance IDs are scoped to the cell. Add `slot` and `instance` to select one control. Add `value` to validate a proposed boolean or enum value without applying it. `editable` reports whether the captured control had a setter and a supported type. Older captures without instance evidence return `instance-evidence-unavailable`.

## 4. Live edits and failure handling

An unknown state, invalid archive input or input change while queued keeps the static view. The CLI and viewer resolve named states identically. The viewer keys jobs by hydrated inputs and host language as well as selection and revision. On success, `execution.origin` distinguishes a disk cache hit (`cache`) from a fresh execution (`run`). `execution.mocked` indicates modeled mock values.

The map and deck draw card previews without building a second document for the workbench. Large groups of new fixed-size previews mount in batches of up to 16 per frame. During map movement or card selection, the queue draws one waiting preview per frame and returns to normal batches after 100 ms without input. Fit can zoom out to 0.25% for large maps. On phones a model preview shows its logical width even when the archive has no captured cells. Selected cards, updates to mounted content, navigation anchors and recorded scroll positions bypass the queue. Pending previews show an ellipsis. Overview tiles skip the focus transition.

A recorded Canvas 2D frame with no painted output is transparent evidence, not missing content. Viewer previews replay it as a transparent canvas bitmap, including an empty command list, so lower layers and page content remain visible. A canvas whose frame is unavailable stays a labelled placeholder; `data-dui-canvas-frame-unavailable` preserves the machine-readable reason.

The viewer subscribes from the archived model at revision zero. It applies a patch only to its declared base revision. After a missed update, the full model and graph replace the local projection together.

The map and mobile deck share up to 4 active card requests per viewer tab. Background cards take up to 3 places, leaving 1 for selection. A request holds its place between polls. Selecting a waiting card wakes the queue. If the server already has the job, its next foreground poll promotes it without restarting it. Background polls send `background=1`. This hint does not change execution identity or results. Each server session runs up to 2 executions, at most 1 of them in the background. This reduces peak worker memory but can delay completion of all previews. Waiting cards keep their static content. Cancellation removes queued requests and transport failures release the place before retrying.

Desktop and mobile cards label disk cache results and mock data separately, alongside any verification warning. Only a pending reply for the current model revision continues polling. A stale or incompatible revision keeps the static card until the selection or current revision changes.

The watcher includes JavaScript chunks and production output changes. After a watched source edit the viewer requires a consumed build artifact newer than the edit. This detects stale output but cannot establish which source produced the build. The disk cache compares known dependency hashes across execution and checks modification times for dependencies discovered later. A selected static document's light DOM is never evidence of shadow content. Boundary evidence can preserve the exact default-slot or empty-live-region projection; unresolved represented, closed or truncated content stays unverified rather than empty, and malformed execution evidence keeps the static fallback.

After a change, the watcher checks file sizes and modification times again at 20 ms intervals before updating the model. It stops at the first matching scan or after three additional scans. This groups brief truncation and replacement steps into one update and bounds the wait on a busy build. Writes that span a longer pause can still appear as separate changes.

**Pictures before the analysis.** While dui follows a running local server, that server says first what a save changes, so the analysis of the sources stands back for the pictures. The files are looked through once a second. A save is analysed when no picture is being made and the last save is two seconds old, six seconds after the first save at the latest, and at once when the server goes away or a screen begins to have no picture. Until then `/api/source-model` answers with `watch.status` `stale` and the reason `saved-sources-not-analysed-yet`. `/api/live` gives each screen its `place` in the sources by the newest analysis: `file:line:column`, or only the file while that was saved later. The first analysis at the start does not wait.

**Keeping the live map in sync.** With `dui open --server`, the GPUI Web viewer follows the latest usable route analysis. File additions and deletions schedule analysis within 2 seconds. During analysis one background loader can give way to the new route. The existing map resumes even if analysis fails. Each route executes its own page. Background loads can share the parsed rules of identical, completely read stylesheets without imports. A relative `@import` is resolved again at the page or sheet URL against the current recorded responses. A new screen takes the first free slot or follows the last card. Its links appear with it and its picture takes priority over waiting cards. Other saves can continue while it first loads. When a window changes size and no other window uses the previous size, dui pauses background loads there and keeps its pictures for the normal grace period. If the server answers differently during that load, the viewer marks the picture as loading until it confirms the inputs or gets a fresh picture. A deleted screen leaves a gap. A selected screen keeps its slot until the selection closes. The card shows a removal notice and keeps the route in its caption. Other cards keep their rows and columns. A manually positioned view keeps its zoom and pan. Fit closes gaps. A new parse error or unresolved import leaves the previous map in place. Routes known only to a running router remain. `/api/live` publishes the current `nodes` and `edges` in `map` and lists only missing original source screens in `gone`. A later addition disappears when it leaves the current snapshot. Removing a route cancels its page at every size, including a paused size. Reusing its address starts a fresh page. An outstanding model read cannot replace the removal notice. The viewer keeps listening when the last visible screen disappears.

**Routes that only the router knows.** When `dui map` ran the project’s router, an opened run keeps the screens that run found. An analysis of the sources alone can miss them. A save to a page updates its picture at once. The viewer cannot prove which files the router’s build reads, so it runs the router again in the background after opening and after each change, with the same code and limits as `dui map` and no browser. The run waits until half a second has passed since the last save and no picture is being made. It starts 10 seconds after the first save in any case. On Linux its processes have the lowest priority. The screens change only after a run succeeds. Until then the open rail says once for the map that the routes come from the saved map, or that they may be old. After a failure the known screens stay and the rail names the reason. The next run comes with the next change. A run that ended at a limit is different: the same router would only reach the limit again after each save. It runs again when a file with the router, a file outside the app's own modules and style sheets (such as `package.json`, a lock file, the Vite configuration or `.env`), a new file or a removed one changes, or when the viewer is opened again. The rail says so. `/api/live` reports the same in `routes` with `status` (`unconfirmed`, `old`, `failed` or `limited`) and `reason`. With `--no-execute` the router does not run, and the saved routes stay marked. `dui desktop` lists the screens of the saved run and does not show this mark.

When a save overlaps a load, a partial server response cannot confirm newly discovered inputs. Distinct query parameters stay separate. For a script with a single numeric `t` or `v` revision, dui can retire the earlier address after the page loaded both versions and one server check confirms that the older address now serves the newer bytes. This rule also applies to the initial unversioned address.

With `?reports=all`, the GPUI report records slots and bounds in `mapPlaces`, link endpoints in `mapLinks`, the laid-out sizes in `mapFrames`, the requested model size in `times.viewport` and up to 2048 characters of the selected frame’s text in `selectedLines`.

The browserless worker hashes the bytes read for HTML, scripts, lazy imports, local responses, linked styles and assets across execution rounds. A conflicting read, changed file or invalid path keeps the static fallback. The disk and viewer caches recheck hashes, even when file size and modification time are unchanged. Local file identities remain private. The execution summary exposes only `evidence.buildEvidence.runtimeFiles` and `producerBound`.

A cooperating build producer can include `buildProof` in the archive’s `snapshot.json`. Version `1` requires two nonempty arrays of `{path, sha256}` records. `sources` must match every modeled file relative to the project root and its current bytes. `artifacts` uses paths relative to the selected build root and must cover every local file consumed by the worker. Use unique, slash-separated relative paths without symlinks and lowercase SHA-256 hex. The combined limit is 8,192 entries and 256 MiB. When source inputs are present, supply `inputsSha256` for the compact UTF-8 JSON of the hydrated input object serialized by dui with sorted object keys. Otherwise omit it.

The producer must bind sources and outputs during the same build. This checks the producer’s declaration for consistency. It cannot establish the producer’s trustworthiness or prove missing responses. An invalid declaration prevents execution credit. Without a declaration, `producerBound` is false and the live edit time check still applies. A build match grants no pixel or release verification.

[2026-12-12 · #1036](https://github.com/de-novo/dui/issues/1036) Live `set` and `reset` change a session. Both `save` paths publish a run with images and reports and leave project source untouched.

On Unix, `dui source-edit REQUEST_JSON` and the MCP tool `source_edit` accept the same request. Preview selects one exact, unique JSX text node in a project-relative TSX entry. It must be the sole child of its element and match a literal at the same byte range in the source model. Letters, numbers, interior spaces, common punctuation and ASCII punctuation except `<`, `>`, `&`, `{` and `}` are supported. The original and proposed source must each parse with one whole text child at the selected position. Expressions, entities, bulk edits and arbitrary patches are unsupported.

For repeated text, run `dui map . --entry src/App.tsx` and select a text node in the archive’s `source-model.json`. Check that `location.file` equals `entry`. Include the optional `target` object in both requests. Copy `sha256` from the matching `files[]` record and `start` and `end` from the node’s `location` (UTF-8 bytes, end exclusive). A stale hash or imprecise range fails without searching for another occurrence. Without a target, the text must be unique in the entry. A source edit affects every rendered instance of that literal.

Preview checks the source again after mapping. An owner, group or permission change invalidates the token. Apply refuses to publish a replacement that would change those attributes.

Both file versions must fit within 2 MiB. Reproduce the disposable fixture check with `cargo test -p dui --test source_edit --locked -- --nocapture`. Preview and apply both reject read-only files. On macOS and Linux they also reject files with extended attributes to avoid losing metadata when replacing the file. The sole exception is system-managed macOS provenance.

`{"op":"preview","project":".","entry":"src/App.tsx","before":"Ready","after":"Complete"}`

Preview returns the old and new text, half-open UTF-8 byte range and `token` without writing. Review them, then repeat with `"op":"apply"` and the returned `token`. A stale file, altered request, ambiguous match or linked path fails before replacement. Apply locks the file, rechecks it and replaces it atomically. Keep other editors idle because locks are advisory. A fresh browserless source model must confirm the file hash, range and new literal. A verification failure after replacement reports `written: true`. Inspect the file before retrying. Run `dui map . --entry src/App.tsx` independently to inspect the new archive and an unchanged control.

One local dui owner process holds a live session's host and renderer. CLI and MCP address that owner by session ID. The viewer reads the same session's revision and latest observed preview over loopback. A saved image is always labeled as an archive. The live inspector shows the running target’s last observed frame and edit status. Refresh on a revision change and discard superseded responses.

Use the core Decider (command → event/effect) and shell-owned resource guards. The operations are `open → inspect → set/reset → save → close`; inspection, edits and saves may repeat. Inspect returns owner, instance, source, type, current value and editability. Each edit carries the session, cell, instance, expected revision and request ID. Serialize edits per session. An invalid type, ambiguous instance or stale revision fails before mutation. A retry of the same request returns its recorded outcome. A reused ID with a different payload fails.

After mutation, read back the value and check the visible DOM or accessibility result. If validation fails after the write, return the observed value and a reason, advance the revision and mark the edit unverified. If the renderer disconnects, invalidate its session and allow reopening from the archived cell. Save publishes a new run atomically. Close releases the owned renderer and host. Navigation to another cell never retargets an in-flight edit.

The first client starts a background instance of the same binary. Publish its loopback address only after binding, under a user-private lock in `~/.dui`. Later clients reuse the instance. An expired session ID requires reopening the cell. Use same-origin JSON reads for the viewer and authenticated local commands for CLI/MCP. Poll a session revision while its inspector is open and stop polling when it closes.

```text
open(project, run, cell, requestId) -> session, revision
inspect(session, cell) -> revision, controls[], observation
set(session, cell, instance, slot, value, expectedRevision, requestId) -> editResult
reset(session, cell, instance, slot, expectedRevision, requestId) -> editResult
save(session, cell, expectedRevision, requestId) -> project, run, cell
close(session) -> closed
editResult = {session, cell, instance, slot, revision, observedValue, status, reason?, evidence}
```

Reset restores the selected control’s value at session open. Save writes the latest observed revision, including its verdict. Check request identity before the expected revision so a retry after a lost reply returns the first result. Retain request outcomes until close. After owner restart the old session expires. If the target revision differs from the archive, show the live provenance separately.

### Run a live CLI or MCP session

Pass a JSON object to `dui live '{…}'` or pass that object as arguments to the MCP tool `live`. Use an archived run directory and a cell from its report. Replace the placeholders below with the returned session ID, live instance ID and slot ID. For runs created by `dui map`, omit `manifest` to rediscover the project.

```jsonl
{"op":"open","project":"PROJECT","manifest":"MANIFEST","run":"RUN_DIRECTORY","cell":{"state":"STATE_ID","width":768},"requestId":"open-1"}
{"op":"inspect","session":"SESSION","cell":{"state":"STATE_ID","width":768}}
{"op":"set","session":"SESSION","cell":{"state":"STATE_ID","width":768},"instance":"INSTANCE","slot":"SLOT","value":true,"expectedRevision":0,"requestId":"edit-1","expect":{"selector":"#menu-toggle","text":"Close"}}
{"op":"reset","session":"SESSION","cell":{"state":"STATE_ID","width":768},"instance":"INSTANCE","slot":"SLOT","expectedRevision":1,"requestId":"reset-1","expect":{"selector":"#menu-toggle","text":"Open"}}
{"op":"save","session":"SESSION","cell":{"state":"STATE_ID","width":768},"expectedRevision":2,"requestId":"save-1"}
{"op":"close","session":"SESSION"}
```

Use a unique request ID per edit. Retry the same payload after a lost reply. For set and reset, `expect.selector` must match one visible HTML element whose trimmed inner text equals `expect.text`. A failed assertion after a write advances the revision and returns `unverified` with the observed value and text. Reset uses the value at open. Close releases the browser and host. An idle session expires after 30 minutes. Save returns the path of a new run under `~/.dui`. Run `dui open` (or `dui open RUN_DIRECTORY`) to open the embedded viewer, or pass the saved directory and cell to `dui inspect`. The archive contains the PNG, its SHA-256 digest, the observed control values and text assertion, the edit sequence and Git provenance. To edit again, open the original source cell.

### Warm edit baseline

On the pinned React inspect fixture, 30 alternating edits took **111.4 ms p50** and **112.9 ms p95** from owner acceptance to verified value and visible text. Opening a fresh session took **1.72 s** on an Apple M1 Pro, Darwin 25.5.0, Node 26.13.0, TypeScript 7.0.2 and Chrome 157.0.8103.79. Cold startup built one host and launched one browser. Both warm counts were zero. Reproduce with `npm ci`, `npm ci --prefix fixtures/replay` and `npm run check:inspect`. Each run prints its environment and fixture hashes.

### Resize a mounted web screen

Run `dui map .` and then `dui open` from the same local Vite project with its dependencies installed. Select a map card and choose **Responsive preview**. Change width or height in CSS pixels and press **Apply**. Choose a CSS query container to change just its own sizing constraint. Use the displayed text fields and single-select menus to edit the mounted page. Each frame comes from Chromium after layout. Closing the dialog ends the session. Sessions of the same project, run and source state share one built host and browser, each in its own browser context, so only the first one builds and launches; that shared process stays for two minutes after its last session closes, and a source change starts a new one. Archive-only cards keep their recorded dimensions and provenance. Native adapters do not advertise this web capability.

CLI and MCP live sessions expose the same measurements. Send `layout` with the open session and its original cell to read viewport dimensions, scroll extents, container IDs and the observed element tree. Send `resize` with either or both axes and an optional `container` ID. Send `sample` with `axis`, integer `min` and `max` (1–4096 CSS pixels), and a `budget` of 2–32 observations. Mutations use the current `expectedRevision` and a fresh `requestId`. Sampling restores the original constraint and reports measured geometry, observed changes in visible elements, text lines or sibling alignment, and unsampled intervals. Evidence covers the sampled frames and the elements returned by the renderer. These operations leave the source archive and verified coverage unchanged.

## 5. Patterns and acceptance

| Pattern | Acceptance check |
|---|---|
| Boundary decoder and pure projection | Read a legacy run and a current run. The map and list resolve the same cells. Unknown statuses surface as data errors. Rust supplies all three verdicts and their reasons. |
| Feature-local state and shared selection | Navigate from a screen to its inspector using only the keyboard. Back restores focus and selection. Reload preserves the selected width. |
| Composition of accessible controls | Exercise verified, unverified and unrenderable cells. Labels and reasons remain readable at 375 and 1280 px. A captured placeholder retains its verdict. |
| One session with serialized commands | Edit a boolean and an enum through CLI and MCP. Check independent controls, duplicate requests, stale edits, disconnect and reset. Compare both read-back values and visible evidence. |
| Embedded client and immutable archive | Install from a clean checkout. Open a deep link with the target app stopped. Missing images show their error. Save a live state and reopen both the old run and the new run. |
| Multi-locale capture and viewer i18n ([#12](https://github.com/de-novo/dui/issues/12)) | Capture `screen × state × width × locale` from manifest `locales` or detected message files (`locales/*.json` / `messages/*.json`). Report per-locale summaries (`report.locales`), missing translation keys, overflow selectors and RTL mismatches. Switch the viewer UI language between `en`, `zh-CN` and `ko` from the workspace rail and filter archive cells by locale (`npm run check:i18n`). |
| Capture diff and pixel-difference overlay ([#11](https://github.com/de-novo/dui/issues/11)) | Compare two captures via `dui diff BEFORE AFTER [--overlay-dir DIR]`, MCP `diff` and the viewer's `?view=diff` view (`/api/diff`). Hide unchanged cells with identical content hashes, group added/removed/changed cells by screen, state and width, list changed source files per cell, render before/after + pixel-difference overlays for verified cells and report status changes without pixel diffs for unverified or unrenderable cells (`npm run check:diff`). |
| Map rendering | `npm run check:viewer-renders` maps a 24-page site with dialogs and a page of 50 nested elements, opens each in the GPUI viewer and fails on a page error or a blank canvas. |
| Self-dogfood of the viewer and site | `npm run verify:pages-demo` maps and audits the static HTML pages and checks local links, image decoding and responsive layout. At 1440×920 and 390×844 it drives the GPUI demo in Chromium, samples the rendered map below the toolbar, checks unshared WASM memory without cross-origin isolation and exercises search, selection, inspector tabs, themes and project changes. Browser errors, missing models, PNG requests or horizontal overflow fail verification. [`demo.yml`](../../.github/workflows/demo.yml) runs it with every showcase project, only when started by hand. [`pages.yml`](../../.github/workflows/pages.yml) deploys page changes with the last demo that passed. It checks the pages with `--pages-only`. |
| Rust viewer audit | `npm run verify:pages-demo` runs the [Rust checker](../../tools/check/examples/viewer-check/main.rs) on each staged HTML page. For a saved capture, run `cargo run --locked -p dui-check --example viewer-check -- --stage NEW_DIR`, then `dui audit RUN_DIR --design NEW_DIR/dui.json`. This stages the native plugin with its [rules](../../scripts/lib/audit/rules.json). Each `dui map` and `dui audit` process has 120 seconds and 64 MiB per output stream. Exit 5 provides diagnostics and fails the check. Missing keyboard or dismissal evidence stays unverified. |
| GPUI WebAssembly viewer CI suite | [`.github/workflows/gpui-viewer.yml`](../../.github/workflows/gpui-viewer.yml) builds the GPUI WebAssembly bundle and `dui`, then runs the 5-script verification suite (`check:viewer`, `check:viewer-renders`, `check:audit`, `check:hot-reload`, `cli-cases -- project-hot-reload`) with `DUI_VIEWER=gpui` and `DUI_GPUI_WEB_DIR` on pull requests and `main` pushes. |

Implement in this order: archive and schema fixtures → router and accessible list → map → live inspection and editing → packaging and benchmark. Use the real two-screen npmgraph case and a redistributable two-control fixture. Measure 30 warm edits with zero host rebuilds or browser restarts. Report cold startup separately from warm p50 and p95. [shadcn/ui](../../.agents/skills/shadcn/SKILL.md)

For Next.js in a workspace, set `appRoot` to the selected member in the workspace profile. Browserless route discovery resolves URL paths from that member and records source files, enclosing layouts and hot-reload entries relative to the workspace. Sibling application routes stay outside the selected map.

## Published screen comparisons

The gallery links to reviewed [comparison files](../../fixtures/showcase/preact-www/) for a saved route at 390×844 and 1440×920. Each pair uses the same revision, build digest, initial HTML, route, viewport, language, color scheme and motion preference. The browser runs the original locally. dui maps and expands the source independently, then prints only its model to PNG. A served document can supply the exact entry HTML when the project map has no matching route. Its project inventory is reported separately. Static results and missing reconstructions carry an explicit status. Browser pixels never fill a gap.

The percentage counts pixels where any RGB channel differs by more than 12 out of 255. Clocks, animations, fonts and missing network responses can change it even across captures of the same app. It cannot establish accuracy or runtime equivalence. See the linked metadata for hashes, unknown layout reads, unresolved nodes and placeholders. The optional multi-route canvas is a separate capture.

To add a project, review the upstream build commands and MIT notice, then add its full commit, license hash, production build, local route and unique port in [the catalog](../../scripts/showcase-projects.json). Only add `archive` for a supported multi-route capture. Use a clean, isolated checkout without credentials. Build the release CLI first. The command below also builds [`draw-models`](../../adapters/render-gpui/tools/draw-models/src/main.rs), which draws the pictures. With Node 26, Chromium and the project package manager installed, replace the key below to refresh one project.

```sh
cargo build --locked --release --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
work=$(mktemp -d)
key=preact-www
cargo run --locked -p dui-check --example showcase -- prepare --root "$work/projects" --build "$key"
cargo run --locked -p dui-check --example showcase -- reference --capture --projects "$work/projects" --out "$work/reference" --only "$key"
cargo run --locked -p dui-check --example showcase -- reconstruct --capture --projects "$work/projects" --reference "$work/reference" --out "$work/reconstructed" --only "$key"
cargo run --locked -p dui-check --example showcase -- pack --projects "$work/projects" --input "$work" --out fixtures/showcase --only "$key"
cargo run --locked -p dui-check --example showcase -- site
cargo test --locked -p dui-check --example showcase
node --test scripts/*showcase*.test.mts
cargo run --locked -p dui-check --example showcase -- site --check
```

Set `chartCount` on a comparison entry to require 1–8 Canvas 2D surfaces. The original capture waits for that count and brings the first chart into view if necessary. Reconstruction relies on default bounded Canvas 2D frame recording, opts into `--execute-virtual-clock`, and refuses a missing recorded chart or a first chart that is not fully on screen. A gallery extract labelled as chart only compares the two canvas bitmaps at their original sizes. It does not certify the surrounding page or replace the full-screen capture gate.

Inspect both widths for private data, missing content and license restrictions before publishing. A tracked change blocks packaging unless its exact diff has been reviewed and approved with `--accept-tracked-diff`. Keep the work directory outside the repository. Pages copies only the approved PNGs, comparison metadata and license for each comparison. Run `npm run build:pages-demo` and `npm run verify:pages-demo` in a clean checkout. The gate verifies the stored pairs and exercises both sizes without rebuilding comparison-only applications.

### Saved application canvases

[Excalidraw](https://github.com/excalidraw/excalidraw) and [Hoppscotch](https://github.com/hoppscotch/hoppscotch) have saved browser evidence for the built entry page at 390 and 1440 px. These entries stay outside the comparison catalog. GPUI shows their screen metadata and a placeholder when no model was exported.

For a static app at `/`, prepare the pinned project as above in a clean environment. Run the following command with a new output directory.

```sh
cargo run --locked -p dui-check --example showcase -- canvas --capture --projects "$work/projects" --out "$work/canvases" --only "$key"
```

Inspect both PNGs, the graph and the notice before copying the reviewed directory to `fixtures/showcase/$key`. Set `canvasSha256` to the printed graph hash, omit `archive`, and regenerate the gallery with `cargo run --locked -p dui-check --example showcase -- site`. The graph records the build digest and image hashes. Pages verifies the pin, notice, route, sizes and element trees before installing these files and deriving the overview. It does not rebuild the upstream app.

### Checking a built entry without a source compiler

Map the directory containing the deployed `index.html`. For a mapped HTML document, `dui expand --execute` searches the selected application directory from `snapshot.app` inside the workspace. Missing or escaping directories stop automatic discovery. Explicit build paths and recorded route shells keep their existing precedence. A built document can run independently of the source compiler. Its result establishes neither source compatibility nor editable source locations.

```sh
dui map "$build"
dui expand "$run/source-model.json" --component 'index.html#document' --execute --execute-route / --width 390 --height 844 --out expanded.json --execution-report execution.json
```

Use the map result's `output` as `$run`. Supply the observed origin with `--execute-base-url` and known resource outcomes with `--inputs`. An unanswered request stays pending. Declare `failed` only when the selected state establishes failure. Inspect `missingBrowserApis` and `measurementReads` in the report. Legacy editing commands have no backend. Element `scroll`, `scrollTo` and `scrollBy` use measured scroll and client dimensions. A change in position queues a local scroll event. Smooth motion, unsupported contexts and missing geometry leave completion pending. As with an unresolved `scrollIntoView`, each unresolved request increments `unresolvedScrolls`. Actual movement sets `elementScrollMoved`. The web renderer and inert canvas card restore a measured position only when both scroll ranges match after layout. A changed range or an unsupported context leaves the position unverified. Either condition marks the screen `layout-read-unknown`. A mounted page can still be unverified.
