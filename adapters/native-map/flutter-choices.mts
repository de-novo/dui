type Data = Record<string, any>;
// Values of Flutter that something around the element chooses: a `Tween` between two ends, by
// how far the animation is, and a value of the theme, such as `Theme.of(context).primaryColor`.
//
// Facts: animation/tween.dart of the Flutter framework (BSD-3-Clause),
// https://api.flutter.dev/flutter/animation/Tween/transform.html
// and https://api.flutter.dev/flutter/material/Theme/of.html
import { Missing } from "./missing-fact.mts";
import { play } from "./rust.mts";

const isNode = (value: any) => value !== null && typeof value === "object";

/** What lies between two values of one form: numbers, and colors, offsets or insets of them. */
export function between(one: any, other: any, share: number): any {
  if (typeof one === "number" && typeof other === "number") return play.tween(one, other, share);
  if (Array.isArray(one) && Array.isArray(other) && one.length === other.length)
    return one.map((item: any, at: any) => between(item, other[at], share));
  if (isNode(one) && isNode(other) && !Array.isArray(one) && !Array.isArray(other)) {
    if (Object.keys(one).sort().join() === Object.keys(other).sort().join())
      return Object.fromEntries(
        Object.entries(one).map(([name, item]: any) => [name, between(item, other[name], share)]),
      );
  } else if (one === other) return one;
  throw new Missing("The two ends of the animation have different forms");
}

export const flutterChoices = {
  /** A value that the theme around the element has. */
  byTheme: ({ api, around }: Data) => around(api, "the theme of the app"),

  /** `begin` at the start, `end` at the end, and a share of both between them. */
  byProgress({ rule, args, around }: Data) {
    const { begin, end } = args;
    if (begin === undefined || end === undefined)
      throw new Missing("The animation needs both ends of its values");
    const share = around(rule.progress, "how far the animation is");
    if (!Number.isFinite(share)) throw new Missing(`${rule.progress} is not a number`);
    return share === 0 ? begin : share === 1 ? end : between(begin, end, share);
  },
};
