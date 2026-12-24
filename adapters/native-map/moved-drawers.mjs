// The navigation drawers of Compose while the finger has them: the sheet stands its offset away
// from its open place, in pixels of the screen, and the scrim is as far from its whole color.
// `drawers` of rules/input/content has the names and the width of the sheet.
import { sixDecimals } from "./rounding.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const lastName = (name) => (typeof name === "string" ? name.split(".").at(-1) : undefined);
const px = (value) => ({ kind: "length", value: sixDecimals(value) + 0, unit: "px" });
const FULL = { kind: "length", value: 100, unit: "percent" };

/** The state as a drawer at rest has it. */
const resting = (state, { offset, value }, word) => {
  const { [offset]: _, ...others } = state.arguments;
  return { ...state, arguments: { ...others, ...(word && { [value]: word }) } };
};

/** The views in a box of their own with these declarations. */
const boxed = (type, declares, views) => ({ type, declares, children: [views].flat() });

/** What the drawer shows with this offset: its state, the share of the scrim and how far it is out. */
function placeOf(rules, node, state, density) {
  const offset = own(state?.arguments, rules.offset);
  if (!Number.isFinite(offset)) return { state };
  if (offset === 0) return { state: resting(state, rules, rules.open) };
  const name = lastName(node.type);
  if (offset > 0) return { state: resting(state, rules, rules.open), unknown: `The sheet of ${name} is past its open place, where it does not stay` };
  if (!density) return { state: resting(state, rules), unknown: `The sheet of ${name} is placed in pixels of the screen, and the surroundings do not include its density` };
  // Compose moves it by whole pixels.
  const away = -Math.round(offset) / density;
  if (away >= rules.width) return { state: resting(state, rules, rules.closed) };
  return { state: resting(state, rules, rules.open), away, share: 1 + offset / density / rules.width };
}

/** The drawer with its sheet where its state says. The page beside a sheet that can be dismissed
 * keeps its width, so its end leaves the screen. */
export function withMovedDrawer(rules, node, density) {
  const rule = own(rules?.views, lastName(node.type));
  if (!rule) return node;
  const given = node.arguments ?? {};
  const { state, away, share, unknown } = placeOf(rules, node, own(given, rules.state), density);
  const moved = { ...node, arguments: { ...given, ...(state && { [rules.state]: state }) }, ...(unknown && { unknown }) };
  const { sheet, page } = rule;
  if (page && given[page] !== undefined) moved.arguments[page] = boxed("drawer page", [["width", FULL], ["shrink", { kind: "number", value: 0 }]], given[page]);
  if (!away) return moved;
  if (given[sheet] !== undefined) moved.arguments[sheet] = boxed("drawer place", [["marginStart", px(-away)], ["shrink", { kind: "number", value: 0 }], ...(page ? [] : [["display", { kind: "keyword", value: "flex" }]])], given[sheet]);
  if (!page) moved.scrimShare = share;
  return moved;
}
