// The one document of this worker. The entry opens it before any other file asks for it.
import type { Document } from "../objects.mts";

export let opened: Document | undefined;

export function open(document: Document) {
  opened = document;
}
export function current(): Document {
  if (!opened) throw new Error("the document is not open yet");
  return opened;
}
