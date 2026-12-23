type Json = Record<string, any>;
type Issue = { property?: string; text: string; reason: string };

/**
 * `edgeCutout`: a round notch cut into one edge of a box (Material `BottomAppBar`'s cradle,
 * Flutter `BottomAppBar.notchMargin`), written as a CSS Borders 4 `border-shape` of lines and circular arcs (CSS Shapes 2 `shape()`).
 *
 * The cut is a circle of the cutout radius plus its margin, centred on the edge at the
 * cutout centre and moved the offset out of the box, with a fillet at each side tangent to
 * the edge inside the box and to the circle from outside. The notch stays on the straight
 * part of the edge between its corner radii; a fillet that does not fit shrinks, and a
 * notch that does not fit, reaches the opposite side or lies inside the box is reported.
 *
 * One `border-shape` is the middle of the border: a stroke of the border width centred on it
 * and a background filled up to it. So the shape is the outline moved in by half the border
 * width: the box and its corner radii shrink by it, the cut circle grows by it, the fillets
 * shrink by it, and the circle's centre stays where it is. The box's size comes from its
 * declared width and height, never from a dui layout result. Lengths resolve on the element
 * through `ownLength`, a percentage of the centre on the edge's length.
 *
 * The functions are serialized into the page, so they take everything they need as arguments.
 */
export function edgeCutout(
  element: HTMLElement,
  values: Record<string, Json | undefined>,
  unresolved: Issue[],
  ownLength: (value: Json) => number | undefined,
): void {
  const edge = values.edgeCutoutEdge?.kind === "keyword" ? String(values.edgeCutoutEdge.value) : "";
  if (!["top", "right", "bottom", "left"].includes(edge)) return;
  const report = (reason: string) =>
    unresolved.push({ property: "edgeCutoutEdge", text: `edgeCutoutEdge: ${edge}`, reason });
  // A length on the element; a percentage is of `basis`, and has none where it is absent.
  const resolve = (value: Json, basis?: number): number | undefined => {
    if (value.kind === "length" && value.unit === "percent")
      return basis === undefined ? undefined : (Number(value.value) * basis) / 100;
    if (value.kind === "length") return ownLength(value);
    if (value.kind !== "clamp") return undefined;
    // CSS Values 4 §10.2: clamp(MIN, VAL, MAX) is max(MIN, min(VAL, MAX)).
    // Its parts are lengths that do not repeat their kind.
    const [min, preferred, max] = [value.min, value.preferred, value.max].map((part: Json) =>
      resolve({ kind: "length", ...part }, basis),
    );
    if (min === undefined || preferred === undefined || max === undefined) return undefined;
    return Math.max(min, Math.min(preferred, max));
  };
  const pixels = (property: string, absent: number, basis?: number) => {
    const value = values[property];
    return value === undefined ? absent : resolve(value, basis);
  };
  const box = edgeCutoutBox(element, values, (value) => resolve(value));
  if (!box) {
    report(
      "only a box sized in pixels with one solid border, pixel padding and pixel radii is cut",
    );
    return;
  }
  const [rtl, rtr, rbr, rbl] = box.radii;
  const { width, height } = box;
  const across = edge === "top" || edge === "bottom";
  const length = across ? width : height;
  const depth = across ? height : width;
  const [start, end] = {
    top: [rtl, rtr],
    bottom: [rbl, rbr],
    left: [rtl, rbl],
    right: [rtr, rbr],
  }[edge as "top"];
  const center = pixels("edgeCutoutCenter", length / 2, length);
  const lengths = [
    pixels("edgeCutoutRadius", 0),
    pixels("edgeCutoutMargin", 0),
    pixels("edgeCutoutFilletRadius", 0),
    pixels("edgeCutoutOffset", 0),
  ];
  if (center === undefined || lengths.some((value) => value === undefined)) {
    report("a length that does not resolve on the element is not cut");
    return;
  }
  const [cut, margin, wanted, offset] = lengths as number[];
  const r = Math.max(cut, 0) + Math.max(margin, 0);
  if (r <= 0 || offset >= r) return;
  if (offset <= -r) {
    report("the cutout circle lies inside the box and does not meet its edge");
    return;
  }
  if (r - offset >= depth) {
    report("the cutout reaches the opposite side of the box");
    return;
  }
  const room = Math.min(center - start, length - end - center);
  const half = (f: number) => Math.sqrt(Math.max((r - offset) * (r + offset + 2 * f), 0));
  if (room <= 0 || half(0) > room) {
    report("the cutout is wider than the straight part of its edge");
    return;
  }
  const fillet = Math.max(
    Math.min(Math.max(wanted, 0), (room * room) / (r - offset) / 2 - (r + offset) / 2),
    0,
  );
  element.style.setProperty(
    "border-shape",
    edgeCutoutShape(edge, box, { center, r, fillet, offset }),
  );
}

/**
 * The border box of a box to cut, its one border width and its corner radii, shrunk where
 * they overlap; none for a box the cut is not written for. Serialized into the page.
 */
export function edgeCutoutBox(
  element: HTMLElement,
  values: Record<string, Json | undefined>,
  resolve: (value: Json) => number | undefined,
): { width: number; height: number; border: number; radii: number[] } | undefined {
  const style = element.style;
  const css = (text: string) =>
    /^-?[\d.]+px$/.test(text) ? parseFloat(text) : text === "" ? 0 : NaN;
  const sides = ["top", "right", "bottom", "left"];
  const borders = sides.map((side) => css(style.getPropertyValue(`border-${side}-width`)));
  const paddings = sides.map((side) => css(style.getPropertyValue(`padding-${side}`)));
  // The border box: `width` and `height` size the content box unless `boxSizing` says otherwise.
  const content = values.boxSizing?.kind === "keyword" && values.boxSizing.value === "border-box";
  const frame = (side: number, other: number) =>
    content ? 0 : borders[side] + borders[other] + paddings[side] + paddings[other];
  const declaredWidth = values.width === undefined ? NaN : resolve(values.width);
  const declaredHeight = values.height === undefined ? NaN : resolve(values.height);
  const width = declaredWidth === undefined ? undefined : declaredWidth + frame(1, 3);
  const height = declaredHeight === undefined ? undefined : declaredHeight + frame(0, 2);
  const solid = sides.every((side) =>
    ["", "solid", "none", "hidden"].includes(style.getPropertyValue(`border-${side}-style`)),
  );
  const radius = (corner: string) => css(style.getPropertyValue(`border-${corner}-radius`));
  const corners = ["top-left", "top-right", "bottom-right", "bottom-left"].map(radius);
  if (
    width === undefined ||
    height === undefined ||
    !Number.isFinite(width) ||
    !Number.isFinite(height) ||
    !paddings.every(Number.isFinite) ||
    !borders.every((border) => border === borders[0]) ||
    !solid ||
    !corners.every(Number.isFinite)
  )
    return undefined;
  // CSS Backgrounds 3 §5.5: radii that overlap on a side all shrink by one factor.
  const [tl, tr, br, bl] = corners;
  const factor = Math.min(
    1,
    ...[
      [tl + tr, width],
      [bl + br, width],
      [tl + bl, height],
      [tr + br, height],
    ].map(([sum, side]) => (sum > 0 ? side / sum : 1)),
  );
  const radii = corners.map((corner) => corner * factor);
  return { width, height, border: borders[0], radii };
}

/**
 * The `shape()` of the middle of the border of `box` with the notch cut into `edge`: lines
 * and arcs clockwise round the outline. Serialized into the page.
 */
export function edgeCutoutShape(
  edge: string,
  box: { width: number; height: number; border: number; radii: number[] },
  notch: { center: number; r: number; fillet: number; offset: number },
): string {
  // The middle of the border, in the coordinates of the box inset by half the border.
  const { width, height } = box;
  const [rtl, rtr, rbr, rbl] = box.radii;
  const w = box.border / 2;
  const { center, r, offset } = notch;
  const fillet = notch.fillet;
  const [mw, mh] = [width - 2 * w, height - 2 * w];
  const [c, mr, mf, mo] = [center - w, r + w, Math.max(fillet - w, 0), offset + w];
  const d = Math.sqrt(Math.max((mr + mf) ** 2 - (mf + mo) ** 2, 0));
  // Where a fillet touches the cut circle: on the line between their centres.
  const k = mr / (mr + mf);
  const [ta, tb] = [d * k, (mf + mo) * k - mo];
  type Step = { to: number[]; radius?: number; sweep?: "cw" | "ccw" };
  // The notch as (along, depth) steps from the start of the edge to its end. The cut circle
  // is drawn in two halves through its deepest point, so that each arc is under a half turn.
  const cut: Step[] = [
    { to: [c - d, 0] },
    ...(mf > 0 ? [{ to: [c - ta, tb], radius: mf, sweep: "cw" as const }] : []),
    { to: [c, mr - mo], radius: mr, sweep: "ccw" },
    { to: [c + ta, tb], radius: mr, sweep: "ccw" },
    ...(mf > 0 ? [{ to: [c + d, 0], radius: mf, sweep: "cw" as const }] : []),
  ];
  const place = ([a, b]: number[]) =>
    ({ top: [a, b], bottom: [a, mh - b], left: [b, a], right: [mw - b, a] })[edge as "top"];
  // The bottom and left edges run backwards round the outline and are mirrored: the two
  // turn each arc round twice, so every arc keeps its sense.
  const backwards = (steps: Step[]): Step[] =>
    steps
      .map((step, at) => ({
        ...steps[steps.length - 1 - at],
        to: steps[steps.length - 2 - at]?.to ?? [],
      }))
      .slice(0, -1);
  const along = (side: string): Step[] => {
    if (edge !== side) return [];
    const placed = (steps: Step[]) => steps.map((step) => ({ ...step, to: place(step.to) }));
    if (side === "top" || side === "right") return placed(cut);
    const end = cut[cut.length - 1].to;
    return placed([{ to: end }, ...backwards(cut)]);
  };
  const inner = (corner: number) => Math.max(corner - w, 0);
  const [qtl, qtr, qbr, qbl] = [rtl, rtr, rbr, rbl].map(inner);
  const corner = (from: number[], to: number[], radius: number): Step[] =>
    radius > 0 ? [{ to: from }, { to, radius, sweep: "cw" }] : [{ to: from }];
  const steps = [
    ...corner([0, qtl], [qtl, 0], qtl),
    ...along("top"),
    ...corner([mw - qtr, 0], [mw, qtr], qtr),
    ...along("right"),
    ...corner([mw, mh - qbr], [mw - qbr, mh], qbr),
    ...along("bottom"),
    ...corner([qbl, mh], [0, mh - qbl], qbl),
    ...along("left"),
  ];
  // On a grid of 1/1024 px. Chrome's scan conversion snaps edges to a finer grid of its
  // own, so the pixels of a curve jump, by up to 49 of 255 levels, when one of its points
  // moves across a snap by any amount, even 0.00001 px; two computations of the same point
  // that round alike draw alike. The grid moves no point by more than 0.0005 px.
  const number = (value: number) => `${Math.round(value * 1024) / 1024}px`;
  const at = ([x, y]: number[]) => `${number(x)} ${number(y)}`;
  const commands = steps.map((step, index) =>
    index === 0
      ? `from ${at(step.to)}`
      : step.radius === undefined
        ? `line to ${at(step.to)}`
        : `arc to ${at(step.to)} of ${number(step.radius)} ${step.sweep} small`,
  );
  return `shape(${[...commands, "close"].join(", ")})`;
}
