// Whether the scripts of a followed page took over what its server sent. A framework puts its own
// properties or listeners on those elements, whatever its name is, or draws inside them. A static
// page has none of that either and is right, so it counts only beside something that never came.
// @ts-expect-error jsdom does not ship types for its internal modules.
import idl from "jsdom/lib/generated/idl/utils.js";
import { window } from "../host/sandbox.mjs";
import { shellElements } from "../provenance/elements.mjs";
import { failedScripts } from "../report/page-errors.mts";
import { page } from "../worker-rules.mts";

type Awaited = { connection: string } | { script: string };

let connection: string | null = null;
/** Notes the connection that the page still waited for when it had to open. */
export function noteAwaited(url: string | null) {
  connection = url;
}

const draws = (element: Element) => !page.silent.includes(element.localName);
// The names of a form or a list are those of its controls.
const names = (element: Element) =>
  ["form", "select"].includes(element.localName) ? [] : Object.getOwnPropertyNames(element);
const listeners = (element: Element): object[] =>
  Object.values(idl.implForWrapper(element)._eventListeners ?? {});

function isTakenOver(element: Element): boolean {
  if (!shellElements.has(element)) {
    // What a script puts beside the page, such as a tool of the developer, is no part of it.
    const parent = element.parentElement;
    return !!parent && parent !== window.document.body && shellElements.has(parent);
  }
  return (
    names(element).length > 0 ||
    listeners(element).some((list) => list && "length" in list && Number(list.length) > 0)
  );
}

/** What the page waits for, when none of its scripts took over an element of its server. */
export function awaitedStart(): Awaited | null {
  const [script] = connection === null ? failedScripts() : [];
  if (connection === null && script === undefined) return null;
  const { body } = window.document;
  const elements = [...(body?.querySelectorAll("*") ?? [])].filter(draws);
  if (!elements.some((element) => shellElements.has(element))) return null;
  if (elements.some(isTakenOver)) return null;
  return connection === null ? { script } : { connection };
}
