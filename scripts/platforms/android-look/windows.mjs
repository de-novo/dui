import { android } from "../../../adapters/native-map/rust.mts";
// Menus and dialogs: what opens in a window of its own over a page.
const { centred, look, rule, text } = android.views;

export function menu(facts) {
  const { width } = facts.size("menu");
  return look({
    name: "menu",
    style: { direction: "column", minWidth: width, borderRadius: facts.corner("menu"), background: facts.paint("menu", "fill", "$background"), color: "$textPrimary", elevation: facts.elevation("menu") },
    // The list under a spinner or a field is as wide as that view, or as its rows.
    when: ["spinner", "completion"].map((variant) => rule([`variant:${variant}`], { minWidth: 0 })),
    parts: [
      { name: "items", style: { direction: "column" }, slot: "content" },
      // What a field says under its suggestions begins at the edge of the list.
      text("hint", "subhead", { paddingX: facts.label("menu.completion", 2).frame.x, color: facts.textColor("menu.completion", "$textPrimary", 2) }),
    ],
  });
}

/// An item keeps its color when it is disabled: its text appearance has one color only.
export function menuItem(facts) {
  const { height, width } = facts.size("menu-item");
  const box = facts.view("menu-item-checked", "CheckBox");
  const side = facts.label("menu-item").frame.x;
  facts.textColor("menu-item-disabled", "$textPrimary");
  const words = (name, style) => text(name, "menu", { whiteSpace: "nowrap", ...style });
  // The rows of the lists under a spinner and under a field are texts of their own layouts.
  const plain = (variant, color) => {
    const id = `menu-item.${variant}`;
    return rule([`variant:${variant}`], { height: facts.size(id).height, paddingX: facts.label(id).frame.x, color: facts.textColor(id, color) });
  };
  return look({
    name: "item",
    style: { alignItems: "center", height, width: "fill", paddingStart: side, paddingEnd: width - box.x - box.width, gap: 16, color: facts.textColor("menu-item", "$textPrimary") },
    when: [rule(["variant:header"], { color: "$accent" }), plain("spinner", "$label"), plain("completion", "$textPrimary")],
    parts: [
      { name: "icon", style: { square: 24 }, slot: "icon" },
      { name: "texts", style: { direction: "column", grow: 1, shrink: 1 }, parts: [words("label"), words("content"), words("shortcut", { color: "$textSecondary" })] },
      { name: "box", only: ["checked"], style: { ...centred, square: box.width, color: "$accent" }, parts: [{ name: "mark", style: { square: 18 }, glyph: "checkedBox" }] },
    ],
  });
}

/// What a dialog has between its title and its buttons: the message of an alert, the message and
/// the field of a preference row, or a list with one choice.
function dialogContent(facts, id, panel) {
  const [message, note] = [facts.label(id, 1).frame, facts.label(`${id}.field`, 1).frame];
  const [box, field] = [facts.case(`${id}.field`).parts.nodes.find((node) => node.id === "edittext_container").frame, facts.view(`${id}.field`, "EditText")];
  const bare = facts.size(`${id}.choices-spinner`).height;
  const [lists, rows] = [facts.view(`${id}.choices-spinner`, "RecycleListView"), facts.view(`${id}.choices-spinner`, "CheckedTextView", 1)];
  const spacer = facts.label(id).frame.y;
  const inset = field.x - box.x;
  // A list keeps this room where no title or no buttons stand at its end.
  const end = bare - rows.y - rows.height;
  if (lists.y + lists.height !== bare) throw new Error("the list does not end with its dialog");
  return [
    {
      ...text("text", "subhead", { paddingX: message.x, minHeight: panel("contentPanel").height }),
      when: [
        rule(["!slot:title"], { paddingTop: spacer }),
        rule(["!slot:actions"], { paddingBottom: spacer }),
        rule(["variant:field"], { paddingX: note.x - box.x, paddingTop: note.y - box.y, paddingBottom: field.y - note.y - note.height - inset, minHeight: 0, color: facts.textColor(`${id}.field`, "$textSecondary", 1), fontSize: 14 }),
      ],
    },
    {
      name: "content",
      style: { direction: "column" },
      when: [rule(["variant:field"], { padding: inset }), rule(["variant:choices", "!slot:title"], { paddingTop: end }), rule(["variant:choices", "!slot:actions"], { paddingBottom: end })],
      slot: "content",
    },
  ];
}

/// The window of a dialog; an alert has the same one.
export function dialog(facts) {
  const id = "alert-dialog";
  const panel = (name) => facts.case(id).parts.nodes.find((node) => node.id === name).frame;
  const title = facts.label(id).frame;
  const icon = facts.view(`${id}.field`, "ImageView");
  const bar = panel("buttonPanel");
  const [first, last] = [facts.view(id, "Button"), facts.view(id, "Button", 1)];
  const [above, side] = [first.y - bar.y, bar.width - last.x - last.width];
  return look({
    name: "surface",
    style: { direction: "column", minWidth: 280, borderRadius: facts.corner(id), background: facts.paint(id, "fill", "$background"), color: facts.textColor(id, "$textPrimary"), elevation: facts.elevation(id) },
    parts: [
      {
        name: "title-row",
        only: ["slot:title"],
        style: { alignItems: "center", paddingTop: title.y, paddingX: title.x },
        // The room under a title goes with what the framework itself puts there.
        when: ["slot:text", "variant:choices"].map((shown) => rule([shown, "!variant:field"], { paddingBottom: facts.view(id, "Space").height })),
        parts: [{ name: "icon", style: { square: icon.width, marginEnd: facts.label(`${id}.field`).frame.x - icon.x - icon.width }, slot: "icon" }, text("title", "title")],
      },
      ...dialogContent(facts, id, panel),
      { name: "buttons", style: { justifyContent: "end", padding: [above, side, above, side] }, slot: "actions" },
    ],
  });
}
