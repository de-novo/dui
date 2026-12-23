import { Json, RenderInput, scalarCss } from "./values.js";

export type MulticolState = {
  container: Record<string, string>;
  children: Map<HTMLElement, Record<string, string>>;
};

export const MULTICOL_STATES = new WeakMap<HTMLElement, MulticolState>();

export function numericStyleNumber(value: Json | undefined): number | undefined {
  return value?.kind === "number" && Number.isFinite(Number(value.value))
    ? Number(value.value)
    : undefined;
}

export function multicolLengthCss(
  value: Json | undefined,
  input: Required<RenderInput>,
): string | undefined {
  if (value?.kind !== "length" && value?.kind !== "clamp") return undefined;
  return scalarCss(value, input);
}

export function resolveMulticolLength(
  container: HTMLElement,
  cssText: string | undefined,
): number | undefined {
  if (!cssText || !CSS.supports("width", cssText)) return undefined;
  const probe = document.createElement("div");
  probe.style.cssText =
    "display:block;visibility:hidden;height:0;margin:0;padding:0;border:0;overflow:hidden;";
  probe.style.width = cssText;
  if (!probe.style.getPropertyValue("width")) return undefined;
  container.append(probe);
  const width = probe.getBoundingClientRect().width;
  probe.remove();
  return Number.isFinite(width) && width >= 0 ? width : undefined;
}

export const CSS_BORDER_BOX = "border-box";

export function cssPixels(css: string | undefined): number {
  return Number.parseFloat(css ?? "0") || 0;
}

export function inlineStyles(element: HTMLElement, properties: string[]): Record<string, string> {
  const out: Record<string, string> = {};
  for (const property of properties) out[property] = element.style.getPropertyValue(property);
  return out;
}

export function restoreInlineStyles(element: HTMLElement, values: Record<string, string>): void {
  for (const [property, value] of Object.entries(values))
    element.style.setProperty(property, value);
}

export function resetMulticolContainer(container: HTMLElement): void {
  const state = MULTICOL_STATES.get(container);
  if (!state) return;
  restoreInlineStyles(container, state.container);
  for (const [child, values] of state.children) restoreInlineStyles(child, values);
  MULTICOL_STATES.delete(container);
}

export function multicolColumnCountWidth(
  availableWidth: number,
  count: number | undefined,
  width: number | undefined,
  gap: number,
): [number, number] | undefined {
  if (count === undefined && width === undefined) return undefined;
  const denominator = Math.max(0, (width ?? 0) + gap);
  const fit = denominator <= 0 ? 1 : Math.max(1, Math.floor((availableWidth + gap) / denominator));
  const usedCount =
    count !== undefined && width !== undefined
      ? Math.max(1, Math.min(Math.round(count), fit))
      : count !== undefined
        ? Math.max(1, Math.round(count))
        : fit;
  return [usedCount, Math.max(0, (availableWidth + gap) / usedCount - gap)];
}

export function appendDatasetReason(element: HTMLElement, reason: string): void {
  const parts = (element.dataset.duiUnresolved ?? "").split(" | ").filter(Boolean);
  if (!parts.includes(reason)) parts.push(reason);
  element.dataset.duiUnresolved = parts.join(" | ");
  element.classList.add("dui-unresolved");
}

export function markMulticolUnsupported(
  container: HTMLElement,
  reason: string,
  child?: HTMLElement,
): void {
  container.dataset.duiMulticolUnresolved = reason;
  appendDatasetReason(container, reason);
  if (child) appendDatasetReason(child, reason);
}

export function nonIdentityZoomInChain(element: HTMLElement): boolean {
  for (let current: HTMLElement | null = element; current; current = current.parentElement) {
    const zoom = Number.parseFloat(getComputedStyle(current).zoom);
    if (!Number.isFinite(zoom) || Math.abs(zoom - 1) > 1e-6) return true;
  }
  return false;
}

/**
 * Places whole, unfragmented block children into multicol columns by hand, only with
 * `nativeColumns: false`: fragmentation cases keep their normal boxes and are marked
 * unresolved. By default the browser's own columns and fragmentation draw them.
 */
export function layoutMulticolContainers(root: ParentNode): void {
  const containers = [
    ...root.querySelectorAll<HTMLElement>("[data-dui-multicol-count], [data-dui-multicol-width]"),
  ];
  for (const container of containers) resetMulticolContainer(container);
  for (const container of containers) {
    delete container.dataset.duiMulticolUnresolved;
    const count = Number.parseFloat(container.dataset.duiMulticolCount ?? "");
    const width = resolveMulticolLength(container, container.dataset.duiMulticolWidth);
    if (container.dataset.duiMulticolWidth !== undefined && width === undefined) {
      markMulticolUnsupported(container, "multi-column width could not be resolved");
      continue;
    }
    const fill = container.dataset.duiMulticolFill || "balance";
    if (!(fill === "balance" || fill === "balance-all")) {
      markMulticolUnsupported(container, "column-fill auto requires sequential fragmentation");
      continue;
    }
    const computed = getComputedStyle(container);
    if (!["block", "inline-block", "list-item", "flow-root"].includes(computed.display)) {
      markMulticolUnsupported(
        container,
        "multi-column layout applies only to block containers here",
      );
      continue;
    }
    if (container.style.getPropertyValue("height")) {
      markMulticolUnsupported(container, "a definite multicol height constrains fragmentation");
      continue;
    }
    const borderLeft = cssPixels(computed.borderLeftWidth);
    const borderTop = cssPixels(computed.borderTopWidth);
    const borderBottom = cssPixels(computed.borderBottomWidth);
    const paddingLeft = cssPixels(computed.paddingLeft);
    const paddingRight = cssPixels(computed.paddingRight);
    const paddingTop = cssPixels(computed.paddingTop);
    const paddingBottom = cssPixels(computed.paddingBottom);
    const contentWidth = Math.max(0, container.clientWidth - paddingLeft - paddingRight);
    const gapValue = container.dataset.duiMulticolGap;
    const resolvedGap = resolveMulticolLength(container, gapValue);
    if (gapValue !== undefined && resolvedGap === undefined) {
      markMulticolUnsupported(container, "multi-column gap could not be resolved");
      continue;
    }
    const gap = resolvedGap ?? (cssPixels(computed.fontSize) || 16);
    const columns = multicolColumnCountWidth(
      contentWidth,
      Number.isFinite(count) ? count : undefined,
      Number.isFinite(width) ? width : undefined,
      gap,
    );
    if (!columns) continue;
    const [columnCount, columnWidth] = columns;
    if (columnCount <= 1) continue;
    const childElements = [...container.children].filter(
      (child): child is HTMLElement =>
        child instanceof HTMLElement && !child.classList.contains("dui-unresolved-label"),
    );
    const whitespaceOnlyText = [...container.childNodes].every(
      (node) => node.nodeType !== Node.TEXT_NODE || !(node.textContent ?? "").trim(),
    );
    if (!whitespaceOnlyText || childElements.length === 0) {
      markMulticolUnsupported(container, "text or anonymous content would fragment across columns");
      continue;
    }
    if (childElements.some(nonIdentityZoomInChain)) {
      markMulticolUnsupported(container, "multi-column measurement under zoom is not proven");
      continue;
    }
    let unsupported = false;
    for (const child of childElements) {
      const childComputedStyle = getComputedStyle(child);
      const childDisplay = childComputedStyle.display;
      const childPosition = childComputedStyle.position;
      const monolithicTags = [
        "IMG",
        "SVG",
        "VIDEO",
        "AUDIO",
        "CANVAS",
        "IFRAME",
        "OBJECT",
        "EMBED",
        "INPUT",
        "TEXTAREA",
        "SELECT",
      ];
      const monolithic =
        monolithicTags.includes(child.tagName) ||
        monolithicTags.includes(child.dataset.duiReplacedTag ?? "");
      const avoid = ["avoid", "avoid-column"].includes(child.dataset.duiBreakInside ?? "");
      if (child.dataset.duiColumnSpan === "all") {
        markMulticolUnsupported(
          container,
          "column-span all is not representable without fragmentation",
          child,
        );
        unsupported = true;
      } else if (
        child.hasAttribute("data-dui-multicol-count") ||
        child.hasAttribute("data-dui-multicol-width")
      ) {
        markMulticolUnsupported(container, "nested multi-column layout", child);
        unsupported = true;
      } else if (!(avoid || monolithic)) {
        markMulticolUnsupported(
          container,
          "breakable block content would fragment across columns",
          child,
        );
        unsupported = true;
      } else if (
        !["block", "flow-root", "list-item"].includes(childDisplay) ||
        childPosition !== "static"
      ) {
        markMulticolUnsupported(
          container,
          "only static in-flow block-level children are proven",
          child,
        );
        unsupported = true;
      } else if (
        cssPixels(childComputedStyle.marginTop) < 0 ||
        cssPixels(childComputedStyle.marginBottom) < 0
      ) {
        markMulticolUnsupported(container, "negative vertical child margins are not proven", child);
        unsupported = true;
      }
    }
    if (unsupported) continue;

    const state: MulticolState = {
      container: inlineStyles(container, ["height", "overflow", "column-count", "column-width"]),
      children: new Map(),
    };
    MULTICOL_STATES.set(container, state);
    container.style.setProperty("column-count", "auto", "important");
    container.style.setProperty("column-width", "auto", "important");
    void container.offsetHeight;
    const originalContentWidth = contentWidth;
    for (const child of childElements) {
      state.children.set(child, inlineStyles(child, ["position", "left", "top", "width"]));
      const childComputed = getComputedStyle(child);
      const marginLeft = cssPixels(childComputed.marginLeft);
      const marginRight = cssPixels(childComputed.marginRight);
      const automatic =
        !child.style.getPropertyValue("width") && child.offsetWidth >= originalContentWidth - 1;
      if (automatic) {
        const borderBox = Math.max(0, columnWidth - marginLeft - marginRight);
        const inset =
          childComputed.boxSizing === CSS_BORDER_BOX
            ? 0
            : cssPixels(childComputed.paddingLeft) +
              cssPixels(childComputed.paddingRight) +
              cssPixels(childComputed.borderLeftWidth) +
              cssPixels(childComputed.borderRightWidth);
        child.style.width = `${Math.max(0, borderBox - inset)}px`;
      }
    }
    // Force the width pass to settle before measuring child heights.
    void container.offsetHeight;
    const containerRect = container.getBoundingClientRect();
    const contentX = containerRect.left + borderLeft + paddingLeft;
    const contentY = containerRect.top + borderTop + paddingTop;
    const measurements = childElements.map((child, index) => {
      const childComputed = getComputedStyle(child);
      return {
        child,
        index,
        rect: child.getBoundingClientRect(),
        marginLeft: cssPixels(childComputed.marginLeft),
        marginTop: cssPixels(childComputed.marginTop),
        marginBottom: cssPixels(childComputed.marginBottom),
        height: child.offsetHeight,
      };
    });
    const verticalGap = (previousBottom: number, nextTop: number) =>
      Math.max(previousBottom, nextTop);
    const distribute = (limit: number) => {
      const assignments = new Map<HTMLElement, { column: number; y: number }>();
      let column = 0;
      let columnBottom = 0;
      let maximum = 0;
      let overflowed = false;
      let hasItem = false;
      let previousBottom = 0;
      for (const item of measurements) {
        let itemY = hasItem
          ? columnBottom + verticalGap(previousBottom, item.marginTop)
          : item.index === 0
            ? Math.max(0, item.marginTop)
            : 0;
        let nextBottom = itemY + item.height;
        if (nextBottom > limit + 0.0001) {
          if (hasItem && column + 1 < columnCount) {
            column += 1;
            itemY = 0;
            nextBottom = item.height;
          } else {
            overflowed = true;
          }
        }
        if (nextBottom > limit + 0.0001) overflowed = true;
        assignments.set(item.child, { column, y: itemY });
        columnBottom = nextBottom;
        maximum = Math.max(maximum, columnBottom);
        previousBottom = item.marginBottom;
        hasItem = true;
      }
      return { assignments, maximum, overflowed };
    };
    const singleColumnHeight = measurements.reduce((sum, item) => {
      const margin =
        item.index === 0
          ? Math.max(0, item.marginTop)
          : verticalGap(measurements[item.index - 1].marginBottom, item.marginTop);
      return sum + margin + item.height;
    }, 0);
    let low = measurements.reduce(
      (maximum, item) =>
        Math.max(maximum, item.height + (item.index === 0 ? Math.max(0, item.marginTop) : 0)),
      0,
    );
    let high = Math.max(singleColumnHeight, low);
    for (let iteration = 0; iteration < 48; iteration += 1) {
      const middle = (low + high) / 2;
      if (distribute(middle).overflowed) low = middle;
      else high = middle;
    }
    const { assignments, maximum: maximumColumnHeight } = distribute(high);
    for (const item of measurements) {
      const assignment = assignments.get(item.child);
      if (!assignment) continue;
      const targetX = contentX + assignment.column * (columnWidth + gap) + item.marginLeft;
      const targetY = contentY + assignment.y;
      item.child.style.position = "relative";
      item.child.style.left = `${targetX - item.rect.left}px`;
      item.child.style.top = `${targetY - item.rect.top}px`;
    }
    const contentHeight = maximumColumnHeight;
    const cssHeight =
      computed.boxSizing === CSS_BORDER_BOX
        ? contentHeight + paddingTop + paddingBottom + borderTop + borderBottom
        : contentHeight;
    container.style.height = `${cssHeight}px`;
    container.style.overflow = "visible";
  }
}
