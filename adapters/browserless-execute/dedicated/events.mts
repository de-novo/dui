// An application dispatchEvent is synchronous and untrusted. A queued
// platform event has an empty JS stack after each listener. The host must
// finish its microtask checkpoint before the next listener is selected.
// Both Worker and its global are isolated EventTargets with no ancestors.
import message from "jsdom/lib/generated/idl/MessageEvent.js";
import event from "jsdom/lib/generated/idl/Event.js";
// @ts-expect-error The DOM engine ships no typings for its event factory.
import errorEvent from "jsdom/lib/generated/idl/ErrorEvent.js";
// @ts-expect-error As above.
import utils from "jsdom/lib/generated/idl/utils.js";
// @ts-expect-error As above.
import engine from "jsdom/lib/jsdom/living/helpers/events.js";
import { hostTaskBoundary } from "../host/task-boundary.mjs";
import { rules, workers as op } from "../worker-rules.mts";

type Listener = {
  callback: (value: object) => void;
  capture: boolean;
  passive: boolean;
  once: boolean;
};
type Target = {
  _eventListeners: Record<string, Listener[]> | null;
  _globalObject: { _currentEvent?: unknown };
  removeEventListener(type: string, callback: Listener["callback"], capture: boolean): void;
};

export function reportLocal(target: EventTarget, details: ErrorEventInit): boolean {
  return engine.fireAnEvent("error", utils.implForWrapper(target), errorEvent, details);
}

type Delivery = { type: "message"; data: unknown } | { type: "error"; details?: ErrorEventInit };
export async function dispatch(
  target: EventTarget,
  request: Delivery,
  report: (cause: unknown) => void,
) {
  const receiver = utils.implForWrapper(target) as Target;
  const realm = receiver._globalObject;
  const { type } = request;
  const value =
    request.type === "message"
      ? engine.createAnEvent(type, realm, message, {})
      : engine.createAnEvent(
          type,
          realm,
          request.details ? errorEvent : event,
          request.details ?? { cancelable: true },
        );
  // An explicit undefined is data, not an omitted MessageEventInit member.
  if (request.type === "message") value.data = request.data;
  value._dispatchFlag = true;
  value.target = receiver;
  value.currentTarget = target;
  value.eventPhase = 2;
  value._path = [
    { item: receiver, shadowAdjustedTarget: receiver, effectiveTarget: receiver, touchTargets: [] },
  ];
  const listeners = () => receiver._eventListeners?.[type] ?? [];
  try {
    for (const capturing of [true, false]) {
      if (value._stopPropagationFlag) break;
      for (const listener of listeners().slice()) {
        if (value._stopImmediatePropagationFlag) break;
        const action = rules.dui_worker_listener(
          capturing,
          listener.capture,
          listeners().includes(listener),
          listener.once,
          listener.passive,
        );
        if (action === op.SKIP) continue;
        if (action & op.REMOVE)
          receiver.removeEventListener(type, listener.callback, listener.capture);
        value._inPassiveListenerFlag = Boolean(action & op.PASSIVE);
        const outside = target !== realm;
        const previous = outside ? realm._currentEvent : undefined;
        try {
          if (outside) realm._currentEvent = value;
          Reflect.apply(listener.callback, receiver, [value]);
        } catch (error) {
          report(error);
        } finally {
          await hostTaskBoundary();
          if (outside) realm._currentEvent = previous;
          value._inPassiveListenerFlag = false;
        }
      }
    }
    return !value._canceledFlag;
  } finally {
    value.eventPhase = 0;
    value.currentTarget = null;
    value._path = [];
    value._dispatchFlag = false;
    value._stopPropagationFlag = false;
    value._stopImmediatePropagationFlag = false;
  }
}
