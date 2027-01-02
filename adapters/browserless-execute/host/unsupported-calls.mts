// A host miss by itself may just be a feature test. Only the engine and
// operations that actually reach an unsupported implementation call this.
import { dom, recordMissingBrowserApi } from "./sandbox.mjs";

export const unsupportedCalls = new Set<string>();

export function unsupportedCall(name: string) {
  recordMissingBrowserApi(name);
  unsupportedCalls.add(name);
}

// jsdom 31 emits these on its private console, not on the page's console.
// Keep only the interface and method, never the explanation or page data.
dom.virtualConsole.on("jsdomError", (error) => {
  if (error.type !== "not-implemented") return;
  const method = /^Not implemented: (\w+)'s (\w+)\(\) method(?:$|:)/.exec(error.message);
  if (method) unsupportedCall(`${method[1]}.${method[2]}`);
});
