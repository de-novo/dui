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

const ANDROID = "Android/R.attr.";
const tidy = (n) => Number(n.toFixed(6)) + 0;
const OPPOSITE = { left: "right", right: "left", start: "end", end: "start", top: "bottom", bottom: "top" };
const FAR = new Set(["right", "end", "bottom"]);
const axisOf = (side) => (side === "top" || side === "bottom" ? "Vertical" : "Horizontal");

// Attribute to the edge of the box it places and the edge of the other child it reads.
const RULES = {
  layout_toLeftOf: ["right", "left"],
  layout_toRightOf: ["left", "right"],
  layout_toStartOf: ["end", "start"],
  layout_toEndOf: ["start", "end"],
  layout_above: ["bottom", "top"],
  layout_below: ["top", "bottom"],
  layout_alignLeft: ["left", "left"],
  layout_alignRight: ["right", "right"],
  layout_alignStart: ["start", "start"],
  layout_alignEnd: ["end", "end"],
  layout_alignTop: ["top", "top"],
  layout_alignBottom: ["bottom", "bottom"],
};
const BASELINE = "layout_alignBaseline";
export const isSiblingRule = (name) => name === BASELINE || Object.hasOwn(RULES, name);

const capital = (word) => word[0].toUpperCase() + word.slice(1);
const physical = (side, direction) =>
  side === "start" || side === "end"
    ? (side === "start") === (direction === "ltr")
      ? "left"
      : "right"
    : side;

// The margins of a view by side, in CSS pixels. `undefined` marks a side that is not known.
// `read(name)` returns the fact of an attribute.
export function marginsOf(read, direction) {
  const known = direction === "ltr" || direction === "rtl";
  const relative = read("layout_marginStart") || read("layout_marginEnd");
  const absolute = read("layout_marginLeft") || read("layout_marginRight");
  const margin = (side) => {
    let names = ["layout_margin", "layout_margin" + axisOf(side)];
    if (axisOf(side) === "Vertical") names.push("layout_margin" + capital(side));
    else if (known) {
      const place = physical(side, direction);
      const word = ["start", "end"].find((name) => physical(name, direction) === place);
      names.push("layout_margin" + capital(word), "layout_margin" + capital(place));
    } else names.push("layout_margin" + capital(side));
    const fact = names.map(read).find(Boolean);
    if (fact) return Number.isFinite(fact.value) && ["dp", undefined].includes(fact.unit) ? fact.value : undefined;
    // Without a direction, left and start may be the same side.
    if (!known && axisOf(side) === "Horizontal" && (side === "left" || side === "right" ? relative : absolute)) return;
    return 0;
  };
  return Object.fromEntries(Object.keys(OPPOSITE).map((side) => [side, margin(side)]));
}

const plus = (base, amount) =>
  amount === 0 ? base : `${base} ${amount < 0 ? "-" : "+"} ${tidy(Math.abs(amount))}`;
// Margins push a far edge back and a near edge on.
const moved = (side, base, amount) => plus(base, FAR.has(side) ? -amount : amount);

// The rules in effect, as edge to the text and margin that place it.
function edges(rules, own, direction) {
  const known = direction === "ltr" || direction === "rtl";
  const placed = {};
  for (const { name, id, margins } of rules) {
    const [side, other] = RULES[name];
    const beside = side !== other;
    const amount = own[side] + (beside ? margins[other] : 0);
    if (!Number.isFinite(amount)) return;
    const [to, of] = known ? [physical(side, direction), physical(other, direction)] : [side, other];
    placed[to] = moved(to, `#${id}.${of}`, amount);
  }
  return placed;
}

// Rules that name start or end replace those that name left and right, pair by pair.
const PAIRS = [
  [["layout_toStartOf", "layout_toEndOf"], ["layout_toLeftOf", "layout_toRightOf"]],
  [["layout_alignStart", "layout_alignEnd"], ["layout_alignLeft", "layout_alignRight"]],
];
function inEffect(rules) {
  const names = new Set(rules.map(({ name }) => name));
  const dropped = PAIRS.filter(([relative]) => relative.some((name) => names.has(name))).flatMap(([, absolute]) => absolute);
  const order = Object.keys(RULES);
  return rules
    .filter(({ name }) => !dropped.includes(name) && name !== BASELINE)
    .sort((a, b) => order.indexOf(a.name) - order.indexOf(b.name));
}

// Edges tied to the parent. They replace the edges tied to other children.
function parentEdges(placed, read, own, direction) {
  const known = direction === "ltr" || direction === "rtl";
  const on = (side) => read("layout_alignParent" + capital(side))?.value === true;
  const sides = ["top", "bottom", ...(on("start") || on("end") ? ["start", "end"] : ["left", "right"])];
  for (const side of sides) {
    if (!on(side)) continue;
    if (!Number.isFinite(own[side])) return false;
    const to = known ? physical(side, direction) : side;
    placed[to] = moved(to, "parent." + to, own[side]);
  }
  return true;
}

// What an axis still needs: a place when no rule gives one, and its room in the parent.
function complete(placed, axis, read, own, direction) {
  const known = direction === "ltr" || direction === "rtl";
  const words = axis === "Vertical" ? ["top", "bottom"] : known ? ["left", "right"] : ["start", "end"];
  const sides = axis === "Vertical" ? words : ["left", "right", "start", "end"];
  const set = sides.filter((side) => placed[side]);
  const size = read(axis === "Vertical" ? "layout_height" : "layout_width")?.value;
  const fills = size === "match_parent" || size === "fill_parent";
  const at = (side) => moved(side, "parent." + side, own[side]);
  if (set.length === 0) {
    const center = read("layout_center" + axis)?.value === true || read("layout_centerInParent")?.value === true;
    if (fills) return words.map((side) => `${side} = ${at(side)}`);
    if (center) return [axis === "Vertical" ? "center-y = parent.center-y" : "center-x = parent.center-x"];
    const first = axis === "Horizontal" && direction === "rtl" ? "right" : words[0];
    return [`${first} = ${at(first)}`];
  }
  if (set.length > 1) return [];
  const free = OPPOSITE[set[0]];
  if (fills) return [`${free} = ${at(free)}`];
  return size === "wrap_content" ? [`${free} ${FAR.has(free) ? "<=" : ">="} ${at(free)}`] : [];
}

/** The `edgeConstraint` text of a child with `rules` `[{ name, id, margins }]`, if it is known. */
export function siblingConstraint(rules, read, direction) {
  const own = marginsOf(read, direction);
  const placed = edges(inEffect(rules), own, direction);
  if (!placed || !parentEdges(placed, read, own, direction)) return;
  const text = [];
  const baseline = rules.find(({ name }) => name === BASELINE);
  if (baseline) {
    delete placed.top;
    delete placed.bottom;
  }
  for (const [side, value] of Object.entries(placed)) text.push(`${side} = ${value}`);
  text.push(...complete(placed, "Horizontal", read, own, direction));
  if (baseline) text.push(`baseline = #${baseline.id}.baseline`);
  else text.push(...complete(placed, "Vertical", read, own, direction));
  const list = text.join(", ");
  return /NaN|undefined/.test(list) ? undefined : list;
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
