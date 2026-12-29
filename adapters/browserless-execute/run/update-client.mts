// The server's own update client: a script of the page that opened a connection to the server and
// that the developer did not write. What it puts over the page is the server's word to the
// developer (an error, a status), not a part of the application's picture. An application can have
// a connection and dialogs of its own, so a text is only held back when it repeats what the server
// said or what failed. Any other one is drawn, and the picture says that it is not verified.
// Rust keeps which scripts are the client and which boxes cover the page. The elements, their
// styles and the files of the project are read here.
import { window } from "../host/sandbox.mjs";
import { onElementCreated } from "../provenance/elements.mjs";
import { isProjectCode, isProjectModule } from "../provenance/project-files.mts";
import { page, putUnits, rules } from "../worker-rules.mts";
import { drawnBy, innermostOn, noteMaker, readStack } from "./page-scripts.mts";
import { quotesServer } from "./server-words.mts";

const op = page.client;
const made = new WeakSet<Element>();

/** Whether the developer wrote the script that opens the connection. */
function isWrittenHere({ module, frame }: ReturnType<typeof innermostOn>): boolean {
  if (module !== undefined) return isProjectModule(module);
  return frame !== undefined && isProjectCode(frame);
}

/** Called while a script opens a connection to the server. */
export function noteUpdateClient() {
  if (isWrittenHere(innermostOn(`${new Error().stack}`))) return;
  rules.dui_client_note();
  onElementCreated(noteElement);
}

function noteElement(element: Element, stack: string) {
  readStack(stack);
  noteMaker(element);
  if (rules.dui_client_made()) made.add(element);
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
    } else if (child.nodeType === 1 && !page.silent.includes((child as Element).localName)) {
      yield* words(contentOf(child as Element));
    }
  }
}

/** Whether the element, or something in it, lies over the whole page. A badge in a corner or a text for screen readers does not. */
function coversPage(element: Element): boolean {
  const { display, position, top, right, bottom, left, width, height } =
    window.getComputedStyle(element);
  putUnits([display, position, top, right, bottom, left, width, height].join("\0"));
  const { innerWidth, innerHeight } = window;
  const covers = rules.dui_client_covers(innerWidth, innerHeight, element.localName === "iframe");
  if (covers !== op.LOOK_INSIDE) return covers === op.COVERING;
  return [...(element.shadowRoot ?? element).children].some(coversPage);
}

/** Whether a file with the client in it also drew a part of the page itself: one bundle of both. */
function drewThePage(): boolean {
  const drawn = [...(window.document.body?.children ?? [])].filter((element) => {
    putUnits(window.getComputedStyle(element).position);
    return !rules.dui_client_lifted();
  });
  return drawn.some((top) =>
    [top, ...top.querySelectorAll("*")].some((element) =>
      drawnBy(element).some((file) => rules.dui_client_file(file)),
    ),
  );
}

type Message = { text: string; proven: boolean };

/** What the update client seems to show over the page now, and whether that is known. */
function shownMessage(): Message | null {
  if (!rules.dui_client_known()) return null;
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
