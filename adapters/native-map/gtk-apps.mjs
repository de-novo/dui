// What GTK's app choosers show: a row for each application that can open the file, in groups with
// a name, and the buttons of the dialog. Which applications are installed is a fact of the
// machine, so the state gives them; the words are those that GTK writes in English.
//
// https://docs.gtk.org/gtk4/class.AppChooserWidget.html says which groups show; their order, their
// names and the row that is selected were read in the reference host (scripts/platforms/gtk-host,
// cases `app-picker-*`).
const isApp = (value) => typeof value?.name === "string";

/** The groups in their order: the property that shows each, whether it does when the app says
 * nothing, its name, and which applications it holds. GTK names no application of a group twice in
 * it, but one that is in two groups has two rows. */
const GROUPS = [
  ["show-default", false, "Default App", (app) => app.isDefault === true],
  ["show-recommended", true, "Recommended Apps", (app) => app.isRecommended === true],
  ["show-other", false, "Other Apps", () => true],
];

const row = ({ name, icon }, state) => ({
  control: { kind: "app-row", ...(state.length ? { state } : {}) },
  slots: { ...(icon ? { icon: [icon] } : {}), label: [name] },
  content: [],
});
const heading = (label) => ({
  control: { kind: "app-row", variant: "heading" },
  slots: { label: [label] },
  content: [],
});
const button = (label, more = {}) => ({
  control: { kind: "button", ...more },
  content: [label],
});

function appRows(apps, given, chosen) {
  const isFlat = given["show-all"] === true;
  const rows = [];
  let isFirst = true;
  for (const [property, usual, label, holds] of GROUPS) {
    const shown = isFlat ? property !== "show-default" : (given[property] ?? usual);
    const held = shown ? apps.filter(holds) : [];
    if (held.length && !isFlat) rows.push(heading(label));
    for (const app of held) {
      rows.push(row(app, isFirst ? chosen : []));
      isFirst = false;
    }
  }
  return rows;
}

/** A list without groups holds an application once for each group that has it, side by side. */
const sideBySide = (rows) =>
  rows
    .map(({ slots }) => slots.label[0])
    .filter((name, at, all) => all.indexOf(name) === at)
    .flatMap((name) => rows.filter(({ slots }) => slots.label[0] === name));

export const gtkAppsActions = {
  /** `installed`: whether the list has the focus, as it does in a dialog. */
  installed(found, value, { rule, given }) {
    if (!Array.isArray(value) || value.length === 0 || !value.every(isApp)) return false;
    // The name of the group for related applications was not measured.
    if (given["show-fallback"] === true) return false;
    // Nor was the application for the type among the rows of a list without groups.
    if (given["show-all"] === true && given["show-default"] === true) return false;
    const chosen = ["selected", ...(rule.installed === "focused" ? ["focused"] : [])];
    const rows = appRows(value, given, chosen);
    if (rows.length === 0) return false;
    found.children.push(...(given["show-all"] === true ? sideBySide(rows) : rows));
  },
  /** The buttons under the list. Without a list of applications nothing says that one is chosen,
   * and GTK then has the last button disabled. */
  appButtons(found, _value, { rule, given }) {
    const isEmpty = given[rule.appButtons] !== undefined && given[rule.appButtons].length === 0;
    found.slots["view-all"] = [button("View All Apps")];
    found.slots.actions = [
      button("Cancel"),
      button("Select", { variant: "suggested", ...(isEmpty ? { state: ["disabled"] } : {}) }),
    ];
  },
};
