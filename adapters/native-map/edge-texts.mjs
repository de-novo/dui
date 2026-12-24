// Constraints between widgets, as the `edgeConstraint` text of the widget they place: the
// constraints and guides of a GTK constraint layout, and the anchors of a Qt Quick item.
//
// Facts: https://docs.gtk.org/gtk4/class.Constraint.html, class.ConstraintGuide.html and
// enum.ConstraintStrength.html; https://doc.qt.io/qt-6/qtquick-positioning-anchors.html
import { Missing } from "./missing-fact.mjs";
import { sixDecimals } from "./rounding.mjs";

const SIGNS = { eq: "=", le: "<=", ge: ">=" };
const ATTRIBUTES = new Set(["left", "right", "top", "bottom", "start", "end", "width", "height", "center-x", "center-y", "baseline"]);
/** The priority in the model of each named strength. Only their order matters. */
const PRIORITIES = { required: 1000, strong: 900, medium: 500, weak: 100 };
const STRENGTHS = { 1001001000: "required", 1000000000: "strong", 1000: "medium", 1: "weak" };
const NAME = /^[\w-]+$/;

/** A named value of an enumeration in lower case, without the name of the enumeration. */
const word = (value, prefix) => String(value).toLowerCase().replaceAll("_", "-").replace(prefix, "");
const nameOf = ({ path }) => path.split(".").at(-1);

/** The element that a constraint names: the layout itself is the parent of the others. */
function element(name, self) {
  if (name === undefined || name === null || name === "super" || name === "parent") return "parent";
  if (!NAME.test(String(name))) throw new Missing(`The facts do not include the name of the widget ${String(name)}`);
  return name === self ? "self" : `#${name}`;
}
const signed = (value) => (value === 0 ? "" : ` ${value < 0 ? "-" : "+"} ${sixDecimals(Math.abs(value))}`);

function strengthOf(value = "required") {
  const name = STRENGTHS[value] ?? word(value, "gtk-constraint-strength-");
  if (!(name in PRIORITIES)) throw new Missing(`The strength ${value} has no place among the named strengths`);
  return PRIORITIES[name] === 1000 ? "" : ` @${PRIORITIES[name]}`;
}

function attributeOf(value) {
  const name = word(value ?? "none", "gtk-constraint-attribute-");
  if (name !== "none" && !ATTRIBUTES.has(name)) throw new Missing(`${value} is no edge of a widget`);
  return name;
}

/** `left = #title.right * 2 + 8 @500` of the properties of one constraint. */
function constraintText(fields) {
  const attribute = attributeOf(fields["target-attribute"]);
  if (attribute === "none") throw new Missing("The constraint does not include the edge that it sets");
  const sign = SIGNS[word(fields.relation ?? "eq", "gtk-constraint-relation-")];
  if (!sign) throw new Missing(`${fields.relation} is no relation of a constraint`);
  const from = attributeOf(fields["source-attribute"]);
  const [factor, constant] = [fields.multiplier ?? 1, fields.constant ?? 0];
  const other = `${element(fields.source, fields.target)}.${from}${factor === 1 ? "" : ` * ${sixDecimals(factor)}`}${signed(constant)}`;
  return `${attribute} ${sign} ${from === "none" ? sixDecimals(constant) : other}${strengthOf(fields.strength)}`;
}

/** What the guide, a box that nothing draws, keeps to. */
function guideTexts(fields) {
  return ["width", "height"].flatMap((side) => [
    ...(fields[`min-${side}`] ? [`${side} >= ${fields[`min-${side}`]}`] : []),
    ...(fields[`max-${side}`] === undefined ? [] : [`${side} <= ${fields[`max-${side}`]}`]),
    ...(fields[`nat-${side}`] === undefined ? [] : [`${side} = ${fields[`nat-${side}`]}${strengthOf(fields.strength ?? "medium")}`]),
  ]);
}

/** The facts of each named object: the constraint or the guide that they belong to. */
function objects(read) {
  const found = new Map();
  for (const { path, on, value } of read) found.set(on, { ...found.get(on), [nameOf({ path })]: value?.value ?? value });
  return found;
}
const model = (fact, on, texts) => ({ ...fact, on, model: { property: "edgeConstraint", value: { kind: "keyword", value: JSON.stringify(texts.join(", ")) } } });

/** The places a Qt anchor line has in the model, and which way its margin moves the edge. */
const LINES = {
  left: ["left", "leftMargin", 1],
  right: ["right", "rightMargin", -1],
  top: ["top", "topMargin", 1],
  bottom: ["bottom", "bottomMargin", -1],
  horizontalCenter: ["center-x", "horizontalCenterOffset", 1],
  verticalCenter: ["center-y", "verticalCenterOffset", 1],
  baseline: ["baseline", "baselineOffset", 1],
};
const EDGES = ["left", "right", "top", "bottom"];

/** `#name.right` of an anchor line such as `name.right`. */
function lineOf(value, self) {
  const [, name, line] = /^(?:(.+)\.)?(\w+)$/.exec(typeof value === "string" ? value : "") ?? [];
  if (!(line in LINES) || !name) throw new Missing("The anchor does not name a line of another item, such as title.right");
  return `${element(name, self)}.${LINES[line][0]}`;
}

export const edgeRules = {
  /** The constraints of a layout, each on the widget whose edge it sets. */
  constraints({ read }) {
    const targets = new Map();
    for (const [, fields] of objects(read)) {
      if (fields.target === undefined) throw new Missing("The constraint does not include the widget that it places");
      targets.set(fields.target, [...(targets.get(fields.target) ?? []), constraintText(fields)]);
    }
    return { gives: [...targets].map(([target, texts]) => model(read[0], element(target) === "parent" ? undefined : target, texts)) };
  },

  /** The sizes of the guides of a layout. */
  guides({ read }) {
    return { gives: [...objects(read)].map(([guide, fields]) => model(read[0], guide, guideTexts(fields))) };
  },

  /** The anchors of an item, which tie its edges to lines of its parent or its siblings. */
  anchors({ read, near, take }) {
    const whole = read.findLast((fact) => nameOf(fact) === "anchors")?.value ?? {};
    const own = Object.fromEntries(read.filter((fact) => nameOf(fact) !== "anchors").map((fact) => [nameOf(fact), fact.value?.value ?? fact.value]));
    const given = { ...whole, ...own };
    const margin = (name) => {
      if (name in given) return given[name];
      const value = near(`anchors.${name}`);
      if (value !== undefined) take(`anchors.${name}`);
      return value;
    };
    const lines = { ...given };
    if (given.centerIn !== undefined)
      for (const line of ["horizontalCenter", "verticalCenter"]) lines[line] = `${given.centerIn}.${line}`;
    const texts = Object.entries(LINES).flatMap(([name, [edge, offset, way]]) => {
      if (lines[name] === undefined) return [];
      const distance = margin(offset) ?? (EDGES.includes(name) ? margin("margins") : undefined) ?? 0;
      return [`${edge} = ${lineOf(lines[name])}${signed(way * distance)}`];
    });
    if (!texts.length) throw new Missing("The facts do not include the line that the item is anchored to");
    return { gives: [model(read[0], read[0].on, texts)] };
  },
};
