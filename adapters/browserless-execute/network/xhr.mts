// Loads the interfaces that Rust gives the page. The bindings are generated from `page/src`.
import module from "../page/compiled.json" with { type: "json" };
import { initSync, installXhr, unfinishedCalls } from "../page/bindings.js";

initSync({ module: Buffer.from(module.wasm, "base64") });
export { installXhr, unfinishedCalls };
