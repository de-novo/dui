// Where the toolbar beside a text selection stands: at the anchor of the selection, inside the
// padding of the screen. The toolbar of a phone is centered on its anchor, above the selection
// when there is room for it; the menu of a desktop starts there. All stay in the area, which
// needs the size of the toolbar.
import { Missing } from "./missing-fact.mjs";
import { numberOf } from "./scroll-facts.mjs";

const dp = { unit: "dp" };
function pointOf(value, name) {
  if (!value || typeof value !== "object") throw new Missing(`The facts do not include the point ${name}`);
  return { x: numberOf(value.dx ?? value.x, name), y: numberOf(value.dy ?? value.y, name) };
}
const sizeOf = (value, name) => ({ width: numberOf(value?.width, name), height: numberOf(value?.height, name) });
const clamp = (value, low, high) => Math.min(Math.max(value, low), high);
const inside = (start, length, room) => Math.max(0, Math.min(start, room - length));

/** The anchor above the selection, and the one below it for when there is no room. */
function anchorsOf({ given }) {
  const both = given("anchors");
  if (both) return [both.primaryAnchor, both.secondaryAnchor ?? both.primaryAnchor];
  const one = given("anchor");
  return one ? [one, one] : [given("anchorAbove"), given("anchorBelow")];
}

/** The area for the toolbar inside the screen, with the edges it keeps free. */
function areaOf({ rule, around }) {
  const { width, height } = sizeOf(around(rule.area, "the size of the area for the toolbar"), rule.area);
  const { margin = 0 } = rule;
  const safe = rule.padding ? around(rule.padding, "the safe area of the screen") : undefined;
  const keyboard = rule.keyboard ? around(rule.keyboard, "the height of the keyboard") : undefined;
  const edge = (value, name) => numberOf(value?.[name] ?? 0, name);
  const top = edge(safe, "top") + margin;
  const sides = rule.arrow === undefined ? undefined : [rule.arrow + edge(safe, "left"), width - edge(safe, "right") - rule.arrow];
  return { left: margin, top, width: width - 2 * margin, height: height - top - margin - edge(keyboard, "bottom"), sides };
}

export const toolbarRules = {
  selectionToolbar(context) {
    const { rule, around, like } = context;
    const area = areaOf(context);
    const own = sizeOf(around(rule.toolbar, "the size of the toolbar"), rule.toolbar);
    const [first, second] = anchorsOf(context);
    const local = (value, name) => {
      const { x, y } = pointOf(value, name);
      return { x: (area.sides ? clamp(x, ...area.sides) : x) - area.left, y: y - area.top };
    };
    const gives = ({ x, y }) => ({ gives: [like(`${rule.gives}.left`, x + area.left, dp), like(`${rule.gives}.top`, y + area.top, dp)] });
    const above = local(first, "above the selection");
    const lifted = Math.min(above.y, area.height - own.height);
    if (rule.at === "corner") return gives({ x: Math.min(above.x, area.width - own.width), y: lifted });
    const centered = (x) => inside(x - own.width / 2, own.width, area.width);
    if (rule.at === "below") return gives({ x: centered(above.x), y: lifted });
    const { distance = { above: 0, below: 0 } } = rule;
    const end = above.y - distance.above;
    const fits = rule.bar === undefined ? end >= own.height : rule.bar <= end - distance.above;
    if (fits) return gives({ x: centered(above.x), y: Math.max(0, end - own.height) });
    const below = local(second, "below the selection");
    return gives({ x: centered(below.x), y: below.y + distance.below });
  },
};
