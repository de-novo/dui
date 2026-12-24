// A short form of a source-model tree for reading and comparing, and what differs between
// two of them, in the words of look-places.mjs.
import { isDeepStrictEqual } from "node:util";

/** A node as its text, or as its tag, control, content and what stays open. */
export function shortForm(node) {
  if (node.kind === "text") return node.parts.map((part) => part.value).join("");
  const byId = new Map((node.children ?? []).map((child) => [child.id, shortForm(child)]));
  const short = { tag: node.tag };
  if (node.control) {
    const { slots, ...control } = node.control;
    short.control = control;
    if (slots) short.slots = Object.fromEntries(Object.entries(slots).map(([slot, ids]) => [slot, ids.map((id) => byId.get(id))]));
    for (const id of Object.values(slots ?? {}).flat()) byId.delete(id);
  }
  if (node.symbol) short.symbol = node.symbol.glyph ? `${node.symbol.name} of ${node.symbol.glyph.families[0]}` : node.symbol.name;
  if (node.props?.src) short.image = node.props.src.value;
  if (node.style) short.style = Object.fromEntries(node.style.map(({ property, value }) => [property, value.value ?? value]));
  if (byId.size) short.content = [...byId.values()];
  if (node.unresolvedStyle) short.open = node.unresolvedStyle.map(({ reason }) => reason);
  return short;
}

const isText = (value) => typeof value === "string";
const listOf = (value) => (value === undefined ? [] : [value].flat());

function* ofControl(before, after) {
  for (const name of ["variant", "size"])
    // From one variant to another, a look that knows either one draws the change.
    if (before[name] !== after[name]) yield* [before[name], after[name]].filter(Boolean).map((value) => `${name} ${value}`);
  const states = [before, after].map((control) => new Set(control.state));
  for (const state of new Set([...states[0], ...states[1]])) if (states[0].has(state) !== states[1].has(state)) yield `state ${state}`;
  const numbers = [before, after].map((control) => control.numbers ?? {});
  for (const name of new Set(numbers.flatMap(Object.keys))) if (numbers[0][name] !== numbers[1][name]) yield `number ${name}`;
  const colors = [before, after].map((control) => control.colors ?? {});
  for (const name of new Set(colors.flatMap(Object.keys))) if (!isDeepStrictEqual(colors[0][name], colors[1][name])) yield `color ${name}`;
  if (before.scheme !== after.scheme) yield "scheme";
}

/** What `before` shows and `after` does not, or shows in another way: `[look, kind, place]`.
 * A difference outside a control has no look: the renderer draws it itself. */
export function* differences(before, after, holder = []) {
  if (isDeepStrictEqual(before, after)) return;
  if (isText(before) || isText(after) || before === undefined || after === undefined) {
    yield holder;
    return;
  }
  const own = before.control ? [before.control.look, before.control.kind] : [];
  if (before.control?.kind !== after.control?.kind || before.control?.look !== after.control?.look) {
    yield before.control ? [...own, "kind"] : holder;
    return;
  }
  if (before.control) for (const place of ofControl(before.control, after.control)) yield [...own, place];
  for (const field of ["symbol", "image", "style", "textSelection"]) if (!isDeepStrictEqual(before[field], after[field])) yield [];
  const slots = (short) => ({ ...short.slots, content: short.content });
  const [left, right] = [slots(before), slots(after)];
  for (const slot of new Set([...Object.keys(left), ...Object.keys(right)])) {
    const place = before.control ? [...own, `slot ${slot}`] : holder;
    const [old, now] = [listOf(left[slot]), listOf(right[slot])];
    if (old.length !== now.length) yield place;
    else for (const [index, item] of old.entries()) yield* differences(item, now[index], place);
  }
}

/** The reasons of a tree that something of it is not converted. */
export const openReasons = (short) =>
  isText(short) ? [] : [...(short.open ?? []), ...[...Object.values(short.slots ?? {}), short.content ?? []].flat().flatMap(openReasons)];
