// The DOM implementation owns the document and dispatches blur/focus.
// Retain a strong reference only until Rust returns a due document.
import focusing, { type FocusDocument } from "jsdom/lib/jsdom/living/helpers/focusing.js";
import { window } from "../host/sandbox.mjs";
import { rules } from "../worker-rules.mts";

type Host = { _document: FocusDocument; _requestFocusFixup?: () => void };
const handles = new WeakMap<FocusDocument, number>();
const pending = new Map<number, FocusDocument>();
let sequence = 0;

export function installFocusFixup(target: Host = window as unknown as Host) {
  const document = target._document;
  const id = handles.get(document) ?? ++sequence;
  handles.set(document, id);
  target._requestFocusFixup = () => {
    if (rules.dui_focus_schedule(id)) pending.set(id, document);
  };
}

export function runFocusFixup(id: number) {
  const document = pending.get(id);
  pending.delete(id);
  if (document && !document._isDestroyed) focusing.focusFixup(document);
}
