// The two workers have separate Wasm instances. Bind each operation to
// the instance that owns its UTF-16 buffer.
import type { Rules } from "./rules/exports.d.mts";
type TextRules = Pick<Rules, "memory" | "dui_utf16" | "dui_application_stack">;

export function bindText(rules: TextRules) {
  function putUnits(text: string) {
    const address = rules.dui_utf16(text.length);
    if (!address) throw new RangeError("Worker input buffer unavailable");
    const input = new Uint16Array(rules.memory.buffer, address, text.length);
    for (let i = 0; i < text.length; ++i) input[i] = text.charCodeAt(i);
    return address;
  }

  // Obtain a fresh view after the rule runs. TextDecoder would replace
  // isolated surrogates, which DOMString must retain.
  function readUnits(address: number, length: number) {
    const output = new Uint16Array(rules.memory.buffer, address, length);
    let value = "";
    for (let i = 0; i < output.length; i += 8192) {
      value += String.fromCharCode(...output.subarray(i, i + 8192));
    }
    return value;
  }

  // The unbundled worker lives in this directory. The bundled one uses
  // a stable source name supplied by the Rust build.
  const workerFolder = new URL(".", import.meta.url).href;
  function applicationStack(stack: string) {
    const address = putUnits(workerFolder + stack);
    const length = rules.dui_application_stack(workerFolder.length);
    return readUnits(address + workerFolder.length * Uint16Array.BYTES_PER_ELEMENT, length);
  }
  return { putUnits, readUnits, applicationStack };
}
