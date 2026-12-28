// Native handles must stay in the worker realm. Rust chooses traversal and
// each default action after the application finishes handling the last event.
import { window } from "../host/sandbox.mjs";
import { dom, putUnits, rules } from "../worker-rules.mts";

export type Stroke = {
  key: string;
  ctrl?: boolean;
  shift?: boolean;
  alt?: boolean;
  meta?: boolean;
};

function control(node: Element) {
  if (node instanceof window.HTMLInputElement || node instanceof window.HTMLButtonElement) {
    putUnits(node.type);
    return rules.dui_replay_key_control();
  }
  return dom.KEY_OTHER;
}

function identity(target: EventTarget | null) {
  if (!(target instanceof window.Element)) return;
  const id = target.id;
  if (id && [...id].length <= 128 && !/[\p{White_Space}\p{Cc}]/u.test(id)) return id;
}

function nextTarget(active: HTMLElement, reverse: boolean) {
  const nodes: HTMLElement[] = [];
  const groups = new Map<HTMLFormElement | null, Map<string, number>>();
  rules.dui_replay_tab_begin();
  for (const node of window.document.querySelectorAll(
    "button,select,input,textarea,a[href],area[href],summary,[tabindex],[contenteditable]",
  )) {
    if (!(node instanceof window.HTMLElement)) continue;
    const field = node instanceof window.HTMLInputElement;
    if (node !== active) {
      if (
        node.tabIndex < 0 ||
        node.matches(":disabled") ||
        node.closest("[hidden],[inert]") ||
        (field && node.type === "hidden")
      )
        continue;
      if (window.getComputedStyle(node).visibility !== "visible") continue;
      let hidden = false;
      for (let ancestor: Element | null = node; ancestor; ancestor = ancestor.parentElement) {
        if (window.getComputedStyle(ancestor).display === "none") {
          hidden = true;
          break;
        }
      }
      if (hidden) continue;
    }
    if (nodes.length === dom.TAB_LIMIT) return;
    let group = 0;
    if (field && node.type === "radio" && node.name) {
      const form = node.form;
      const names = groups.get(form) ?? new Map<string, number>();
      groups.set(form, names);
      group = names.get(node.name) ?? nodes.length + 1;
      names.set(node.name, group);
    }
    rules.dui_replay_tab_add(node.tabIndex, group, field && node.checked);
    nodes.push(node);
  }
  const at = nodes.indexOf(active);
  return at < 0 ? undefined : nodes[rules.dui_replay_tab_target(at, reverse) - 1];
}

function implicit(
  target: HTMLElement,
  click: HTMLElement["click"],
  request: HTMLFormElement["requestSubmit"],
) {
  if (!(target instanceof window.HTMLInputElement) || !target.form) return dom.KEY_NONE;
  const form = target.form;
  let first: HTMLInputElement | HTMLButtonElement | undefined;
  let fields = 0;
  for (const node of window.document.querySelectorAll("input,button")) {
    if (
      !(node instanceof window.HTMLInputElement || node instanceof window.HTMLButtonElement) ||
      node.form !== form
    )
      continue;
    if (!first && (node.type === "submit" || node.type === "image")) first = node;
    if (control(node) === dom.KEY_TEXT) fields++;
  }
  const next = rules.dui_replay_implicit(
    !!first,
    first?.type === "image",
    first?.matches(":disabled") ?? false,
    fields,
  );
  if (next === dom.KEY_ACTIVATE && first) click.call(first);
  if (next === dom.KEY_IMPLICIT) request.call(form);
  return next === dom.KEY_ACTIVATE ? dom.KEY_IMPLICIT : next;
}

const defaults = new Map([
  [dom.KEY_ACTIVATE, "activate"],
  [dom.KEY_TRAVERSE, "focus"],
  [dom.KEY_IMPLICIT, "submit"],
  [dom.KEY_CANCELLED, "cancelled"],
  [dom.KEY_NONE, "none"],
  [dom.KEY_UNSUPPORTED, "unsupported"],
]);

export function bindKeyboard() {
  const { click, focus } = window.HTMLElement.prototype;
  const request = window.HTMLFormElement.prototype.requestSubmit;
  const { KeyboardEvent } = window;
  const events = [
    "keydown",
    "keypress",
    "keyup",
    "blur",
    "focus",
    "invalid",
    "submit",
    "click",
    "input",
    "change",
  ];
  return (target: HTMLElement, stroke: Stroke) => {
    const doc = window.document;
    const seen: { event: Event; targetId?: string; submitterId?: string }[] = [];
    let overflow = false;
    const stopped = new WeakSet<Event>();
    const record = (event: Event) => {
      if (seen.length >= dom.REPLAY_MAX_KEY_EVENTS) {
        overflow = true;
        return;
      }
      seen.push({
        event,
        targetId: identity(event.target),
        submitterId: event instanceof window.SubmitEvent ? identity(event.submitter) : undefined,
      });
    };
    // Preserve application cancellation separately from the host stopping
    // a navigation. No form data is read or sent by the replay command.
    const contain = (event: Event) => {
      if (!event.defaultPrevented) {
        stopped.add(event);
        event.preventDefault();
      }
    };
    const before = identity(doc.activeElement);
    const focused = () => target.isConnected && doc.activeElement === target;
    putUnits(stroke.key);
    const code = rules.dui_replay_key_code();
    const init = {
      key:
        stroke.key === "Space"
          ? " "
          : stroke.shift && stroke.key.length === 1
            ? stroke.key.toUpperCase()
            : stroke.key,
      code: stroke.key.length === 1 ? "Key" + stroke.key.toUpperCase() : stroke.key,
      keyCode: code,
      which: code,
      ctrlKey: stroke.ctrl,
      altKey: stroke.alt,
      shiftKey: stroke.shift,
      metaKey: stroke.meta,
      bubbles: true,
      cancelable: true,
      composed: true,
      view: window,
    };
    const dispatch = (phase: string) => {
      const node = doc.activeElement ?? doc.body;
      return !node.dispatchEvent(
        new KeyboardEvent(phase, { ...init, charCode: phase === "keypress" ? code : 0 }),
      );
    };
    for (const type of events) window.addEventListener(type, record, true);
    window.addEventListener("submit", contain);
    try {
      const decide = (phase: number, cancelled: boolean) =>
        rules.dui_replay_key_default(phase, code, cancelled, focused(), control(target));
      let action = decide(dom.KEY_DOWN, dispatch("keydown"));
      if (action === dom.KEY_PRESS) action = decide(dom.KEY_PRESSED, dispatch("keypress"));
      if (action === dom.KEY_TRAVERSE) {
        const next = nextTarget(target, !!stroke.shift);
        if (next) focus.call(next);
        if (!next || doc.activeElement !== next) action = dom.KEY_UNSUPPORTED;
      } else if (action === dom.KEY_ACTIVATE) click.call(target);
      else if (action === dom.KEY_IMPLICIT) action = implicit(target, click, request);

      const focusInvalid = () => {
        const invalid = seen.find(
          ({ event }) => event.type === "invalid" && !event.defaultPrevented,
        );
        if (invalid?.event.target instanceof window.HTMLElement) focus.call(invalid.event.target);
      };
      focusInvalid();
      const up = dispatch("keyup");
      if (action === dom.KEY_ARM) {
        action = decide(dom.KEY_UP, up);
        if (action === dom.KEY_ACTIVATE) {
          click.call(target);
          focusInvalid();
        }
      }
      if (overflow) throw new Error("keyboard event limit exceeded");
      return {
        trusted: false,
        focusBefore: before,
        focusAfter: identity(doc.activeElement),
        defaultAction: defaults.get(action),
        events: seen.map(({ event, targetId, submitterId }) => ({
          kind: event.type,
          targetId,
          submitterId,
          prevented: event.defaultPrevented && !stopped.has(event),
          submissionBlocked: stopped.has(event) || undefined,
        })),
      };
    } finally {
      for (const type of events) window.removeEventListener(type, record, true);
      window.removeEventListener("submit", contain);
    }
  };
}
