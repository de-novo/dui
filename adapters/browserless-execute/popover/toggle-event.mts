import { rules, popover as p } from "../worker-rules.mts";
import { type Realm, type Define, type Host, elementState } from "./state.mts";
import { retarget } from "./tree.mts";

export function installToggleEvent(window: Realm, defineGlobal: Define) {
  if (typeof window.ToggleEvent === "function") return;
  const data = new WeakMap<Event, { oldState: string; newState: string; source: Element | null }>();
  class SandboxToggleEvent extends window.Event {
    constructor(type: string, init: ToggleEventInit = {}) {
      super(type, init);
      const source = init.source ?? null;
      if (source !== null && !(source instanceof window.Element))
        throw new TypeError("Failed to construct 'ToggleEvent': source is not an Element or null");
      data.set(this, {
        oldState: String(init.oldState ?? ""),
        newState: String(init.newState ?? ""),
        source,
      });
    }
    get oldState() {
      return data.get(this)?.oldState ?? "";
    }
    get newState() {
      return data.get(this)?.newState ?? "";
    }
    get source() {
      return retarget(data.get(this)?.source ?? null, this.currentTarget);
    }
  }
  Object.defineProperty(SandboxToggleEvent.prototype, Symbol.toStringTag, { value: "ToggleEvent" });
  defineGlobal("ToggleEvent", SandboxToggleEvent);
}
export function queueToggle(
  { window, enqueueTask, cancelTask }: Host,
  element: HTMLElement,
  opening: boolean,
  source: Element | null,
) {
  const face = elementState(element);
  const state = rules.dui_popover_toggle(face.toggle?.state ?? 0, opening);
  if (face.toggle) cancelTask(face.toggle.task);
  const task = enqueueTask(() => {
    if (face.toggle?.task === task) face.toggle = null;
    element.dispatchEvent(
      new window.ToggleEvent("toggle", {
        oldState: state & p.OPEN ? "open" : "closed",
        newState: opening ? "open" : "closed",
        source,
      }),
    );
  });
  face.toggle = { task, state };
}
