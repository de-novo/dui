// DOM properties and fresh parses belong to this realm. Rust chooses the
// fields and provenance. Values remain local, including password strings.
import { JSDOM } from "jsdom";
import { window } from "../host/sandbox.mjs";
import { dom, putUnits, rules, scroll } from "../worker-rules.mts";

const twins = new WeakMap<Element, { markup: string; element: Element | null }>();

function twin<T extends Element>(node: T): T | null {
  try {
    const markup = node.outerHTML;
    const known = twins.get(node);
    if (known?.markup === markup) return known.element as T | null;
    const element = JSDOM.fragment(markup).firstElementChild;
    twins.set(node, { markup, element });
    return element as T | null;
  } catch {
    twins.delete(node);
    return null;
  }
}

function field(kind: number, value: string | number | boolean, parsed?: typeof value) {
  const markup = rules.dui_form_markup(
    kind,
    parsed !== undefined,
    parsed === value,
    value === true,
  );
  return { value, source: markup ? "markup" : "property" };
}

export function formControlState(node: Element) {
  if (node instanceof window.HTMLInputElement) {
    putUnits(node.type);
    const fields = rules.dui_form_fields(dom.FORM_INPUT);
    if (fields & dom.FORM_VALUE)
      return { value: field(dom.FORM_VALUE, node.value, twin(node)?.value) };
    if (fields & dom.FORM_CHECKED) {
      return {
        checked: field(dom.FORM_CHECKED, node.checked, twin(node)?.checked),
        indeterminate:
          fields & dom.FORM_MIXED ? field(dom.FORM_MIXED, node.indeterminate) : undefined,
      };
    }
    if (fields === dom.FORM_EMPTY) return {};
  }
  if (node instanceof window.HTMLTextAreaElement)
    return {
      value: field(rules.dui_form_fields(dom.FORM_TEXTAREA), node.value, twin(node)?.value),
    };
  if (node instanceof window.HTMLSelectElement)
    return {
      selectedIndex: field(
        rules.dui_form_fields(dom.FORM_SELECT),
        node.selectedIndex,
        twin(node)?.selectedIndex,
      ),
    };
  if (node instanceof window.HTMLOptionElement) {
    const parent = node.parentElement;
    const outer = parent?.parentElement;
    const depth = rules.dui_form_owner(
      parent instanceof window.HTMLSelectElement,
      parent instanceof window.HTMLOptGroupElement,
      outer instanceof window.HTMLSelectElement,
    );
    const owner = [null, parent, outer][depth] as HTMLSelectElement | null;
    if (!owner) return;
    // Both tree walks visit the select first. Its parse belongs to this
    // observation. Serializing the whole select per option would be quadratic.
    const parsed = twins.get(owner)?.element as HTMLSelectElement | null | undefined;
    return {
      selected: field(
        rules.dui_form_fields(dom.FORM_OPTION),
        node.selected,
        parsed?.options?.[node.index]?.selected,
      ),
    };
  }
}

// CSSOM properties and DOM identities are local to this realm. Copy one
// measured value at a time. Rust chooses which proofs can still be used.
import { hostObserver } from "../host/observers.mts";
import type { HostObserver } from "../host/observers.mts";
import { xpath } from "../host/paths.mts";
import { scrollStyleRevision } from "../style/cssom-writes.mjs";
import {
  boxLookupsAligned,
  layoutMeasurements,
  type Box,
  type Found,
} from "../layout/past-reads.mts";

const style = scroll.style;
export const viewportScroll = {
  get x() {
    return rules.dui_scroll_view(0);
  },
  get y() {
    return rules.dui_scroll_view(1);
  },
};
function rejects(property: number, value: unknown) {
  putUnits(typeof value === "string" ? value : "");
  return !!rules.dui_scroll_reject(property);
}
function overflow(axis: number, value: string) {
  putUnits(value);
  return rules.dui_scroll_overflow(axis);
}

export function unsupportedScrollContext(target: Element) {
  for (let el: Element | null = target; el; el = el.parentElement) {
    const css = window.getComputedStyle(el);
    for (const [name, property] of scroll.context as [string, number][]) {
      if (rejects(property, Reflect.get(name === "dir" ? el : css, name))) return true;
    }
    if (
      el !== target &&
      scroll.ancestor
        .map((name) => Reflect.get(css, name))
        .some((value) => rejects(style.CLIP, value))
    )
      return true;
    for (const name of el === target ? scroll.margins : scroll.padding) {
      if (rejects(style.INSET, Reflect.get(css, name))) return true;
    }
  }
  return false;
}
export const scrolledElements = new WeakSet<Element>();
export const queuedElementScrolls = new WeakSet<Element>();
export let hasElementScroll = false;
export function noteElementScroll(element: Element) {
  hasElementScroll = true;
  scrolledElements.add(element);
}

type Bounds = { left: number; top: number };
type ScrollEvidence = {
  path: string;
  styleRevision: number;
  offset: Bounds & { maxLeft: number; maxTop: number };
};
// A mutation on a sibling may move this element without touching it.
export let scrollEvidence = new WeakMap<Element, ScrollEvidence>();
let scrollObserver: HostObserver | undefined;
function invalidateScrollEvidence() {
  scrollEvidence = new WeakMap();
}
export function rememberScroll(
  element: Element,
  found: Found,
  left: number,
  top: number,
  bounds: Bounds,
) {
  if (!rules.dui_scroll_remember(left, top)) {
    scrollEvidence.delete(element);
    return;
  }
  if (!scrollObserver) {
    scrollObserver = hostObserver(window, invalidateScrollEvidence);
    scrollObserver.observe(window.document, {
      subtree: true,
      attributes: true,
      childList: true,
      characterData: true,
    });
  } else if (scrollObserver.takeRecords().length) {
    invalidateScrollEvidence();
  }
  if (
    !rules.dui_scroll_aligned(
      !!found.flowRead,
      layoutMeasurements.boxes[found.key] === found.box,
      !!layoutMeasurements.lookups.length,
      boxLookupsAligned,
    )
  ) {
    scrollEvidence.delete(element);
    return;
  }
  scrollEvidence.set(element, {
    path: found.key,
    styleRevision: scrollStyleRevision,
    offset: { left, top, maxLeft: bounds.left, maxTop: bounds.top },
  });
}
export function currentScrollEvidence(element: Element) {
  const evidence = scrollEvidence.get(element);
  if (!evidence) return;
  if (scrollObserver?.takeRecords().length) {
    invalidateScrollEvidence();
    return;
  }
  const { path, styleRevision, offset } = evidence;
  let step = rules.dui_scroll_proof(style.REVISION, styleRevision, scrollStyleRevision);
  for (;;) {
    switch (step) {
      case style.PATH:
        step = rules.dui_scroll_proof(step, 1, Number(xpath(element) === path));
        break;
      case style.LEFT:
        step = rules.dui_scroll_proof(step, offset.left, element.scrollLeft);
        break;
      case style.TOP:
        step = rules.dui_scroll_proof(step, offset.top, element.scrollTop);
        break;
      case style.VALID:
        return evidence;
      default:
        return;
    }
  }
}
export function snapshotScroll(element: Element) {
  const evidence = currentScrollEvidence(element);
  if (!evidence) return;
  const { path, offset } = evidence;
  const bounds = localScrollBounds(element, layoutMeasurements.boxes[path]);
  if (
    rules.dui_scroll_same_bounds(
      bounds?.left ?? NaN,
      bounds?.top ?? NaN,
      offset.maxLeft,
      offset.maxTop,
    )
  )
    return offset;
}
export function elementScrollOffset(element: Element) {
  let x = 0,
    y = 0;
  if (hasElementScroll) {
    for (let node = element.parentElement; node; node = node.parentElement) {
      if (!scrolledElements.has(node)) continue;
      for (
        let child: Element | null = element;
        child && child !== node;
        child = child.parentElement
      ) {
        if (rejects(style.CHILD, window.getComputedStyle(child).position)) return null;
      }
      x += node.scrollLeft;
      y += node.scrollTop;
    }
  }
  return { x, y };
}

export function localScrollBounds(element: Element, box?: Box | null) {
  const doc = window.document;
  if (
    !box ||
    !rules.dui_scroll_local_target(
      true,
      element === doc.documentElement,
      element === doc.body,
      element.isConnected,
      element.ownerDocument === doc,
    ) ||
    unsupportedScrollContext(element)
  )
    return null;
  const css = window.getComputedStyle(element);
  const pair = css.overflow;
  const x = css.overflowX;
  const y = css.overflowY;
  if (
    !rules.dui_scroll_axes(
      x ? overflow(2, x) : overflow(0, pair),
      y ? overflow(2, y) : overflow(1, pair),
    ) ||
    rejects(style.FLEX, css.flexDirection)
  )
    return null;
  const left = rules.dui_scroll_bound(box.scrollWidth ?? NaN, box.clientWidth ?? NaN);
  const top = rules.dui_scroll_bound(box.scrollHeight ?? NaN, box.clientHeight ?? NaN);
  return Number.isNaN(left) || Number.isNaN(top) ? null : { left, top };
}
