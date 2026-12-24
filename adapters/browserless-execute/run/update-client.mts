// The server's own update client: the script of the page that opened the connection to the
// server. What such a script puts into the page is the server's word to the developer (an error,
// a status), not a part of the application's picture.
import { window } from "../host/sandbox.mjs";
import path from "node:path";
import { root } from "../host/options.mjs";
import { onElementCreated } from "../provenance/elements.mjs";

// The scripts of the page on a stack, innermost first. A bundle can run its modules from text and
// name each one itself (`sourceURL`); such names tell the client from the application in one file.
type Scripts = { modules: string[]; file: string | null };
const served = path.join(root, "served") + path.sep;
function scriptsOn(stack: string): Scripts {
  const names = [...stack.matchAll(/(?:\(|at )([^\s()]+):\d+:\d+\)?$/gm)].map(([, name]) => name);
  return {
    modules: names.filter((name) => /^(?!(?:file|node|evalmachine):)[a-z][a-z.+-]*:/i.test(name)),
    file: names.find((name) => name.includes(served)) ?? null,
  };
}

const files = new Set<string>();
const folders = new Set<string>();
const folderOf = (name: string) => name.slice(0, name.lastIndexOf("/") + 1);
const made = new WeakSet<Element>();

/** Called while a script opens a connection to the server. */
export function noteUpdateClient() {
  const scripts = scriptsOn(`${new Error().stack}`);
  // The module that opened it, and those around it that called it. Whoever only loaded the client
  // lies elsewhere.
  const innermost = folderOf(scripts.modules[0] ?? "");
  for (const folder of scripts.modules.map(folderOf)) {
    if (innermost.startsWith(folder)) folders.add(folder);
  }
  if (scripts.file && !scripts.modules.length) files.add(scripts.file);
  onElementCreated(noteElement);
}

function noteElement(element: Element, stack: string) {
  const scripts = scriptsOn(stack);
  const own = scripts.modules.length
    ? folders.has(folderOf(scripts.modules[0]))
    : scripts.file !== null && files.has(scripts.file);
  if (own) made.add(element);
}

function madeByClient(element: Element): boolean {
  if (made.has(element)) return true;
  // `new Overlay()` of an own element class leaves no creating call, but fills its shadow root.
  const inside = element.shadowRoot?.firstElementChild;
  return inside ? madeByClient(inside) : false;
}

/** What an element shows: its shadow tree, the page of a frame, or its own content. */
function contentOf(element: Element): Node {
  const page =
    element.localName === "iframe" ? (element as HTMLIFrameElement).contentDocument?.body : null;
  return page ?? element.shadowRoot ?? element;
}

function* words(node: Node): Generator<string> {
  for (const child of node.childNodes) {
    if (child.nodeType === 3) {
      const text = (child as Text).data.trim();
      if (text) yield text;
    } else if (
      child.nodeType === 1 &&
      !["style", "script"].includes((child as Element).localName)
    ) {
      yield* words(contentOf(child as Element));
    }
  }
}

/** The text that the update client shows over the page now, or null when it shows nothing. */
export function serverMessage(): string | null {
  const { body, documentElement } = window.document;
  const shown = [...documentElement.children, ...(body?.children ?? [])]
    .filter((element) => element !== body && madeByClient(element))
    .flatMap((element) => [...words(contentOf(element))]);
  return shown.length ? shown.join("\n") : null;
}
