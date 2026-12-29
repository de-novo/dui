import { android } from "../../../adapters/native-map/rust.mts";
// The room that a toolbar keeps free at its two ends (`contentInsetStart` and the like of
// https://developer.android.com/reference/android/widget/Toolbar). A title starts there, or behind
// the button and the margin of a title when that is further. A menu may stand in the room at the end.
const { part, rule } = android.material;

/// The margin around a title (`titleMargin` of `Widget.Toolbar`).
export const MARGIN = 4;

/// Lets the numbers `inset-start`, `inset-navigation`, `inset-end` and `inset-actions` move what a
/// bar holds. `property` keeps the room before the titles, `lead` is how far a button reaches in
/// the look, and `button` in the toolbar. `navigation` is the room that the style of the toolbar
/// keeps at the start when it has a button.
export function withInsets(control, { titles, property, lead, button = lead, navigation }) {
  const { root } = control;
  const pad = root.style.paddingX ?? 0;
  const from = (number, start, least) => ({ [property]: { times: number, plus: -start, least } });
  const behind = button + MARGIN - lead;
  control.defaults = { ...control.defaults, "inset-navigation": navigation };
  const words = part(root, titles);
  // A look that is made from another one has its own places.
  const isInset = (one) => one.if.some((condition) => condition.includes("inset-"));
  const before = words.when.filter((one) => !isInset(one) && !one.if.includes("slot:leading"));
  words.when = [
    rule(["has:inset-start"], from("inset-start", pad, MARGIN - pad)),
    rule(["slot:leading"], from("inset-navigation", lead, behind)),
    rule(["slot:leading", "has:inset-start", "less:inset-navigation=inset-start"], from("inset-start", lead, behind)),
    ...before,
  ];
  const room = (number, plus = 0) => ({ minWidth: { times: number, plus, least: 0 }, justifyContent: "end" });
  const actions = part(root, "actions");
  actions.when = [
    ...(actions.when ?? []).filter((one) => !isInset(one)),
    rule(["has:inset-end"], room("inset-end", -pad)),
    rule(["slot:actions", "has:inset-actions", "!has:inset-end or less:inset-end=inset-actions"], room("inset-actions")),
  ];
  return control;
}
