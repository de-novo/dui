// The reference CSS of the image values of a float area (`shape-outside: <image>`), written
// from the cells' own image values and not by the adapter.
import type { Json } from "../cells.js";

/** A stop at a percentage, the only stop position the cells' gradients use. */
function stopsCss(stops: Json[]): string | undefined {
  const out: string[] = [];
  for (const stop of stops) {
    if (stop.start?.unit !== "percent" || stop.end || stop.hint) return undefined;
    out.push(`${stop.color} ${stop.start.value}%`);
  }
  return out.join(", ");
}

const at = (center: Json) => `at ${center.x.alignment * 100}% ${center.y.alignment * 100}%`;
const kebab = (word: string) => word.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);

/** The CSS image of an image value, or `undefined` for a form the cells do not use. */
export function imageShapeCss(input: Json): string | undefined {
  const paint = input.paint ?? {};
  const stops = paint.stops ? stopsCss(paint.stops) : undefined;
  switch (paint.kind) {
    case "linearGradient":
      return stops && `linear-gradient(${paint.angle}deg, ${stops})`;
    case "radialGradient":
      return (
        stops &&
        `radial-gradient(${paint.shape} ${kebab(paint.extent)} ${at(paint.center)}, ${stops})`
      );
    case "conicGradient":
      return stops && `conic-gradient(from ${paint.fromAngle}deg ${at(paint.center)}, ${stops})`;
    case "image":
      // The check stages the cell pictures in `assets`, beside the folder of the page.
      return paint.reference?.kind === "asset"
        ? `url("../assets/${paint.reference.asset}")`
        : undefined;
    default:
      return undefined;
  }
}
