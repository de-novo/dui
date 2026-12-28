// Only the worker can retain the live sender, capture owner, and event objects.
// Rust checks the hit and orders every dispatch, including conditional defaults.
// @ts-expect-error jsdom does not ship types for its internal modules.
import idl from "jsdom/lib/generated/idl/utils.js";
import { define, window } from "../host/sandbox.mjs";
import { resizeViewport } from "../style/window-facts/environment.mts";
import { dom, readUnits, rules } from "../worker-rules.mts";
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
