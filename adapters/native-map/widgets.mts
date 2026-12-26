// The shared catalog is installed on import. Action handlers still run in
// Node and need the original facts as well as the ordered argument names.
import { bindingFor, environmentInputs } from "./content.mts";
import { transfer } from "./inputs.mts";

type Node = {
  children?: unknown;
  facts?: unknown;
  declares?: unknown;
  control?: unknown;
  platform: string;
  type?: string;
  kind?: string;
  style?: string;
  arguments?: Record<string, { facts?: object[] }>;
};
type Rule = { when?: unknown; hidden?: unknown; unless?: unknown; default?: unknown };
type Addition = { states?: string[]; numbers?: object; variant?: string };
const widget = (action: string | object, value: unknown) =>
  transfer({ op: "widget", action }, value);
const input = ({ platform, type, kind, style, arguments: given }: Node) => ({
  platform,
  type,
  kind,
  style,
  arguments: given,
});
function presence(node: Node) {
  return Object.fromEntries(
    (["children", "facts", "declares", "control"] as const)
      .filter((k) => node[k] !== undefined)
      .map((key) => [key, true]),
  );
}
export function prepare(node: Node) {
  const result = widget("prepare", { ...input(node), ...presence(node) });
  result.inside = result.inside.flatMap((name: string) => node.arguments?.[name]?.facts ?? []);
  return result;
}
export const contentPlan = (node: Node, plan = "all") => widget({ plan }, input(node));
export const readControl = (node: Node) => widget("control", input(node)) ?? undefined;
export const styled = (platform: string, node: Node) =>
  widget("styled", { platform, type: node.type, arguments: node.arguments }) ?? undefined;
export const entryControl = (rule: object, { shown: parent }: { shown?: object }) =>
  widget("entry", { rule, parent });
export const withFacts = (control: object, ...sources: Addition[]) =>
  widget("facts", {
    control,
    facts: sources.map(({ states, numbers, variant }) => ({ states, numbers, variant })),
  });
export const isNaming = (rule: object) => widget("naming", rule);
export const holds = ({ when, hidden, unless, default: defaults }: Rule, given: object) =>
  widget("holds", { rule: { when, hidden, unless, default: defaults }, given });
export const maskActions = {
  cellMasks(_found: object, value: unknown) {
    if (widget("mask", value) === null) return false;
  },
};

export function withBetween(control: object | undefined, children: unknown[]) {
  if (children.length < 2) return children;

  return control
    ? children.flatMap((child, index) => (index ? [{ control }, child] : [child]))
    : children;
}

export const declarations = (pairs: object[], from: object) =>
  pairs.length ? widget("declarations", pairs).map((item: object) => ({ ...item, from })) : [];

type Slots = { actions?: ({ type: string } | string)[]; text?: unknown[] };
export function dialogSlots(slots: Slots, rule: object, platform: string) {
  const buttons = slots.actions?.map(
    (item) => typeof item === "string" || bindingFor(platform, item.type)?.kind === "button",
  );
  return widget("dialog", { slots, rule, buttons });
}
export const offeredRoom = (
  content: object[],
  rule: object,
  { sizing: size }: { sizing?: unknown },
) => widget("offered", { content, rule, size });
export const sizingActions = {
  startsAs(found: { numbers: Record<string, number> }, value: unknown, { rule }: { rule: object }) {
    const names = widget("starts", { value, rule });
    if (!names.length) return false;
    if (names[0]) found.numbers[names[0]] = 1;
  },
};

type Written = { lastShows?: string; style: unknown[]; children: unknown[] };
const passwordAction =
  (password: string) =>
  (found: Written, value: unknown, { rule, given }: { rule: object; given: object }) => {
    const result = widget({ password }, { value, rule, given, lastShows: found.lastShows });
    if (!result) return false;
    if (result.lastShows !== undefined) found.lastShows = result.lastShows;
    if (result.style) found.style.push(result.style);
    if (result.child !== undefined) found.children.push(result.child);
  };
export const hiddenTextActions = {
  masked: passwordAction("masked"),
  sign: passwordAction("sign"),
  lastShows: passwordAction("lastShows"),
};

export function withLastLetter(slots: Slots, mask?: string) {
  if (!mask || !slots.text) return slots;
  const answer = widget("lastLetter", { text: slots.text, mask });
  return answer === null ? slots : { ...slots, text: [answer] };
}

export const atPlace = (
  node: Node & { environment?: object; unread?: string[] },
  outer: object,
  platform: string,
) => {
  const { type, arguments: given, environment, unread } = node;
  if (
    !environment &&
    !Object.keys(outer ?? {}).length &&
    !environmentInputs(platform).some((k) => given && Object.hasOwn(given, k))
  )
    return node;
  const patch = widget("place", {
    node: { type, arguments: given, environment, unread },
    outer,
    platform,
  });
  return { ...node, ...patch };
};
export const statesAt = (env: object | undefined, platform: string, control: object) =>
  env ? widget("states", { env, platform, control }) : [];
