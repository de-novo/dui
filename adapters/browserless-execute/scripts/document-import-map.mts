// The import map of the document: the maps of its scripts, put together in the order they run.
import { errors, serializeError } from "../host/error-handles.mts";
import { window } from "../host/sandbox.mjs";
import { emptyImportMap, mergeImportMap, parseImportMap, resolveImport } from "./import-maps.mts";

const map = emptyImportMap();
const resolved = new Map<string, string>();
const taken = new WeakSet<Element>();

export const isImportMap = (script: Element) =>
  script.getAttribute("type")?.trim().toLowerCase() === "importmap";

export function takeImportMap(script: Element) {
  if (taken.has(script)) return;
  taken.add(script);
  // The standard has no external import maps.
  if (script.hasAttribute("src")) {
    script.dispatchEvent(new window.Event("error"));
    return;
  }
  try {
    mergeImportMap(map, parseImportMap(script.textContent ?? "", window.document.baseURI));
  } catch (error) {
    errors.push(serializeError(error, { type: "script-error" }));
  }
}

/** The address of a specifier in the script at `base`. A later map does not change an earlier answer. */
export function moduleAddress(specifier: string, base: string): string {
  const key = `${base}\0${specifier}`;
  let address = resolved.get(key);
  if (address === undefined) {
    address = resolveImport(map, specifier, base);
    resolved.set(key, address);
  }
  return address;
}
export const hasImportMap = () => map.imports.size > 0 || map.scopes.size > 0;
