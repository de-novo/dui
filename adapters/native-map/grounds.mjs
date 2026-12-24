// The view that lies behind a widget and fills its place: a view of the app, or its color.
import { aligned } from "./overlays.mjs";
import { tintColor } from "./row-labels.mjs";

const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";

/** A color as a view that fills its place. */
const filled = (color) => ({ type: "SwiftUICore.Color", declares: [["width", "100%"], ["height", "100%"], ["background", color]] });

/** The view behind a widget. `undefined` for one that is not understood. */
export function groundView(value) {
  if (isNode(value) && !tintColor(value)) return value;
  const color = tintColor(value);
  return color && filled(color);
}

export const groundActions = {
  // What lies behind the control, in its slot. `by` names the argument that says where a view that is
  // smaller than the control stands.
  ground(found, value, { rule, given }) {
    const view = groundView(value);
    const place = lastName(given[rule.by] ?? undefined);
    const shown = view && (place ? aligned([view], place) : view);
    if (!shown) return false;
    found.slots[rule.ground] = [shown];
  },
};
