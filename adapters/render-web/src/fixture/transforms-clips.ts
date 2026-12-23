// The reference CSS of transforms, clip shapes and replaced content.
import type { Json } from "../cells.js";
import { fillPositionCss } from "./fills.js";
import {
  type ReferenceCase,
  type View,
  lengthCss,
  push,
  pushKeyword,
  scalarCss,
} from "./values.js";

function transformCss(value: Json | undefined, view: View): string | undefined {
  if (!value || value.kind !== "transforms") return undefined;
  return [...(value.operations ?? [])]
    .reverse()
    .map((operation: Json) => {
      if (operation.translate) {
        return `translate(${lengthCss(operation.translate.x, view)}, ${lengthCss(operation.translate.y, view)})`;
      }
      if (operation.scale) return `scale(${operation.scale.x}, ${operation.scale.y})`;
      if (operation.rotate) return `rotate(${operation.rotate.degrees}deg)`;
      if (operation.rotate3d) {
        const { x, y, z, degrees } = operation.rotate3d;
        return `rotate3d(${x}, ${y}, ${z}, ${degrees}deg)`;
      }
      return "";
    })
    .filter(Boolean)
    .join(" ");
}

function clipBoxCss(box: string): string {
  return box.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
}

function clipCornersCss(corners: Json, view: View): string {
  const names = ["topLeft", "topRight", "bottomRight", "bottomLeft"];
  const horizontal = names.map((name) => lengthCss(corners[name]?.x ?? {}, view));
  const vertical = names.map((name) => lengthCss(corners[name]?.y ?? {}, view));
  return horizontal.join(" ") === vertical.join(" ")
    ? horizontal.join(" ")
    : `${horizontal.join(" ")} / ${vertical.join(" ")}`;
}

function clipRoundCss(round: Json | undefined, view: View): string {
  return round ? ` round ${clipCornersCss(round, view)}` : "";
}

function clipRadiusCss(radius: Json | string, view: View): string {
  if (typeof radius === "string")
    return radius.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
  return lengthCss(radius, view);
}

function clipCenterCss(center: Json, view: View): string {
  const axis = (value: Json | undefined) => {
    const alignment = Number(value?.alignment ?? 0) * 100;
    const offset = value?.offset ? lengthCss(value.offset, view) : undefined;
    if (!offset) return `${alignment}%`;
    if (alignment === 0) return offset;
    return `calc(${alignment}% + ${offset})`;
  };
  return `at ${axis(center.x)} ${axis(center.y)}`;
}

// The reference stage draws the neutral shape with the CSS basic-shape grammar it
// means, exactly what the adapter under test must reproduce through the model.
function clipShapeShapeCss(shape: Json, view: View): string | undefined {
  if (shape.inset) {
    const edges = [shape.inset.top, shape.inset.right, shape.inset.bottom, shape.inset.left]
      .map((edge: Json) => lengthCss(edge, view))
      .join(" ");
    return `inset(${edges}${clipRoundCss(shape.inset.round, view)})`;
  }
  if (shape.xywh) {
    const rect = shape.xywh;
    const parts = [rect.x, rect.y, rect.width, rect.height]
      .map((part: Json) => lengthCss(part, view))
      .join(" ");
    return `xywh(${parts}${clipRoundCss(rect.round, view)})`;
  }
  if (shape.rect) {
    const rect = shape.rect;
    const edge = (value: Json | string) =>
      typeof value === "string" ? value : lengthCss(value as Json, view);
    const parts = [rect.top, rect.right, rect.bottom, rect.left].map(edge).join(" ");
    return `rect(${parts}${clipRoundCss(rect.round, view)})`;
  }
  if (shape.circle) {
    const circle = shape.circle;
    const radius = circle.radius !== undefined ? clipRadiusCss(circle.radius, view) : "";
    const center = circle.center ? ` ${clipCenterCss(circle.center, view)}` : "";
    return `circle(${`${radius}${center}`.trim()})`;
  }
  if (shape.ellipse) {
    const ellipse = shape.ellipse;
    let radiusX = ellipse.radiusX !== undefined ? clipRadiusCss(ellipse.radiusX, view) : "";
    let radiusY = ellipse.radiusY !== undefined ? clipRadiusCss(ellipse.radiusY, view) : "";
    // One radial-size keyword sizes both axes in the source grammar; the CSS ellipse()
    // function accepts keywords only as a pair, so the single keyword serializes twice.
    if (radiusX && !radiusY && radiusX.includes("-side")) radiusY = radiusX;
    if (radiusY && !radiusX && radiusY.includes("-side")) radiusX = radiusY;
    const radii = [radiusX, radiusY].filter(Boolean).join(" ");
    const center = ellipse.center ? ` ${clipCenterCss(ellipse.center, view)}` : "";
    return `ellipse(${`${radii}${center}`.trim()})`;
  }
  if (shape.polygon) {
    const polygon = shape.polygon;
    const points = (polygon.points ?? [])
      .map((point: Json) => `${lengthCss(point.x, view)} ${lengthCss(point.y, view)}`)
      .join(", ");
    if (!points) return undefined;
    const prefix = [
      polygon.fillRule ? String(polygon.fillRule) : undefined,
      polygon.round ? `round ${lengthCss(polygon.round, view)}` : undefined,
    ]
      .filter(Boolean)
      .join(" ");
    return `polygon(${prefix ? `${prefix}, ` : ""}${points})`;
  }
  if (typeof shape.box === "string") return clipBoxCss(shape.box);
  return undefined;
}

// Fixture cells carry exactly one clip; the reference never exercises the multi-shape
// intersection the adapter reports unsupported.
export function clipShapeCss(value: Json | undefined, view: View): string | undefined {
  if (!value || value.kind !== "clipShape") return undefined;
  const clip = (value.clips ?? [])[0];
  if (!clip) return undefined;
  const css = clipShapeShapeCss(clip.shape ?? {}, view);
  if (css === undefined) return undefined;
  if (typeof clip.shape?.box === "string") return css;
  const box = clip.referenceBox ? clipBoxCss(String(clip.referenceBox)) : undefined;
  return [css, box].filter(Boolean).join(" ");
}

/** Transforms, clip shapes and replaced content. Tells whether the property is one of them. */
export function transformShapeCss({
  property,
  value,
  view,
  allValues,
  css,
}: ReferenceCase): boolean {
  switch (property) {
    case "transform":
      push(css, "transform", transformCss(value, view));
      break;
    case "transformOriginX":
    case "transformOriginY": {
      const x =
        scalarCss(property === "transformOriginX" ? value : allValues.transformOriginX, view) ??
        "center";
      const y =
        scalarCss(property === "transformOriginY" ? value : allValues.transformOriginY, view) ??
        "center";
      push(css, "transform-origin", `${x} ${y}`);
      break;
    }
    case "clipShape":
      push(css, "clip-path", clipShapeCss(value, view));
      break;
    case "replacedContentFit":
      pushKeyword(css, "object-fit", value);
      break;
    case "replacedContentPosition":
      if (value.kind === "position") push(css, "object-position", fillPositionCss(value, view));
      break;
    default:
      return false;
  }
  return true;
}
