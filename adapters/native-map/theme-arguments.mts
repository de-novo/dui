// JS owns callable arguments, exact object equality and the receiver of
// each supplied color reader. Rust walks the tree and applies the rules.
import { isDeepStrictEqual } from "node:util";
import { resolve } from "./observations.mts";
import { content } from "./content-host.mts";
import { colorPairs } from "./theme-colors.mts";
import { checkedProject } from "./rust.mts";
const ports = {
  resolve,
  adapted: (...args: unknown[]) => content("flutter.adapted", ...args),
  colorPairs,
  apply: Reflect.apply,
  keys: Object.keys,
  same: isDeepStrictEqual,
  cycle() {
    throw new RangeError("Maximum call stack size exceeded");
  },
};
export function themed(root: object, rules: object = {}, context: object = {}) {
  return checkedProject("inherited_theme", "visit", root, rules, context, ports);
}
