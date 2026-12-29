// The entry of the converters that run on live values. Rust names every operation,
// such as `widgets.prepare` or `tree.layout`, and holds what lasts between two.
import "./inputs.mts";
import { checkedProject } from "./rust.mts";

export function content(op: string, ...args: unknown[]) {
  return checkedProject("live_actions", op, args);
}
const bind =
  (op: string) =>
  (...args: any[]) =>
    content(op, ...args);
export const anchoredViews = bind("geometry.anchoredViews");
export const androidValue = bind("readers.androidValue");
export const bindingFor = bind("catalog.binding");
export const clipAtPadding = bind("geometry.clipAtPadding");
export const colorOf = bind("motion.colorOf");
export const nativeMotion = bind("motion.native");
export const placeChildren = bind("geometry.placeChildren");
export const readControl = bind("widgets.control");
export const resolveValues = bind("sdk.resolve");
export const seedColors = bind("themes.seed");
export const siblingFacts = bind("geometry.siblingFacts");
export const tintAt = bind("moments.tint");
export const withOwnConstraints = bind("geometry.withOwnConstraints");
export const withThemeColors = bind("themes.apply");
export const controlTree = (root: object, convert: unknown) =>
  content("screen.screen", root, convert).node;
/** What each content rule does with a value, by its name. */
export const ACTIONS: Record<string, (found: any, value: any, context?: any) => any> = content(
  "registry.table",
  (name: string) => content.bind(undefined, "registry.act", name),
);
