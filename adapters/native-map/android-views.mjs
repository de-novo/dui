// The view reader requests siblings in SDK order. An observed missing
// sibling is distinct from one that has not been requested yet.
import { call } from "./rust.mts";
import { androidValue, NOTHING } from "./android-kinds.mjs";

export const VIEW_KINDS = new Set(call({ android: "viewNames" }));

const observed = (value) => typeof value === "number" && !Number.isFinite(value) ? {} : value;

export function convertView(kind, value, unit, options, binding) {
  const { target, owner, direction, container, axis, along, aspect, flags, edge, siblings } = options;
  const seen = {};
  const input = {
    value: observed(value), unit, seen, key: kind === "showDividers" ? String(value) : undefined,
    options: { target, owner: String(owner ?? ""), direction, container, axis, along, aspect, flags, edge },
  };
  for (;;) {
    const result = androidValue({ view: kind }, input, binding);
    if (result?.error) throw new TypeError(result.error);
    if (!result?.ask || result === NOTHING) return result;
    const name = result.ask;
    const path = name === "other" || name === "start" ? options[name] : "Android/R.attr." + name;
    const sibling = siblings?.(path, { own: true });
    seen[name] = sibling ? { value: observed(sibling.value), unit: sibling.unit } : null;
  }
}
