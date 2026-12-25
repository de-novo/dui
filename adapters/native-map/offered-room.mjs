// A SwiftUI sheet offers its content some room, and is as large as the content makes of it. Most
// views take the room they need; some take all they are offered, across (`wide`) or down (`high`).
// The rule `$offers` of the sheet lists those views, as they were measured in sheets on macOS.
const AXES = ["wide", "high"];
/** The word that a value names, such as `form` of `.form`. */
const wordOf = (value) => (typeof value === "string" ? value.split(".").at(-1) : undefined);
const isNode = (item) => item !== null && typeof item === "object";
/** SwiftUI has its views in two modules, and each of them is known by both names. */
const viewOf = (type = "") => type.replace(/^SwiftUI(Core)?\./, "");

/** The axes that the frames of a view set, or let grow without an end. */
function framed(facts = []) {
  const found = {};
  for (const { value } of facts) {
    if (!isNode(value)) continue;
    for (const [axis, size, most] of [["wide", "width", "maxWidth"], ["high", "height", "maxHeight"]]) {
      if (wordOf(value[most]) === "infinity") found[axis] = true;
      else if (value[size] !== undefined && value[size] !== null) found[axis] = false;
    }
  }
  return found;
}

/** The axes on which a view takes all the room it is offered. */
export function takenAxes(node, rules) {
  if (!isNode(node)) return new Set();
  const view = viewOf(node.type);
  const given = node.arguments ?? {};
  const inside = [given.content, node.children].flat(2).filter(isNode);
  // Only the view itself counts, not what lies over or behind it.
  const shown = node.type === "modified" ? inside.slice(0, 1) : inside;
  const own = AXES.filter((axis) => rules[axis].includes(view) || (rules.styled[view] && Object.entries(rules.styled[view]).every(([name, word]) => wordOf(given[name]) === word)));
  const along = rules.along[view];
  const deeper = along || rules.around.includes(view) || node.type === "modified" ? shown.flatMap((one) => (along && viewOf(one.type) === rules.spacer ? [along] : [...takenAxes(one, rules)])) : [];
  const set = framed(node.facts);
  return new Set(AXES.filter((axis) => set[axis] ?? (own.includes(axis) || deeper.includes(axis))));
}

/** What the sizing of a sheet says: the size it starts from (`word`), and the axes on which the
 * content is fitted, all of them for `fitted` alone. One that another sizing holds is its `self`. */
function sizingOf(value) {
  if (!isNode(value)) return { word: wordOf(value), fitted: wordOf(value) === "fitted" ? AXES : [] };
  const { self, horizontal, vertical } = value.arguments ?? {};
  const inner = self === undefined ? { word: wordOf(value.type?.split("(")[0]), fitted: [] } : sizingOf(self);
  const own = value.type?.includes(".fitted(") ? AXES.filter((axis) => (axis === "wide" ? horizontal : vertical) === true) : [];
  return { ...inner, fitted: [...inner.fitted, ...own] };
}

/** The numbers of a sheet with this content. An axis that is fitted to the content offers nothing. */
export function offeredRoom(content, rules, { sizing }) {
  const axes = content.length === 1 ? takenAxes(content[0], rules) : new Set();
  const { fitted } = sizingOf(sizing);
  return Object.fromEntries([...axes].filter((axis) => !fitted.includes(axis)).map((axis) => [axis, 1]));
}

export const sizingActions = {
  // The size that a sheet starts from: the number for each word that has one.
  startsAs(found, value, { rule }) {
    const { word } = sizingOf(value);
    if (!Object.hasOwn(rule.startsAs, word ?? "")) return false;
    if (rule.startsAs[word]) found.numbers[rule.startsAs[word]] = 1;
  },
};
