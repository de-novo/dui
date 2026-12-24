# Node names for dui's V8 engine (leaving)

These files exist only so that the browserless worker bundle, written for Node, runs unchanged in V8 embedded in
`dui` (step A of the V8 plan). They give Node's module names (`node:fs`, `node:vm`, `node:events`, …) and Node's
globals (`process`, `Buffer`, timers, …) over the Rust host in `crates/dui-render-browserless/src/v8_engine`.

The host is the part that stays: contexts, modules, the event loop, the clock, file reads and limits. Nothing in this
folder holds a rule of dui. A name the worker reaches but this host does not give is `absent`: it loads, and throws
`dui's V8 host has no Node <name>` when it is called or constructed.

How they are used: `crates/dui-render-browserless/build.rs` bundles `globals.cts` as the script that runs first, and
bundles the worker with every Node module name aliased to the file of the same name here.

Two packages are bundled into these shims only, never into the Node worker (root `devDependencies`, pinned):

| Package | Why | Leaves when |
|---|---|---|
| `readable-stream` 4.8.0 | jsdom loads every resource through undici, whose response body extends Node's `Readable` and reads its state; this is Node's own stream code as a package | step D: dui's own resource loader in Rust replaces jsdom's undici path |
| `web-streams-polyfill` 4.5.1 | the Streams standard (`ReadableStream`, `WritableStream`, `TransformStream`, the queuing strategies); the worker gives these classes to pages that jsdom leaves without them | the web interfaces move to Rust |

Their notices, and those of their own dependencies, go into the release's third-party notice file once the `v8`
feature ships. Until then the feature is off in release builds.

They leave with step C (V8 is the only engine and the worker no longer imports Node modules). Parts leave earlier:
`url.cts` and the web classes in `globals.cts` with step E (globals in Rust), and `stream.cts` with step G (no jsdom).
