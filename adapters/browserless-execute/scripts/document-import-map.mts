// The import map of the document: the maps of its scripts, put together in the order they run.
import { errors, serializeError } from "../host/error-handles.mts";
import { window } from "../host/sandbox.mjs";
import { takeMapText } from "./import-maps.mts";
export { hasImportMap, moduleAddress } from "./import-maps.mts";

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
    takeMapText(script.textContent ?? "", window.document.baseURI);
  } catch (error) {
    errors.push(serializeError(error, { type: "script-error" }));
  }
}
