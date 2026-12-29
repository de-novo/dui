// Screen and selection facts are read in dependency order. Rust decides
// whether the toolbar fits at its first anchor and which edges constrain it.
import { display, placed } from "./observations.mts";
import { numberOf } from "./scroll-facts.mts";

const sizeOf = (value, name) => ({ width: numberOf(value?.width, name), height: numberOf(value?.height, name) });
const edge = (value, name) => numberOf(value?.[name] ?? 0, name);
const point = (value) => value && typeof value === "object" ? { x: value.dx ?? value.x, y: value.dy ?? value.y } : undefined;

function anchorsOf(given) {
  const both = given("anchors");
  if (both) return [both.primaryAnchor, both.secondaryAnchor ?? both.primaryAnchor];
  const one = given("anchor");
  return one ? [one, one] : [given("anchorAbove"), given("anchorBelow")];
}

export const toolbarRules = {
  selectionToolbar({ rule, around, like, given }) {
    const area = sizeOf(around(rule.area, "the size of the area for the toolbar"), rule.area);
    const safe = rule.padding ? around(rule.padding, "the safe area of the screen") : undefined;
    const keyboard = rule.keyboard ? around(rule.keyboard, "the height of the keyboard") : undefined;
    const top = edge(safe, "top");
    const left = rule.arrow === undefined ? undefined : edge(safe, "left");
    const right = rule.arrow === undefined ? undefined : edge(safe, "right");
    const bottom = edge(keyboard, "bottom");
    const own = sizeOf(around(rule.toolbar, "the size of the toolbar"), rule.toolbar);
    const [first, second] = anchorsOf(given);
    const input = { rule, area, top, left, right, bottom, own, first: point(first) };
    const result = display("selectionToolbar", input);
    if (!result.needSecond) return placed(result, like);
    return placed(display("selectionToolbar", { ...input, second: point(second) ?? null }), like);
  },
};
