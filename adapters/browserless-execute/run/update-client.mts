// The server's own update client: the script of the page that opened the connection to the
// server. What such a script puts into the page is the server's word to the developer (an error,
// a status), not a part of the application's picture.
import { window } from '../host/sandbox.mjs';
import { captureGeneratedFrame, elementProvenance } from '../provenance/elements.mjs';

const clients = new Set<string>();

/** Called while a script opens a connection to the server. */
export function noteUpdateClient() {
  const frame = captureGeneratedFrame();
  if (frame) clients.add(frame.file);
}

function madeByClient(element: Element): boolean {
  const made = elementProvenance.get(element);
  if (made) return Boolean(made.generated && clients.has(made.generated.file));
  // `new Overlay()` of an own element class leaves no creating call, but fills its shadow root.
  const inside = element.shadowRoot?.firstElementChild;
  return inside ? madeByClient(inside) : false;
}

function* words(node: Node): Generator<string> {
  for (const child of node.childNodes) {
    if (child.nodeType === 3) {
      const text = (child as Text).data.trim();
      if (text) yield text;
    } else if (child.nodeType === 1 && !['style', 'script'].includes((child as Element).localName)) {
      yield* words((child as Element).shadowRoot ?? child);
    }
  }
}

/** The text that the update client shows over the page now, or null when it shows nothing. */
export function serverMessage(): string | null {
  const { body, documentElement } = window.document;
  const shown = [...documentElement.children, ...(body?.children ?? [])]
    .filter((element) => element !== body && madeByClient(element))
    .flatMap((element) => [...words(element.shadowRoot ?? element)]);
  return shown.length ? shown.join('\n') : null;
}
