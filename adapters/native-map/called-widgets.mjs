// A widget in whose place other views stand. A widget or a function of the app has the views that
// its code returned for the state on show (`result` beside its `type`). Some classes show what a builder
// returned instead of themselves, such as the `errorBuilder` of an image that failed to load:
// `replacedBy` of rules/input/content names the arguments of each class, the one that decides first.
// An argument with `of` counts only when it holds one of these classes, with the arguments that are
// named there: an item of a menu whose own menu is a palette shows that palette.
import { returned } from "./callback-results.mjs";

const isView = (value) => typeof value === "string" || typeof value?.type === "string";
const hasResult = (value) => value !== null && typeof value === "object" && (Object.hasOwn(value, "result") || isView(value));

const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** The view that an entry of `replacedBy` finds in a widget. */
function viewOf(entry, widget, nameOf) {
  const { argument, of } = typeof entry === "string" ? { argument: entry } : entry;
  const value = widget.arguments?.[argument];
  if (!hasResult(value)) return;
  const wanted = of && of[nameOf(value.type, of)];
  return (of ? wanted && Object.entries(wanted).every(([name, word]) => lastName(value.arguments?.[name]) === word) : true) ? returned(value) : undefined;
}

/** The view that stands in the place of a widget, which can have a builder of its own again. */
export function standIn(rules, widget, nameOf) {
  if (typeof widget?.type === "string" && isView(widget.result)) return standIn(rules, widget.result, nameOf);
  const entries = rules?.[nameOf(widget?.type, rules)] ?? [];
  const view = entries.map((entry) => viewOf(entry, widget, nameOf)).find((one) => one !== undefined);
  return isView(view) ? standIn(rules, view, nameOf) : widget;
}

/** The reason why a widget of the app shows nothing: neither its class is known nor what its code
 * returned. Classes of Flutter come with their library, such as `widgets.Text`. */
export function withoutResult({ platform, type, ...given }, isKnown) {
  const isTold = ["children", "facts", "declares", "control"].some((name) => given[name] !== undefined) || Object.keys(given.arguments ?? {}).length > 0;
  if (platform !== "flutter" || isTold || !/^[A-Z]\w*$/.test(type ?? "") || isKnown(type)) return;
  return `What ${type} of the app builds is not known`;
}
