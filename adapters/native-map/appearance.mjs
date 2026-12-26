import { Missing } from "./missing-fact.mjs";
import { resolve } from "./style-resolution.mjs";

export const appearance = (family, value) => resolve({ family }, value);

// Replay only observations already requested. A read may throw or consume
// another fact, so each callback runs once, in the order of the requests.
export function plan(family, input, context) {
  const { rule, around, near, given } = context;
  const answers = {};
  for (;;) {
    const result = appearance(family, { ...input, rule, answers });
    if (result.error) throw new Missing(result.error);
    if (!result.slot) return result;
    const { key, slot, op, reason } = result;
    const value = op === "near" ? near(key === "near" ? rule.scaling.near : rule[key])
      : op === "take" ? (context.take(rule[key]), undefined)
      : op === "given" ? given(key)
      : around(key === "around" ? rule.scaling.around : rule[key], reason);
    answers[slot] = { value };
  }
}

export const view = (action, index = -1) => (context) => {
  const { rule, read, take, like } = context;
  const { value, path, yAxis, size } = read.at(index);
  // An explicit undefined top inset still selects the direct inset record.
  const hasTop = action === "capInsets" && value !== null && typeof value === "object" && "top" in value;
  const out = plan("view", { action, value, path, yAxis, size, hasTop }, context);
  if (out.tiles) out.model.value.repeat = rule.tiles;
  if (out.take) take(rule[out.take]);
  if (out.empty) return { gives: [] };
  if (out.model?.property === "maskBorder") {
    for (const [edge, n] of Object.entries(out.model.value.slice)) if (n === null) out.model.value.slice[edge] = NaN;
  }
  if (out.model) return { gives: [like("model", undefined, { model: out.model })] };
  if (out.content) return { gives: Object.entries(out.content).map(([property, item]) =>
    like("model", undefined, { on: "content", model: { property, value: item } })) };
  if (!Object.hasOwn(out, "value")) return {};
  if (out.align) {
    const { alignment } = value;
    out.value.alignment = { value: alignment && typeof alignment === "object" && "value" in alignment ? alignment.value : alignment };
  }
  // A non-finite computed length (for example from an absent parent
  // dimension) serializes as null. Keep it unresolved for the converter.
  for (const item of Object.values(out.value)) if (item?.unit === "dp" && item.value === null) item.value = NaN;
  return { gives: [like(out.plain ? rule.plain : rule.gives, out.value, ...(out.yAxis ? [{ yAxis: out.yAxis }] : []))] };
};
