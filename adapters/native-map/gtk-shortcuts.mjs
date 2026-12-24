// What GTK writes itself in a window of keyboard shortcuts: the text of a gesture, and the columns
// that the groups of a section fill.
//
// https://docs.gtk.org/gtk4/enum.ShortcutType.html
// https://docs.gtk.org/gtk4/property.ShortcutsSection.max-height.html
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const lastName = (value) => String(value).split(".").at(-1).replace(/^GTK_SHORTCUT_/, "").toLowerCase().replaceAll("_", "-");

/** The most columns of a page that the reference host drew. */
const COLUMNS = 2;

/** The lines of a group: its title and one for each shortcut. */
function linesOf(group) {
  const rows = group.arguments?.children ?? [];
  return Array.isArray(rows) && rows.every(isNode) ? rows.length + 1 : undefined;
}

/** The groups in columns of at most `most` lines, in their order. */
function filled(groups, most) {
  const columns = [];
  let left = 0;
  for (const group of groups) {
    const lines = linesOf(group);
    if (lines === undefined) return;
    if (!columns.length || lines > left) {
      columns.push([]);
      left = most;
    }
    columns.at(-1).push(group);
    left -= lines;
  }
  return columns;
}

export const gtkShortcutsActions = {
  /** A shortcut that is a gesture shows a picture in place of keys. GTK writes the text below the
   * title for the gestures it knows, and leaves both to the app for another one. */
  gesture(found, value, { rule, given }) {
    const name = lastName(value);
    if (name === "accelerator") return;
    if (!name.startsWith("gesture")) return false;
    found.numbers.gesture = 1;
    if (name === "gesture") return;
    found.variant = name.slice("gesture-".length);
    const text = given.subtitle ?? rule.gesture[name];
    if (text === undefined) return false;
    if (given.subtitle === undefined) (found.slots.subtitle ??= []).push(text);
  },
  /** The one section on show: the one that the window names, or the first. How the title bar of a
   * window with several sections looks is not measured, so that stays open. */
  shownSection(found, value, { rule, given }) {
    const sections = [value].flat();
    if (!sections.every(isNode)) return false;
    const name = given[rule.shownSection];
    const at = name == null ? 0 : sections.findIndex((section) => section.arguments?.[rule.shownSection] === name);
    if (at < 0) return false;
    found.children.push(...sections.slice(at, at + 1));
    if (sections.length > 1) return false;
  },
  /** The groups of a section, in as many columns as they need. Which groups a page of several
   * shows is not documented, so that stays open. */
  keyColumns(found, value, { rule, given }) {
    const most = given[rule.keyColumns] ?? rule.else;
    if (!Array.isArray(value) || !value.every(isNode) || !Number.isFinite(most)) return false;
    const columns = filled(value, most);
    if (!columns) return false;
    found.children.push(...columns.slice(0, COLUMNS).map((content) => ({ control: { kind: "keyboard-shortcuts-column" }, content })));
    if (columns.length > COLUMNS) return false;
  },
};
