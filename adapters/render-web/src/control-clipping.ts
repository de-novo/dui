// A local geometry observation for --boxes-out. Do not infer a renderer
// defect or rewrite the layout. This function is embedded in the capture page.
export function controlClipping(element: Element) {
  if (!element.matches('button, input, select, textarea, a[href], [role="button"]')) return;
  const box = element.getBoundingClientRect();
  if (
    !box.width ||
    !box.height ||
    box.right <= 0 ||
    box.bottom <= 0 ||
    box.left >= innerWidth ||
    box.top >= innerHeight ||
    getComputedStyle(element).visibility !== "visible"
  )
    return;
  const edges = { left: 0, right: 0, top: 0, bottom: 0 };
  let node: Element | null = element;
  while (node && node !== document.body && node !== document.documentElement) {
    const style = getComputedStyle(node);
    // Out-of-flow descendants may escape intermediate clipping ancestors.
    if (
      style.position === "absolute" ||
      style.position === "fixed" ||
      style.opacity === "0" ||
      style.transform !== "none" ||
      style.rotate !== "none" ||
      style.scale !== "none" ||
      style.zoom !== "1"
    )
      return;
    if (node !== element && style.display !== "contents" && style.display !== "inline") {
      const bounds = node.getBoundingClientRect();
      if (
        style.overflowX === "hidden" ||
        (style.overflowX === "clip" && style.overflowClipMargin === "0px")
      ) {
        edges.left = Math.max(
          edges.left,
          bounds.left + parseFloat(style.borderLeftWidth) - box.left,
        );
        edges.right = Math.max(
          edges.right,
          box.right - bounds.right + parseFloat(style.borderRightWidth),
        );
      }
      if (
        style.overflowY === "hidden" ||
        (style.overflowY === "clip" && style.overflowClipMargin === "0px")
      ) {
        edges.top = Math.max(edges.top, bounds.top + parseFloat(style.borderTopWidth) - box.top);
        edges.bottom = Math.max(
          edges.bottom,
          box.bottom - bounds.bottom + parseFloat(style.borderBottomWidth),
        );
      }
    }
    node = node.parentElement;
  }
  if (edges.left + edges.right >= box.width || edges.top + edges.bottom >= box.height) return;
  if (Object.values(edges).some((value) => value > 0.5)) return edges;
}
