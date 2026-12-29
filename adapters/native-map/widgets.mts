// The shared catalog is installed on import. The reader keeps opaque SDK
// objects by identity. Rust prepares each request and applies its patches.
import { catalog } from "./content.mts";
import { transfer } from "./inputs.mts";
import { checkedProject } from "./rust.mts";

const ports = {
  transfer,
  catalog,
  typeError: (message: string) => new TypeError(message),
};
const live = (name: string, ...args: unknown[]) =>
  checkedProject("live_actions", `widgets.${name}`, args, undefined, undefined, ports);
export const prepare = (node: object) => live("prepare", node);
export const contentPlan = (node: object, plan?: string) => live("plan", node, plan);
export const readControl = (node: object) => live("control", node);
export const styled = (platform: string, node: object) => live("styled", platform, node);
export const entryControl = (rule: object, context: object) => live("entry", rule, context);
export const withFacts = (control: object, ...sources: object[]) => live("facts", control, sources);
export const isNaming = (rule: object) => live("naming", rule);
export const holds = (rule: object, given: object) => live("holds", rule, given);
export const maskActions = { cellMasks: (_: object, value: unknown) => live("mask", value) };
export const withBetween = (control: object | undefined, children: unknown[]) =>
  live("between", control, children);
export const declarations = (pairs: object[], from: object) => live("declarations", pairs, from);
export const dialogSlots = (slots: object, rule: object, platform: string) =>
  live("dialog", slots, rule, platform);
export const offeredRoom = (content: object[], rule: object, options: object) =>
  live("offered", content, rule, options);
export const sizingActions = {
  startsAs: (found: object, value: unknown, context: object) =>
    live("starts", found, value, context),
};
const password = (name: string) => (found: object, value: unknown, context: object) =>
  live("password", name, found, value, context);
export const hiddenTextActions = {
  masked: password("masked"),
  sign: password("sign"),
  lastShows: password("lastShows"),
};
export const withLastLetter = (slots: object, mask?: string) => live("lastLetter", slots, mask);
export const atPlace = (node: object, outer: object, platform: string) =>
  live("place", node, outer, platform);
export const statesAt = (env: object | undefined, platform: string, control: object) =>
  live("states", env, platform, control);
