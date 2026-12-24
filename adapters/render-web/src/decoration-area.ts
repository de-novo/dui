/**
 * `decorationArea`, which CSS has no word for: a box paints its background, borders, round
 * corners, outline and shadows on a rectangle in place of its border box, and its content
 * keeps its layout, as an Android view on its way to another size (dui-layout
 * `decoration_area`). A rectangle of a negative size paints nothing.
 *
 * The renderer writes the rectangle as `data-dui-decoration-area`. This pass moves the box's
 * own paint onto a layer at that rectangle, under the content in the box's own stacking
 * context, and leaves the box its border widths without colour. The box becomes the layer's
 * containing block and a stacking context; one in which that changes where a descendant is
 * placed or painted, one that cuts its overflow at that edge, and a table or replaced box
 * are reported with `decorationArea` in `data-dui-unresolved`. An inline-level box has none.
 *
 * `clearDecorationLayers` takes the layers away before the passes that read the children run
 * again; `paintOnDecorationAreas` runs after every pass that sizes a box.
 *
 * The functions are serialized into the page, so they take everything they need as arguments.
 */
export function clearDecorationLayers(root: HTMLElement): void {
  for (const layer of root.querySelectorAll("[data-dui-decoration-layer]")) layer.remove();
}

type AreaPart = { px: number } | { share: number } | "auto";

/** The rectangle of a spec in a border box of `width` by `height`, as dui-layout has it. */
export function decorationRectangle(
  spec: { form: string; parts: AreaPart[] },
  width: number,
  height: number,
): { x: number; y: number; w: number; h: number } {
  const length = (part: AreaPart, basis: number, auto: number) =>
    part === "auto" ? auto : "px" in part ? part.px : part.share * basis;
  const [a, b, c, d] = spec.parts;
  if (spec.form === "xywh")
    return {
      x: length(a, width, 0),
      y: length(b, height, 0),
      w: length(c, width, 0),
      h: length(d, height, 0),
    };
  const [left, top] = [length(d, width, 0), length(a, height, 0)];
  if (spec.form === "inset")
    return {
      x: left,
      y: top,
      w: width - left - length(b, width, 0),
      h: height - top - length(c, height, 0),
    };
  return {
    x: left,
    y: top,
    w: Math.max(length(b, width, width), left) - left,
    h: Math.max(length(c, height, height), top) - top,
  };
}

/**
 * Whether the layer cannot be added without changing more than the box's own paint: a
 * table or replaced box, one that cuts its overflow, or one with a descendant
 * that a new containing block or stacking context would place or paint elsewhere.
 */
export function decorationBlocked(box: HTMLElement): boolean {
  const style = getComputedStyle(box);
  const replaced = ["IMG", "INPUT", "TEXTAREA", "SELECT", "VIDEO", "CANVAS", "IFRAME"];
  if (
    /table/.test(style.display) ||
    style.overflowX !== "visible" ||
    style.overflowY !== "visible" ||
    replaced.includes(box.tagName)
  )
    return true;
  return [...box.querySelectorAll<HTMLElement>("*")].some((inner) => {
    const own = getComputedStyle(inner);
    return (
      (style.position === "static" && own.position === "absolute") ||
      (own.position !== "static" && own.zIndex !== "auto")
    );
  });
}

export function paintOnDecorationAreas(root: HTMLElement): void {
  const report = (element: HTMLElement) => {
    const parts = (element.dataset.duiUnresolved ?? "").split(" ").filter(Boolean);
    if (!parts.includes("decorationArea")) parts.push("decorationArea");
    element.dataset.duiUnresolved = parts.join(" ");
  };
  // The computed properties of the box's own paint, which the layer takes over.
  const paint = [
    "background-color",
    "background-image",
    "background-size",
    "background-position",
    "background-repeat",
    "background-origin",
    "background-clip",
    "box-shadow",
    "outline-width",
    "outline-style",
    "outline-color",
    "outline-offset",
    ...["top", "right", "bottom", "left"].flatMap((side) =>
      ["width", "style", "color"].map((part) => `border-${side}-${part}`),
    ),
    ...["top-left", "top-right", "bottom-right", "bottom-left"].map(
      (corner) => `border-${corner}-radius`,
    ),
  ];
  for (const box of root.querySelectorAll<HTMLElement>("[data-dui-decoration-area]")) {
    // An inline-level box has no decoration area, and a box that is not drawn none.
    if (/^(inline|contents$|none$)/.test(getComputedStyle(box).display)) continue;
    if (decorationBlocked(box)) {
      report(box);
      continue;
    }
    const spec = JSON.parse(box.dataset.duiDecorationArea ?? "{}");
    const area = decorationRectangle(spec, box.offsetWidth, box.offsetHeight);
    const style = getComputedStyle(box);
    const layer = document.createElement("div");
    layer.setAttribute("data-dui-decoration-layer", "");
    for (const name of paint) layer.style.setProperty(name, style.getPropertyValue(name));
    Object.assign(layer.style, {
      position: "absolute",
      boxSizing: "border-box",
      left: `${area.x - Number.parseFloat(style.borderLeftWidth)}px`,
      top: `${area.y - Number.parseFloat(style.borderTopWidth)}px`,
      width: `${Math.max(area.w, 0)}px`,
      height: `${Math.max(area.h, 0)}px`,
      margin: "0",
      zIndex: "-1",
      pointerEvents: "none",
    });
    if (area.w <= 0 || area.h <= 0) layer.style.display = "none";
    if (style.position === "static") box.style.position = "relative";
    if (style.zIndex === "auto") box.style.zIndex = "0";
    for (const name of ["background", "box-shadow", "outline-style", "border-image"])
      box.style.setProperty(name, "none");
    box.style.setProperty("border-color", "transparent");
    box.prepend(layer);
  }
}
