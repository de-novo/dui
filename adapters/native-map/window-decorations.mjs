// The buttons of a window in the order that a GTK decoration layout names them:
// `minimize:maximize,close` puts one before the title and two after it.
// https://docs.gtk.org/gtk4/property.Settings.gtk-decoration-layout.html
const BUTTONS = ["minimize", "maximize", "close"];

/** The names on both sides of the colon. No window of GTK 4 has the fallback menu. */
function sidesOf(layout) {
  if (typeof layout !== "string") return;
  const [start, end = []] = layout.split(":").map((side) => side.split(",").map((name) => name.trim()).filter((name) => name && name !== "menu"));
  return { start, end };
}
const sideOf = (value) => String(value ?? "start").toLowerCase().replace("gtk_pack_", "");

/** Marks the buttons that one side leaves out. The icon of the window is a picture that the
 * layout does not hold, and the look draws the buttons in one order only. */
function ownButtons(found, layout, side) {
  const names = sidesOf(layout)?.[side];
  if (!names || names.join() !== BUTTONS.filter((name) => names.includes(name)).join()) return false;
  for (const name of BUTTONS) if (!names.includes(name)) found.numbers[`without-${name}`] = 1;
}

/** Puts the buttons of both sides around the title of a header bar. */
function besideTitle(found, layout, { hidden, start, end }, given) {
  const sides = sidesOf(layout);
  if (!sides) return false;
  if (given[hidden] === false) return;
  const add = (side, slot, order) => {
    if (!sides[side].length) return;
    const buttons = [{ type: "GtkWindowControls", arguments: { side, "decoration-layout": layout } }];
    found.slots[slot] = order(buttons, found.slots[slot] ?? []);
  };
  add("start", start, (buttons, others) => [...buttons, ...others]);
  add("end", end, (buttons, others) => [...others, ...buttons]);
}

export function decorations(found, layout, { rule: { decorations: rule, unless }, given }) {
  // The layout of the desktop counts only for a widget without its own.
  if (unless && (given[unless] ?? null) !== null) return;
  return rule.side ? ownButtons(found, layout, sideOf(given[rule.side])) : besideTitle(found, layout, rule, given);
}
