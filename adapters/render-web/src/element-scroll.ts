// Shared by the inert shadow card and the standalone renderer. Keep both functions
// self-contained: render-page embeds them in its classic script alongside browser.js.
export type ElementScroll = { left: number; top: number; maxLeft: number; maxTop: number };

export function readElementScroll(
  executed: { url?: unknown; servedRoot?: unknown } | undefined,
  props: Record<string, { kind: string; value?: unknown }> | undefined,
): ElementScroll | undefined {
  const marker = props?.["data-dui-layout-read"];
  if (
    marker?.kind !== "literal" ||
    marker.value !== "unknown" ||
    !props?.["data-dui-scroll-left"] ||
    typeof executed?.url !== "string" ||
    !URL.canParse(executed.url) ||
    typeof executed.servedRoot !== "string" ||
    !/^file:\/\/\/.*\/$/.test(executed.servedRoot)
  )
    return;
  const [left, top, maxLeft, maxTop] = ["left", "top", "max-left", "max-top"].map((key) => {
    const expr = props[`data-dui-scroll-${key}`];
    if (
      expr?.kind !== "literal" ||
      typeof expr.value !== "string" ||
      !/^\d+(?:\.\d+)?$/.test(expr.value)
    )
      return NaN;
    return Number(expr.value);
  });
  if (
    ![left, top, maxLeft, maxTop].every(Number.isFinite) ||
    (left === 0 && top === 0) ||
    left > maxLeft ||
    top > maxTop
  )
    return;
  return { left, top, maxLeft, maxTop };
}

export function restoreElementScroll(element: HTMLElement, offset: ElementScroll): boolean {
  if (
    !element.isConnected ||
    element.clientWidth <= 0 ||
    element.clientHeight <= 0 ||
    element.scrollWidth - element.clientWidth !== offset.maxLeft ||
    element.scrollHeight - element.clientHeight !== offset.maxTop
  )
    return false;

  // Match the execution bridge's supported local scrolling contexts. parentElement
  // stops at the shadow boundary, so scaling a card never changes its logical bounds.
  for (let node: HTMLElement | null = element; node; node = node.parentElement) {
    const style = getComputedStyle(node);
    if (
      style.direction !== "ltr" ||
      style.writingMode !== "horizontal-tb" ||
      style.position === "sticky" ||
      style.position === "fixed" ||
      style.transform !== "none" ||
      style.scrollBehavior !== "auto" ||
      style.scrollSnapType !== "none"
    )
      return false;
    const target = node === element;
    if (target) {
      if (
        style.flexDirection.endsWith("reverse") ||
        ![style.overflowX, style.overflowY].every((axis) =>
          ["auto", "scroll", "hidden"].includes(axis),
        )
      )
        return false;
    } else if (style.overflowX !== "visible" || style.overflowY !== "visible") return false;
    for (const side of ["top", "right", "bottom", "left"]) {
      const inset = style.getPropertyValue(`scroll-${target ? "margin" : "padding"}-${side}`);
      if (inset && inset !== "auto" && inset !== "0px") return false;
    }
  }
  const { scrollLeft, scrollTop } = element;
  if (scrollLeft === offset.left && scrollTop === offset.top) return true;
  element.scrollTo({ left: offset.left, top: offset.top, behavior: "instant" });
  if (element.scrollLeft === offset.left && element.scrollTop === offset.top) return true;
  // A browser can round fractional offsets. Never keep just one successful axis.
  element.scrollTo({ left: scrollLeft, top: scrollTop, behavior: "instant" });
  return false;
}
