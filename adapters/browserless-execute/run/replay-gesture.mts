// Only the worker can retain the live sender, capture owner, and event objects.
// Rust checks the hit and orders every dispatch, including conditional defaults.
// @ts-expect-error jsdom does not ship types for its internal modules.
import idl from "jsdom/lib/generated/idl/utils.js";
import {
  currentScrollEvidence,
  localScrollBounds,
  noteElementScroll,
  queuedElementScrolls,
  rememberScroll,
  scrollEvidence,
  unsupportedScrollContext,
  viewportScroll,
} from "../document/control-handles.mts";
import { height, width } from "../host/options.mts";
import { define, window } from "../host/sandbox.mjs";
import { deliverIntersections } from "../layout/intersection-options.mts";
import {
  layoutMeasurements,
  measurementBoxFor,
  recordMeasurementRead,
} from "../layout/past-reads.mts";
import { resizeViewport } from "../style/window-facts/environment.mts";
import {
  dispatchingViewportScroll,
  scheduleVirtual,
  setDispatchingViewportScroll,
  setSweepScrollDispatch,
} from "../time/timer-arguments.mts";
import { dom, readUnits, rules, scroll } from "../worker-rules.mts";
import { accessCode, accessReader, invisible } from "./replay-access.mts";
import { hiddenReason, type bindTargets } from "./replay-targets.mts";

export type Gesture =
  | { kind: "hover" | "leave" | "press" | "release" | "cancel" | "touch" }
  | { kind: "drag"; to: string; moves: number }
  | { kind: "scroll"; delta: number }
  | { kind: "resize"; width: number; height: number };

const kinds = {
  hover: dom.GESTURE_HOVER,
  leave: dom.GESTURE_LEAVE,
  press: dom.GESTURE_PRESS,
  release: dom.GESTURE_RELEASE,
  cancel: dom.GESTURE_CANCEL,
  drag: dom.GESTURE_DRAG,
  touch: dom.GESTURE_TOUCH,
  scroll: dom.GESTURE_SCROLL,
  resize: dom.GESTURE_RESIZE,
};

function listens(node: Element, ...types: string[]) {
  const bindings = idl.implForWrapper(node)._eventListeners;
  return types.some((type) => !!bindings?.[type]?.length);
}
export function gestureListener(node: HTMLElement) {
  return listens(
    node,
    "pointerenter",
    "pointerover",
    "mouseenter",
    "mouseover",
    "pointerdown",
    "touchstart",
    "wheel",
    "dragstart",
    "dragover",
    "drop",
  );
}

type Contact = { node: HTMLElement; id: string; pointerId: number; prevented: boolean };
type Reading = { kind: string; targetId: string; point?: number[]; prevented: boolean };
const viewport = () => [window.innerWidth, window.innerHeight];

export function bindGestures(registry: ReturnType<typeof bindTargets>) {
  const { PointerEvent, MouseEvent, TouchEvent, WheelEvent, Event, DOMException } = window;
  const { dispatchEvent } = window.EventTarget.prototype;
  const { focus } = window.HTMLElement.prototype;
  let held: Contact | undefined;
  let capture: HTMLElement | undefined;
  let over: HTMLElement | undefined;
  function active(id: number) {
    if (!held || held.pointerId !== id)
      throw new DOMException("No active pointer", "NotFoundError");
    return held;
  }
  function setCapture(node: HTMLElement, id: number) {
    active(id);
    if (!node.isConnected) throw new DOMException("Detached node", "InvalidStateError");
    capture = node;
  }
  // Store the pending capture override until the next pointer event.
  define(
    "setPointerCapture",
    function (this: HTMLElement, id: number) {
      setCapture(this, id);
    },
    window.Element.prototype,
  );
  define(
    "hasPointerCapture",
    function (this: HTMLElement, id: number) {
      return held?.pointerId === id && capture === this;
    },
    window.Element.prototype,
  );
  define(
    "releasePointerCapture",
    function (this: HTMLElement, id: number) {
      active(id);
      if (capture === this) capture = undefined;
    },
    window.Element.prototype,
  );

  function interests(node: HTMLElement) {
    if (held) return held.node === node ? ["release", "cancel"] : [];
    const result: string[] = [];
    if (over === node) result.push("leave");
    else if (listens(node, "pointerenter", "pointerover", "mouseenter", "mouseover"))
      result.push("hover");
    if (listens(node, "pointerdown")) result.push("press");
    if (listens(node, "touchstart")) result.push("touch");
    return result;
  }

  function prepare(target: HTMLElement, id: string, command: Gesture) {
    const survey = registry.scan();
    const read = accessReader(survey);
    const measure = (node: HTMLElement) =>
      read(node, node.matches(":disabled") || node.getAttribute("aria-disabled") === "true");
    const start = command.kind === "resize" ? undefined : measure(target);
    let drop: HTMLElement | undefined;
    if (command.kind === "drag") {
      const matches = [...window.document.querySelectorAll("[id]")].filter(
        (node) => node.id === command.to,
      );
      if (matches.length !== 1)
        return { action: matches.length ? dom.REPLAY_AMBIGUOUS : dom.REPLAY_MISSING };
      const destination = matches[0];
      if (
        !(destination instanceof window.HTMLElement) ||
        hiddenReason(destination) ||
        invisible(destination)
      )
        return { action: dom.REPLAY_UNSUPPORTED };
      drop = destination;
    }
    const end = drop && measure(drop);
    const kind = kinds[command.kind];
    const action = rules.dui_gesture_check(
      kind,
      accessCode(start?.pointer),
      accessCode(end?.pointer),
      !!held,
      over === target,
      target.draggable,
      target === window.document.documentElement,
    );
    if (action !== dom.REPLAY_GESTURE) return { action };
    if (command.kind !== "resize" && (!start?.point || (drop && !end?.point)))
      return { action: dom.REPLAY_UNSUPPORTED };
    if (
      command.kind === "scroll" &&
      ![target.clientWidth, target.clientHeight, target.scrollWidth, target.scrollHeight].every(
        Number.isFinite,
      )
    ) {
      return { action: dom.REPLAY_UNSUPPORTED };
    }
    const owner = capture;
    const ownerId =
      owner === held?.node ? held?.id : survey.candidates.find((c) => c.node === owner)?.targetId;
    if (owner && (!ownerId || !owner.isConnected)) return { action: dom.REPLAY_UNSUPPORTED };
    const dispatch = () => {
      const events: Reading[] = [];
      const before = viewport();
      const initial = command.kind === "scroll" ? target.scrollTop : undefined;
      let prevented = held?.prevented ?? false;
      let accept = false;
      const moves = command.kind === "drag" ? command.moves : 0;
      const same = command.kind === "hover" ? over === target : held?.node === (owner ?? target);
      const touch = command.kind === "touch";
      const pointerId = touch ? 2 : 1;
      if (command.kind === "press" || touch) {
        held = { node: target, id, pointerId, prevented: false };
        if (touch) capture = target;
      }
      if (command.kind === "resize") {
        define("innerWidth", command.width);
        define("innerHeight", command.height);
        resizeViewport({ width: command.width, height: command.height });
      }
      for (let i = 0; i < dom.GESTURE_EVENTS; i++) {
        const size = rules.dui_gesture_event(kind, i, !!owner, same, prevented, accept, moves);
        if (!size) break;
        const type = readUnits(rules.dui_gesture_units(), size);
        const dropping = type === "dragenter" || type === "dragover" || type === "drop";
        const receiver = dropping && drop ? drop : (owner ?? target);
        const targetId = dropping && command.kind === "drag" ? command.to : (ownerId ?? id);
        // A pointerdown can remove its own control. Never relay the
        // compatibility mouse event to its replacement.
        if (type === "mousedown" && !receiver.isConnected) break;
        if (!receiver.isConnected) throw new Error("gesture target detached during dispatch");
        let point = start?.point;
        if (point && end?.point) {
          const destination = end.point;
          if (type === "drag")
            point = point.map((v, k) => rules.dui_gesture_coordinate(v, destination[k], i, moves));
          if (dropping || type === "dragend") point = destination;
        }
        const bubbles = ![
          "mouseenter",
          "mouseleave",
          "pointerenter",
          "pointerleave",
          "resize",
        ].includes(type);
        const cancelable =
          bubbles &&
          !["gotpointercapture", "lostpointercapture", "pointercancel", "dragend"].includes(type);
        const down = type === "pointerdown" || type === "mousedown" || type === "gotpointercapture";
        const init = {
          bubbles,
          cancelable,
          composed: bubbles,
          view: window,
          clientX: point?.[0],
          clientY: point?.[1],
          buttons: down ? 1 : 0,
        };
        let event: Event;
        if (type === "resize") event = new Event(type);
        else if (type === "wheel" && command.kind === "scroll")
          event = new WheelEvent(type, { ...init, deltaY: command.delta });
        else if (type.startsWith("touch")) {
          if (!point) throw new Error("missing touch location");
          const [clientX, clientY] = point;
          const contact = Object.freeze(
            Object.assign(new window.Object(), {
              target,
              identifier: 0,
              clientX,
              clientY,
              screenX: clientX,
              screenY: clientY,
              pageX: clientX + window.scrollX,
              pageY: clientY + window.scrollY,
              radiusX: 1,
              radiusY: 1,
              rotationAngle: 0,
              force: type === "touchstart" ? 0.5 : 0,
            }),
          );
          const contacts = type === "touchstart" ? [contact] : [];
          event = new TouchEvent(type, {
            ...init,
            touches: contacts,
            targetTouches: contacts,
            changedTouches: [contact],
          });
        } else if (type.includes("pointer") || type === "click") {
          event = new PointerEvent(type, {
            ...init,
            pointerId,
            pointerType: touch ? "touch" : "mouse",
            isPrimary: true,
            pressure: down ? 0.5 : 0,
            button: type === "pointermove" ? -1 : 0,
          });
        } else event = new MouseEvent(type, init);
        if (type === "lostpointercapture") capture = undefined;
        dispatchEvent.call(type === "resize" ? window : receiver, event);
        if (event.isTrusted) throw new Error("expected synthetic dispatch");
        events.push({ kind: type, targetId, point, prevented: event.defaultPrevented });
        if (type === "pointerdown" && held) held.prevented = prevented = event.defaultPrevented;
        if (type === "mousedown" && !event.defaultPrevented) focus.call(receiver);
        if (type === "dragstart") prevented = event.defaultPrevented;
        if (type === "dragover") accept = event.defaultPrevented;
        if (type === "wheel" && command.kind === "scroll" && !event.defaultPrevented)
          receiver.scrollBy({ top: command.delta, behavior: "instant" });
      }
      if (command.kind === "release" || command.kind === "cancel" || touch) {
        held = undefined;
        capture = undefined;
      }
      if (command.kind === "hover") over = target;
      if (command.kind === "leave") over = undefined;
      return () => ({
        trusted: false,
        events,
        viewport: before,
        finalViewport: viewport(),
        scroll: initial === undefined ? undefined : [initial, target.scrollTop],
      });
    };
    return { action, dispatch };
  }
  return { prepare, interests };
}

// Scrolling uses the same JS realm for property access, coercion, promises
// and dispatch. Rust owns the viewport, proof checks and destinations.
const op = scroll.codes;
export let unresolvedScrolls = 0;
const numeric = (value: unknown) => (typeof value === "number" ? value : NaN);

export function pageScrollExtent(axis: "x" | "y", size: "width" | "height") {
  let extent = 0;
  for (const box of Object.values(layoutMeasurements.boxes)) {
    extent = rules.dui_scroll_extent(
      extent,
      !!box?.hidden,
      !!box?.insideScrollport,
      numeric(box?.[axis]),
      numeric(box?.[size]),
    );
  }
  return extent;
}

function setViewportScroll(x: number, y: number, mode = op.INSTANT) {
  const change = rules.dui_scroll_viewport(x, y, mode);
  if (change === op.UNKNOWN) unresolvedScrolls = rules.dui_scroll_unresolved();
  if (change !== op.MOVE) return;
  // A nested listener reads the already committed position. The document
  // is the event target even when a listener is installed on the Window.
  const outer = dispatchingViewportScroll;
  setDispatchingViewportScroll(true);
  try {
    window.document.dispatchEvent(new window.Event("scroll", { bubbles: true }));
  } finally {
    setDispatchingViewportScroll(outer);
  }
  deliverIntersections();
}

type ScrollInput = Partial<
  Record<"behavior" | "left" | "top" | "block" | "container" | "inline", unknown>
>;
type Resolve = (value: object) => void;

function dictionary(value: unknown): value is ScrollInput {
  return value !== null && (typeof value === "object" || typeof value === "function");
}

function member(values: string[], value: unknown, intoView = true) {
  if (value === undefined) return;
  if (intoView && typeof value === "symbol")
    throw new window.TypeError("Invalid scrollIntoView option");
  return values.indexOf(String(value));
}

function behaviorOf(value: unknown, intoView: boolean) {
  const index = member(scroll.behaviors, value, intoView);
  return rules.dui_scroll_behavior(index !== undefined, index ?? 0);
}

function scrollRequest(args: unknown[]) {
  const first = args[0];
  const arity = rules.dui_scroll_arity(args.length, first == null, dictionary(first));
  if (arity === op.INVALID) throw new window.TypeError("Invalid scroll options");
  const pair = arity === 2;
  const options: ScrollInput = pair
    ? { left: first, top: args[1] }
    : ((first ?? {}) as ScrollInput);
  const behavior = behaviorOf(options.behavior, false);
  if (behavior === op.INVALID) throw new window.TypeError("Invalid scroll behavior");
  return { options, behavior, pair };
}

// The getter for the current position runs before ToNumber. A BigInt,
// Symbol or throwing valueOf must propagate through the original Promise.
function coordinate(value: unknown, current: number, pair: boolean, relative = false) {
  return rules.dui_scroll_coordinate(
    relative,
    !pair && value === undefined,
    numeric(current),
    +(value as number),
  );
}

function queueElementScroll(element: Element) {
  if (queuedElementScrolls.has(element)) return;
  queuedElementScrolls.add(element);
  scheduleVirtual(
    () => {
      queuedElementScrolls.delete(element);
      element.dispatchEvent(new window.Event("scroll"));
    },
    0,
    [],
    false,
  );
}

function done(resolve: Resolve) {
  resolve(Object.assign(new window.Object(), { interrupted: false }));
}

function scrollElement(element: Element, method: number, args: unknown[], resolve: Resolve) {
  if (!(element instanceof window.Element)) throw new window.TypeError("Illegal invocation");
  const { options, behavior, pair } = scrollRequest(args);
  const relative = !!rules.dui_scroll_relative(method);
  const rawLeft = options.left;
  const left = coordinate(rawLeft, element.scrollLeft, pair, relative);
  const rawTop = options.top;
  const top = coordinate(rawTop, element.scrollTop, pair, relative);
  const found = measurementBoxFor(element);
  const implicit = !pair && (rawLeft === undefined || rawTop === undefined);
  const usesOffset = rules.dui_scroll_uses_offset(!!found.flowRead, relative, implicit);
  const moved = !!usesOffset && !!(element.scrollLeft || element.scrollTop);
  const bounds = rules.dui_scroll_offset_known(moved, moved && !!currentScrollEvidence(element))
    ? localScrollBounds(element, found.box)
    : null;
  const api = scroll.methods[method];
  if (rules.dui_scroll_move(behavior, !!bounds, left, top) === op.UNKNOWN) {
    scrollEvidence.delete(element);
    unresolvedScrolls = rules.dui_scroll_unresolved();
    recordMeasurementRead(element, api, { ...found, box: null });
    return;
  }
  const x = rules.dui_scroll_clip(left, bounds!.left);
  const y = rules.dui_scroll_clip(top, bounds!.top);
  recordMeasurementRead(element, api, found, { left: x, top: y });
  const previousX = element.scrollLeft;
  // Preserve the short circuit if the first getter already proves a move.
  const previousY = previousX === x ? element.scrollTop : NaN;
  if (!rules.dui_scroll_same_bounds(x, y, numeric(previousX), numeric(previousY))) {
    element.scrollLeft = x;
    element.scrollTop = y;
    noteElementScroll(element);
    rememberScroll(element, found, x, y, bounds!);
    queueElementScroll(element);
    deliverIntersections();
  }
  done(resolve);
}

function scrollElementIntoView(
  element: Element,
  input: unknown,
  resolve: Resolve,
  reject: (reason: unknown) => void,
) {
  if (!(element instanceof window.Element)) {
    reject(new window.TypeError("Illegal invocation"));
    return;
  }
  const options = dictionary(input) ? input : undefined;
  const alignment = (value: unknown, horizontal: boolean) => {
    const index = member(scroll.alignments, value);
    return rules.dui_scroll_alignment(
      index !== undefined,
      index ?? 0,
      horizontal,
      !!input,
      input === null,
    );
  };
  const behavior = behaviorOf(options?.behavior, true);
  const block = alignment(options?.block, false);
  const index = member(scroll.containers, options?.container);
  const container = rules.dui_scroll_container(index !== undefined, index ?? 0);
  const inline = alignment(options?.inline, true);
  if (!rules.dui_scroll_options(behavior, block, container, inline)) {
    reject(new window.TypeError("Invalid scrollIntoView option"));
    return;
  }
  const attached = !!element.isConnected;
  if (
    rules.dui_scroll_target(attached, attached && element.ownerDocument === window.document) ===
    op.STAY
  ) {
    return done(resolve);
  }
  const found = measurementBoxFor(element);
  const box = found.box;
  const decision = rules.dui_scroll_into(!!box?.hidden, !!box, behavior);
  if (decision === op.STAY) return done(resolve);
  if (decision === op.UNKNOWN || unsupportedScrollContext(element)) {
    for (let parent = element.parentElement; parent; parent = parent.parentElement) {
      scrollEvidence.delete(parent);
    }
    unresolvedScrolls = rules.dui_scroll_unresolved();
    recordMeasurementRead(element, "scrollIntoView", { ...found, box: null });
    return;
  }
  const left = rules.dui_scroll_destination(
    numeric(box?.x),
    numeric(box?.width),
    viewportScroll.x,
    width,
    inline,
    pageScrollExtent("x", "width"),
  );
  const top = rules.dui_scroll_destination(
    numeric(box?.y),
    numeric(box?.height),
    viewportScroll.y,
    height,
    block,
    pageScrollExtent("y", "height"),
  );
  recordMeasurementRead(element, "scrollIntoView", found, { left, top });
  setViewportScroll(left, top);
  done(resolve);
}

export function installElementScrolling() {
  for (const [method, api] of scroll.methods.entries()) {
    if (api in window.Element.prototype) continue;
    Object.defineProperty(window.Element.prototype, api, {
      configurable: true,
      enumerable: true,
      writable: true,
      value: function (this: Element, ...args: unknown[]) {
        return new window.Promise((resolve) => scrollElement(this, method, args, resolve));
      },
    });
  }
  if (!("scrollIntoView" in window.Element.prototype)) {
    Object.defineProperty(window.Element.prototype, "scrollIntoView", {
      configurable: true,
      enumerable: true,
      writable: true,
      value: function scrollIntoView(this: Element, options: unknown = true) {
        return new window.Promise((resolve, reject) =>
          scrollElementIntoView(this, options, resolve, reject),
        );
      },
    });
  }
}

// A frame has no measured scroll bounds. Leave its promise pending.
export function installFrameScrolling(frame: Pick<typeof window, "Element">) {
  for (const api of [...scroll.methods, "scrollIntoView"]) {
    define(
      api,
      () => {
        unresolvedScrolls = rules.dui_scroll_unresolved();
        return new window.Promise(() => {});
      },
      frame.Element.prototype,
    );
  }
}

export function installViewportScrolling() {
  define("scrollTo", (...args: unknown[]) => {
    const { options, pair, behavior } = scrollRequest(args);
    const left = coordinate(options.left, viewportScroll.x, pair);
    const top = coordinate(options.top, viewportScroll.y, pair);
    setViewportScroll(left, top, behavior);
  });
  for (const [key, axis] of [
    ["scrollX", "x"],
    ["scrollY", "y"],
    ["pageXOffset", "x"],
    ["pageYOffset", "y"],
  ] as const) {
    Object.defineProperty(window, key, { configurable: true, get: () => viewportScroll[axis] });
  }
}

export function sweepViewportTo(y: number) {
  setSweepScrollDispatch(true);
  try {
    setViewportScroll(0, y);
  } finally {
    setSweepScrollDispatch(false);
  }
}
