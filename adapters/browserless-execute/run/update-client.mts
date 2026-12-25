// The server's own update client: the script of the page that opened the connection to the
// server. What such a script puts into the page is the server's word to the developer (an error,
// a status), not a part of the application's picture.
import { window } from "../host/sandbox.mjs";
import path from "node:path";
import { root } from "../host/options.mjs";
import { onElementCreated } from "../provenance/elements.mjs";

// The scripts of the page on a stack, innermost first. A bundle can run its modules from text and
// name each one itself (`sourceURL`); such names tell the client from the application in one file.
type Scripts = { modules: string[]; files: string[] };
const served = path.join(root, "served") + path.sep;
function scriptsOn(stack: string): Scripts {
  const names = [...stack.matchAll(/(?:\(|at )([^\s()]+):\d+:\d+\)?$/gm)].map(([, name]) => name);
  return {
    modules: names.filter((name) => /^(?!(?:file|node|evalmachine):)[a-z][a-z.+-]*:/i.test(name)),
    files: names.filter((name) => name.includes(served)),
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
  if (scripts.files.length && !scripts.modules.length) files.add(scripts.files[0]);
  onElementCreated(noteElement);
}

// The client itself, or a script that the client called directly, such as the one that draws its messages.
function madeByFile([maker, ...callers]: string[]): boolean {
  const caller = callers.find((file) => file !== maker);
  return files.has(maker ?? "") || files.has(caller ?? "");
}

function noteElement(element: Element, stack: string) {
  const scripts = scriptsOn(stack);
  const own = scripts.modules.length
    ? folders.has(folderOf(scripts.modules[0]))
    : madeByFile(scripts.files);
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

/** Whether the box is pinned to both edges of the window, or as long as the window is. */
function spans(from: string, to: string, size: string, whole: number): boolean {
  if (from !== "auto" && from !== "" && to !== "auto" && to !== "") return true;
  return [`${whole}px`, "100%"].includes(size);
}

/** Whether the element, or something in it, lies over the whole page. A badge in a corner or a text for screen readers does not. */
function coversPage(element: Element): boolean {
  const style = window.getComputedStyle(element);
  if (style.display === "none") return false;
  const { top, right, bottom, left, width, height } = style;
  const covers =
    ["fixed", "absolute"].includes(style.position) &&
    spans(left, right, width, window.innerWidth) &&
    spans(top, bottom, height, window.innerHeight);
  if (covers || element.localName === "iframe") return covers;
  return [...(element.shadowRoot ?? element).children].some(coversPage);
}

/** The text that the update client shows over the page now, or null when it shows nothing. */
export function serverMessage(): string | null {
  const { body, documentElement } = window.document;
  const shown = [...documentElement.children, ...(body?.children ?? [])]
    .filter((element) => element !== body && madeByClient(element) && coversPage(element))
    .flatMap((element) => [...words(contentOf(element))]);
  return shown.length ? shown.join("\n") : null;
}
