// Document facts for bounded exploration. Never record form values, labels,
// text, response bodies or live handles. Rust decides what to attempt next.
import { sha256Hex } from "../host/digest.mjs";
import { window } from "../host/sandbox.mjs";
import { trackRequests } from "../network/replay-requests.mts";
import { virtualNow } from "../time/clock.mjs";
import { putUnits, rules } from "../worker-rules.mts";

function kindOf(node: Element) {
  if (node instanceof window.HTMLButtonElement) return "button";
  if (node instanceof window.HTMLInputElement || node instanceof window.HTMLTextAreaElement) {
    putUnits(node.type);
    if (rules.dui_replay_text_control()) return "text";
    if (node.type === "button" || node.type === "submit" || node.type === "reset") return "button";
  }
}

export function pageReader() {
  const requests = trackRequests();
  function read() {
    const doc = window.document;
    const controls = [];
    let omittedControls = 0;
    const ids = new Set<string>();
    const repeated = new Set<string>();
    for (const node of doc.querySelectorAll("[id]")) {
      if (ids.has(node.id)) repeated.add(node.id);
      ids.add(node.id);
    }
    for (const node of doc.querySelectorAll("button,input,textarea")) {
      if (node.closest("[hidden],[inert]")) continue;
      const targetId = node.id;
      const kind = kindOf(node);
      if (
        !kind ||
        !targetId ||
        controls.length >= 128 ||
        repeated.has(targetId) ||
        [...targetId].length > 128 ||
        /[\p{White_Space}\p{Cc}]/u.test(targetId)
      ) {
        omittedControls++;
        continue;
      }
      const field =
        node instanceof window.HTMLInputElement || node instanceof window.HTMLTextAreaElement;
      controls.push({
        targetId,
        kind,
        disabled: node.matches(":disabled") || node.getAttribute("aria-disabled") === "true",
        focused: doc.activeElement === node,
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
