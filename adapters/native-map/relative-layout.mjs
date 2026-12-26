// Children of an Android `RelativeLayout` that lie next to one another, as `edgeConstraint`.
//
// Facts: https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/widget/RelativeLayout.java
// (Apache-2.0)
// - A box beside another keeps the margin of both; a box aligned with an edge keeps its own.
// - A later rule replaces the edge an earlier one set, in the order beside, aligned, parent.
// - A baseline rule replaces every other vertical rule and reads no margin.
// - A pair of rules that names start or end replaces the pair that names left and right.
// - An axis without a rule is centered when asked, else starts at the start or top margin.
// - `match_parent` fills the room up to the parent's margins; other sizes stay inside them.
//
// The value of a fact is `{ id, margins }`: the name of the other child and the margins it
// has. Only the reader of a whole layout knows them (`siblingFacts`).

import { place } from "./placement.mjs";

const ANDROID = "Android/R.attr.";
const names = new Set(place("relativeNames", {}));
export const isSiblingRule = (name) => names.has(name);

const sides = ["left", "right", "start", "end", "top", "bottom"];
const margins = ["margin", "marginHorizontal", "marginVertical", "marginLeft", "marginRight", "marginStart", "marginEnd", "marginTop", "marginBottom"];
const attributes = [...margins, "width", "height", "centerHorizontal", "centerVertical", "centerInParent",
  "alignParentLeft", "alignParentRight", "alignParentTop", "alignParentBottom", "alignParentStart", "alignParentEnd"];

// The framework lookup supplies the last declaration of each named attribute.
// A present but unresolved margin must not be treated as an absent margin.
function observed(read, keys) {
  const facts = {};
  for (const key of keys) {
    const item = read("layout_" + key);
    if (item) facts[key] = { value: item.value, unit: item.unit };
  }
  return facts;
}

export function marginsOf(read, direction) {
  const values = place("margins", { direction, facts: observed(read, margins) });
  return Object.fromEntries(sides.map((side, i) => [side, values[i] ?? undefined]));
}

export function siblingConstraint(rules, read, direction) {
  return place("relative", { direction, rules, facts: observed(read, attributes) }) ?? undefined;
}

function siblingEdges(entries) {
  const rules = entries.map(({ fact, rule }) => ({ name: rule.part, ...fact.value }));
  if (rules.some(({ id, margins }) => typeof id !== "string" || !margins)) return;
  const { siblings, direction } = entries[0].fact;
  const text = siblingConstraint(rules, (name) => siblings(ANDROID + name, { own: true }), direction);
  return text && [{ property: "edgeConstraint", value: { kind: "keyword", value: `"${text}"` } }];
}
export const RELATIVE_GROUPS = {
  siblingEdges: [siblingEdges, "The other child of the layout, or a margin, is not known"],
};

const NAME = /^@\+?(?:[\w.]+:)?id\/([\w.]+)$/;
const nameOf = (raw) => raw?.match(NAME)?.[1];

// The facts of each element of a layout file, where a rule that names another child of the
// same `RelativeLayout` carries that child. The other children of such a layout get a
// constraint too (`constraints`, by index), since the layout places them all alike.
export function siblingFacts(elements, directions) {
  const facts = elements.map((element) => element.facts);
  const constraints = new Map();
  const reader = (element) => (name) => element.facts.findLast(({ path }) => path === "R.attr." + name);
  elements.forEach(({ tag }, parent) => {
    if (tag !== "RelativeLayout") return;
    const direction = directions[parent];
    const children = elements.map((_, at) => at).filter((at) => elements[at].parent === parent);
    const named = new Map(children.map((at) => [nameOf(elements[at].literals.id), at]));
    const ruled = (at) => elements[at].facts.some(({ path }) => isSiblingRule(path.slice(7)));
    if (!children.some(ruled)) return;
    for (const at of children) {
      if (!ruled(at)) {
        const text = siblingConstraint([], reader(elements[at]), direction);
        const size = reader(elements[at])("layout_width");
        if (text && size) constraints.set(at, { from: size.from, text });
        continue;
      }
      facts[at] = elements[at].facts.map((fact) => {
        const name = fact.path.slice(7);
        const id = isSiblingRule(name) ? nameOf(elements[at].literals[name]) : undefined;
        const other = named.get(id);
        // A child that is gone hands its rule on to the child it is itself placed by.
        if (id === undefined || other === undefined || elements[other].literals.visibility === "gone") return fact;
        return { ...fact, value: { id, margins: marginsOf(reader(elements[other]), direction) } };
      });
    }
  });
  return { facts, constraints };
}
