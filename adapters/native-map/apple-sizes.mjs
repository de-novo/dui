// Sizes and places of SwiftUI views that follow from what stands around them: the size that the
// parent offers (`GeometryProxy.size`) or the container that scrolls (`ScrollGeometry.containerSize`).
// Each rule gives the plain `frame` or `padding` with which SwiftUI draws the same picture
// (measured with NSHostingView, macOS 26.5; the names of the inputs are in
// rules/input/native-surroundings.v1.json).
import { Missing } from "./missing-fact.mjs";

const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const wordOf = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const dp = (value) => ({ value, unit: "dp" });

/** The arguments of a call by name. A call with one argument may arrive as its value. */
const argumentsOf = ({ value }) => (isObject(value) ? Object.fromEntries(Object.entries(value).map(([name, arg]) => [name, isObject(arg) && "value" in arg ? arg.value : arg])) : { _: value });

function sizeFrom(around, name, what) {
  const { width, height } = around(name, what) ?? {};
  if (![width, height].every(Number.isFinite)) throw new Missing(`It depends on ${what}, and ${name} has no width and height`);
  return { width, height };
}

const AXES = { horizontal: "width", vertical: "height" };
/** The sides of a set of axes, such as `horizontal` or `["horizontal", "vertical"]`. */
function sidesOf(axes) {
  const sides = [axes].flat().map((axis) => AXES[wordOf(axis)]);
  if (!sides.length || sides.includes(undefined)) throw new Missing(`The axes ${axes} are not known`);
  return sides;
}

const framed = (like, path, sides, alignment) => like(path, { ...Object.fromEntries(sides.map(([side, length]) => [side, dp(length)])), ...(alignment === undefined ? {} : { alignment: { value: alignment } }) });

/** What one of `count` equal parts takes, with the space between those it spans. */
const partOf = (whole, { count = 1, span = 1, spacing = 0 }) => ((whole - spacing * (count - 1)) / count) * span + spacing * (span - 1);

export const appleSizeRules = {
  /** A view with a ratio of its sides, as large as the offered size lets it be, or as it needs. */
  ratioFrame({ rule, read: [fact], around, like }) {
    const { aspectRatio, contentMode } = argumentsOf(fact);
    const ratio = isObject(aspectRatio) ? (aspectRatio.width?.value ?? aspectRatio.width) / (aspectRatio.height?.value ?? aspectRatio.height) : aspectRatio;
    if (!(ratio > 0)) throw new Missing("Without a ratio the view keeps the one of its own size, which its content decides");
    const offered = sizeFrom(around, rule.size, "the size that the parent offers");
    const isWide = offered.width / offered.height > ratio;
    const byHeight = wordOf(contentMode) === "fill" ? !isWide : isWide;
    const width = byHeight ? offered.height * ratio : offered.width;
    return { gives: [framed(like, rule.gives, [["width", width], ["height", width / ratio]])] };
  },

  /** A share of the container that scrolls, or what the app's own code makes of its length. */
  containerFrame({ rule, read: [fact], around, like }) {
    const { _: axes, axes: named, alignment, result, ...parts } = argumentsOf(fact);
    const isCode = rule.code === true;
    if (isCode && !isObject(result)) throw new Missing(`${fact.path} is code of the app, and its result is not given`);
    const whole = isCode ? result : sizeFrom(around, rule.size, "the size of the container");
    const sides = sidesOf(axes ?? named);
    const lengths = sides.map((side) => [side, isCode ? whole[side] : partOf(whole[side], parts)]);
    if (!lengths.every(([, length]) => Number.isFinite(length))) throw new Missing(`${fact.path} names no length for each of its axes`);
    return { gives: [framed(like, rule.gives, lengths, alignment)] };
  },

  /** A cell that does not decide how large its column or row is, and fills what the others leave. */
  unsizedCell({ rule, read: [fact], around, like }) {
    const offered = sizeFrom(around, rule.size, "the size of the cell");
    return { gives: [framed(like, rule.gives, sidesOf(argumentsOf(fact)._).map((side) => [side, offered[side]]))] };
  },

  /** The place of the middle of a view in the room its parent offers, all of which it takes. */
  centeredAt({ rule, read: [fact], like }) {
    const { x, y, position, _: point = position } = argumentsOf(fact);
    const middle = isObject(point) ? argumentsOf({ value: point }) : { x, y };
    if (![middle.x, middle.y].every(Number.isFinite)) throw new Missing(`${fact.path} names no point`);
    const { width, height } = fact.size ?? {};
    if (![width, height].every(Number.isFinite)) throw new Missing("The place of the middle of a view needs the laid-out size of the view");
    const frame = { x: middle.x - width / 2, y: middle.y - height / 2, width, height };
    return { gives: [like(rule.gives, Object.fromEntries(Object.entries(frame).map(([name, length]) => [name, dp(length)])), { yAxis: "down" })] };
  },

  /** The start of a view in a stack, moved by how far the largest guide of the stack is past its own. */
  guidePadding({ rule, read: [fact], around, like }) {
    const { _: guide, guide: named = guide, result } = argumentsOf(fact);
    const edge = rule.edges[wordOf(named)];
    if (!edge) throw new Missing(`The guide ${named} counts from the size of the view, which its content decides`);
    if (!Number.isFinite(result)) throw new Missing(`${fact.path} is code of the app, and its result is not given`);
    const largest = around(rule.guides, "the largest value of the guide in the stack");
    return { gives: [like(rule.gives, { edges: { value: edge }, length: dp(largest - result) })] };
  },

  /** A button as wide as the room it is offered, in place of one as wide as its label. */
  buttonWidth({ rule, read: [fact], like }) {
    const { _: sizing = argumentsOf(fact).sizing } = argumentsOf(fact);
    if (!["automatic", "fitted", "flexible"].includes(wordOf(sizing))) throw new Missing(`The size ${sizing} of a button is not known`);
    return { gives: wordOf(sizing) === "flexible" ? [like(rule.gives, { minWidth: dp(0), maxWidth: { value: "infinity" } })] : [] };
  },

  /** The size that a view controller asks for. A popover takes it, and a window keeps its own
   * (measured with NSPopover and NSWindow, macOS 26.5). */
  askedSize({ rule, read: [fact], around, like }) {
    const isPopover = around(rule.popover, "whether a popover shows the view controller");
    if (typeof isPopover !== "boolean") throw new Missing(`${rule.popover} says whether a popover shows the view controller`);
    const { width, height } = isObject(fact.value) ? argumentsOf(fact) : {};
    if (![width, height].every(Number.isFinite)) throw new Missing(`${fact.path} names no width and height`);
    return { gives: isPopover ? [framed(like, rule.gives, [["width", width], ["height", height]])] : [] };
  },

  /** What the app's code made of the geometry of a view, as the effects it returned. */
  returnedEffects({ rule, read: [fact], like }) {
    const { result } = argumentsOf(fact);
    if (!Array.isArray(result)) throw new Missing(`${fact.path} is code of the app, and its result is not given`);
    return { gives: result.map(({ name, value }) => like(`${rule.type}.${name}`, value)) };
  },
};
