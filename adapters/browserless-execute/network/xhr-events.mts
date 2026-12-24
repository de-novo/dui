// What XMLHttpRequest and its upload have in common: progress events and their handlers.
import { window } from "../host/sandbox.mjs";
import { handlerAttributes } from "./handler-attributes.mts";

const { EventTarget, ProgressEvent, TypeError } = window;

type ProgressType = "loadstart" | "progress" | "abort" | "error" | "load" | "loadend";

let creatingUpload = false;

export class XhrEventTarget extends EventTarget {}
handlerAttributes(XhrEventTarget.prototype, [
  "loadstart",
  "progress",
  "abort",
  "error",
  "load",
  "timeout",
  "loadend",
]);

/** The interface of `request.upload`. A page cannot construct one. */
export class XhrUpload extends XhrEventTarget {
  constructor() {
    super();
    if (!creatingUpload) throw new TypeError("Illegal constructor");
  }
}

export function createUpload(): XhrUpload {
  creatingUpload = true;
  try {
    return new XhrUpload();
  } finally {
    creatingUpload = false;
  }
}

/** Fires a progress event (XMLHttpRequest §3.9). A total of zero means that the length is unknown. */
export function fireProgress(target: EventTarget, type: ProgressType, loaded = 0, total = 0) {
  target.dispatchEvent(new ProgressEvent(type, { lengthComputable: total !== 0, loaded, total }));
}
