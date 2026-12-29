import { nextDeliveries, readDeliveries } from "../time/delivery-host.mts";
// Document facts for bounded exploration. Never record form values, labels,
// text, response bodies or live handles. Rust decides what to attempt next.
import { sha256Hex } from "../host/digest.mjs";
import { window } from "../host/sandbox.mjs";
import { trackRequests } from "../network/replay-requests.mts";
import { virtualNow } from "../time/instant-host.mts";
import { dom, putUnits, rules } from "../worker-rules.mts";

import { type bindGestures, gestureListener } from "./replay-gesture.mts";
import { accessReader } from "./replay-access.mts";
import { historyBinding } from "./replay-history.mts";
import {
  activeElement,
  type bindTargets,
  identifier,
  realm,
  treeMarkup,
} from "./replay-targets.mts";

function repeatedIds(tree: Document | ShadowRoot = window.document) {
  const ids = new Set<string>();
  const repeated = new Set<string>();
  for (const node of tree.querySelectorAll("[id]")) {
    if (ids.has(node.id)) repeated.add(node.id);
    ids.add(node.id);
  }
  return repeated;
}

function addressable(id: string, repeated: Set<string>) {
  return !repeated.has(id) && identifier(id) !== undefined;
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
    if (!node) return;
    const view = realm(node);
    if (node instanceof view.HTMLInputElement) {
      if (node.type === "checkbox")
        return {
          kind: "checkbox",
          checked: checked.call(node),
          indeterminate: indeterminate.call(node),
        };
      if (node.type === "radio") return { kind: "radio", checked: checked.call(node) };
    }
    if (!(node instanceof view.HTMLSelectElement)) return;
    const duplicates =
      node.getRootNode() === window.document
        ? (repeated ?? repeatedIds())
        : repeatedIds(node.getRootNode() as Document | ShadowRoot);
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
  const view = realm(node);
  if (node instanceof view.HTMLButtonElement) return "button";
  if (node instanceof view.HTMLAnchorElement && node.hasAttribute("href")) return "link";
  if (node instanceof view.HTMLInputElement || node instanceof view.HTMLTextAreaElement) {
    putUnits(node.type);
    if (rules.dui_replay_text_control()) return "text";
    if (node.type === "button" || node.type === "submit" || node.type === "reset") return "button";
  }
}

export function pageReader(
  choice: ReturnType<typeof choiceReader>,
  registry: ReturnType<typeof bindTargets>,
  gestures: ReturnType<typeof bindGestures>,
) {
  const requests = trackRequests();
  function read() {
    const survey = registry.scan();
    const { repeated, omit } = survey;
    const access = accessReader(survey);
    const active = activeElement();
    const controls = [];
    let remaining = dom.REPLAY_MAX_OPTIONS;
    for (const { node, targetId, scoped } of survey.candidates) {
      const view = realm(node);
      const selection = choice(node, repeated, remaining);
      const kind = selection
        ? "choice"
        : (kindOf(node) ?? (gestureListener(node) ? "region" : undefined));
      if (!kind || controls.length >= 128) {
        omit(!kind ? "unsupported" : "limit");
        continue;
      }
      remaining -= selection?.options?.length ?? 0;
      const field =
        node instanceof view.HTMLInputElement || node instanceof view.HTMLTextAreaElement;
      const disabled = node.matches(":disabled") || node.getAttribute("aria-disabled") === "true";
      controls.push({
        targetId,
        scoped,
        access: access(node, disabled),
        gestures: gestures.interests(node),
        kind,
        selection,
        disabled,
        focused: active === node,
        formMember: "form" in node && node.form ? true : undefined,
        readOnly: kind === "text" && field && node.readOnly,
      });
    }
    const omissions = Array.from(survey.omissions, ([reason, count]) => ({ reason, count }));
    return {
      markupSha256: sha256Hex(treeMarkup(survey.trees)),
      timeMs: Math.floor(virtualNow()),
      history: historyBinding().read(controls.some((control) => control.kind === "link")),
      controls,
      omittedControls: omissions.reduce((sum, item) => sum + item.count, 0),
      omissions: omissions.length ? omissions : undefined,
      requests: requests.snapshot(),
      deliveries: readDeliveries(),
    };
  }
  return {
    read,
    advance: () => {
      requests.advance();
      nextDeliveries();
    },
  };
}
