type Json = Record<string, any>;

/**
 * One gradient paint as CSS. `length` and `center` write the caller's lengths and positions.
 * The function is serialized into the page together with its callers, so it takes everything
 * it needs as arguments.
 */
export function gradientCss(
  paint: Json,
  length: (value: Json) => string,
  center: (value: Json | undefined) => string,
): string | undefined {
  const kebab = (value: unknown) => String(value).replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
  // Spaces whose CSS spelling is not plain kebab case.
  const spaces: Record<string, string> = { displayP3: "display-p3" };
  const stops = ((paint.stops ?? []) as Json[])
    .flatMap((stop) => [
      [stop.color, ...[stop.start, stop.end].filter(Boolean).map(length)].join(" "),
      ...(stop.hint ? [length(stop.hint)] : []),
    ])
    .join(", ");
  const interpolation = paint.interpolation as Json | undefined;
  const space = interpolation
    ? ` in ${spaces[interpolation.space] ?? kebab(interpolation.space)}${interpolation.hue ? ` ${interpolation.hue} hue` : ""}`
    : "";
  const prefix = paint.repeating ? "repeating-" : "";
  switch (paint.kind) {
    case "linearGradient": {
      const line = paint.corner
        ? `to ${kebab(paint.corner).replace("-", " ")}`
        : `${paint.angle}deg`;
      return `${prefix}linear-gradient(${line}${space}, ${stops})`;
    }
    case "radialGradient": {
      const shape = String(paint.shape ?? "ellipse");
      const size = paint.radius
        ? shape === "circle"
          ? length(paint.radius.x)
          : `${length(paint.radius.x)} ${length(paint.radius.y)}`
        : kebab(paint.extent ?? "farthestCorner");
      return `${prefix}radial-gradient(${shape} ${size} at ${center(paint.center)}${space}, ${stops})`;
    }
    case "conicGradient":
      return `${prefix}conic-gradient(from ${paint.fromAngle ?? 0}deg at ${center(paint.center)}${space}, ${stops})`;
    default:
      return undefined;
  }
}
