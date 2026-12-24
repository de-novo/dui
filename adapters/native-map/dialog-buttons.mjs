// The buttons of a dialog that the platform arranges itself. AppKit and SwiftUI make every
// button large, pick the default one, move the way out to the end and add buttons that the
// application left out. A `$dialog` rule of rules/input/content.v1.json has the choices of a
// class; the AppKit reference host measured them (the cases alert-dialog-*).

const isText = (value) => typeof value === "string";
const lastName = (value) => (isText(value) ? value.split(".").at(-1) : undefined);
const given = (item) => item.arguments ?? {};
// What only the dialog reads.
const OWN = ["keyboardShortcut", "role"];

/** What a button is for: `cancel`, `destructive` or nothing special. */
function roleOf(item, { cancelTitle }) {
  // AppKit knows the way out by its title.
  if (cancelTitle !== undefined && given(item).title === cancelTitle) return "cancel";
  if (given(item).hasDestructiveAction === true) return "destructive";
  return lastName(given(item).role) ?? lastName(item.type);
}

/** The button that Return presses: the one the application names, or the first one. */
function defaultOf(buttons, rule) {
  const named = buttons.find((item) => lastName(given(item).keyboardShortcut) === "defaultAction");
  if (named) return named;
  // AppKit gives Return to the button added first, or to none when that one is the way out;
  // SwiftUI looks for the first that is not.
  const first = rule.cancelTitle === undefined ? buttons.find((item) => roleOf(item, rule) !== "cancel") : buttons[0];
  const isPlain = first && !["cancel", "destructive"].includes(roleOf(first, rule)) && given(first).keyEquivalent === undefined;
  return isPlain ? first : undefined;
}

/** The buttons in the order the dialog shows them, with what it makes of each. */
function arranged(items, rule) {
  const buttons = items.map((item) => (isText(item) ? { type: rule.type, arguments: { title: item } } : item));
  if (!buttons.length) buttons.push({ type: rule.type, arguments: { title: rule.ok } });
  else if (rule.cancel && !buttons.some((item) => roleOf(item, rule) === "cancel")) {
    const isAdded = rule.cancel.when === "always" || buttons.some((item) => roleOf(item, rule) === rule.cancel.when);
    if (isAdded) buttons.push({ type: rule.type, arguments: { title: rule.cancel.title, role: "cancel" } });
  }
  const chosen = defaultOf(buttons, rule);
  const shown = buttons.map((item) => {
    const rest = Object.fromEntries(Object.entries(given(item)).filter(([name]) => !OWN.includes(name)));
    const destroys = roleOf(item, rule) === "destructive";
    const dialogRole = item === chosen ? "default" : destroys ? "destructive" : undefined;
    return { isLast: roleOf(item, rule) === "cancel", item: { ...item, arguments: { controlSize: rule.size, ...rest, ...(dialogRole ? { dialogRole } : {}) } } };
  });
  return [...shown.filter(({ isLast }) => !isLast), ...shown.filter(({ isLast }) => isLast)].map(({ item }) => item);
}

/** What an alert of iOS makes of a button: an action of UIKit, with its role as the style. */
function actionOf(item, rule) {
  if (isText(item)) return { type: rule.type, arguments: { title: item } };
  const { _: title, label, disabled } = given(item);
  const role = roleOf(item, rule);
  const style = ["cancel", "destructive"].includes(role) ? { style: role } : {};
  return { type: rule.type, arguments: { title: title ?? label, ...style, ...(disabled === true ? { isEnabled: false } : {}) } };
}

/** What a button says, for a page that draws the buttons of the application itself. */
const labelOf = (item, { unnamed = {} }) => (isText(item) ? undefined : (given(item).title ?? given(item)._ ?? given(item).label ?? unnamed[item.type])) ?? item;

/** What such a page says on its buttons. One with more than `most` of them keeps the first and
 * shows the others in the menu of a second one, and one without any has the button `usual`. */
function labelsOf(actions, rule) {
  const { most = Infinity, rest, usual } = rule;
  if (!actions.length) return usual === undefined ? [] : [usual];
  const labels = actions.flatMap((item) => labelOf(item, rule));
  return labels.length > most ? [labels[0], rest] : labels;
}

/** The slots of a dialog as the platform fills them. Among the actions of an application, only
 * the buttons are buttons; a text field stands above them. */
export function dialogSlots({ actions = [], content = [], ...slots }, rule, isButton) {
  if (rule.labels) {
    const labels = labelsOf(actions, rule);
    return { ...slots, ...(content.length ? { content } : {}), ...(labels.length ? { actions: labels } : {}) };
  }
  const fields = actions.filter((item) => !isText(item) && !isButton(item));
  const above = [...content, ...fields];
  // `hides`: the role that the platform shows no button for.
  const own = actions.filter((item) => !fields.includes(item) && !(rule.hides && !isText(item) && roleOf(item, rule) === rule.hides));
  const buttons = rule.size ? arranged(own, rule) : (own.length ? own : [rule.ok].filter(isText)).map((item) => actionOf(item, rule));
  return { ...slots, ...(buttons.length ? { actions: buttons } : {}), ...(above.length ? { content: above } : {}) };
}
