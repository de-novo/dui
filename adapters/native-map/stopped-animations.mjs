// The objects of Flutter that hold a value which moves: at the moment on show each is one value.
// The source gives it (`value`), or it follows from the objects that it is made from.
// `animations` of rules/input/content names the classes. A value of the source is a widget-like
// `{type, arguments}` in the content and `{api, args}` in the style facts.
//
// Facts: animation/animations.dart of the Flutter framework (BSD-3-Clause),
// https://api.flutter.dev/flutter/animation/Animation/value.html
import { eased } from "./eased-shares.mjs";
import { between } from "./flutter-choices.mjs";
import { Missing } from "./missing-fact.mjs";
import { curveOf } from "./motion-curves.mjs";
import { MotionGap } from "./motion-table.mjs";
import { sixDecimals } from "./rounding.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const isGiven = (value) => value !== undefined && value !== null;
const nameOf = (value) => (typeof value === "string" ? value : isObject(value) ? (value.type ?? value.api) : undefined);
const shortName = (name) => name.split(".").at(-1);

/** What the table says about a value of the source, when it is one of these objects. */
function ruleOf(rules, value) {
  const name = nameOf(value);
  return typeof name === "string" ? own(rules, shortName(name)) : undefined;
}

/** The easing of a curve of the source, which the motion table reads as a widget-like value. */
function easingOf(curve) {
  try {
    return curveOf("flutter", isObject(curve) && curve.api ? { type: curve.api, arguments: curve.args } : curve);
  } catch (error) {
    throw error instanceof MotionGap ? new Missing(error.message) : error;
  }
}

const does = {
  /** The first of two when they are apart, else the one it goes on with. */
  current: ([current, next]) => (current === next ? next : current),
  same: ([value]) => value,
  reversed: ([value]) => sixDecimals(1 - value),
  mean: ([one, other]) => sixDecimals((one + other) / 2),
  largest: (values) => Math.max(...values),
  smallest: (values) => Math.min(...values),
  /** The end of a way is exact, whatever the curve says. */
  curved([share], { curve, reverseCurve, status }) {
    const isBack = isGiven(reverseCurve) && /\breverse$/.test(status ?? "");
    if (share === 0 || share === 1) return share;
    return sixDecimals(eased(easingOf(isBack ? reverseCurve : curve), share));
  },
  tweened([share], { begin, end }) {
    if (!isGiven(begin) || !isGiven(end)) throw new Missing("The animation needs both ends of its values");
    return share === 0 ? begin : share === 1 ? end : between(begin, end, share);
  },
};

/** Whether a value of the source is such an object. A `Tween` is one with the animation that
 * drives it; alone it is a way without a place on it. */
export function isAnimation(rules, value) {
  const rule = ruleOf(rules, value);
  if (!rule) return false;
  return !rule.driven || rule.from.some((name) => isGiven(own(value.arguments ?? value.args, name)));
}

/** The value of such an object at the moment on show. */
export function stoppedValue(rules, value) {
  if (!isAnimation(rules, value)) return value;
  const rule = ruleOf(rules, value);
  if ("is" in rule) return rule.is;
  const args = value.arguments ?? value.args ?? {};
  if (isGiven(args.value)) return stoppedValue(rules, args.value);
  const parents = (rule.from ?? []).map((name) => own(args, name)).filter(isGiven);
  if (!parents.length) throw new Missing(`What value the ${shortName(nameOf(value))} has at the moment on show is not known`);
  return does[rule.does](parents.map((parent) => stoppedValue(rules, parent)), args);
}

/** The widget with the values that its animations have. One without a value stays as it is, so
 * that the argument is reported. */
export function withStoppedValues(rules, node) {
  const given = Object.entries(node.arguments ?? {});
  if (!rules || !given.some(([, value]) => isAnimation(rules, value))) return node;
  const valueOf = (value) => {
    try {
      return stoppedValue(rules, value);
    } catch (error) {
      if (error instanceof Missing) return value;
      throw error;
    }
  };
  return { ...node, arguments: Object.fromEntries(given.map(([name, value]) => [name, valueOf(value)])) };
}
