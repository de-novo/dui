// The server's own update client: a script of the page that opened a connection to the server and
// that the developer did not write. What it puts over the page is the server's word to the
// developer (an error, a status), not a part of the application's picture. An application can have
// a connection and dialogs of its own, so a text is only held back when it repeats what the server
// said or what failed. Any other one is drawn, and the picture says that it is not verified.
import path from "node:path";
import { fileURLToPath } from "node:url";
import { root } from "../host/options.mjs";
import { window } from "../host/sandbox.mjs";
import { elementProvenance, onElementCreated } from "../provenance/elements.mjs";
import type { Frame } from "../provenance/frames.mts";
import { isProjectCode, isProjectModule } from "../provenance/project-files.mts";
import { quotesServer } from "./server-words.mts";

// The scripts of the page on a stack, innermost first. A bundle can run its modules from text and
// name each one itself (`sourceURL`); such names tell the client from the application in one file.
type Scripts = { modules: string[]; files: string[]; frames: Frame[] };
const served = path.join(root, "served") + path.sep;
function scriptsOn(stack: string): Scripts {
  const places = [...stack.matchAll(/(?:\(|at )([^\s()]+):(\d+):(\d+)\)?$/gm)];
  // A module goes by its address, another script by its path.
  const frames = places
    .filter(([, name]) => name.includes(served))
    .map(([, name, line, column]) => ({
      file: name.startsWith("file:") ? fileURLToPath(name) : name,
      line: Number(line),
      column: Number(column),
    }));
  return {
    modules: places
      .map(([, name]) => name)
      .filter((name) => /^(?!(?:file|node|evalmachine):)[a-z][a-z.+-]*:/i.test(name)),
    files: frames.map(({ file }) => file),
    frames,
  };
}

const files = new Set<string>();
const folders = new Set<string>();
const folderOf = (name: string) => name.slice(0, name.lastIndexOf("/") + 1);
const made = new WeakSet<Element>();

/** Whether the developer wrote the script that opens the connection. */
function isWrittenHere({ modules, frames }: Scripts): boolean {
  if (modules.length) return isProjectModule(modules[0]);
  return frames.length > 0 && isProjectCode(frames[0]);
}

/** Called while a script opens a connection to the server. */
export function noteUpdateClient() {
  const scripts = scriptsOn(`${new Error().stack}`);
  if (isWrittenHere(scripts)) return;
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

/** Whether a file with the client in it also drew a part of the page itself: one bundle of both. */
function drewThePage(): boolean {
  const drawn = [...(window.document.body?.children ?? [])].filter(
    (element) => !["fixed", "absolute"].includes(window.getComputedStyle(element).position),
  );
  return drawn.some((top) =>
    [top, ...top.querySelectorAll("*")].some((element) =>
      files.has(elementProvenance.get(element)?.generated?.file ?? ""),
    ),
  );
}

type Message = { text: string; proven: boolean };

/** What the update client seems to show over the page now, and whether that is known. */
function shownMessage(): Message | null {
  if (!files.size && !folders.size) return null;
  const { body, documentElement } = window.document;
  const shown = [...documentElement.children, ...(body?.children ?? [])]
    .filter((element) => element !== body && madeByClient(element) && coversPage(element))
    .flatMap((element) => [...words(contentOf(element))]);
  if (!shown.length) return null;
  return { text: shown.join("\n"), proven: quotesServer(shown) && !drewThePage() };
}

/** The message of the server that covers the page, or null: what is below is no picture. */
export function serverMessage(): string | null {
  const message = shownMessage();
  return message?.proven ? message.text : null;
}

/** A text over the page that can be the server's as well as the application's. */
export function unprovenMessage(): string | null {
  const message = shownMessage();
  return message && !message.proven ? message.text : null;
}
