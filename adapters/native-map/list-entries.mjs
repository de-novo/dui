// What a setter says about one entry of a list that a widget holds, such as a segment that cannot
// be chosen or whose title is off its middle. The entry keeps that when it gets another content.
const isMarked = (entry) => Boolean(entry?.control);
const isMoved = (entry) => entry?.type === "moved";

/** The entry with a content in place of the one it has. */
export function replaced(entry, value) {
  if (isMarked(entry)) return { ...entry, content: [replaced(entry.content[0], value)] };
  return isMoved(entry) ? { ...entry, children: [value] } : value;
}

/** The list with an entry that is drawn as a part of its own, unless the setter says not to. */
export function marked(list, { mark, at, unless }, given) {
  const place = given[at];
  if (!(place in list) || typeof given[unless] !== "boolean") return;
  const entry = isMarked(list[place]) ? list[place].content[0] : list[place];
  return list.with(place, given[unless] ? entry : { control: mark, content: [entry] });
}

const dp = (value) => ({ value, unit: "dp" });
/// A box of its own around the content: a transform does not reach text in a line.
const movedBy = (x, y, content) => ({
  type: "moved",
  declares: [["display", "inline-block"], ["transform", { kind: "transforms", operations: [{ translate: { x: dp(x), y: dp(y) } }] }]],
  children: [content],
});

/** The list with an entry whose content is off its place by the size that the setter gives. */
export function moved(list, { moves, at }, given) {
  const { width: x, height: y } = given[moves] ?? {};
  const entry = list[given[at]];
  if (entry === undefined || ![x, y].every(Number.isFinite)) return;
  const change = (one) => {
    if (isMarked(one)) return { ...one, content: [change(one.content[0])] };
    const content = isMoved(one) ? one.children[0] : one;
    return x || y ? movedBy(x, y, content) : content;
  };
  return list.with(given[at], change(entry));
}
