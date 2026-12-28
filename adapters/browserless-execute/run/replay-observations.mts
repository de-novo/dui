// Document facts for bounded exploration. Never record form values, labels,
// text, response bodies or live handles. Rust decides what to attempt next.
import { sha256Hex } from "../host/digest.mjs";
import { window } from "../host/sandbox.mjs";
import { trackRequests } from "../network/replay-requests.mts";
import { virtualNow } from "../time/clock.mjs";
import { dom, putUnits, rules } from "../worker-rules.mts";

function repeatedIds() {
  const ids = new Set<string>();
  const repeated = new Set<string>();
  for (const node of window.document.querySelectorAll("[id]")) {
    if (ids.has(node.id)) repeated.add(node.id);
    ids.add(node.id);
  }
  return repeated;
}

function addressable(id: string, repeated: Set<string>) {
  return !!id && !repeated.has(id) && [...id].length <= 128 && !/[\p{White_Space}\p{Cc}]/u.test(id);
}

export function optionDisabled(option: HTMLOptionElement) {
  return option.disabled || !!option.closest("optgroup[disabled]");
}

// The native getters are captured before an application installs value trackers.
// Only selection bits and references leave this boundary.
export function choiceReader() {
  const input = window.HTMLInputElement.prototype;
  const checked = Object.getOwnPropertyDescriptor(input, "checked")!.get!;
  const indeterminate = Object.getOwnPropertyDescriptor(input, "indeterminate")!.get!;
  const selected = Object.getOwnPropertyDescriptor(
    window.HTMLOptionElement.prototype,
    "selected",
  )!.get!;
  return (node: Element | undefined, repeated?: Set<string>, limit = dom.REPLAY_MAX_OPTIONS) => {
    if (node instanceof window.HTMLInputElement) {
      if (node.type === "checkbox")
        return {
          kind: "checkbox",
          checked: checked.call(node),
          indeterminate: indeterminate.call(node),
        };
      if (node.type === "radio") return { kind: "radio", checked: checked.call(node) };
    }
    if (!(node instanceof window.HTMLSelectElement)) return;
    const duplicates = repeated ?? repeatedIds();
    const options = [];
    let omitted = 0;
    for (const option of node.options) {
      if (
        options.length >= limit ||
        !addressable(option.id, duplicates) ||
        option.closest("[hidden],[inert]")
      ) {
        omitted++;
        continue;
      }
      options.push({
        targetId: option.id,
        selected: selected.call(option) as boolean,
        disabled: optionDisabled(option),
      });
    }
    return { kind: "select", multiple: node.multiple, options, omitted };
  };
}

function kindOf(node: Element) {
  if (node instanceof window.HTMLButtonElement) return "button";
  if (node instanceof window.HTMLInputElement || node instanceof window.HTMLTextAreaElement) {
    putUnits(node.type);
    if (rules.dui_replay_text_control()) return "text";
    if (node.type === "button" || node.type === "submit" || node.type === "reset") return "button";
  }
}

export function pageReader(choice: ReturnType<typeof choiceReader>) {
  const requests = trackRequests();
  function read() {
    const doc = window.document;
    const controls = [];
    let omittedControls = 0;
    const repeated = repeatedIds();
    let remaining = dom.REPLAY_MAX_OPTIONS;
    for (const node of doc.querySelectorAll("button,input,textarea,select")) {
      if (node.closest("[hidden],[inert]")) continue;
      const targetId = node.id;
      const selection = choice(node, repeated, remaining);
      const kind = selection ? "choice" : kindOf(node);
      if (!kind || controls.length >= 128 || !addressable(targetId, repeated)) {
        omittedControls++;
        continue;
      }
      remaining -= selection?.options?.length ?? 0;
      const field =
        node instanceof window.HTMLInputElement || node instanceof window.HTMLTextAreaElement;
      controls.push({
        targetId,
        kind,
        selection,
        disabled: node.matches(":disabled") || node.getAttribute("aria-disabled") === "true",
        focused: doc.activeElement === node,
        formMember: "form" in node && node.form ? true : undefined,
        readOnly: kind === "text" && field && node.readOnly,
      });
    }
    return {
      markupSha256: sha256Hex(doc.documentElement.outerHTML),
      timeMs: Math.floor(virtualNow),
      controls,
      omittedControls,
      requests: requests.snapshot(),
    };
  }
  return { read, advance: requests.advance };
}
