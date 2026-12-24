import { boxPathCss, Json, lengthCss, RenderInput } from "./values.js";
import { fillAxisCss, pathDataCss } from "./fills.js";

/** Whether the viewer's distance follows the longer side of the box, which CSS cannot say. */
export function seenFromLongerSide(value: Json | undefined): boolean {
  return (value?.operations ?? []).some((one: Json) => one.perspective?.longerSides !== undefined);
}

export function transformCss(
  value: Json | undefined,
  input: Required<RenderInput>,
): string | undefined {
  if (!value || value.kind !== "transforms") return undefined;
  const operations = [...(value.operations ?? [])].reverse().map((operation: Json) => {
    const { translate, scale, rotate, skew, matrix, rotate3d, perspective, matrix3d } = operation;
    if (translate) {
      const axes = [translate.x, translate.y].map((axis) => lengthCss(axis, input)).join(", ");
      return translate.z
        ? `translate3d(${axes}, ${lengthCss(translate.z, input)})`
        : `translate(${axes})`;
    }
    if (scale)
      return scale.z === undefined
        ? `scale(${scale.x}, ${scale.y})`
        : `scale3d(${scale.x}, ${scale.y}, ${scale.z})`;
    if (rotate) return `rotate(${rotate.degrees}deg)`;
    if (skew) return `skew(${skew.x}deg, ${skew.y}deg)`;
    if (matrix)
      return `matrix(${[matrix.a, matrix.b, matrix.c, matrix.d, matrix.e, matrix.f].join(", ")})`;
    if (rotate3d)
      return `rotate3d(${rotate3d.x}, ${rotate3d.y}, ${rotate3d.z}, ${rotate3d.degrees}deg)`;
    if (perspective)
      return `perspective(${perspective.distance ? lengthCss(perspective.distance, input) : "none"})`;
    if (matrix3d) return `matrix3d(${matrix3d.join(", ")})`;
    return "";
  });
  return operations.filter(Boolean).join(" ") || undefined;
}

export function clipBoxCss(box: string): string {
  return box.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
}

export function clipLengthCss(length: Json, input: Required<RenderInput>): string {
  return lengthCss(length, input);
}

export function clipCornersCss(corners: Json, input: Required<RenderInput>): string {
  const names = ["topLeft", "topRight", "bottomRight", "bottomLeft"] as const;
  const horizontal = names.map((name) => clipLengthCss(corners[name]?.x ?? {}, input));
  const vertical = names.map((name) => clipLengthCss(corners[name]?.y ?? {}, input));
  return horizontal.join(" ") === vertical.join(" ")
    ? horizontal.join(" ")
    : `${horizontal.join(" ")} / ${vertical.join(" ")}`;
}

export function clipRoundCss(round: Json | undefined, input: Required<RenderInput>): string {
  return round ? ` round ${clipCornersCss(round, input)}` : "";
}

export function clipRadiusCss(radius: unknown, input: Required<RenderInput>): string | undefined {
  if (typeof radius === "string") return radius.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
  if (radius && typeof radius === "object" && ("unit" in radius || "sum" in radius))
    return clipLengthCss(radius as Json, input);
  return undefined;
}

export function clipCenterCss(center: Json, input: Required<RenderInput>): string {
  return `at ${fillAxisCss(center.x, input)} ${fillAxisCss(center.y, input)}`;
}

// Serialize one neutral clip shape back to the CSS basic-shape grammar it means
// (CSS Masking 1 §5.1). Percentages stay symbolic: the browser resolves them against
// the same reference box the model names, so no layout read is needed here.
export function clipShapeCss(shape: Json, input: Required<RenderInput>): string | undefined {
  if (shape.inset) {
    const inset = shape.inset;
    const edges = [inset.top, inset.right, inset.bottom, inset.left]
      .map((edge: Json) => clipLengthCss(edge, input))
      .join(" ");
    return `inset(${edges}${clipRoundCss(inset.round, input)})`;
  }
  if (shape.xywh) {
    const rect = shape.xywh;
    const parts = [rect.x, rect.y, rect.width, rect.height]
      .map((edge: Json) => clipLengthCss(edge, input))
      .join(" ");
    return `xywh(${parts}${clipRoundCss(rect.round, input)})`;
  }
  if (shape.rect) {
    const rect = shape.rect;
    const edge = (value: Json | string) =>
      typeof value === "string" ? value : clipLengthCss(value as Json, input);
    const parts = [rect.top, rect.right, rect.bottom, rect.left].map(edge).join(" ");
    return `rect(${parts}${clipRoundCss(rect.round, input)})`;
  }
  if (shape.circle) {
    const circle = shape.circle;
    const radius = circle.radius !== undefined ? clipRadiusCss(circle.radius, input) : undefined;
    if (circle.radius !== undefined && radius === undefined) return undefined;
    const center = circle.center ? ` ${clipCenterCss(circle.center, input)}` : "";
    return `circle(${`${radius ?? ""}${center}`.trim()})`;
  }
  if (shape.ellipse) {
    const ellipse = shape.ellipse;
    const radiusX =
      ellipse.radiusX !== undefined ? clipRadiusCss(ellipse.radiusX, input) : undefined;
    const radiusY =
      ellipse.radiusY !== undefined ? clipRadiusCss(ellipse.radiusY, input) : undefined;
    if (ellipse.radiusX !== undefined && radiusX === undefined) return undefined;
    if (ellipse.radiusY !== undefined && radiusY === undefined) return undefined;
    let radii: string | undefined;
    if (radiusX !== undefined && radiusY !== undefined) radii = `${radiusX} ${radiusY}`;
    // One radial-size keyword sizes both axes in the source grammar; the CSS ellipse()
    // function accepts keywords only as a pair, so the single keyword serializes twice.
    else if (radiusX !== undefined && radiusX.includes("-side")) radii = `${radiusX} ${radiusX}`;
    else if (radiusY !== undefined && radiusY.includes("-side")) radii = `${radiusY} ${radiusY}`;
    else if (radiusX !== undefined || radiusY !== undefined) return undefined;
    const center = ellipse.center ? ` ${clipCenterCss(ellipse.center, input)}` : "";
    return `ellipse(${`${radii ?? ""}${center}`.trim()})`;
  }
  if (shape.polygon) {
    const polygon = shape.polygon;
    const points = (polygon.points ?? [])
      .map((point: Json) => `${clipLengthCss(point.x, input)} ${clipLengthCss(point.y, input)}`)
      .join(", ");
    if (!points) return undefined;
    const prefix = [
      polygon.fillRule ? String(polygon.fillRule) : undefined,
      polygon.round ? `round ${clipLengthCss(polygon.round, input)}` : undefined,
    ]
      .filter(Boolean)
      .join(" ");
    return `polygon(${prefix ? `${prefix}, ` : ""}${points})`;
  }
  if (shape.path) {
    const rule = shape.path.fillRule ? `${shape.path.fillRule}, ` : "";
    return `path(${rule}"${pathDataCss(shape.path.segments ?? [])}")`;
  }
  if (shape.boxPath) return boxPathCss(shape.boxPath, (length) => clipLengthCss(length, input));
  if (shape.ray) {
    const { angle, size, contain, center } = shape.ray;
    const parts = [`${angle}deg`];
    if (size) parts.push(clipBoxCss(String(size)));
    if (contain) parts.push("contain");
    if (center) parts.push(clipCenterCss(center, input));
    return `ray(${parts.join(" ")})`;
  }
  if (typeof shape.box === "string") return clipBoxCss(shape.box);
  return undefined;
}
