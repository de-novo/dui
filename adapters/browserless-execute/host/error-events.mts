// Tells the page of what it threw, as a browser does: an `error` event for an exception, an
// `unhandledrejection` event for a promise (HTML, "report an exception" and "unhandled promise
// rejections"). A page that cancels the event has dealt with the error.
// @ts-expect-error jsdom has no types for its inner files.
import ErrorEvent from "jsdom/lib/generated/idl/ErrorEvent.js";
// @ts-expect-error As above.
import PromiseRejectionEvent from "jsdom/lib/generated/idl/PromiseRejectionEvent.js";
// @ts-expect-error As above.
import idlUtils from "jsdom/lib/generated/idl/utils.js";
// @ts-expect-error As above.
import engineEvents from "jsdom/lib/jsdom/living/helpers/events.js";
// @ts-expect-error As above.
import reportException from "jsdom/lib/jsdom/living/helpers/runtime-script-errors.js";
import { servedAt } from "../network/served-origin.mts";
import { artifactFrames } from "../provenance/frames.mts";
import { dom, window } from "./sandbox.mjs";

type Told = { error: unknown; isUnhandled: boolean };

/** The exception that `isDealtWith` tells the page of right now. */
let telling: Told | null = null;

// The owning Window receives the report, never the worker's live value.
// Its diagnostic was composed in the worker. Describing null here would
// erase the message and incorrectly attribute it to the page.
const forwarded = new WeakSet<object>();
export function markWorkerException(event: object) {
  forwarded.add(event);
}

/** Whether the page dealt with `error`, which `raise` tells it of. */
export function isDealtWith(error: unknown, raise: () => void): boolean {
  const outer = telling;
  const told = { error, isUnhandled: false };
  telling = told;
  try {
    raise();
  } finally {
    telling = outer;
  }
  return !told.isUnhandled;
}

/** Tells `view` of an exception that its script threw. True when it dealt with it. */
export function tellException(error: unknown, view: object = window): boolean {
  return isDealtWith(error, () => reportException(view, error));
}

/** Tells the page of a promise that nobody handled. True when it dealt with it. */
export function tellRejection(promise: Promise<unknown>, reason: unknown): boolean {
  const view = idlUtils.implForWrapper(window);
  const told = { cancelable: true, promise, reason };
  return !engineEvents.fireAnEvent("unhandledrejection", view, PromiseRejectionEvent, told);
}

/** What `Error` and its kind say of themselves, which can be a script of the page. */
function wordsOf(error: unknown): string {
  try {
    return String(error);
  } catch {
    return "exception";
  }
}

// Exception identity belongs to the application. Reading an accessor or
// stringifying its value must never cancel the remaining listener calls.
export function exceptionDetails(error: unknown): {
  name?: string;
  message: string;
  stack?: string;
} {
  const read = (key: string) => {
    if (error === null || typeof error !== "object") return;
    try {
      const value = Reflect.get(error, key);
      if (typeof value === "string") return value;
    } catch {
      // The application supplied a throwing accessor.
    }
  };
  return { name: read("name"), message: read("message") ?? wordsOf(error), stack: read("stack") };
}

/** The engine names the file of this computer, and leaves out what kind of error it is. */
function describe(event: Event) {
  const inner = idlUtils.implForWrapper(event);
  const { error } = inner;
  let stack: unknown;
  try {
    stack = error?.stack;
  } catch {
    // The page can define it.
  }
  const [frame] = artifactFrames(stack);
  inner.message = `Uncaught ${wordsOf(error)}`;
  inner.filename = (frame && servedAt(frame.file)?.url) ?? window.document.URL;
  inner.lineno = frame?.line ?? 0;
  inner.colno = frame?.column ?? 0;
}

/**
 * Calls `raised` for each exception that the DOM engine tells the page of by itself, as for one of
 * an event listener, before the page hears of it. What it gives is called when the page did not
 * deal with the exception.
 */
export function observeExceptions(raised: (error: unknown) => () => void) {
  let last: { error: unknown; unhandled: () => void } | null = null;
  window.addEventListener("error", (event) => {
    // One that the page made itself is no exception.
    if (!event.isTrusted || !ErrorEvent.is(event)) return;
    if (forwarded.has(idlUtils.implForWrapper(event))) return;
    describe(event);
    if (!telling) last = { error: event.error, unhandled: raised(event.error) };
  });
  dom.virtualConsole.on("jsdomError", (told) => {
    if (told.type !== "unhandled-exception") return;
    if (telling) {
      telling.isUnhandled ||= Object.is(telling.error, told.cause);
    } else if (last && Object.is(last.error, told.cause)) {
      last.unhandled();
      last = null;
    }
  });
}
