// Pages that are swiped instead of chosen from a bar: a row of dots over the foot of the page says
// which one is shown. The `swiped` part of a rule names the argument with the style of the pages,
// the names of that style, and what the application says about the dots.
import { plan } from "./control-resolution.mjs";

const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** The name of a style and what it is made with: `.page`, or `.page(indexDisplayMode: .never)`. */
export function styleOf(value) {
  if (isNode(value)) return { name: value.name ?? lastName(value.type), given: value.arguments ?? {} };
  return { name: lastName(value), given: {} };
}

export const areSwiped = ({ swiped }, given) => Boolean(swiped) && swiped.names.includes(styleOf(given[swiped.by]).name);

/** The picture of an entry, which stands in place of a dot: `pictures` says which argument of the
 * class `type` the ones of the entry are. */
function pictureOf({ arguments: given = {}, children = [] }, rule) {
  const { type, pictures } = rule;
  const named = Object.keys(pictures).find((name) => given[name] !== undefined && !isNode(given[name]));
  if (named) return { type, arguments: { [pictures[named]]: given[named] } };
  const nodes = [...Object.values(given), ...children].flat().filter(isNode);
  return nodes.map((one) => (one.type === type ? one : pictureOf(one, rule))).find(Boolean);
}

/** The dots of the pages, with the one at `index` as the current one: none when the application
 * hides them, and one page has a dot only when it always wants them. */
export function dotsOf(entries, index, { swiped }, given) {
  const { dots, behind } = swiped;
  const mode = styleOf(given[swiped.by]).given[dots];
  const background = styleOf(given[behind.by]).given[behind.mode];
  const control = plan("dots", { mode, background, count: entries.length, index });
  if (!control) return [];
  const pictures = entries.map((entry) => pictureOf(entry, swiped)).map((one) => one && { ...one, declares: Object.entries(swiped.style) });
  return [{ control, ...(entries.length && pictures.every(Boolean) ? { content: pictures } : {}) }];
}
