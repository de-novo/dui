// The caller owns sibling lookup and the identity of the no-write token.
// The Rust reader validates a complete resolved value before projecting it.
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import { call } from "./rust.mts";

export const NOTHING = Symbol("sets nothing");
export const ANDROID_KINDS = new Set(call({ android: "names" }));

export function androidValue(android, value, binding) {
  if (binding) {
    const answer = call({ reader: { op: "declaration", action: "write" }, value: { ...binding, android: value } });
    return answer?.skip ? NOTHING : answer ?? undefined;
  }
  const result = call({ android, value });
  return result.tag === "skip" ? NOTHING : result.output;
}

export const modelGap = (value, size) => androidValue("gap", { value, size });

function sibling(kind, { siblings, aspect, color }) {
  if (!siblings) return;
  if (kind === "androidDrawable" && aspect !== "foreground")
    return siblings("Android/R.attr.layout_width", { own: true });
  if (kind === "shadowAlpha") return siblings(color);
  if (kind === "shiftedInk") return siblings("Android/R.attr.useBoundsForWidth");
}

export function convertAndroid(kind, value, unit, options = {}, binding) {
  const member =
    unit === undefined && (kind !== "shiftedInk" || value === true)
      ? sibling(kind, options)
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
    (entries) =>
      androidValue("drawableFields", {
        entries: entries.map(({ fact, rule }) => ({ fact, part: rule.part })),
        writes: background.writes,
      }),
    "The drawable needs its owning shape, resolved fields and compatible geometry",
  ],
  layerTransform: [
    (entries) =>
      androidValue("group", {
        entries: entries.map(({ fact: { value, unit }, rule }) => ({
          fact: { value, unit },
          rule: { part: rule.part, unit: rule.unit },
        })),
      }),
    "Native transform parts are invalid or compose in an undocumented order",
  ],
};
