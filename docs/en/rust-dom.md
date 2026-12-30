# Document in Rust: design

English | [简体中文](../zh-CN/rust-dom.md) | [한국어](../ko/rust-dom.md)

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

**What crosses to Node.** Only these forms: a number, a text in UTF-16, the number of an object of the document, the place of a page value that the host keeps, and lists of texts or objects. No JSON and no copy of the tree. `wasm.rs` and `objects.mts` are the two sides. A member that is not built ends the run with its name, unless section 6 decided to leave it out.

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
- A collection runs only at a memory checkpoint close to the cap, or when the document uses more than 8 MiB and one and a half times as much as after the last collection ([#3094](https://github.com/de-novo/dui/pull/3094)). The second depends on the page only and never on time, so two runs collect at the same moments.
- **A page that can see its garbage** makes a `WeakRef` or a `FinalizationRegistry`. Then only the second kind of collection runs, because the page sees it at the same moment in each run ([#3094](https://github.com/de-novo/dui/pull/3094)).
- **Abort signals.** Today a `Request` with a signal counts as such a page too, on both documents, because a collection can lose its abort. On the document in Rust the signal is an object of our own, and `fetch` in Rust (#2930) can keep the link from request to signal in `dui-dom`. Then the page cannot see the collection, and the flag goes for these pages. This is a condition for the switch, because `AbortController` is in the build of all nine apps read here. `WeakRef` is in four, and whether their screens reach it has to be counted.

## 4. One module with the rules of #2930

Agreed with the owner of #2930:

1. **One WebAssembly module, one instance and one memory per worker.** Today there are three: the rules, `XMLHttpRequest` with `fetch`, and this document. Rust calls Rust inside of it, without JavaScript between.
2. **Two ways to bind, each for its case.** A member of the document is a plain function that finds the number of its object and calls a raw export: many calls, small values. wasm-bindgen serves few calls with values of the page: promises, callbacks, requests. An attribute through wasm-bindgen costs about 3,500 instructions, and an empty raw export with its lookup 155.
3. **Tried on 2026-12-30 with `dui-dom` and the page objects in one module.** Seven built pages gave the same report as with two modules, apart from the metrics and memory fields, and two of them made their requests through it. The module has 2.90 MB instead of 3.42. An empty page takes 2.7% fewer instructions, and the seven pages 2.3% fewer in the median, the worst 4.1% more. Its profile is `opt-level = 3` without LTO: with the size profile of today two apps cost 9.8% more. A trap ends both parts, and the run ends with its reason ([#3073](https://github.com/de-novo/dui/pull/3073)). No trap was tried while the report is written. **Not proven:** the page tests on one module, and how much of the gain comes from `panic = "abort"`.
4. **The document starts the module,** because it makes the window. The page objects need the window, so their imports are attached after it. There is one document instance for each worker: documents that a page makes live in it, and a frame has none.
5. The jsdom build links the module without `dui-dom`, by a Cargo feature.
6. Everyone in the module keeps three rules: no borrow of our state while code of the page runs, a panic or trap ends the run, and one stack of 1 MiB for all.

**Observers.** The rules for order, thresholds and queues are in Rust already (`rules/observers*`, `rules/resize*`, `rules/intersection*`). They become functions over state that is handed to them. State, numbers and classes are in `dui-dom`. #2930 ports nothing of them.

**Order:** the module's host values come by an install call; both ways to bind in one module with `dui-dom`; one crate that links both; the other rules last.

**Not ported twice:** #2930 has the logic that both documents call: served resources, the text of style sheets, module resolution, provenance, images, script order. This design has everything in the table of section 2.

## 5. Parts by need

A part is built when a screen or a named pattern reaches it. Its first pull request names that screen. The sizes are Rust lines without tests.

The comparison runs built pages of ten pinned apps on both documents, 89 screens. The two Next.js apps run from a local server, the others from their files. "With scripts" means that the scripts of the page ran on both.

| 2026-12-30, main `90d2f24b6` with all open branches of the three lanes | Screens |
|---|---:|
| All | 89 |
| Stopped | 0 |
| No content of their own on either document: memos without its server | 4 |
| Scripts ran on both and the page shows content of its own | 85 |
| of these equal | 51 |
| of these different, all listed below | 34 |

**What the 34 differences are.** All but one are in a text or in the content of `<noscript>`; one is a count of timers. No element is missing. The document in Rust is right on 31 of these screens and wrong on 3.

| Difference: jsdom, then the document in Rust | Screens | Who is right |
|---|---:|---|
| `clip: rect(0px 0px 0px 0px)`, then with commas, in the live region of Next.js. The chat of shadcn-store also has a `min-size` that jsdom makes up, and `border: none; border-width: 0px`, which jsdom joins to `border: 0px`; that last form is not measured in Chrome yet | 22 | We are. Chrome 159 writes commas |
| The same `clip` and quotes of font names, and `margin: 0px 0px 20px`, then with a fourth value `0px`, on `/_global-error` of both apps | 2 | **For `margin` jsdom is.** The shortest form is the right one. Fixed in lane B |
| `<noscript>` read as elements, then as text | 5 | We are, by the [HTML standard](https://html.spec.whatwg.org/multipage/scripting.html#the-noscript-element): where scripts run it is text |
| `pendingTimers` 0, then 1, on frigate `/login`. The picture is the same | 1 | **jsdom is.** One frame too many to look at the focus. Fixed in lane B |
| Font names without quotes, then `"Segoe UI"` with them. Both screens also have the next row | 2 | We are. Chrome 159 keeps the quotes of a name with a space |
| Only `outline: medium`, then `outline: none` | 2 | We are. Chrome 159 keeps `none` as the script wrote it |

On main alone it was 29 with scripts and 59 stopped. "Own content" is counted because a page with an empty root is the same on every document and proves nothing. memos `/explore` was run again with a server that answers: 397 elements, two of them `<relative-time>` with a shadow tree, no difference.

**One click for each app**, which has to change the page. The controls and the markup after it are compared.

| App | Click | Controls after it | Text |
|---|---|---|---|
| astro-paper | Theme switch | equal | equal |
| astrowind | Menu in the header | equal | equal |
| large-router | Link to another route | equal | equal |
| angular-realworld | Link to another route | equal | equal, but for `<noscript>` |
| frigate | Button "Add Camera Group", opens a dialog | equal, 21 | `outline: medium` |
| shadcn-admin | Button in the side bar | equal | `outline: medium` |
| next-shadcn-admin | Button on the first screen | equal | `clip` with commas |
| shadcn-vue-admin | Menu button, opens a menu | equal | `outline: medium`, quotes of font names |
| shadcn-store | Menu button, opens a menu | equal | `clip` with commas |
| memos | Not chosen yet. It needs its server | | |

**Next.js counts as covered** when its scripts ran on both documents and a click changed the page. The first half holds for all 24 screens, the second for both of its apps. An earlier version of this text counted them as equal although their scripts had not run: from files, the worker refuses a page with `async` scripts.

| # | Part | Who needs it | Acceptance | Size, about | Needs |
|---|---|---|---|---:|---|
| 1 | Custom elements: `define`, `get`, upgrade of parsed and made elements, `connectedCallback`, `disconnectedCallback`, `attributeChangedCallback` with `observedAttributes` | astrowind: header, theme switch and statistics are such elements, 14 of 15 screens stop. memos: `<relative-time>`, all 4 stop. astro-paper has the last callback too | those screens equal; the custom element cases of `html_reflection.rs` and `dom_node_identity.rs` | 450 | none |
| 2 | Selectors with `::view-transition-*`: they match no element of a page at rest. Computed `mask` and other shorthands that a library reads. `scrollTop` and `scrollLeft` of an element | astro-paper, all 15 screens. shadcn-store, 4. shadcn-vue-admin, the chart on its dashboard. The chats of both Next.js apps | those screens equal | 150 | none |
| 3 | Shadow trees: `attachShadow`, slots, styles inside, events across the border | The Next.js route announcer: 18 of 24 screens, every page with its scripts. memos `<relative-time>` | those screens equal; 10 tests | 600 | 1 for elements with their own class |
| 4 | Values and validity of `email` and `range`, native validation before a submit | `email`: astrowind, memos, angular-realworld and four others. `range`: memos audio, frigate | sign-in forms after typing equal; the main-window cases of `email_input.rs` and `range_input.rs` | 350 | none |
| 5 | `new FormData(form, submitter)`, its list and the `formdata` event | Form actions of React and Next.js, whose pending state is visible. Shoelace adds the values of its fields in the event | one page of that pattern | 200 | 4 |
| 6 | Popovers: `popovertarget`, show and hide, `:popover-open`, `toggle` | astro-paper, the table of contents of a post | the click on it equal; the cases of `popover.rs` that it reaches | 300 | none |
| 7 | `<iframe>` as an element with a box and no document. Its window is refused by name | memos `/explore`, a memo with an embedded video. dui does not load the foreign page | that screen equal | 60 | none |
| 8 | State of the observers in `dui-dom` | frigate's live page (`ResizeObserver`), astrowind (`IntersectionObserver`), frigate settings (`MutationObserver`) | those screens equal on the moved code | 500 | section 4 |
| 9 | Sheets made by a script: `new CSSStyleSheet`, `replaceSync`, `adoptedStyleSheets` of the document and of a shadow tree | Vuetify and the packages below. No screen of the ten apps at rest | one page made with Vuetify equal | 150 | 3 for shadow trees |

**What the first version of part 3 leaves out.** jsdom has both. Until they are built, they end the run by name.

| Left out | Who needs it |
|---|---|
| `::slotted()` for an element that is in a slot | 6 of the 75 packages of section 6: Shoelace, Web Awesome, Ionic, Ionicons, Swiper, Framework7. None of the ten apps |
| Part 9 | The same six in their shadow trees. In the document: Vuetify for its theme, PrimeNG, React Aria, and react-resizable-panels, which both Next.js apps ship |

Both are counted again in the web corpus.

### Tests that leave the count

392 of 636 page tests pass, 244 fail. The groups are counted by what the source of each test uses, so they are close, not exact. **Proposal for the maintainer's table of removals.** The tests stay for jsdom until it goes. The pull request that takes them out lists each by name. Nothing leaves before that decision.

| Group | Failing | Does a screen of the ten apps need it? | Proposal |
|---|---:|---|---|
| Workers | 78 | None starts one at rest | Not built. All leave the count |
| Windows of frames | 54 | None reads the window of a frame | Not built. 26 test only frames and leave. The other 28 test something else in every window: they keep the main window and lose the frame |
| Blob, `File` and object URLs | 25 | Used for downloads and for files that a user picks. No selected state has one | Not built. All leave |
| `FormData` | 14 | Part 5 | Stay, unless a test reads only a frame or a worker |
| Email, range, month | 15 | Part 4. Month: no | 7 for month leave with their row in section 6 |
| Popovers | 12 | Part 6 | Stay. The order of nested ones is built last |
| Shadow trees and slots | 15 | Part 3 | Stay |
| Fonts | 5 | No page at rest calls `FontFace` | Decided with its row in section 6 |
| Others | 26 | Each is read one by one: update clients, sign-in, scrolling, text | Stay |

**What a user loses** is in section 6.

### Time

An estimate of 2026-12-30, 18:00 KST. "Work" is the working time of an agent, "rounds" are rounds of checks of 10 to 20 minutes.

| Lane | What is left | Work | Rounds |
|---|---|---|---:|
| A | 1, 3 and 6 are open as [#3054](https://github.com/de-novo/dui/pull/3054), [#3060](https://github.com/de-novo/dui/pull/3060) and [#3072](https://github.com/de-novo/dui/pull/3072). Then 7 | 1 to 3 h | 4 |
| B | 2, 4, 5 and 9 are open as [#3053](https://github.com/de-novo/dui/pull/3053), [#3055](https://github.com/de-novo/dui/pull/3055), [#3056](https://github.com/de-novo/dui/pull/3056), [#3071](https://github.com/de-novo/dui/pull/3071), [#3079](https://github.com/de-novo/dui/pull/3079), [#3087](https://github.com/de-novo/dui/pull/3087) and [#3098](https://github.com/de-novo/dui/pull/3098). Then what the comparison shows next | 2 to 4 h | 4 |
| C | The omissions, the cost of a change, the memory of a page that stays open, clicks, part 8, one module | 8 to 14 h | 9 |

**The switch can be proposed on 2027-01-02 at the earliest.** Lane C is the longest and decides it. Two things can move the date by days, and neither can be estimated yet: what the frameworks of section 8 and the web corpus still show, and the decision on section 6.

## 6. Decided omissions

**A member that we decide not to build does not end the run.** The page goes on, the member behaves in one of two ways, and the report of the card names it.

- **Absent**, as in a browser without it. `"name" in object` is false, so a page that tests for it takes its other way.
- **The error that the standard gives**, where a page without the member would break although it is ready for a failure. Example: a `Worker` whose script does not load fires `error`.

Only an unknown gap stops the run. A decided omission is a line in one list in `crates/dui-dom`. The names of the list go into the field for missing browser APIs that the report already has.

**No screen that jsdom shows is lost through a decided omission.** A row that meets a real page becomes a part of section 5 and leaves this table.

**How often a page meets a row.** Three searches on 2026-12-30:

- *Calls.* The scripts of 65 screens in eight of the ten apps ran with a counter on each of these members, on jsdom. **None called any of them.** This is a page at rest: a click can start one. The clicks of section 8 answer that.
- *Builds.* The scripts that the ten apps ship.
- *Packages.* The newest versions of 75 packages that ship scripts, from the list of [#2931](https://github.com/de-novo/dui/issues/2931): component libraries for React, Vue, Svelte and Angular, documentation themes, charts, formulas and animation. Chosen there for styles, so libraries for maps, editors and video are few. The ten apps' own packages fill part of that: maplibre-gl, monaco-editor and hls.js are in them.

| Member | What jsdom draws today and would be gone | Who has it | In place of it |
|---|---|---|---|
| The window of an `<iframe>` whose `src` is a screen of the same app, or that has a literal `srcdoc` in an HTML file | Nothing. dui runs the screen of the app on its own and draws it in the frame ([source model](source-model.md#embedded-documents)). This has to stay, and it does not need the window of the frame: the three tests of `frame_documents.rs` pass on both documents. `srcdoc` is drawn as long as the page has not run. After the run it is an empty box on both | No app writes `srcdoc`. In the packages it is only a name in lists of attributes | The same picture, with part 7 |
| A script that reads the document of a frame | A text that it copied out of the frame into the page. The page around it stays | Video and slide libraries, saving a chart as a picture. React and focus helpers ask only when the focus is in a frame | `contentDocument` is null and `contentWindow` too, as for a frame that is not in a document |
| `new Worker` | **Content that only the worker computes.** The page around it stays | frigate (configuration editor, 7 files), memos (2), astro-paper (search, 1). Of the packages mathjax (speech) and quasar | `error` event. Whether each of them then takes another way is not checked |
| A worker made of a `Blob` | The same | maplibre-gl and hls.js, both after a click or with a network answer. A map also needs WebGL, which dui does not have, so no map is drawn today | The same |
| Picture from a `blob:` address | Nothing. The report says `blob URL unavailable for images` | 8 of 15 packages with `createObjectURL`: a preview of a file that the user picked. 5 use it for downloads, one for a worker and one for subtitles | `error` event of the picture |
| Data read from a `blob:` address | **A text that the page made itself and reads back.** The page around it stays | plyr, the subtitles of a video, after a network answer. No app | `fetch` rejects with `TypeError`, as for a network error |
| `FontFace` in a script | **Text in that font** | maplibre-gl, memos (its editor) | Absent. `document.fonts.ready` works |
| `valueAsNumber` and stepping of a month field | **A text computed from the month** | No app and no package reads it | Not decided. It cannot be absent, because the other fields share the member, and `NaN` would be a made-up value. It ends the run by name. The right value takes about ten lines |
| `createRange`, `indexedDB`, `buffered` of a video | Not counted yet | No screen at rest calls `createRange` | Not decided. They end the run by name |

**These rows are for the maintainer.** Until the decision, no lane builds or removes one. The worker row and data from a `blob:` address are the only two that lose content which jsdom draws: that content is then missing, and only the report says so. Across 397 routes, Excalidraw `/` used FontFace and read indexedDB. Solid CodeImage `/` and `/404` read indexedDB. An empty store and an absent API gave the same initial body on all three. Hiding createRange on Solid CodeImage `/` removed the editor cursor element.

The `formdata` event left the table on 2026-12-30: Shoelace meets it, so it is in part 5.

## 7. Limits

Measured on one quiet machine, first screen alone, both documents in turn, at least 9 rounds for the decision. Each app has to hold them, not the average.

| | Limit | First numbers, 3 rounds |
|---|---|---|
| Wall time and processor time of a screen | not above jsdom | 0.47 to 0.74 s against 0.76 to 1.11 s, 33 to 38% less, processor time 27 to 32% less, in the four apps whose scripts ran on both |
| Peak memory of the process | not above jsdom | 148 to 203 MB against 154 to 204 MB in the same four |
| An empty page | not above jsdom | not measured on this machine |
| 60,000 changes of one text ([#2911](https://github.com/de-novo/dui/pull/2911)) | under the cap, peak not above jsdom | 453 against 516 MB |
| Reading a member | 1 µs | 0.4 to 0.8 µs, `querySelector` 1.0. jsdom: 0.1 and 0.7 |
| Changing an attribute or making an element | not above jsdom | **Not met:** 8.7 and 21.7 µs with [#3070](https://github.com/de-novo/dui/pull/3070), before 19.7 and 24.8, against 6.5 and 16.4. In a loop of 200,000 on a busy machine. It is work for lane C |

**Profile of 2026-12-30.** The number, text and object forms of section 1 stay as they are: most of the time of a change went into records for the observers of the worker itself, which no page can see. Kept in Rust, they take a changed attribute to 8.7 µs. Making an element then costs most in reading the stack for the place in the source, on both documents. [#3057](https://github.com/de-novo/dui/pull/3057) makes that cheaper on both, so the limit is measured against the faster jsdom.

**A page that stays open.** Measured on 2026-12-30: one page, about 600 nodes replaced per save, the memory limit of 384 MiB that dui ships. "Measured" is what the worker counts toward the limit.

| 250 saves | Process at the end | Measured |
|---|---:|---:|
| jsdom on main | 344 MB | 41 MiB at first, then up to 200, never below 101 |
| jsdom with [#3089](https://github.com/de-novo/dui/pull/3089) | 187 MB | 42 to 43 MiB |
| Rust DOM with #3089 | 380 MB | 50 to 57 MiB at its lowest, at most 141 between two collections |
| Rust DOM with #3089 and [#3094](https://github.com/de-novo/dui/pull/3094) | 235 MB | 46 to 52 MiB at its lowest, at most 64 |

**The limit "not above jsdom" is still not met on a page that stays open.** It is about 50 MB: 18 in the memory of WebAssembly, which never shrinks, 26 in the heap of V8 and 10 in the rest. That is [#3093](https://github.com/de-novo/dui/issues/3093), for lane C.

**The same page with a `WeakRef`, 500 saves.** At first the document freed nothing for such a page, and our own table of handles kept each replaced list.

| | Saves on one open page | Measured | Process at the end |
|---|---:|---:|---:|
| jsdom with #3089 | 500 | 42 to 43 MiB | 187 MB |
| Rust DOM with #3089 | 158, then the page is opened again | up to 302 MiB | 471 MB |
| Rust DOM with #3089 and [#3094](https://github.com/de-novo/dui/pull/3094) | 500 | 46 to 73 MiB | 246 MB |

A page test with 500 saves holds this. A page that reaches the cap for another reason does not fail either: it ends with `{"follow":"reload","because":"memory"}`, is opened again and says so. State that only the open page had is lost then.

## 8. When the switch is proposed

All of these, with links, in #2749:

1. Every screen of the ten apps, and one click on each that changes the page, is equal on both documents, or the difference is a proven fault of jsdom. The report names compared and all screens.
2. A page of each supported framework does the same: React, Next.js, Vue, Svelte, Angular, Astro. So does the web corpus. Each stop is listed by the name of what is missing. The report counts three groups: compared with scripts, compared without, stopped.

   The web corpus starts from the 15 entries in [the showcase list](../../scripts/showcase-projects.json) and [large-router](../../fixtures/large-router). Count the built HTML pages, the pinned start routes and the concrete routes found by `dui map`. Count each route of the same build once, including the two CoreUI entries and any overlap with the ten apps. List builds that failed and route templates without a concrete address separately. Include concrete paths from the ten apps, including `one` for the two large-router parameters. Count identical Next.js error documents once. Both Next.js maps timed out, so their built HTML may miss client routes. At `51fb5c02a` the comparison covered 397 distinct routes. Of 73 tracked HTML files with scripts, 65 are separate fixtures. The other 8 are the large-router entry already counted above and 7 files from the site, experiments and evidence. A comparison with scripts requires execution on both documents. A matching static tree alone does not show that the scripts ran.

3. All page tests pass, except those the maintainer took out of the count.
4. The limits of section 7 hold.
5. The pages that can see their garbage are counted. Each stays under its cap or is opened again, as section 7 says.
6. No screen that jsdom shows is lost through a decided omission.
7. The memory, processor and time limits of the worker have passing tests on it.
8. The live view, saving and replay run on it in the real viewer.

The maintainer then decides on the switch, and later on the removal of jsdom.

## 9. Lanes

Three lanes with files of their own. The tables `members.rs` and `names.txt` are shared: a lane adds lines only for its parts and merges main before it pushes.

| Lane | Parts | Files |
|---|---|---|
| A, elements | 1, 3, 6, 7 | `tree.rs`, `nodes.rs`, `markup.rs`, `lists.rs`, `events.rs`, new `custom.rs`, `shadow.rs`, `popover.rs` |
| B, styles and forms | 2, 4, 5, 9 | `selector.rs`, `sheet.rs`, `rules.rs`, `style.rs`, `computed.rs`, `media.rs`, `controls.rs`, `focus.rs`, new `forms.rs` |
| C, border and life | 8, section 4, the limits, abort signals, the comparison | `wasm.rs`, `value.rs`, `free.rs`, `observers.rs`, `abort.rs`, `window.rs`, `adapters/rust-dom`, `build.rs` |

A comes first, because it opens the most screens. If there are only two lanes, B's part 2 goes to A and the rest of B to C. Each pull request says which screens it opens, how the count of page tests changes and how many lines of `adapters/rust-dom` it adds and removes.
