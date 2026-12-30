# Document in Rust: design

This design binds the work on [#2749](https://github.com/de-novo/dui/issues/2749): the document worker runs on a document in Rust, so that jsdom and the code that only serves it can be deleted. Today the shipped worker uses jsdom. The document in Rust is an internal developer build (`DUI_RUST_DOM=1`), off by default, and changes no support claim. **Changing the default and removing jsdom each need the maintainer's approval.**

Numbers are from `e61158934`, 2026-12-30, unless another source is named. "About" marks an estimate.

## 1. Who owns what

`crates/dui-dom` has no I/O, clock or randomness. It is the only owner of the state of a document. V8 stays the owner of the page's own values: functions, classes, promises, modules.

| State | Owner in `crates/dui-dom/src` |
|---|---|
| Nodes, attributes, the tree and its version | `tree.rs`, `nodes.rs`, `attributes.rs`, `markup.rs`, `lists.rs`, `walker.rs` |
| Events, listeners, abort signals | `events.rs`, `abort.rs` |
| Style sheets, rules, computed values, media answers | `sheet.rs`, `rules.rs`, `style.rs`, `computed.rs`, `selector.rs`, `media.rs` |
| Values of controls, forms, focus | `controls.rs`, `focus.rs`, later `forms.rs` |
| Registrations, queues and records of all observers | `observers.rs` |
| Address, history, cookies, storage | `window.rs`, `address.rs`, `cookies.rs`, `storage.rs` |
| What is alive | `free.rs` |

Two things are not in it:

- **Layout answers.** Geometry comes from `dui-layout` outside of the worker. The document asks for it by the number of a node and keeps the read. It never computes a size.
- **Resources.** Which bytes answer an address, and the evidence for it, are rules of [#2930](https://github.com/de-novo/dui/issues/2930). The document gets the result: a sheet with its text, an image with its size, or an error.

**What crosses to Node.** Only these forms: a number, a text in UTF-16, the number of an object of the document, the place of a page value that the host keeps, and lists of texts or objects. No JSON and no copy of the tree. `wasm.rs` and `objects.mts` are the two sides. A member that is not built ends the run with its name.

## 2. Exchange and deletion

The worker's own files import jsdom by module path. The developer build answers those paths with small entries in `adapters/rust-dom/engine`, and `crates/dui-render-browserless/build.rs` lists every replaced file. This is the whole interface of the exchange: **no file of the worker asks which document it runs on.** The jsdom build stays byte-identical until the switch.

The switch goes in three pull requests:

1. The default build uses the document in Rust. jsdom stays available for one developer build, to compare.
2. After the second approval: jsdom, its files below, the lists in `build.rs` and the entries that only speak jsdom's inner names go.
3. The remaining files ask the document directly.

| Deleted | Files | Lines |
|---|---:|---:|
| `adapters/browserless-execute/layout`: `intersection-options.mts` | 1 | 995 |
| `popover.mts` and `popover/{buttons,invokers,selectors,state}.mts` | 5 | 871 |
| `run/{replay-gesture,navigation}.mts` | 2 | 652 |
| `time/{opacity,instant-host,focus-host}.mts` | 3 | 601 |
| `document/{shadow-trees.mjs,control-handles,mutation-handles,address-reads}` | 4 | 907 |
| `dedicated/{serialization,worker,scope,rejections,messages,events}.mts` | 6 | 1,433 |
| `host/`: form data, observers, range and email input, sandbox, parameters, errors, frames, interfaces, reflection, media ranges, node type, hardware | 15 | 1,955 |
| `network/{served-resources,bodies,links,blob-urls}.mts`, `network/blob-urls/signals.mts` | 5 | 589 |
| `fonts/font-descriptors.mts`, `dom/{inner-text,blob-streams}.mjs`, `style/style-blocks.mts`, `style/viewport.mjs`, `style/window-facts/*` (five files) | 10 | 841 |
| **Worker files** | **51** | **8,844** of 28,698 |
| `adapters/rust-dom`: `replaced.mts`, `engine/{utils,interfaces,hooks,implementation,environment,reactions}.mts` | 7 | 344 |

- `network/served-resources.mts` moves to Rust first, under #2930. Then this list loses it.
- **What stays:** about 19,850 lines. At `a43a4d2ee` they were 16,268 lines of host code and 3,602 lines of logic. Of the host code, up to 5,793 lines read or change elements and can follow once the document is in Rust. 6,075 are classes and callbacks that the page calls, 2,937 use Node, `vm` or V8's memory, and 1,463 only pass values to Rust rules ([list](https://github.com/de-novo/dui/issues/2930#issuecomment-8204841069)).
- **#2930 takes** `XMLHttpRequest` (546 lines) and `fetch` whole, and about 475 lines of logic that both documents call. For timers and the clock it found no gain. So most of the 19,850 lines stay after the switch, and what follows has to be decided part by part.
- The npm package jsdom goes with everything that only it needs. The bundled worker is 9.0 MB with jsdom and 7.2 MB without.
- A Rust rule in `adapters/browserless-execute/rules` that only a deleted file calls goes too, unless `dui-dom` calls it.

## 3. Life of an object

- An object of the document has a number. **A number is never used again.** Asking for an object that has ended stops the run; it never gives another object.
- V8 decides what the page still holds. `free.rs` decides what the document still needs: the tree, focus, waiting tasks, records, listeners. A new field does not compile until someone decides what it keeps.
- A collection runs only at a memory checkpoint close to the cap, or when the document uses more than 32 MiB and twice as much as after the last collection. Both depend on the page only and never on time, so two runs collect at the same moments.
- **A page that can see its garbage** makes a `WeakRef` or a `FinalizationRegistry`. Then nothing is freed, because a forced collection would change what the page sees. That stays.
- **Abort signals.** Today a `Request` with a signal also turns freeing off, on both documents. On the document in Rust the signal is an object of our own, and `fetch` in Rust (#2930) can keep the link from request to signal in `dui-dom`. Then the page cannot see the collection, and the flag goes for these pages. This is a condition for the switch, because `AbortController` is in the build of all nine apps read here. `WeakRef` is in four, and whether their screens reach it has to be counted.

## 4. One module with the rules of #2930

Agreed with the owner of #2930:

1. **One WebAssembly module, one instance and one memory per worker.** Today there are three: the rules, `XMLHttpRequest` with `fetch`, and this document. Rust calls Rust inside of it, without JavaScript between.
2. **Two ways to bind, each for its case.** A member of the document is a plain function that finds the number of its object and calls a raw export: many calls, small values. wasm-bindgen serves few calls with values of the page: promises, callbacks, requests. An attribute through wasm-bindgen costs about 3,500 instructions, and an empty raw export with its lookup 155.
3. A small crate has proven that both forms share one memory and one state. **Not proven:** size, start and real pages with `dui-dom` in the same module.
4. The jsdom build links the module without `dui-dom`, by a Cargo feature.
5. Everyone in the module keeps three rules: no borrow of our state while code of the page runs, a panic or trap ends the run, and a stack of 128 KiB. For the third, the depth of selectors, markup and tree walks in `dui-dom` still has to be proven.

**Observers.** The rules for order, thresholds and queues are in Rust already (`rules/observers*`, `rules/resize*`, `rules/intersection*`). They become functions over state that is handed to them. State, numbers and classes are in `dui-dom`. #2930 ports nothing of them.

**Order:** the module's host values come by an install call; both ways to bind in one module with `dui-dom`; one crate that links both; the other rules last.

**Not ported twice:** #2930 has the logic that both documents call: served resources, the text of style sheets, module resolution, provenance, images, script order. This design has everything in the table of section 2.

## 5. Parts by need

A part is built when a screen or a named pattern reaches it. Its first pull request names that screen. The sizes are Rust lines without tests.

The comparison runs built pages of ten pinned apps on both documents, without network answers. Two runs together: 89 screens. **54 were compared.** 46 are equal apart from wrong labels on form fields ([#3045](https://github.com/de-novo/dui/pull/3045)) and `background: transparent`, which jsdom writes as `none`. The five of angular-realworld differ only in the content of `<noscript>`: jsdom reads it as elements, but where scripts run it is text ([HTML standard](https://html.spec.whatwg.org/multipage/scripting.html#the-noscript-element)). In three the text that a script writes into `<style>` was lost ([#3050](https://github.com/de-novo/dui/pull/3050)). **35 were not compared.** They stop at three things: custom elements 18, a selector of view transitions 15, the computed `mask` 2.

| # | Part | Who needs it | Acceptance | Size, about | Needs |
|---|---|---|---|---:|---|
| 1 | Custom elements: `define`, `get`, upgrade of parsed and made elements, `connectedCallback`, `disconnectedCallback`, `attributeChangedCallback` with `observedAttributes` | astrowind: header, theme switch and statistics are such elements, 14 of 15 screens stop. memos: `<relative-time>`, all 4 stop. astro-paper has the last callback too | those screens equal; the custom element cases of `html_reflection.rs` and `dom_node_identity.rs` | 450 | none |
| 2 | Selectors with `::view-transition-*`: they match no element of a page at rest. Computed `mask` and other shorthands that a library reads | astro-paper, all 15 screens. shadcn-vue-admin, the chart on its dashboard | those screens equal | 150 | none |
| 3 | Shadow trees: `attachShadow`, slots, styles inside, events across the border | The Next.js route announcer. memos `<relative-time>` | those screens equal; 10 tests | 600 | 1 for elements with their own class |
| 4 | Values and validity of `email` and `range`, native validation before a submit | `email`: astrowind, memos, angular-realworld and four others. `range`: memos audio, frigate | sign-in forms after typing equal; the main-window cases of `email_input.rs` and `range_input.rs` | 350 | none |
| 5 | `new FormData(form, submitter)` and its list | Form actions of React and Next.js, whose pending state is visible | one page of that pattern | 200 | 4 |
| 6 | Popovers: `popovertarget`, show and hide, `:popover-open`, `toggle` | astro-paper, the table of contents of a post | the click on it equal; the cases of `popover.rs` that it reaches | 300 | none |
| 7 | `<iframe>` as an element with a box and no document. Its window is refused by name | astrowind and memos, a video after its click. dui has no answer for the foreign page | the click equal | 60 | none |
| 8 | State of the observers in `dui-dom` | frigate's live page (`ResizeObserver`), astrowind (`IntersectionObserver`), frigate settings (`MutationObserver`) | those screens equal on the moved code | 500 | section 4 |

Not built unless a screen reaches them: `createRange`, `FontFace` and `document.fonts`, `indexedDB`, `buffered` of a video, month fields. Monaco in frigate's configuration editor starts a `Worker`; its screen needs answers that no selected state gives today.

### Tests that leave the count

392 of 636 page tests pass, 244 fail. The groups are counted by what the source of each test uses, so they are close, not exact. **Proposal for the maintainer's table of removals.** The tests stay for jsdom until it goes. The pull request that takes them out lists each by name. Nothing leaves before that decision.

| Group | Failing | Does a screen of the ten apps need it? | Proposal |
|---|---:|---|---|
| Workers | 78 | None starts one at rest | Not built. All leave the count |
| Windows of frames | 54 | None reads the window of a frame | Not built. 26 test only frames and leave. The other 28 test something else in every window: they keep the main window and lose the frame |
| Blob, `File` and object URLs | 25 | Used for downloads and for files that a user picks. No selected state has one | Not built. All leave |
| `FormData` | 14 | Part 5 needs the constructor. The `formdata` event and its order: no | About 3 stay, 11 leave |
| Email, range, month | 15 | Part 4. Month: no | 7 for month leave |
| Popovers | 12 | Part 6 | Stay. The order of nested ones is built last |
| Shadow trees and slots | 15 | Part 3 | Stay |
| Fonts | 5 | No page at rest calls `FontFace` | Leave |
| Others | 26 | Each is read one by one: update clients, sign-in, scrolling, text | Stay |

**What a user loses.** One small page per row ran on both documents. On the document in Rust such a page does not draw something else: its run ends with the name of what is missing, and the card keeps the labelled static result.

| Group | What dui draws today with jsdom | After it | |
|---|---|---|---|
| Worker | A page whose first content comes from a worker shows it. Also from a worker made of a `Blob` | The page has no executed result | **Changes a supported screen** ([docs](web-viewer.md)) |
| `<iframe srcdoc>`, or a frame from the same server | An empty box. The content of a frame is not drawn | The same box | No change |
| A script that writes into a frame and reads it back | The page around it shows what it read | No executed result | **Changes a screen that works today** |
| Picture from a `blob:` address | Nothing. The report says `blob URL unavailable for images` | No executed result, so the rest of the page is missing too | **Changes the rest of such a page** |
| Data read from a `blob:` address | The page shows it | No executed result | **Changes a supported screen** ([docs](web-viewer.md)) |
| `formdata` event | A listener's entries are in the list | Part 5 has to refuse a page that listens, by name | **Changes a supported case** ([docs](web-viewer.md)) |
| Month field as a number | `valueAsNumber` and stepping work | A script that reads it ends the run. The field itself is drawn | **Changes a supported case** ([docs](web-viewer.md)) |
| `FontFace` in a script | The page goes on after `load()`. `document.fonts.ready` works on both | No executed result | **Changes a supported case** ([docs](web-viewer.md)) |

**These rows need the maintainer's own decision.** "None of the ten apps needs it" does not answer them. The web corpus has to say how many of its pages each row meets, before the decision. A cheaper middle way exists for two of them: `new Worker` can fire the `error` event of a script that did not load, and an object URL can stay unanswered for a picture. Then the page goes on, and the report names the gap.

### Time per part

My own working time, from what comparable parts took, and rounds of checks of 10 to 20 minutes each. Rough, not a promise.

| Part | Work | Rounds | Beside |
|---|---|---:|---|
| 1 custom elements | 1 to 2 h | 2 | 2, 4 |
| 2 selectors and shorthands | 0.5 to 1 h | 1 to 2 | all |
| 3 shadow trees | 2 to 4 h | 3 | 4, 5 |
| 4 email, range, validity | 1 to 2 h | 2 | 1, 3 |
| 5 `FormData` | 0.5 to 1 h | 1 to 2 | 1, 3, 6 |
| 6 popovers | 1 to 2 h | 2 | 4, 5 |
| 7 `<iframe>` | under 0.5 h | 1 | all |
| 8 observers | 2 to 4 h | 3 | 1 to 7 |
| One module with #2930 | 2 to 4 h, with its owner | 3 | 1 to 7 |
| Cost of a change and of a new element | 1 to 3 h | 2 | 2, 4, 5 |

1, 3, 6 and 7 follow each other in one lane. Not in the table: what the frameworks of section 7 and the web corpus still show. That is the largest unknown.

## 6. Limits

Measured on one quiet machine, first screen alone, both documents in turn, at least 9 rounds for the decision. Each app has to hold them, not the average.

| | Limit | First numbers, 3 rounds |
|---|---|---|
| Wall time and processor time of a screen | not above jsdom | 0.45 to 0.91 s against 0.88 to 1.29 s, 29 to 62% less, in the six apps whose first screen ran on both |
| Peak memory of the process | not above jsdom | 151 to 202 MB against 155 to 219 MB |
| An empty page | not above jsdom | not measured on this machine |
| 60,000 changes of one text ([#2911](https://github.com/de-novo/dui/pull/2911)) | under the cap, peak not above jsdom | 453 against 516 MB |
| Reading a member | 1 µs | 0.4 to 0.8 µs, `querySelector` 1.0. jsdom: 0.1 and 0.7 |
| Changing an attribute or making an element | not above jsdom | **Not met:** 21 and 18 µs against 5 and 10, in a loop of 200,000. It is work for lane C |

## 7. When the switch is proposed

All of these, with links, in #2749:

1. Every screen of the ten apps, and one click on each that changes the page, is equal on both documents, or the difference is a proven fault of jsdom. The report names compared and all screens.
2. A page of each supported framework does the same: React, Next.js, Vue, Svelte, Angular, Astro. So does the web corpus. Each stop is listed by the name of what is missing.
3. All page tests pass, except those the maintainer took out of the count.
4. The limits of section 6 hold.
5. The pages without freeing are counted, and each stays under its cap.
6. The memory, processor and time limits of the worker have passing tests on it.
7. The live view, saving and replay run on it in the real viewer.

The maintainer then decides on the switch, and later on the removal of jsdom.

## 8. Lanes

Three lanes with files of their own. The tables `members.rs` and `names.txt` are shared: a lane adds lines only for its parts and merges main before it pushes.

| Lane | Parts | Files |
|---|---|---|
| A, elements | 1, 3, 6, 7 | `tree.rs`, `nodes.rs`, `markup.rs`, `lists.rs`, `events.rs`, new `custom.rs`, `shadow.rs`, `popover.rs` |
| B, styles and forms | 2, 4, 5 | `selector.rs`, `sheet.rs`, `rules.rs`, `style.rs`, `computed.rs`, `media.rs`, `controls.rs`, `focus.rs`, new `forms.rs` |
| C, border and life | 8, section 4, the limits, abort signals, the comparison | `wasm.rs`, `value.rs`, `free.rs`, `observers.rs`, `abort.rs`, `window.rs`, `adapters/rust-dom`, `build.rs` |

A comes first, because it opens the most screens. If there are only two lanes, B's part 2 goes to A and the rest of B to C. Each pull request says which screens it opens, how the count of page tests changes and how many lines of `adapters/rust-dom` it adds and removes.
