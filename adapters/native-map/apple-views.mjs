// Facts of a view that change what its other facts draw: the tint while the view is dimmed,
// the margins of the view above it, bounds that are turned and the edges of the safe area.
// Measured on Mac Catalyst and macOS 26.5.
import { Missing } from "./missing-fact.mjs";
import { isColor } from "./native-shapes.mjs";

const SIDES = ["top", "left", "bottom", "right"];
const AXIS = { top: "vertical", left: "horizontal", bottom: "vertical", right: "horizontal" };
const ENDS = { left: "leading", right: "trailing" };
const dp = (value) => ({ value, unit: "dp" });

// The sRGB transfer function (IEC 61966-2-1).
const toLinear = (part) => (part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4);
const fromLinear = (part) => (part <= 0.0031308 ? part * 12.92 : 1.055 * part ** (1 / 2.4) - 0.055);
// How much light each part of sRGB gives, seen in the D50 white of color profiles.
const LIGHT = [0.2225, 0.7169, 0.0606];
const DIMMED_ALPHA = 0.8;

/** The gray that is as light as a color, a little transparent. */
function dimmed([red, green, blue, alpha]) {
  const light = [red, green, blue].reduce((sum, part, k) => sum + toLinear(part / 255) * LIGHT[k], 0);
  const gray = Math.round(fromLinear(light) * 255);
  return [gray, gray, gray, Math.round(alpha * DIMMED_ALPHA)];
}

const lengthOf = (value) => value?.value ?? value;
function sidesOf(margins, what) {
  const sides = SIDES.map((side) => lengthOf(margins?.[side]));
  if (!sides.every(Number.isFinite)) throw new Missing(`${what} are not given for each side`);
  return Object.fromEntries(SIDES.map((side, k) => [side, sides[k]]));
}

export const appleViewRules = {
  dimmedTint({ rule, read, near, take, around, like }) {
    if (read.at(-1).value !== "dimmed") return {};
    const own = near(rule.tint);
    const tint = own ?? around(rule.gives, "the tint color of the view");
    if (!isColor(tint)) throw new Missing("The tint color is no color of its own");
    if (own) take(rule.tint);
    return { gives: [like(rule.gives, dimmed(tint))] };
  },

  /** A view that lies near the edge of the view above it keeps the margins of that one. */
  keptMargins({ rule, read, near, take, around, like }) {
    if (read.at(-1).value !== true) return {};
    const own = near(rule.margins);
    const outer = sidesOf(around(rule.gives, "the margins of the view above it"), "The margins of the view above it");
    const { x, y, width, height } = around(rule.frame, "the frame of the view");
    const size = around(rule.size, "the size of the view above it");
    const away = { top: y, left: x, bottom: size.height - y - height, right: size.width - x - width };
    const least = own ? sidesOf(own, "The margins of the view") : rule.usual;
    if (own) take(rule.margins);
    return { gives: [like(rule.gives, Object.fromEntries(SIDES.map((side) => [side, dp(Math.max(least[side], outer[side] - away[side]))])))] };
  },

  /** The content of a row or of an empty page keeps the margins above it along the axes it names. */
  axisMargins({ rule, read, near, take, around, like }) {
    const named = [read.at(-1).value].flat().flatMap((axis) => (axis === "both" ? ["horizontal", "vertical"] : [axis]));
    if (!named.length) return {};
    const outer = sidesOf(around(rule.above, "the margins of the view above it"), "The margins of the view above it");
    const own = near(rule.margins);
    const { leading, trailing, ...rest } = own ?? {};
    const least = own ? sidesOf({ left: leading, right: trailing, ...rest }, "The margins of the content") : rule.usual;
    if (own) take(rule.margins);
    const kept = SIDES.map((side) => [ENDS[side] ?? side, dp(named.includes(AXIS[side]) ? Math.max(least[side], outer[side]) : least[side])]);
    return { gives: [like(rule.gives, Object.fromEntries(kept))] };
  },

  /** The view of a page keeps at least the margins that the system asks for at its sides. */
  leastMargins({ rule, read, near, take, around, like }) {
    if (read.at(-1).value !== true) return {};
    const least = around(rule.least, "the least margins of the system");
    const given = near(rule.margins);
    const own = sidesOf(given ?? around(rule.gives, "the margins of the view"), "The margins of the view");
    if (given) take(rule.margins);
    const sides = { ...own, left: Math.max(own.left, lengthOf(least.leading)), right: Math.max(own.right, lengthOf(least.trailing)) };
    return { gives: [like(rule.gives, Object.fromEntries(SIDES.map((side) => [side, dp(sides[side])])))] };
  },

  /** The rows of a wide table begin and end where a line of text is still easy to read. */
  readableRows({ rule, read, around, like }) {
    if (read.at(-1).value !== true) return {};
    const { x, width } = around(rule.readable, "the readable width of the table");
    const size = around(rule.size, "the size of the table");
    return { gives: [like(rule.gives, { leading: dp(x), trailing: dp(size.width - x - width) }, { on: "item" })] };
  },

  /** Bounds turn about their origin, which is the corner that the y axis starts from. */
  turnedContent({ read, like }) {
    const { value: degrees, yAxis } = read.at(-1);
    if (!Number.isFinite(degrees)) throw new Missing("The rotation of the bounds is no angle");
    if (degrees === 0) return {};
    const isDown = yAxis === "down";
    const percent = (value) => ({ kind: "length", value, unit: "percent" });
    const values = {
      transform: { kind: "transforms", operations: [{ rotate: { degrees: isDown ? degrees : -degrees } }] },
      transformOriginX: percent(0),
      transformOriginY: percent(isDown ? 0 : 100),
    };
    return { gives: Object.entries(values).map(([property, value]) => like("model", undefined, { on: "content", model: { property, value } })) };
  },

  /** `edgesIgnoringSafeArea` leaves out the safe area of the screen. What it does with the
   * keyboard could not be measured. */
  screenEdges({ rule, read, around, like }) {
    const keyboard = lengthOf(around.ifGiven(rule.keyboard)?.height ?? 0);
    if (keyboard > 0) throw new Missing("What the modifier does with the room of the keyboard is not known");
    return { gives: [like(rule.gives, { regions: { value: "container" }, edges: { value: read.at(-1).value } })] };
  },

  /** A hidden view leaves its stack, unless the stack keeps the room of hidden views. */
  hiddenInStack({ rule, read, around, like }) {
    if (read.at(-1).value !== true || around.ifGiven(rule.leaves) !== false) return { gives: read };
    return { gives: [like("model", undefined, { model: { property: "visibility", value: { kind: "keyword", value: "hidden" } } })] };
  },
};
