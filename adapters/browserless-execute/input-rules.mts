// One stateless set of input calculations, also embedded in opt-in reference pages.
import source from "./input-rules/compiled.json" with { type: "json" };
import type { Rules } from "./input-rules/exports.d.mts";
export const inputBytes = Buffer.from(source.wasm, "base64");
export const inputs = new WebAssembly.Instance(new WebAssembly.Module(inputBytes))
  .exports as unknown as Rules;
