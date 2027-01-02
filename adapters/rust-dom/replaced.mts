// Stands in for the files of the worker that correct or extend the inside of jsdom. `build.rs`
// lists them. Each export has the name and the type that the rest of the worker expects.
import { bindParameters } from "../browserless-execute/host/parameters.mts";
import type { HostObserver, HostRecord } from "../browserless-execute/host/observers.mts";
import { window } from "../browserless-execute/host/sandbox.mjs";
import { readRange } from "../browserless-execute/fonts/font-handles.mts";
import type { Source } from "../browserless-execute/fonts/font-descriptors.mts";
import { fontGrammars, geometry, observers, rules } from "../browserless-execute/worker-rules.mts";
import { installPostMessage } from "../browserless-execute/time/broadcast-channel.mts";
import { enqueueVirtualTask } from "../browserless-execute/time/timer-arguments.mts";
import type { SelectedMedia } from "../browserless-execute/style/window-facts/media-answers.mts";
import {
  viewportSize,
  type WindowSize,
} from "../browserless-execute/style/window-facts/environment.mts";
import type { Delivery } from "../browserless-execute/dedicated/events.mts";
import { markWorkerException } from "../browserless-execute/host/error-events.mts";
import { hostTaskBoundary } from "../browserless-execute/time/instant-host.mts";
import { close, current, ownerOf } from "./engine/current.mts";
import { fireAnEvent } from "./engine/events.mts";
import { reportTo } from "./engine/scope.mts";
import { List } from "./objects.mts";
import { hooks } from "./engine/hooks.mts";
import { implForWrapper } from "./engine/utils.mts";

import {
  NUMBER_PROPERTIES,
  rectObject,
  unknownRect,
  rectangleLookup,
  transformNeedsVisualRect,
} from "../browserless-execute/run/replay-access.mts";
import {
  nodeConnected,
  nodeDocument,
  unknownFrameAnswer,
  noteNonFiniteLayoutAnswer,
  recordMeasurementRead,
  roundedMeasurement,
} from "../browserless-execute/layout/past-reads.mts";

hooks.usedSize = (element, name, borderBox) => {
  const api = "getComputedStyle." + name;
  const found = rectangleLookup(element, api);
  const box = found.box;
  const width = name === "width";
  const resize = box?.resize;
  let answer = borderBox
    ? width
      ? resize?.borderWidth
      : resize?.borderHeight
    : width
      ? resize?.contentWidth
      : resize?.contentHeight;
  if (
    answer === undefined &&
    borderBox &&
    box &&
    !box.visualRectRequired &&
    !transformNeedsVisualRect(element)
  ) {
    answer = width ? box.width : box.height;
  }
  if (answer === undefined || !Number.isFinite(answer) || answer < 0) {
    recordMeasurementRead(element, api, {
      ...found,
      box: null,
      metricUnavailable: box ? true : undefined,
    });
    noteNonFiniteLayoutAnswer(element, api);
    return undefined;
  }
  recordMeasurementRead(element, api, found, roundedMeasurement(answer));
  return answer;
};

const NOTHING = 0xffffffff;
// The clock of the host would mix them with the timers of the page in another order each time.
hooks.later = (run, owner) => void enqueueVirtualTask(run, { kind: "document", owner });
/** What the DOM in Rust already does. */
function nothing() {}

// host/{email-input,range-input,form-data,frame-lifetime,media-ranges,frames,observers} and
// time/focus-host.
export {
  nothing as bindFormDataAttributes,
  nothing as bindObserverRealm,
  nothing as bindRangeInput,
  nothing as installEmailInput,
  nothing as installFormData,
  nothing as installMediaRanges,
  nothing as installObservers,
  nothing as installRangeInput,
};
/** `host/attributes`: all names and values in one call, without an object for each attribute. */
export function attributeValues(node: Element) {
  const values: Record<string, string> = {};
  const all = current().call("attributes", [current().handle(node)!]) as string[];
  for (let at = 0; at < all.length; at += 2) values[all[at]] = all[at + 1];
  return values;
}
export function installFocusFixup() {
  hooks.focusLost = () => void rules.dui_focus_schedule(1);
}
export const runFocusFixup = () => void current().call("fix_focus", []);
/** Frame nodes share prototypes with the page. Follow the live owner after adoption. */
export function installFrames() {
  bindParameters(window);
  const MessageEvent = window.MessageEvent;
  hooks.prepareFrame = (child, detached) => {
    installPostMessage(child, { MessageEvent, detached });
    Object.setPrototypeOf(child.postMessage, child.Function.prototype);
  };
  const page = window.document;
  const view = Object.getOwnPropertyDescriptor(window.Document.prototype, "defaultView")!.get!;
  function inFrame(element: Element) {
    const document = nodeDocument.call(element);
    return document && document !== page && view.call(document);
  }
  function empty(element: Element) {
    return (
      rules.dui_geometry_fragments(!!nodeConnected.call(element), true, false) ===
      geometry.codes.EMPTY
    );
  }
  for (const prototype of [
    window.Element.prototype,
    window.HTMLElement.prototype,
    window.SVGElement.prototype,
  ]) {
    for (const name of NUMBER_PROPERTIES) {
      const read = Object.getOwnPropertyDescriptor(prototype, name)!.get!;
      Object.defineProperty(prototype, name, {
        configurable: true,
        get(this: Element) {
          if (!inFrame(this)) return read.call(this);
          return empty(this) ? 0 : unknownFrameAnswer(this, name, NaN);
        },
      });
    }
    for (const name of ["getBoundingClientRect", "getClientRects"] as const) {
      const read = prototype[name];
      Object.defineProperty(prototype, name, {
        configurable: true,
        writable: true,
        value(this: Element) {
          if (!inFrame(this)) return Reflect.apply(read, this, []);
          if (empty(this)) return name === "getClientRects" ? [] : rectObject(0, 0, 0, 0);
          return unknownFrameAnswer(
            this,
            name,
            name === "getClientRects" ? [unknownRect()] : unknownRect(),
          );
        },
      });
    }
  }
}
const OPTIONS = {
  attributes: observers.ATTRIBUTES,
  attributeOldValue: observers.ATTRIBUTE_OLD,
  characterData: observers.CHARACTER_DATA,
  characterDataOldValue: observers.CHARACTER_OLD,
  childList: observers.CHILD_LIST,
  subtree: observers.SUBTREE,
};
/** An observer of the worker itself. The page cannot replace its methods. */
export function hostObserver(
  _page: object,
  callback: (records: HostRecord[]) => void,
): HostObserver {
  const page = current();
  const take = () => page.heard(handle);
  const run = () => callback(take());
  const observer = page.member("MutationObserver", "", NOTHING, run) as MutationObserver;
  const handle = page.handle(observer)!;
  page.call("own_observer", [handle]);
  const own = (name: string) => ({
    value: (...values: unknown[]) => page.member("MutationObserver", name, handle, ...values),
  });
  return Object.defineProperties(observer, {
    disconnect: own("disconnect"),
    observe: {
      value(target: Node, options: MutationObserverInit) {
        const names = options.attributeFilter;
        let flags: number = names ? observers.ATTRIBUTE_FILTER : 0;
        for (const name of Object.keys(OPTIONS) as (keyof typeof OPTIONS)[]) {
          if (options[name]) flags |= OPTIONS[name];
        }
        page.call("watch", [handle, page.handle(target)!, flags], names && new List(names, true));
      },
    },
    takeRecords: { value: take },
  });
}

// dedicated/events.
export { reportTo as reportScope };
export { close as endScope };
export const reportLocal = (target: EventTarget, details: ErrorEventInit) =>
  fireAnEvent("error", implForWrapper(target), { name: "ErrorEvent" }, { ...details });
/** Rust chooses the next listener. The microtasks of one end before that. */
export async function dispatch(
  target: EventTarget,
  request: Delivery,
  report: (cause: unknown) => void,
) {
  const page = ownerOf(target)!;
  const { type } = request;
  let name = "PromiseRejectionEvent";
  let fields: object = { ...request, cancelable: type === "unhandledrejection" };
  if (request.type === "message") [name, fields] = ["MessageEvent", {}];
  else if (request.type === "error") {
    [name, fields] = [request.details ? "ErrorEvent" : "Event", request.details ?? {}];
  }
  // This keeps the event until the end.
  const event = page.make(name, [type, fields]);
  const handle = page.handle(event)!;
  // An explicit undefined is data, not an omitted member.
  if (request.type === "message") page.call("set_field", [handle], name, "data", request.data);
  if (request.type === "error" && request.forwarded) markWorkerException(implForWrapper(event));
  page.call("begin_delivery", [page.handle(target)!, handle]);
  for (let more = true; more;) {
    try {
      more = page.call("next_listener", []) as boolean;
    } catch (error) {
      report(error);
    }
    if (more) await hostTaskBoundary();
  }
  return page.call("end_delivery", []) as boolean;
}

// style/window-facts/{computed-styles,color-schemes,media-answers,match-media}. The answers of
// the media go into every question and to the rules of the page.
export {
  nothing as answerMediaLists,
  nothing as installSvgFontSizes,
  nothing as noteFrameSize,
  nothing as preferColorScheme,
  nothing as sizeStylesByWindow,
};
/** `matchMedia` (CSSOM View §4.2). */
export function mediaMatcher(_target: Window, _size: WindowSize, selected: SelectedMedia) {
  const answers = Object.entries(selected).flatMap(([name, answer]) =>
    // A state can have a part of an answer only.
    typeof answer?.keyword === "string" && typeof answer.bare === "boolean"
      ? [name, answer.keyword, answer.bare ? "bare" : ""]
      : [],
  );
  const facts = new List(answers, true);
  current().call("choose_media", [], facts);
  return function matchMedia(query: string) {
    const text = String(query);
    const ask = ({ width, height }: WindowSize) =>
      current().call("matches_media", [width, height], text, facts) as [string, string];
    let last = viewportSize();
    let [media, matches] = ask(last);
    return {
      media,
      get matches() {
        if (last !== viewportSize()) {
          last = viewportSize();
          [media, matches] = ask(last);
        }
        return matches !== "";
      },
      onchange: null,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
      dispatchEvent: () => false,
    };
  };
}

// popover.
export const installPopoverInterfaces = nothing;
export function installPopoverSupport() {
  return {
    serializableState(element: unknown) {
      const inner = implForWrapper(element);
      if (inner?.nodeType !== 1 || inner.getAttributeNS(null, "popover") === null) return undefined;
      return { open: inner._isShown };
    },
  };
}

// fonts/font-descriptors.
export const FONT_FACE_MAX_SOURCES = rules.dui_font_sources();
export function fontDomException(message: string, name: string) {
  return new (current().global.DOMException)(message, name);
}
export const fontSyntaxError = (message: string) => fontDomException(message, "SyntaxError");
/** Any text is a name, as in Chrome. */
export const cssParseFamilyName = (input: unknown) => String(input);
export function cssParseUnicodeRanges(input: unknown) {
  const parsed = readRange(String(input));
  if (!parsed) throw fontSyntaxError(`${input} is not a range of characters`);
  return parsed;
}
export function parseFontDescriptorValue(name: keyof typeof fontGrammars, input: unknown) {
  const read = current().call("font_descriptor", [], fontGrammars[name], String(input));
  if (read === null) throw fontSyntaxError(`${input} is not a value of ${name}`);
  return read as string;
}
export function parseFontSrcList(input: unknown) {
  const texts = current().call("font_sources", [], String(input)) as string[];
  const sources: Source[] = [];
  while (texts.length && sources.length < FONT_FACE_MAX_SOURCES) {
    const [family, url, format, count] = texts.splice(0, 4);
    const tech = texts.splice(0, Number(count));
    sources.push(
      family
        ? { kind: "local", family }
        : { kind: "url", url, ...(format && { format }), ...(tech.length && { tech }) },
    );
  }
  if (!sources.length) throw fontSyntaxError("a font needs one local() or url()");
  return sources;
}
export function parseFontShorthand(input: unknown) {
  const font = current().call("wanted_font", [], String(input)) as string[] | null;
  if (!font) throw fontSyntaxError(`${input} is not a font`);
  const [style = "normal", weight = "normal", width = "normal", ...families] = font;
  return { system: !font.length, families, style, weight, width };
}

/** Host only. Public getComputedStyle returns resolved values. */
export function clientStyle(_view: Window, element: Element): string {
  const page = current();
  return page.call("client_style", [page.handle(element)!]) as string;
}

export { documentBlobScripts } from "./blob-scripts.mts";

/** Optional timing reads must not turn a CSSOM refusal into a worker failure. */
export function animationStyle(_view: Window, element: Element): string | undefined {
  const page = current();
  return page.call("animation_style", [page.handle(element)!]) as string | undefined;
}
