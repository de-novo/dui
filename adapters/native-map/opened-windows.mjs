// What a widget opens in a window of its own: the dialog of a preference row, the list of a
// closed list or that under a field. `$opens` of rules/input/content.v1.json names it.
import { contentRules } from "./content-rules.mjs";
import { isAnchored, overlay } from "./overlays.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);

/** The arguments of the window, in the order of the rule: those that move or are shared, and
 * where the application gives none, what the platform or another argument says. */
function windowArguments({ takes, usual = {}, chosen }, given) {
  const entries = Object.entries(takes).map(([name, as]) => {
    const value = own(given, name) ?? own(usual, name);
    return [as, typeof value === "object" && value !== null && !Array.isArray(value) && value.like ? own(given, value.like) : value];
  });
  if (chosen) {
    const at = [own(given, chosen.among)].flat().indexOf(own(given, chosen.by));
    if (at >= 0) entries.push([chosen.as, at]);
  }
  return Object.fromEntries(entries.filter(([, value]) => value !== undefined && value !== null));
}

const matches = (when = {}, given) => Object.entries(when).every(([name, value]) => (own(given, name) ?? null) === value);

/** The widget with the window over it while `while` is true. Without that the arguments of the
 * window change nothing on the screen and are gone. */
export function withWindow(platform, node) {
  const rule = contentRules(platform, node.type).exact?.$opens;
  if (!rule) return node;
  const { [rule.state]: state, ...said } = node.arguments ?? {};
  // A controller can say whether the window is open, and what is written in it.
  const given = { ...(state?.arguments ?? state), ...said };
  const form = rule.forms.find(({ when }) => matches(when, given));
  const shared = new Set(rule.shares);
  const taken = new Set([rule.while, ...rule.forms.flatMap(({ takes, when }) => [...Object.keys(takes), ...Object.keys(when ?? {})])]);
  const rest = Object.fromEntries(Object.entries(given).filter(([name]) => shared.has(name) || !taken.has(name)));
  if (given[rule.while] !== true) return { ...node, arguments: rest };
  const window = { type: form.type, arguments: windowArguments(form, given) };
  const place = overlay(form.over, [window]);
  // How wide the list is beside its widget.
  place.declares = [...place.declares, ...Object.entries(form.box ?? {})];
  const around = isAnchored(form.over) ? [["position", "relative"]] : [];
  return { ...node, arguments: rest, declares: [...(node.declares ?? []), ...around], children: [...(node.children ?? []), place] };
}
