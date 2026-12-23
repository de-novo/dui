/**
 * `topLayer: painted` and `topLayerScope: painted`, which CSS has no words for: a box keeps
 * its place in the layout and is painted at the end of its scope, ordered by its `zIndex`,
 * over the scope's content and below what follows it, outside the clips, opacity and effects
 * of the boxes between it and the scope. The scope is the nearest box with
 * `topLayerScope: painted`, which makes a stacking context, or else the document (source
 * model, `topLayer` and `topLayerScope`).
 *
 * The renderer marks such boxes with `data-dui-top-layer` and the scopes with
 * `data-dui-top-layer-scope`, and isolates the scopes. This pass raises a painted box over
 * everything else in the stacking context of its scope, which paints it at the scope's end.
 * A box between it and its scope that makes a stacking context or clips would keep it, and
 * a box whose insets would move it once positioned is not raised; both are reported with
 * `topLayer` in `data-dui-unresolved`.
 *
 * The function is serialized into the page, so it takes everything it needs as arguments.
 */
export function raisePaintedTopLayers(root: HTMLElement): void {
  const report = (element: HTMLElement) => {
    const parts = (element.dataset.duiUnresolved ?? "").split(" ").filter(Boolean);
    if (!parts.includes("topLayer")) parts.push("topLayer");
    element.dataset.duiUnresolved = parts.join(" ");
  };
  // Whether a box between a painted box and its scope paints it apart or cuts it.
  const holds = (box: HTMLElement) => {
    const own = getComputedStyle(box);
    const parent = box.parentElement ? getComputedStyle(box.parentElement).display : "";
    const effects = [own.transform, own.filter, own.backdropFilter, own.clipPath, own.maskImage];
    return (
      own.overflowX !== "visible" ||
      own.overflowY !== "visible" ||
      own.opacity !== "1" ||
      effects.some((effect) => effect !== "none") ||
      own.mixBlendMode !== "normal" ||
      own.isolation === "isolate" ||
      own.perspective !== "none" ||
      /paint|layout|strict|content/.test(own.contain) ||
      /opacity|transform|filter|perspective/.test(own.willChange) ||
      /fixed|sticky/.test(own.position) ||
      (own.zIndex !== "auto" && (own.position !== "static" || /flex|grid/.test(parent)))
    );
  };
  for (const box of root.querySelectorAll<HTMLElement>('[data-dui-top-layer="painted"]')) {
    const scope = box.parentElement?.closest<HTMLElement>("[data-dui-top-layer-scope]");
    const end = scope && root.contains(scope) ? scope : root;
    let held = false;
    let between = box.parentElement;
    for (; between && between !== end; between = between.parentElement) held ||= holds(between);
    const own = getComputedStyle(box);
    const insets = [own.top, own.right, own.bottom, own.left];
    const moves = own.position === "static" && insets.some((inset) => inset !== "auto");
    if (held || !between || moves) {
      report(box);
      continue;
    }
    if (own.position === "static") box.style.position = "relative";
    const order = own.zIndex === "auto" ? 0 : Number(own.zIndex);
    box.style.zIndex = String(2000000000 + Math.max(-1e8, Math.min(1e8, order)));
  }
}
