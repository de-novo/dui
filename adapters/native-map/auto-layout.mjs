// Auto Layout constraints between views, as `edgeConstraint`.
//
// Facts: the UIKit and AppKit reference of `NSLayoutConstraint`, `NSLayoutAnchor` and
// `NSLayoutDimension`.
// - `item1.attribute1 = multiplier × item2.attribute2 + constant`, or `≤` and `≥`.
// - A constraint belongs to no view: one that names this view second says the same of it.
// - A guide of a view is its box less the insets the guide has.
//
// Measured with UIKit 26 under Mac Catalyst and AppKit 26 on macOS 26.5.2:
// - The system spacing between two views is 8 points, and from a view to its superview 8 in
//   UIKit and 20 in AppKit. Between baselines it follows the fonts, which no fact gives.
// - Some controls hold to their size more strongly than a plain view (`HUGGING`).
//
// The value of a fact holds the arguments of a call that makes one constraint, or a list of
// constraints. An item is `self`, `superview` or `#id` of another
// child of the same view, and `auto-layout-tree.mjs` brings the constraints of a tree there.
// An item with a layout guide is `{ item, guide, insets }`, and `margins` are the layout margins
// that `leadingMargin` and its like read. `priority` and `isActive` of a call hold what the
// source sets on the constraint afterwards.
import { visualConstraints } from "./visual-format.mjs";

const plain = (given) => (given !== null && typeof given === "object" && Object.hasOwn(given, "value") ? given.value : given);
const tidy = (n) => Number(n.toFixed(6)) + 0;

const ATTRIBUTES = {
  left: "left", right: "right", top: "top", bottom: "bottom", leading: "start", trailing: "end",
  centerX: "center-x", centerY: "center-y", width: "width", height: "height",
  firstBaseline: "baseline", lastBaseline: "last-baseline",
};
const FLIPPED = { "=": "=", "<=": ">=", ">=": "<=" };
// The names of the arguments that hold a member of a constraint.
const MEMBERS = { self: "firstAnchor", anchor: "secondAnchor", m: "multiplier", c: "constant", view1: "firstItem", attr1: "firstAttribute", view2: "secondItem", attr2: "secondAttribute" };
const RELATIONS = { "=": "=", "<=": "<=", ">=": ">=", equal: "=", lessThanOrEqual: "<=", greaterThanOrEqual: ">=" };
const PRIORITIES = {
  required: 1000, defaultHigh: 750, dragThatCanResizeScene: 510, dragThatCanResizeWindow: 510, sceneSizeStayPut: 500, windowSizeStayPut: 500,
  dragThatCannotResizeScene: 490, dragThatCannotResizeWindow: 490, defaultLow: 250, fittingSizeLevel: 50, fittingSizeCompression: 50,
};

// The hugging priorities of classes that differ from the usual 250, along x and y.
const both = { contentHuggingX: 750, contentHuggingY: 750 };
const down = { contentHuggingY: 750 };
const HUGGING = {
  UISwitch: both, UIStepper: both, UIActivityIndicatorView: both, UIDatePicker: both, UIColorWell: both,
  UISlider: down, UISegmentedControl: down, UIProgressView: down, UIPageControl: down, UISearchBar: down, UIToolbar: down, UINavigationBar: down,
  NSSwitch: both, NSStepper: both,
  NSTextField: down, NSSecureTextField: down, NSSearchField: down, NSTokenField: down, NSComboBox: down, NSPopUpButton: down, NSSlider: down,
  NSSegmentedControl: down, NSProgressIndicator: down, NSLevelIndicator: down, NSDatePicker: down, NSTableView: down, NSPathControl: down,
};

/** The insets of a guide or of the layout margins as numbers, or nothing. */
function insetsOf(given) {
  const sides = Object.fromEntries(["top", "left", "bottom", "right"].map((side) => [side, plain(plain(given)?.[side])]));
  return Object.values(sides).every(Number.isFinite) ? sides : undefined;
}

/** How far a guide with these insets moves an attribute of its view. */
function offsetOf(name, { top, left, bottom, right }, direction) {
  if (["start", "end"].includes(name) && left !== right && !["ltr", "rtl"].includes(direction)) return;
  const [start, end] = direction === "rtl" ? [right, left] : [left, right];
  return { left, right: -right, top, bottom: -bottom, start, end: -end, "center-x": (left - right) / 2, "center-y": (top - bottom) / 2, width: -left - right, height: -top - bottom }[name];
}

const isItem = (name) => typeof name === "string" && /^(?:self|superview|#[^\s,.]+)$/.test(name);

/** An anchor as `{ item, attribute, offset }`, with what its guide takes off. */
function anchorOf(given, direction) {
  const value = plain(given);
  if (typeof value === "string") return anchorOf({ item: "self", attribute: value }, direction);
  const own = plain(value?.item);
  const { item, guide, insets, margins } = typeof own === "string" ? { ...value, item: own } : (own ?? {});
  const [, base, margin] = /^(\w+?)(Margin|WithinMargins)?$/.exec(String(plain(value?.attribute)).replace(/Anchor$/, "")) ?? [];
  const name = Object.hasOwn(ATTRIBUTES, base ?? "") ? ATTRIBUTES[base] : undefined;
  const view = plain(item);
  if (!name || !isItem(view)) return;
  if (!margin && guide === undefined) return { item: view, attribute: name, offset: 0 };
  const taken = insetsOf(margin ? margins : insets);
  const offset = taken && offsetOf(name, taken, direction);
  return offset === undefined ? undefined : { item: view, attribute: name, offset };
}

/** The arguments of a call under the names of the members of a constraint. */
const membersOf = (value) => Object.fromEntries(Object.entries(value).map(([name, given]) => [MEMBERS[name] ?? name, given]));

/** The points that the system leaves between two edges. */
function systemSpacing(first, second, platform) {
  if (!first || !second || [first, second].some(({ attribute }) => attribute.includes("baseline"))) return;
  return platform === "macOS" && second.item === "superview" ? 20 : 8;
}

/** One constraint as `{ first, second, relation, factor, constant, priority }`. */
function constraintOf(given, { direction, platform }) {
  const value = membersOf(given);
  const at = (anchor, item, attribute) => anchorOf(value[anchor] ?? { item: value[item], attribute: value[attribute] }, direction);
  const alone = plain(value.secondAnchor) === null || (value.secondAnchor === undefined && (plain(value.secondItem) ?? null) === null && (value.secondItem !== undefined || plain(value.secondAttribute) === "notAnAttribute"));
  const first = at("firstAnchor", "firstItem", "firstAttribute");
  const second = alone ? null : at("secondAnchor", "secondItem", "secondAttribute");
  const number = (name, fallback) => (value[name] === undefined ? fallback : plain(value[name]));
  const priority = number("priority", 1000);
  const own = { first, second, relation: RELATIONS[plain(value.relation)], priority: PRIORITIES[priority] ?? priority };
  if (!plain(value.spacing)) return { ...own, factor: number("multiplier", 1), constant: number("constant", 0) };
  return { ...own, factor: 1, constant: systemSpacing(first, second, platform) * number("multiplier", 1) };
}

// Only a size can stand alone: a place needs another one that it is measured from.
const isKnown = ({ first, second, relation, factor, constant, priority }) =>
  first && (second || (second === null && ["width", "height"].includes(first.attribute))) && relation && [factor, constant, priority].every(Number.isFinite) && priority >= 1 && priority <= 1000;

/** Whether a constraint of a list belongs to the element: it moves the view it names first,
 * or the second when the first is the view around both. */
const isOwn = ({ first, second }) => first?.item === "self" || (first?.item === "superview" && second?.item === "self");

const OPERAND = { self: "self", superview: "parent" };
const plus = (text, amount) => (amount === 0 ? text : `${text} ${amount < 0 ? "-" : "+"} ${Math.abs(amount)}`);

/** A known constraint as a rule of the element, or nothing when it does not name the element. */
function ruleOf({ first, second, relation, factor, constant, priority }) {
  const strength = priority === 1000 ? "" : ` @${priority}`;
  // first + its offset = factor × (second + its offset) + constant
  const rest = constant - first.offset + factor * (second?.offset ?? 0);
  if (!second || factor === 0) return first.item === "self" ? `${first.attribute} ${relation} ${tidy(rest)}${strength}` : undefined;
  const line = (own, sign, other, by, amount) =>
    `${own.attribute} ${sign} ${plus(`${OPERAND[other.item] ?? other.item}.${other.attribute}${tidy(by) === 1 ? "" : ` * ${tidy(by)}`}`, tidy(amount))}${strength}`;
  if (first.item === "self") return line(first, relation, second, factor, rest);
  if (second.item !== "self") return;
  return line(second, factor > 0 ? FLIPPED[relation] : relation, first, 1 / factor, -rest / factor);
}

/** The constraints in the argument of a call, or in the value of a property. */
function listed(value) {
  const given = plain(value?.constraints ?? value?.trackingConstraints ?? value?.constraint ?? value);
  const list = Array.isArray(given) ? given.map(plain) : [given];
  return list.every((one) => one !== null && typeof one === "object" && !Array.isArray(one)) ? list : undefined;
}

// A docked or hidden keyboard is near the bottom edge alone (UIKeyboardLayoutGuide.h), and one
// that floats is only followed when the app asks for it.
const isActiveAt = (part, edge) => (typeof edge === "string" && ["top", "leading", "trailing", "bottom"].includes(edge) ? (edge === "bottom") === (part === "near") : undefined);

const READERS = {
  list: (value) => listed(value),
  near: (value) => ({ true: listed(value), false: [] })[isActiveAt("near", plain(value?.edge))],
  away: (value) => ({ true: listed(value), false: [] })[isActiveAt("away", plain(value?.edge))],
  format(value, { platform }) {
    const named = (given) => Object.fromEntries(Object.entries(plain(given) ?? {}).map(([name, item]) => [name, plain(item)]));
    const options = [plain(value?.opts) ?? []].flat().map(plain);
    if (typeof plain(value?.format) !== "string" || !options.every((name) => FORMAT_OPTIONS.has(name))) return;
    return visualConstraints({ format: plain(value.format), options, metrics: named(value.metrics), views: named(value.views) }, platform);
  },
};
// The option that measures the space from baseline to baseline changed no constraint under
// Mac Catalyst, although the documentation says that it does: it stays unread.
const FORMAT_OPTIONS = new Set([
  ...["Left", "Right", "Top", "Bottom", "Leading", "Trailing", "CenterX", "CenterY", "LastBaseline", "FirstBaseline"].map((name) => `alignAll${name}`),
  "directionLeadingToTrailing", "directionLeftToRight", "directionRightToLeft", "spacingEdgeToEdge",
]);

/** The rules of one fact, or nothing when a part of it is not known. */
function rulesOf({ fact, rule }) {
  const { value } = fact;
  if (value === null || typeof value !== "object") return;
  if (!Object.hasOwn(READERS, rule.part)) {
    if (plain(value.isActive) === false) return [];
    const made = constraintOf({ relation: rule.part, ...(rule.spacing ? { spacing: true } : {}), ...value }, fact);
    const text = isKnown(made) && ruleOf(made);
    return text ? [text] : undefined;
  }
  const active = READERS[rule.part](value, fact)?.filter((one) => plain(one.isActive) !== false);
  const own = active?.map((one) => constraintOf(one, fact));
  // A constraint whose items are not known may be one of the element's own.
  if (!own?.every(({ first, second }) => first && second !== undefined)) return;
  const kept = own.filter(isOwn);
  return kept.every(isKnown) ? kept.map(ruleOf) : undefined;
}

/** Whether a fact with constraints moves the element itself, as far as anyone can tell. */
export const movesItself = (fact, rule) => rulesOf({ fact, rule })?.length !== 0;

function viewConstraints(entries) {
  const lists = entries.map(rulesOf);
  if (!lists.every(Boolean)) return;
  const rules = [...new Set(lists.flat())];
  if (!rules.length) return [];
  const usual = Object.entries(HUGGING[entries[0].fact.owner] ?? {}).map(([property, value]) => ({ property, value: { kind: "number", value }, usual: true }));
  return [...usual, { property: "edgeConstraint", value: { kind: "keyword", value: `"${rules.join(", ")}"` } }];
}
export const AUTO_LAYOUT_GROUPS = {
  viewConstraints: [viewConstraints, "The other view of a constraint, its attribute or the insets of its guide are not known"],
};
