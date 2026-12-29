// Live rule objects, callbacks, and Node exceptions cannot cross JSON. Rust
// holds every operation and calls back through these ports only.
import { isDeepStrictEqual } from "node:util";
import { call, checkedProject, project } from "./rust.mts";
import { readers, transfer } from "./inputs.mts";
import { plan, returned } from "./observations.mts";
import { catalog } from "./content.mts";
import { request } from "./constructor-host.mts";
import { withModelNames, withOwnConstraints } from "./geometry.mts";
import { motion, MotionGap } from "./motion-facts.mts";

type Fields = Record<string, any>;
// An explicitly shared anchor has one offset. Object identity is lost on the wire.
function anchor(this: Fields, key: string, value: unknown) {
  return key === "itemAnchor" && this.containerAnchor === value ? undefined : value;
}
const bind =
  (op: string, ...held: unknown[]) =>
  (...args: unknown[]) =>
    content(op, ...held, ...args);
// Readers with a handle table of their own, and what each asks Node for.
const kits = {
  navigation: {
    plan,
    holds: bind("widgets.holds"),
    overlay: bind("tree.overlay"),
    topItem: bind("tree.top"),
    tabItemNumbers: bind("tree.tabNumbers"),
  },
  dialogs: { string: String, request },
  shortcuts: { count: (items: unknown[]) => items.length },
  windows: {
    cycle: () => {
      throw new RangeError("Maximum call stack size exceeded");
    },
    overlay: bind("tree.overlay"),
    motion,
    equal: isDeepStrictEqual,
    // The motion converter owns the class of its gaps.
    gap: (error: unknown) => error instanceof MotionGap,
    omit: (input: object, keys: PropertyKey[]) => {
      const out: Record<PropertyKey, unknown> = { ...input };
      for (const key of keys) delete out[key];
      return out;
    },
    typeError: (message: string) => new TypeError(message),
    declarations: (original: unknown[] | undefined, size: unknown[]) => [
      ...(original ?? []),
      ...size,
    ],
  },
  pages: { apply: Reflect.apply, rows: bind("tables.rows"), fill: bind("tables.fill") },
};
const ports: Fields = {
  call,
  kits,
  project,
  readers,
  transfer,
  indicators: project("navigation_indicators"),
  catalog,
  none: null,
  withModelNames,
  withOwnConstraints,
  plan,
  returned,
  // A speaker of the app reads its own members.
  say: (speaker: { say(key: unknown): unknown }, key: unknown) => speaker.say(key),
  anchored: (request: object) => call(request, anchor),
};
/** Run an operation of Rust, such as `widgets.prepare` or `tree.layout`. */
export function content(op: string, ...args: unknown[]) {
  return checkedProject("live_actions", op, args, undefined, undefined, ports);
}
/** What each rule does with a value, by its name. Rust holds the table. */
export const ACTIONS: Record<string, (found: any, value: any, context?: any) => any> = content(
  "registry.table",
  (name: string) => bind("registry.act", name),
);
export function readContent(node: object, pass?: string, plan?: unknown) {
  return content("content.readContent", node, pass, plan);
}
