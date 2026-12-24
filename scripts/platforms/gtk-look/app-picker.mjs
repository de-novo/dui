// The list of the applications that can open a file, alone and in the dialog that asks for one.
import { FAINT, look, mark, text } from "./shared.mjs";

const ALL = "app-picker-all";
const NONE = "app-picker-none";
const DIALOG = "app-picker-dialog-none";
const HEADED = "app-picker-dialog-heading";
const low = ({ y, height }) => y + height;
const right = ({ x, width }) => x + width;

/// A row of the list with its icon and name, or the name of a group of rows. `chosen` says
/// what a selected row looks like.
export function appRow(facts, { ink, chosen }) {
  const [row, image, name] = [facts.node(ALL, "row"), facts.node(ALL, "image"), facts.node(ALL, "label", 1)];
  const [head, title] = [facts.node(ALL, "header"), facts.label(ALL)];
  return look({
    name: "row",
    type: "body",
    style: { alignItems: "center", width: "fill", height: row.height, paddingX: image.x - row.x, gap: name.x - right(image), color: ink },
    when: [
      ...chosen,
      {
        if: ["variant:heading"],
        type: "bold",
        style: { ...facts.font(ALL), alignItems: "start", height: head.height, paddingStart: title.frame.x - head.x, paddingTop: title.frame.y - head.y },
      },
    ],
    parts: [{ name: "icon", only: ["!variant:heading"], style: { square: image.width }, slot: "icon" }, text("name", "label")],
  });
}

/// How much larger than the text of the theme Pango draws its size `large`.
const LARGE = 1.2;

/// What the list says when it is empty: an icon over a line of text, both in the middle.
/// The block of a text with several lines is as wide as the longest one.
function empty(facts) {
  const [icon, words] = [facts.node(NONE, "image"), facts.node(NONE, "label")];
  return {
    name: "empty",
    only: ["slot:empty"],
    style: { position: "absolute", inset: 0, direction: "column", alignItems: "center", justifyContent: "center", color: "$text", opacity: FAINT },
    parts: [
      mark("icon", "apps", { square: icon.height, shrink: 0, marginTop: icon.y - facts.node(NONE, "box").y }),
      { name: "words", style: { marginTop: words.y - low(icon), fontSize: facts.font(NONE).fontSize * LARGE, textWidthBasis: "longest-line" }, slot: "empty" },
    ],
  };
}

/// `edge` is the color of the line around the list and `ink` that of its texts.
export function appPicker(facts, { edge, ink }) {
  facts.paint(ALL, "view", "$view");
  const [frame, chooser] = [facts.size(DIALOG), facts.node(DIALOG, "appchooser")];
  const [all, cancel, select] = [0, 1, 2].map((at) => facts.node(DIALOG, "button", at));
  const [heading, below] = [facts.node(HEADED, "label"), facts.node(HEADED, "appchooser")];
  const dialog = "variant:dialog";
  return look(
    {
      name: "picker",
      type: "body",
      style: { direction: "column", color: "$text" },
      when: [
        {
          if: [dialog],
          style: { width: frame.width, height: frame.height, background: "$window", paddingX: chooser.x, paddingTop: chooser.y, paddingBottom: frame.height - low(select) },
        },
      ],
      parts: [
        {
          name: "heading",
          only: [dialog, "slot:heading"],
          style: { alignSelf: "center", marginTop: heading.y - chooser.y, marginBottom: below.y - low(heading) },
          slot: "heading",
        },
        {
          name: "list",
          style: { position: "relative", direction: "column", grow: 1, shrink: 1, border: 1, borderColor: edge, background: "$view", color: ink, overflow: "hidden" },
          parts: [{ name: "rows", style: { direction: "column" }, slot: "content" }, empty(facts)],
        },
        { name: "view-all", only: [dialog, "slot:view-all"], style: { direction: "column", marginTop: all.y - low(chooser) }, slot: "view-all", stretch: true },
        {
          name: "actions",
          only: [dialog, "slot:actions"],
          style: { alignSelf: "end", marginTop: cancel.y - low(all), gap: select.x - right(cancel) },
          slot: "actions",
        },
      ],
    },
    [
      { if: ["!slot:content", "!slot:empty"], what: "The apps that are installed" },
      { if: ["slot:empty"], what: "The outline of the icon over the words of an empty list; an equivalent simple shape is drawn" },
    ],
  );
}
