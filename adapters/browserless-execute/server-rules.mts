// A server entry needs no document rules. Its instance lives for one render.
import source from "./server-rules/compiled.json" with { type: "json" };
import type { Rules } from "./server-rules/exports.d.mts";
import { bindText } from "./worker-text.mts";

const binary = new WebAssembly.Module(Buffer.from(source.wasm, "base64"));
export const rules = new WebAssembly.Instance(binary).exports as unknown as Rules;
export const { applicationStack, putUnits } = bindText(rules);
