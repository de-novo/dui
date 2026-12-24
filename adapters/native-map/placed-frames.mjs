// Views and layers that keep their frame until the view around them has its size: with an
// autoresizing mask, or with the constraints of Core Animation. Both become `edgeConstraint`.
//
// Facts of the mask, measured with UIKit 26 under Mac Catalyst and AppKit 26 on macOS 26.5.2,
// which agree to the pixel:
// - The parts of an axis that may change share what the superview grows or shrinks by in
//   proportion to their lengths. Without one the view keeps its distance from the start.
// - Between two margins that may change, a view that fills its superview stays in the middle. A
//   shorter one at the start edge jumps to the end edge as soon as the length changes at all,
//   which no rule about the length says, so it stays open.
//
// Facts of `CAConstraint` (CAConstraintLayoutManager.h): `attribute = scale × source + offset`,
// in the coordinates of the superlayer. What no constraint says stays as the frame has it.
//
// `container` of a fact holds the size that the superview had when the frame was set.
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import { movesItself } from "./auto-layout.mjs";

const isRecord = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const plain = (given) => (isRecord(given) && Object.hasOwn(given, "value") ? given.value : given);
const tidy = (n) => Number(n.toFixed(6)) + 0;
const keyword = (rules) => ({ kind: "keyword", value: `"${rules.join(", ")}"` });

const FRAMES = ["iOS/UIKit.UIView.frame", "macOS/AppKit.NSView.frame", "iOS/QuartzCore.CALayer.frame"];
const CONSTRAINTS = registry.entries.filter(({ kind }) => kind === "viewConstraints");
const MASKS = ["iOS/UIKit.UIView.autoresizingMask", "macOS/AppKit.NSView.autoresizingMask"];
const LAYERS = ["macOS/QuartzCore.CALayer.constraints"];

/** Lengths of `names` as numbers of points, or nothing. */
function points(given, names) {
  const value = plain(given);
  const found = names.map((name) => plain(value?.[name]));
  return found.every(Number.isFinite) ? found : undefined;
}
const frameOf = (siblings) => points(siblings?.(FRAMES, { own: true })?.value, ["x", "y", "width", "height"]);

/** `<attribute> = <operand> * <factor> + …`, from operands with their factors and a number. */
function rule(attribute, terms, constant) {
  const parts = terms.filter(([, factor]) => tidy(factor) !== 0);
  const written = parts.map(([operand, factor], at) => {
    const size = tidy(at ? Math.abs(factor) : factor);
    return `${at ? (factor < 0 ? " - " : " + ") : ""}${operand}${size === 1 ? "" : ` * ${size}`}`;
  });
  const rest = tidy(constant);
  if (!written.length) return `${attribute} = ${rest}`;
  return `${attribute} = ${written.join("")}${rest ? ` ${rest < 0 ? "-" : "+"} ${Math.abs(rest)}` : ""}`;
}

// --- Autoresizing masks ---

/** How start and size of one axis follow the length of the superview: `[factor, constant]`. */
function resized([start, size, total], [startMoves, sizeMoves, endMoves]) {
  const parts = [startMoves ? start : 0, sizeMoves ? size : 0, endMoves ? total - start - size : 0];
  const moving = parts[0] + parts[1] + parts[2];
  let shares = parts.map((part) => (moving ? part / moving : 0));
  // Nothing that may change has a length yet: the parts share alike.
  const several = [startMoves, sizeMoves, endMoves];
  if (!moving) shares = several.map((moves) => (moves ? 1 / several.filter(Boolean).length : 0));
  // It jumps to the end edge at the first change, and stays at the start without one.
  if (startMoves && endMoves && !sizeMoves && start === 0 && moving) return;
  return [start, size].map((length, at) => [shares[at], length - total * shares[at]]);
}

const PARTS = {
  x: [["flexibleLeftMargin", "minXMargin"], ["flexibleWidth", "width"], ["flexibleRightMargin", "maxXMargin"]],
  down: [["flexibleTopMargin", "minYMargin"], ["flexibleHeight", "height"], ["flexibleBottomMargin", "maxYMargin"]],
  up: [["maxYMargin"], ["height"], ["minYMargin"]],
};
const NAMES = new Set(Object.values(PARTS).flat(2));

function resizedRules(value, { siblings, container, yAxis }) {
  const mask = [value ?? []].flat().map(plain);
  const frame = frameOf(siblings);
  const around = points(container, ["width", "height"]);
  if (!mask.every((name) => NAMES.has(name)) || !frame || !around) return;
  const vertical = mask.some((name) => /Y|[Hh]eight|Top|Bottom/.test(name));
  if (vertical && yAxis !== "down" && yAxis !== "up") return;
  const [x, y, width, height] = frame;
  const top = yAxis === "up" ? around[1] - y - height : y;
  const may = (parts) => parts.map((names) => names.some((name) => mask.includes(name)));
  const across = resized([x, width, around[0]], may(PARTS.x));
  const down = resized([top, height, around[1]], may(PARTS[yAxis === "up" ? "up" : "down"]));
  if (!across || !down) return;
  const line = (attribute, side, [factor, constant]) => rule(attribute, [[`parent.${side}`, factor]], constant);
  return [line("left", "width", across[0]), line("width", "width", across[1]), line("top", "height", down[0]), line("height", "height", down[1])];
}

// --- The constraints of Core Animation ---

const LAYER_ATTRIBUTES = {
  minX: ["x", "left"], midX: ["x", "center-x"], maxX: ["x", "right"], width: ["x", "width"],
  minY: ["y", "top"], midY: ["y", "center-y"], maxY: ["y", "bottom"], height: ["y", "height"],
};
const TURNED = { top: "bottom", bottom: "top" };

function layerRule(given, up) {
  const { attribute, sourceName, sourceAttribute, scale = 1, offset = 0 } = Object.fromEntries(Object.entries(plain(given) ?? {}).map(([name, member]) => [name, plain(member)]));
  const [own, source] = [LAYER_ATTRIBUTES[attribute], LAYER_ATTRIBUTES[sourceAttribute]];
  if (!own || !source || ![scale, offset].every(Number.isFinite)) return;
  const item = sourceName === "superlayer" ? "parent" : /^#[^\s,.]+$/.test(sourceName ?? "") ? sourceName : undefined;
  if (!item) return;
  // Upwards a place is measured from the bottom: `y = parent.height - place`.
  const turned = ([axis, name]) => axis === "y" && name !== "height" && up;
  const name = (side) => (turned(side) ? (TURNED[side[1]] ?? side[1]) : side[1]);
  const sign = turned(own) ? -1 : 1;
  const terms = [[`${item}.${name(source)}`, sign * scale * (turned(source) ? -1 : 1)]];
  const height = (turned(own) ? 1 : 0) + (turned(source) ? sign * scale : 0);
  return { axis: own[0], size: ["width", "height"].includes(own[1]), text: rule(name(own), [...terms, ["parent.height", height]], sign * offset) };
}

function layerRules(value, { siblings, yAxis }) {
  const given = plain(value);
  if (!Array.isArray(given) || !given.length) return;
  const rules = given.map((one) => layerRule(one, yAxis !== "down"));
  if (!rules.every(Boolean)) return;
  const [x, y, width, height] = frameOf(siblings) ?? [0, 0, 0, 0];
  const vertical = rules.some(({ axis }) => axis === "y") || y !== 0;
  if (vertical && yAxis !== "down" && yAxis !== "up") return;
  const kept = [["x", "left", x, "width", width], ["y", yAxis === "up" ? "bottom" : "top", y, "height", height]].flatMap(([axis, start, at, size, length]) => {
    const own = rules.filter((one) => one.axis === axis);
    const places = own.filter((one) => !one.size).length;
    const from = start === "bottom" ? rule(start, [["parent.height", 1]], -at) : rule(start, [], at);
    return [...(places ? [] : [from]), ...(places < 2 && !own.some((one) => one.size) ? [rule(size, [], length)] : [])];
  });
  return [...rules.map(({ text }) => text), ...kept];
}

// --- Both as kinds, and what they take over from the frame ---

const placed = (rules) => rules && keyword(rules);
export const PLACED_KINDS = {
  autoresizing: (value, unit, options) => (unit === undefined ? placed(resizedRules(value, options)) : undefined),
  layerConstraints: (value, unit, options) => (unit === undefined ? placed(layerRules(value, options)) : undefined),
};

/** Whether another fact of the element decides the place that its frame would give. */
export function isPlacedElsewhere(fact) {
  const last = (inputs) => {
    const found = fact.siblings?.(inputs, { own: true });
    return found && { ...found, siblings: fact.siblings, yAxis: found.platform === "iOS" ? "down" : found.yAxis };
  };
  const moved = (rule) => {
    const found = last(rule.input);
    return found && movesItself(found, rule);
  };
  if (CONSTRAINTS.some(moved)) return true;
  const mask = last(MASKS);
  if (mask && resizedRules(mask.value, mask)) return true;
  const layer = last(LAYERS);
  return Boolean(layer && layerRules(layer.value, layer));
}
