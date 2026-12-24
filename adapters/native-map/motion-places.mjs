// Points of a node as shares of its size.
import { gap, isRecord } from "./motion-table.mjs";

const HORIZONTAL = { left: 0, center: 0.5, right: 1 };
const VERTICAL = { top: 0, center: 0.5, bottom: 1 };

/** A point of the node as shares of its size, from a name such as `topLeading`,
 * `BottomEnd` or `centerRight`, or from its two numbers. */
export function pointOf(value, rtl) {
  if (Array.isArray(value)) return value;
  if (isRecord(value)) {
    // `Alignment(x, y)` of Flutter counts from −1 to 1, and a directional one from the start.
    if (/^Alignment(Directional)?$/.test(value.type)) {
      const { x, start = 0, y } = value.arguments ?? {};
      const across = x ?? start * (rtl ? -1 : 1);
      return Number.isFinite(across) && Number.isFinite(y) ? [(across + 1) / 2, (y + 1) / 2] : gap("The point is not known");
    }
    const [x, y] = [value.x ?? value.pivotFractionX, value.y ?? value.pivotFractionY];
    // A bias alignment counts from −1 to 1.
    if ("horizontalBias" in value) return [(value.horizontalBias * (rtl ? -1 : 1) + 1) / 2, (value.verticalBias + 1) / 2];
    return Number.isFinite(x) && Number.isFinite(y) ? [x, y] : gap("The point is not known");
  }
  const name = String(value).replace(/^.*\./, "").toLowerCase();
  const physical = name.replace(/leading|start/, rtl ? "right" : "left").replace(/trailing|end/, rtl ? "left" : "right");
  const pick = (sides) => Object.entries(sides).find(([side]) => side !== "center" && physical.includes(side))?.[1] ?? sides.center;
  if (!/^(top|bottom|center|left|right|vertically|horizontally)+$/.test(physical)) gap("The point is not known", name);
  return [pick(HORIZONTAL), pick(VERTICAL)];
}
