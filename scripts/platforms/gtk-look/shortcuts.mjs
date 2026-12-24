// The window that lists an app's keyboard shortcuts: a page of groups in columns, whose rows show
// a key or the picture of a gesture beside its title.
import { FAINT, look, text } from "./shared.mjs";

const PAGE = "keyboard-shortcuts-window-height-12";
const PAGES = "keyboard-shortcuts-window-height-6";
const GESTURE = "keyboard-shortcuts-row-pinch";
const right = ({ x, width }) => x + width;
const low = ({ y, height }) => y + height;

/// The distances of a page. Its first four labels are the title of the group, two keys with the
/// plus between them, and the title of the first row.
function places(facts) {
  const [group, second] = [0, 1].map((at) => facts.node(PAGE, "shortcuts-group", at));
  const besides = facts.case(PAGE).parts.nodes.filter(({ name, frame }) => name === "shortcuts-group" && frame.x > group.x)[0].frame;
  const [title, key, plus, single, name] = [0, 1, 2, 3, 4].map((at) => facts.node(PAGE, "label", at));
  const [first, next] = [0, 2].map((at) => facts.node(PAGE, "shortcut", at));
  const word = facts.label(PAGE, 1).frame;
  const section = facts.node(PAGE, "shortcuts-section");
  const stack = facts.node(PAGE, "stack");
  return {
    key,
    single,
    room: section.x - stack.x,
    betweenGroups: second.y - low(group),
    betweenColumns: besides.x - right(group),
    belowTitle: first.y - low(title),
    betweenRows: next.y - low(first),
    betweenKeys: plus.x - right(key),
    besideKeys: name.x - right(single),
    padding: word.x - key.x,
    // Twice as far as the text stands above the middle of its key.
    foot: 2 * (key.y - word.y) + key.height - word.height,
    lead: key.y - first.y,
  };
}

const lying = (name, gap) => ({ name, style: { alignItems: "start", gap } });
export function shortcutsSection(facts) {
  const { betweenColumns } = places(facts);
  return look({ ...lying("section", betweenColumns), parts: [{ ...lying("content", betweenColumns), slot: "content" }] });
}

export const shortcutsColumn = (facts) => look({ name: "column", parts: [{ name: "content", style: { direction: "column", gap: places(facts).betweenGroups }, slot: "content" }] });

/// The keys of all rows of a group take the width of the widest, so its rows are a table.
export function shortcutsGroup(facts) {
  const { belowTitle, betweenRows } = places(facts);
  const root = {
    name: "group",
    style: { direction: "column", color: "$text" },
    parts: [
      { name: "title", type: "bold", style: { whiteSpace: "nowrap", paddingBottom: belowTitle - betweenRows }, slot: "title" },
      { name: "content", type: "body", style: { display: "table" }, slot: "content" },
    ],
  };
  return { ...look(root), hands: ["number:in-group=1"] };
}

const IN_GROUP = "has:in-group";

/// The keys in a slot with a plus between them. A letter has a square of its own; `word`, `word-2`
/// and so on name the keys with more. `cap` is what a key of the theme looks like.
function keyLine(facts, cap, slot) {
  const { betweenKeys, single, padding, lead, foot } = places(facts);
  const plus = { name: "plus", only: ["!first"], style: { opacity: FAINT, marginEnd: betweenKeys }, text: "+" };
  const key = { name: "key", type: "small", style: { alignItems: "center", justifyContent: "center", width: single.width, height: single.height, marginTop: lead, paddingBottom: foot, ...cap }, when: [{ if: ["current:word"], style: { width: "auto", paddingX: padding - (cap.border ?? 0) } }], slot: "item" };
  const pair = { name: "pair", style: { alignItems: "center" }, when: [{ if: ["!last"], style: { marginEnd: betweenKeys } }], repeat: `slot:${slot}`, parts: [plus, key] };
  return { name: "line", style: { alignItems: "center" }, parts: [pair] };
}

export const shortcutLabel = (facts, cap) => look({ ...keyLine(facts, cap, "content"), name: "row", type: "body", style: { alignItems: "center", color: "$text" } });

export function shortcutsRow(facts, cap) {
  const { betweenRows, besideKeys } = places(facts);
  const [image, words] = [facts.node(GESTURE, "image"), facts.node(GESTURE, "box", 1)];
  if (words.x - right(image) !== besideKeys) throw new Error("a key and a gesture stand apart from their titles by other distances");
  const cell = { if: [IN_GROUP], style: { display: "table-cell", verticalAlign: "middle", paddingTop: betweenRows } };
  const lines = [text("title"), { name: "subtitle", style: { whiteSpace: "nowrap", opacity: FAINT }, slot: "subtitle" }, { name: "content", slot: "content" }];
  return look(
    {
      name: "row",
      type: "body",
      style: { alignItems: "center", color: "$text" },
      when: [{ if: [IN_GROUP], style: { display: "table-row" } }],
      parts: [
        { name: "keys", only: ["!has:gesture"], when: [cell], parts: [keyLine(facts, cap, "keys")] },
        { name: "picture", only: ["has:gesture"], when: [cell], parts: [{ name: "place", style: { square: image.width }, parts: [{ name: "icon", style: { square: image.width, fontSize: image.width }, slot: "icon" }] }] },
        { name: "words", style: { paddingStart: besideKeys }, when: [cell], parts: [{ name: "lines", style: { direction: "column" }, parts: lines }] },
      ],
    },
    [{ if: ["has:gesture", "!slot:icon"], what: "The picture that the toolkit brings for a gesture; its place is kept" }],
  );
}

/// `bar` and `controls` are the look of the theme's title bar and of its window buttons, `find` a
/// button with an icon, `page` what a button of the pages looks like, and `line` the color of the
/// window's edges, with `inside` between them.
export function shortcutsWindow(facts, { bar, controls, find, page, line, inside }) {
  const { room } = places(facts);
  const [body, above] = [facts.node(PAGES, "stack"), facts.node(PAGES, "headerbar")];
  // The buttons may stand a little below the middle of the header.
  const [middle, sought] = [above, facts.node(PAGES, "button", 3)].map(({ y, height }) => y + height / 2);
  const pages = facts.case(PAGES).parts.nodes.filter(({ classes }) => classes?.includes("text-button")).map(({ frame }) => frame);
  const [edge, inner] = [1, 3];
  facts.paint(PAGE, "frame.0.2", line, { ground: inside });
  facts.paint(PAGE, "frame.1.2", inside);
  facts.paint(PAGE, "frame.2.2", line, { ground: "$window" });
  const frame = (name, at, border, borderColor) => ({ name, only: ["has:solid"], style: { position: "absolute", inset: at, border, borderColor } });
  const parts = bar.parts.map((part) => {
    if (part.name === "start") return { ...part, parts: [find] };
    if (part.name === "end") return { ...part, parts: [{ ...controls, name: "buttons", parts: controls.parts.filter(({ name }) => name !== "maximize") }] };
    return { ...part, parts: [{ ...part.parts[0], text: "Shortcuts" }] };
  });
  return look(
    {
      name: "window",
      type: "body",
      style: { direction: "column", background: "$window", color: "$text", overflow: "hidden", boxShadow: "0px 3px 9px 1px #00000080", borderTopLeftRadius: 15, borderTopRightRadius: 15 },
      // Where nothing composes the windows, a frame stands for the shadow.
      when: [{ if: ["has:solid"], style: { boxShadow: "none", borderTopLeftRadius: 0, borderTopRightRadius: 0, paddingX: above.x, paddingTop: above.y, paddingBottom: edge + inner + edge } }],
      parts: [
        // The header lies over the inner line.
        frame("edge", 0, edge, `${line} over ${inside}`),
        frame("inside", edge, inner, inside),
        frame("line", edge + inner, edge, `${line} over $window`),
        { ...bar, name: "header", style: { ...bar.style, position: "relative" }, when: [...(bar.when ?? []), { if: ["has:solid"], style: { height: above.height, paddingTop: Math.max(0, 2 * (sought - middle)) } }], parts },
        { name: "content", style: { grow: 1, padding: room }, when: [{ if: ["has:solid"], style: { paddingStart: room + body.x - above.x } }], slot: "content" },
        {
          name: "pages",
          only: ["slot:pages"],
          style: { justifyContent: "center", gap: pages[1].x - right(pages[0]), paddingBottom: low(body) - low(pages[0]) },
          parts: [{ name: "page", style: { alignItems: "center", justifyContent: "center", square: pages[0].width, borderRadius: pages[0].width / 2, ...page.style }, when: [{ if: ["first"], style: page.on }], repeat: "slot:pages", parts: [{ name: "number", type: page.type, slot: "item" }] }],
        },
      ],
    },
    ["The exact shadow of a window", "The outline of the symbolic icon; an equivalent simple shape is drawn"],
  );
}
