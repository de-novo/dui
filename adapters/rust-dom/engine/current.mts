// The document of the page, and the scopes of its workers. Each has an instance of the DOM in Rust.
import type { Document } from "../objects.mts";

/** The document of the page. The entry opens it before any other file asks for it. */
export let opened: Document | undefined;
/** What counts in the memory of the page, in the order of its creation. */
export const live = new Set<Document>();
/** The scopes of workers that ended. A script can still hold their objects. */
let ended: WeakRef<Document>[] = [];

export function open(document: Document) {
  opened = document;
  live.add(document);
}
export function current(): Document {
  if (!opened) throw new Error("the document is not open yet");
  return opened;
}
/** The document or the scope that made this object. */
export function ownerOf(value: unknown): Document | undefined {
  if (opened?.handle(value) !== undefined) return opened;
  for (const own of live) if (own.handle(value) !== undefined) return own;
  for (const own of ended) if (own.deref()?.handle(value) !== undefined) return own.deref();
}
/** Its memory goes as soon as no script holds anything of it. */
export function close(scope: object) {
  const own = ownerOf(scope);
  if (!own || own === opened || !live.delete(own)) return;
  ended = ended.filter((other) => other.deref());
  ended.push(new WeakRef(own));
}
