// Children of an Android `CoordinatorLayout` that are anchored to another view of it.
//
// Facts: https://android.googlesource.com/platform/frameworks/support/+/refs/heads/androidx-main/coordinatorlayout/coordinatorlayout/src/main/java/androidx/coordinatorlayout/widget/CoordinatorLayout.java
// (Apache-2.0)
// - `layout_anchorGravity` names a point of the anchor, its start and top unless it says more.
// - `layout_gravity` says on which side of that point the view lies. Without it the view is
//   centered on the point; with it an axis it leaves out is before the point.
// - The view then stays inside the parent, its own margins away from the edges.
// - The anchor itself is placed by its gravity, at the start and top unless it says more.
//
// The bar below a page takes a floating button into itself, as `BottomAppBar.Behavior` does:
// the look of the bar then says where the button stands.
import { marginsOf } from "./relative-layout.mjs";

const PARENT = "androidx.coordinatorlayout.widget.CoordinatorLayout";
const LIBRARY = "com.google.android.material.";
const BAR = LIBRARY + "bottomappbar.BottomAppBar";
const BUTTONS = new Set(["FloatingActionButton", "ExtendedFloatingActionButton"].map((name) => `${LIBRARY}floatingactionbutton.${name}`));
const DECLARED = "http://schemas.android.com/apk/res-auto ";
const NAME = /^@\+?(?:[\w.]+:)?id\/([\w.]+)$/;
const nameOf = (raw) => raw?.match(NAME)?.[1];
/// Below the rules that keep the view in its parent, above how it hugs its content.
const WISH = 500;

const UNKNOWN = "Its place at the anchor needs the text direction, and margins in dp";

const AXES = [
  { near: "left", far: "right", center: "center-x", middle: "center_horizontal", fills: "layout_width" },
  { near: "top", far: "bottom", center: "center-y", middle: "center_vertical", fills: "layout_height" },
];

/// The words of a gravity as the sides of one axis: `near`, `far` or `center`.
function sideOf(gravity, axis, direction) {
  const words = new Set((gravity ?? "").split("|"));
  if (axis.near === "left")
    for (const [word, near] of [["start", "ltr"], ["end", "rtl"]])
      if (words.has(word)) return direction === near ? "near" : ["ltr", "rtl"].includes(direction) ? "far" : undefined;
  if (words.has(axis.near)) return "near";
  if (words.has(axis.far)) return "far";
  return words.has("center") || words.has(axis.middle) ? "center" : null;
}

const plus = (base, amount) => (amount ? `${base} ${amount < 0 ? "-" : "+"} ${Math.abs(amount)}` : base);
const inside = (axis, margins, [near, far] = [">=", "<="]) => [
  `${axis.near} ${near} ${plus("parent." + axis.near, margins[axis.near])}`,
  `${axis.far} ${far} ${plus("parent." + axis.far, -margins[axis.far])}`,
];

/// Where the anchored view stands along one axis.
function beside(axis, { point, own, id, margins }) {
  const at = `#${id}.${point === "center" ? axis.center : axis[point]} @${WISH}`;
  // A side of the view is the opposite edge of the view: one before the point ends at it.
  const edge = { near: axis.far, far: axis.near, center: axis.center }[own];
  return [`${edge} = ${at}`, ...inside(axis, margins)];
}

/// Where a view without an anchor stands along one axis.
function alone(axis, { side, fills, margins }) {
  const [near, far] = inside(axis, margins, ["=", "="]);
  if (fills) return [near, far];
  if (side !== "center") return [side === "near" ? near : far];
  return [`${axis.center} = ${plus("parent." + axis.center, (margins[axis.near] - margins[axis.far]) / 2)}`];
}

const known = (list) => (list.some((rule) => /NaN|undefined/.test(String(rule))) ? undefined : list.join(", "));
const first = (direction, axis) => (axis.near === "left" && direction === "rtl" ? "far" : "near");

/**
 * What the anchors of a layout file say about its elements, by index: `constraints` as
 * `{ from, text }`, or `{ from, reason }` for a place that is not known, and `inBar` as the index of the bar that takes a floating button in.
 * `types` are the classes of the elements.
 */
export function anchoredViews(elements, directions, types) {
  const [constraints, inBar] = [new Map(), new Map()];
  const reader = ({ facts }) => (name) => facts.findLast(({ path }) => path === "R.attr." + name);
  const place = (at, textOf) => {
    const { [at]: element } = elements;
    const read = reader(element);
    const margins = marginsOf(read, directions[element.parent]);
    const text = known(AXES.flatMap((axis) => textOf(axis, read, margins)));
    const from = read("layout_width")?.from;
    if (from) constraints.set(at, text ? { from, text } : { from, reason: UNKNOWN });
  };
  elements.forEach((element, at) => {
    const parent = elements[element.parent];
    const id = nameOf(element.attributes[DECLARED + "layout_anchor"]);
    if (parent?.tag !== PARENT || !id) return;
    const anchor = elements.findIndex((one) => one.parent === element.parent && nameOf(one.literals.id) === id);
    if (anchor < 0 || anchor === at) return;
    if (types[anchor] === BAR && BUTTONS.has(types[at])) return inBar.set(at, anchor);
    const direction = directions[element.parent];
    const towards = element.attributes[DECLARED + "layout_anchorGravity"];
    const gravity = element.literals.layout_gravity;
    place(at, (axis, _, margins) => {
      const side = (words, fallback) => {
        const found = sideOf(words, axis, direction);
        return found === null ? fallback : found;
      };
      const own = side(gravity, gravity ? "near" : "center");
      const point = side(towards, first(direction, axis));
      return own && point ? beside(axis, { point, own, id, margins }) : [undefined];
    });
    place(anchor, (axis, read, margins) => {
      const found = sideOf(elements[anchor].literals.layout_gravity, axis, direction);
      const fills = ["match_parent", "fill_parent"].includes(read(axis.fills)?.value);
      const side = found === null ? first(direction, axis) : found;
      return side ? alone(axis, { side, fills, margins }) : [undefined];
    });
  });
  return { constraints, inBar };
}
