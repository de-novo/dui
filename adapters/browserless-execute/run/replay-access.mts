// The worker is the only owner of live computed styles and measured boxes.
// Rust clips the probe and decides the outcome. No geometry is synthesized.
import { state } from "../host/artifacts.mjs";
import { window } from "../host/sandbox.mjs";
import { measuredRectFrom, rectangleLookup } from "../layout/measured-geometry.mjs";
import { measurementReads } from "../layout/reads.mjs";
import { dom, rules } from "../worker-rules.mts";
import { composedParent, realm, type Survey } from "./replay-targets.mts";

// The private replay binding is removed before application code runs. These
// boxes never enter the shared layout answers or the host's repeat cache.
const targets = (state._duiReplay as { targetBoxes?: Record<string, unknown> } | undefined)
  ?.targetBoxes;

const accessNames = new Map([
  [dom.TARGET_ELIGIBLE, "eligible"],
  [dom.TARGET_DISABLED, "disabled"],
  [dom.TARGET_INVISIBLE, "invisible"],
  [dom.TARGET_POINTER_EVENTS, "pointer-events"],
  [dom.TARGET_CLIPPED, "clipped"],
  [dom.TARGET_OUTSIDE, "outside"],
  [dom.TARGET_OCCLUDED, "occluded"],
  [dom.TARGET_UNKNOWN, "unknown"],
]);

export function accessCode(name: string | undefined) {
  for (const [code, label] of accessNames) if (label === name) return code;
  return dom.TARGET_UNKNOWN;
}

type Style = (node: Element) => CSSStyleDeclaration;
export function invisible(
  node: Element,
  style: Style = (element) => realm(element).getComputedStyle(element),
) {
  const own = style(node);
  if (own.visibility === "hidden" || own.visibility === "collapse") return true;
  for (let ancestor: Element | null = node; ancestor; ancestor = composedParent(ancestor)) {
    const css = style(ancestor);
    if (css.display === "none" || css.contentVisibility === "hidden") return true;
  }
  return false;
}

export function accessReader(survey: Survey) {
  const cache = new Map<Element, CSSStyleDeclaration>();
  const style: Style = (node) => {
    let item = cache.get(node);
    if (!item) {
      item = realm(node).getComputedStyle(node);
      cache.set(node, item);
    }
    return item;
  };
  const boxes = new Map<Element, DOMRect>();
  function box(node: Element) {
    let result = boxes.get(node);
    if (!result) {
      // Retain the lookup for layout feedback without attributing an
      // unknown probe to the application or invoking its DOM overrides.
      const api = "getBoundingClientRect";
      const found = rectangleLookup(node, api);
      const before = measurementReads.length;
      const box = found.disconnected ? found.box : (targets?.[found.key] ?? found.box);
      result = measuredRectFrom(node, api, { ...found, box, probe: true });
      // Mark only the host's own sample. A full sample has no new row.
      if (measurementReads.length === before + 1) {
        Object.assign(measurementReads[before], { replayProbe: true });
      }
      boxes.set(node, result);
    }
    return result;
  }
  const clips = (value: string) => !!value && value !== "visible";
  function probe(node: HTMLElement) {
    if (
      node.getRootNode() !== window.document ||
      node.assignedSlot ||
      survey.omissions.has("limit")
    )
      return dom.TARGET_UNKNOWN;
    const rect = box(node);
    rules.dui_target_start(
      rect.left,
      rect.top,
      rect.right,
      rect.bottom,
      window.innerWidth,
      window.innerHeight,
    );
    for (let ancestor = node.parentElement; ancestor; ancestor = ancestor.parentElement) {
      const css = style(ancestor);
      if (css.clipPath && css.clipPath !== "none") return dom.TARGET_UNKNOWN;
      const x = clips(css.overflowX || css.overflow);
      const y = clips(css.overflowY || css.overflow);
      if (x || y) {
        const a = box(ancestor);
        rules.dui_target_clip(a.left, a.top, a.right, a.bottom, x, y);
      }
    }
    if (rules.dui_target_status() !== dom.TARGET_ELIGIBLE) return rules.dui_target_status();
    const own = style(node);
    for (const other of survey.all) {
      if (other.getRootNode() !== window.document || other.contains(node) || node.contains(other))
        continue;
      const css = style(other);
      if (
        !css.position ||
        css.position === "static" ||
        css.pointerEvents === "none" ||
        invisible(other, style)
      )
        continue;
      const r = box(other);
      const later = !!(
        node.compareDocumentPosition(other) & window.Node.DOCUMENT_POSITION_FOLLOWING
      );
      rules.dui_target_cover(
        r.left,
        r.top,
        r.right,
        r.bottom,
        Number(own.zIndex) || 0,
        Number(css.zIndex) || 0,
        later,
        node.parentElement === other.parentElement && (!css.clipPath || css.clipPath === "none"),
      );
    }
    return rules.dui_target_status();
  }
  return (node: HTMLElement, disabled: boolean) => {
    const hidden = invisible(node, style);
    const focus = rules.dui_target_access(disabled, hidden, false, true);
    let pointer = rules.dui_target_access(
      disabled,
      hidden,
      style(node).pointerEvents === "none",
      true,
    );
    if (pointer === dom.TARGET_ELIGIBLE) pointer = probe(node);
    const point =
      pointer === dom.TARGET_ELIGIBLE || pointer === dom.TARGET_OCCLUDED
        ? [rules.dui_target_x(), rules.dui_target_y()]
        : undefined;
    return {
      focus: accessNames.get(focus),
      pointer: accessNames.get(pointer),
      point,
      slotted: !!node.assignedSlot || undefined,
    };
  };
}
