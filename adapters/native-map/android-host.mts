// The caller owns sibling lookup and the identity of the no-write token.
// The Rust reader validates a complete resolved value before projecting it.
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import { Missing } from "./missing-fact.mts";
import { observe } from "./observations.mts";
type Fields = Record<string, any>;
import { call } from "./rust.mts";

export const NOTHING = Symbol("sets nothing");
export const ANDROID_KINDS = new Set(call({ android: "names" }));

export function androidValue(android: unknown, value: unknown, binding?: Fields) {
  if (binding) {
    const answer = call({
      reader: { op: "declaration", action: "write" },
      value: { ...binding, android: value },
    });
    return answer?.skip ? NOTHING : (answer ?? undefined);
  }
  const result = call({ android, value });
  return result.tag === "skip" ? NOTHING : result.output;
}

export const modelGap = (value: unknown, size: unknown) => androidValue("gap", { value, size });

export function convertAndroid(
  kind: string,
  value: unknown,
  unit: unknown,
  options: Fields = {},
  binding?: Fields,
) {
  const { siblings } = options;
  const query =
    siblings &&
    observe({
      op: "androidSibling",
      kind,
      unit: unit !== undefined,
      foreground: options.aspect === "foreground",
      enabled: value === true,
    });
  const member = query
    ? query.own
      ? siblings(query.path, { own: true })
      : siblings(query.option ? options[query.option] : query.path)
    : undefined;
  const extra = member && { value: member.value, unit: member.unit };
  const {
    aspect,
    axis,
    axes,
    backdrop,
    base,
    corner,
    direction,
    inset,
    mode,
    parent,
    part,
    side,
    size,
    tint,
  } = options;
  return androidValue(
    { value: kind },
    {
      value,
      unit,
      extra,
      options: {
        aspect,
        axis,
        axes,
        backdrop,
        base,
        corner,
        direction,
        inset,
        mode,
        parent,
        part,
        side,
        size,
        tint,
      },
    },
    binding,
  );
}

// Use the same projections for a resolved drawable and its separate fields.
const background = registry.entries.find((rule) => rule.input === "Android/R.attr.background");
export const ANDROID_GROUPS = {
  androidDrawable: [
    (entries: { fact: Fields; rule: Fields }[]) =>
      androidValue("drawableFields", {
        entries: entries.map(({ fact, rule }) => ({ fact, part: rule.part })),
        writes: background!.writes,
      }),
    "The drawable needs its owning shape, resolved fields and compatible geometry",
  ],
  layerTransform: [
    (entries: { fact: Fields; rule: Fields }[]) =>
      androidValue("group", {
        entries: entries.map(({ fact: { value, unit }, rule }) => ({
          fact: { value, unit },
          rule: { part: rule.part, unit: rule.unit },
        })),
      }),
    "Native transform parts are invalid or compose in an undocumented order",
  ],
};

// The view reader requests siblings in SDK order. An observed missing
// sibling is distinct from one that has not been requested yet.
export const VIEW_KINDS = new Set(call({ android: "viewNames" }));

const observed = (value: unknown) =>
  typeof value === "number" && !Number.isFinite(value) ? {} : value;

export function convertView(
  kind: string,
  value: unknown,
  unit: unknown,
  options: Fields,
  binding?: Fields,
) {
  const { target, owner, direction, container, axis, along, aspect, flags, edge, siblings } =
    options;
  const seen: Fields = {};
  const input = {
    value: observed(value),
    unit,
    seen,
    key: kind === "showDividers" ? String(value) : undefined,
    options: {
      target,
      owner: String(owner ?? ""),
      direction,
      container,
      axis,
      along,
      aspect,
      flags,
      edge,
    },
  };
  for (;;) {
    const result = androidValue({ view: kind }, input, binding);
    if (result?.error) throw new TypeError(result.error);
    if (!result?.ask || result === NOTHING) return result;
    const name = result.ask;
    const query = observe({ op: "viewSibling", name });
    const path = query.option ? options[query.option] : query.path;
    const sibling = siblings?.(path, { own: true });
    seen[name] = sibling ? { value: observed(sibling.value), unit: sibling.unit } : null;
  }
}

export function selection(select: unknown, observations: unknown) {
  const plan = androidValue({ select }, observations);
  if (plan?.error) throw new Missing(plan.error);
  return plan;
}
export function tonalScheme(seed: unknown, { style, scheme }: Fields, facts: unknown) {
  return androidValue("scheme", { seed, style, scheme, facts });
}
