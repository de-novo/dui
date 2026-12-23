/**
 * `minInteractiveSize`, which CSS has no word for: a control takes part in its parent's layout
 * with a frame of at least that width and height and is drawn centered in it at its own size,
 * as Flutter's `_InputPadding` and Compose's `minimumInteractiveComponentSize` lay it out
 * (dui-layout `interactive_area`). The frame takes the control's margins, its flex and grid
 * placement, and a percentage size; a block in flow is stretched across it, and a fixed size
 * across the parent's lines makes the frame as large as the larger of the two.
 *
 * The renderer writes the size in px as `data-dui-min-interactive-size`. This pass puts each
 * such element in a flex box that is the frame, and gives the element's outer placement to
 * it. An absolutely positioned or fixed box is reported with `minInteractiveSize` in
 * `data-dui-unresolved`.
 *
 * `clearInteractiveFrames` takes the frames away before the style passes run again;
 * `frameInteractiveAreas` runs before every pass that measures a box.
 *
 * The functions are serialized into the page, so they take everything they need as arguments.
 */
export function clearInteractiveFrames(root: HTMLElement): void {
  for (const frame of root.querySelectorAll("[data-dui-interactive-frame]"))
    frame.replaceWith(...frame.childNodes);
}

export function frameInteractiveAreas(root: HTMLElement): void {
  const report = (element: HTMLElement) => {
    const parts = (element.dataset.duiUnresolved ?? "").split(" ").filter(Boolean);
    if (!parts.includes("minInteractiveSize")) parts.push("minInteractiveSize");
    element.dataset.duiUnresolved = parts.join(" ");
  };
  for (const element of root.querySelectorAll<HTMLElement>("[data-dui-min-interactive-size]")) {
    const size = Number(element.dataset.duiMinInteractiveSize);
    const parent = element.parentElement;
    const own = getComputedStyle(element);
    if (!(size > 0) || !parent || own.display === "none" || own.display === "contents") continue;
    if (/absolute|fixed/.test(own.position)) {
      report(element);
      continue;
    }
    const around = getComputedStyle(parent);
    const flex = /^(inline-)?flex$/.test(around.display);
    const row = flex && around.flexDirection.startsWith("row");
    const flow = !flex && !/^(inline-)?grid$/.test(around.display);
    const frame = document.createElement("div");
    frame.setAttribute("data-dui-interactive-frame", "");
    const outer = frame.style;
    Object.assign(outer, {
      display: "flex",
      flexDirection: row ? "row" : "column",
      justifyContent: "center",
      alignItems: "center",
      minWidth: `${size}px`,
      minHeight: `${size}px`,
      margin: own.margin,
      flexGrow: own.flexGrow,
      flexShrink: own.flexShrink,
      flexBasis: own.flexBasis,
      alignSelf: flow ? "auto" : own.alignSelf,
      justifySelf: own.justifySelf,
      gridRow: own.gridRow,
      gridColumn: own.gridColumn,
    });
    const inner = element.style;
    const stretched = own.alignSelf === "stretch" || flow;
    inner.margin = "0";
    inner.flexBasis = "auto";
    inner.justifySelf = "auto";
    inner.gridRow = "auto";
    inner.gridColumn = "auto";
    inner.alignSelf = stretched ? "stretch" : "auto";
    // A percentage size is the frame's, and the control fills it.
    for (const side of ["width", "height"] as const) {
      if (!inner[side].endsWith("%")) continue;
      outer[side] = inner[side];
      inner[side] = "100%";
    }
    // A fixed size across the parent's lines is not stretched, and neither is the frame.
    const across = row ? "height" : "width";
    if (inner[across].endsWith("px"))
      outer[across] = `${Math.max(Number.parseFloat(inner[across]), size)}px`;
    element.replaceWith(frame);
    frame.append(element);
  }
}
