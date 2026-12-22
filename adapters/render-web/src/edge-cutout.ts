type Json = Record<string, any>;
type Issue = { property?: string; text: string; reason: string };

/**
 * `edgeCutout`: a round notch cut into one edge of a box (Material `BottomAppBar`'s cradle,
 * Flutter `BottomAppBar.notchMargin`), written as a CSS Borders 4 `border-shape` polygon.
 *
 * The cut is a circle of the cutout radius plus its margin, centred on the edge at the
 * cutout centre and moved the offset out of the box, with a fillet at each side tangent to
 * the edge inside the box and to the circle from outside. The notch stays on the straight
 * part of the edge between its corner radii; a fillet that does not fit shrinks, and a
 * notch that does not fit, reaches the opposite side or lies inside the box is reported.
 *
 * One `border-shape` is the middle of the border: a stroke of the border width centred on it
 * and a background filled up to it. So the polygon is the outline moved in by half the border
 * width: the box and its corner radii shrink by it, the cut circle grows by it, the fillets
 * shrink by it, and the circle's centre stays where it is. The box's size comes from its
 * declared pixel width and height, never from a dui layout result.
 *
 * The function is serialized into the page, so it takes everything it needs as arguments.
 */
export function edgeCutout(
  element: HTMLElement,
  values: Record<string, Json | undefined>,
  unresolved: Issue[],
): void {
  const edge = values.edgeCutoutEdge?.kind === "keyword" ? String(values.edgeCutoutEdge.value) : "";
  if (!["top", "right", "bottom", "left"].includes(edge)) return;
  const report = (reason: string) =>
    unresolved.push({ property: "edgeCutoutEdge", text: `edgeCutoutEdge: ${edge}`, reason });
  const style = element.style;
  const pixels = (property: string, absent: number, basis?: number) => {
    const value = values[property];
    if (value === undefined) return absent;
    if (value.kind !== "length") return undefined;
    if (value.unit === "px") return Number(value.value);
    if (value.unit === "percent" && basis !== undefined) return (Number(value.value) * basis) / 100;
    return undefined;
  };
  const css = (text: string) =>
    /^-?[\d.]+px$/.test(text) ? parseFloat(text) : text === "" ? 0 : NaN;
  const sides = ["top", "right", "bottom", "left"];
  const borders = sides.map((side) => css(style.getPropertyValue(`border-${side}-width`)));
  const paddings = sides.map((side) => css(style.getPropertyValue(`padding-${side}`)));
  // The border box: `width` and `height` size the content box unless `boxSizing` says otherwise.
  const content = values.boxSizing?.kind === "keyword" && values.boxSizing.value === "border-box";
  const frame = (side: number, other: number) =>
    content ? 0 : borders[side] + borders[other] + paddings[side] + paddings[other];
  const declaredWidth = pixels("width", NaN);
  const declaredHeight = pixels("height", NaN);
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
  ) {
    report(
      "only a box sized in pixels with one solid border, pixel padding and pixel radii is cut",
    );
    return;
  }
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
  const [rtl, rtr, rbr, rbl] = corners.map((corner) => corner * factor);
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
    report("only pixel lengths and a percentage centre are written");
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

  // The middle of the border, in the coordinates of the box inset by half the border.
  const w = borders[0] / 2;
  const [mw, mh] = [width - 2 * w, height - 2 * w];
  const [c, mr, mf, mo] = [center - w, r + w, Math.max(fillet - w, 0), offset + w];
  const d = Math.sqrt(Math.max((mr + mf) ** 2 - (mf + mo) ** 2, 0));
  const steps = 48;
  const arc = (cx: number, cy: number, radius: number, from: number, to: number) => {
    const count = Math.max(Math.ceil((Math.abs(to - from) / (Math.PI / 2)) * steps), 1);
    return Array.from({ length: count + 1 }, (_, step) => {
      const angle = from + ((to - from) * step) / count;
      return [cx + radius * Math.cos(angle), cy + radius * Math.sin(angle)];
    });
  };
  // The notch as (along, depth) pairs from the start of the edge to its end.
  const left: number[][] = [[c - d, 0]];
  if (mf > 0) left.push(...arc(c - d, mf, mf, -Math.PI / 2, Math.atan2(-(mo + mf), d)));
  let from = Math.atan2(mf + mo, -d);
  if (from < Math.PI / 2) from += 2 * Math.PI;
  left.push(...arc(c, -mo, mr, from, Math.PI / 2));
  const notch = [
    ...left,
    ...left
      .slice(0, -1)
      .reverse()
      .map(([a, b]) => [2 * c - a, b]),
  ];
  const place = ([a, b]: number[]) =>
    ({ top: [a, b], bottom: [a, mh - b], left: [b, a], right: [mw - b, a] })[edge as "top"];
  const inner = (corner: number) => Math.max(corner - w, 0);
  const [qtl, qtr, qbr, qbl] = [rtl, rtr, rbr, rbl].map(inner);
  const ring = (cx: number, cy: number, radius: number, from: number) =>
    radius > 0 ? arc(cx, cy, radius, from, from + Math.PI / 2) : [[cx, cy]];
  const along = (side: string, points: number[][]) => (edge === side ? points : []);
  const notched = notch.map(place);
  const points = [
    ...ring(qtl, qtl, qtl, Math.PI),
    ...along("top", notched),
    ...ring(mw - qtr, qtr, qtr, -Math.PI / 2),
    ...along("right", notched),
    ...ring(mw - qbr, mh - qbr, qbr, 0),
    ...along("bottom", [...notched].reverse()),
    ...ring(qbl, mh - qbl, qbl, Math.PI / 2),
    ...along("left", [...notched].reverse()),
  ];
  const at = (value: number) => `${Number(value.toFixed(3))}px`;
  style.setProperty(
    "border-shape",
    `polygon(${points.map(([x, y]) => `${at(x)} ${at(y)}`).join(", ")})`,
  );
}
