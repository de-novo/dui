// A widget in whose place other views stand. A widget or a function of the app has the views that
// its code returned for the state on show (`result` beside its `type`). Some classes show what a builder
// returned instead of themselves, such as the `errorBuilder` of an image that failed to load:
// `replacedBy` of rules/input/content names the arguments of each class, the one that decides first.
import { returned } from "./callback-results.mjs";

const isView = (value) => typeof value === "string" || typeof value?.type === "string";
const hasResult = (value) => value !== null && typeof value === "object" && (Object.hasOwn(value, "result") || isView(value));

/** The view that stands in the place of a widget, which can have a builder of its own again. */
export function standIn(rules, widget, nameOf) {
  if (typeof widget?.type === "string" && isView(widget.result)) return standIn(rules, widget.result, nameOf);
  const names = rules?.[nameOf(widget?.type, rules)] ?? [];
  const name = names.find((one) => hasResult(widget.arguments?.[one]));
  const view = name && returned(widget.arguments[name]);
  return isView(view) ? standIn(rules, view, nameOf) : widget;
}
