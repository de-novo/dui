// The window that lists an app's keyboard shortcuts: a page of groups in columns, whose rows show
// a key or the picture of a gesture beside its title.
import { GESTURES, gestureGlyph } from "./gestures.mjs";
import { FAINT, look, mark, text } from "./shared.mjs";
import { framed } from "./window-frame.mjs";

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
  const side = { square: image.width };
  const drawn = GESTURES.map((name) => ({ name, only: [`variant:${name}`, "!slot:icon"], style: side, glyph: gestureGlyph(name) }));
  return look(
    {
      name: "row",
      type: "body",
      style: { alignItems: "center", color: "$text" },
      when: [{ if: [IN_GROUP], style: { display: "table-row" } }],
      parts: [
        { name: "keys", only: ["!has:gesture"], when: [cell], parts: [keyLine(facts, cap, "keys")] },
        { name: "picture", only: ["has:gesture"], when: [cell], parts: [{ name: "place", style: side, parts: [{ name: "icon", style: { ...side, fontSize: image.width }, slot: "icon" }, ...drawn] }] },
        { name: "words", style: { paddingStart: besideKeys }, when: [cell], parts: [{ name: "lines", style: { direction: "column" }, parts: lines }] },
      ],
    },
    [{ if: ["has:gesture", "!slot:icon"], what: "The hand that the toolkit draws for a gesture; a simple shape says the same" }],
  );
}

const NAMED = "keyboard-shortcuts-window-sections";
/// The button that names the section on show and opens the list of the others. The header keeps
/// as much room for it as for the title of a search, whose words are GTK's own.
function sectionButton(facts, own) {
  const at = facts.case(NAMED).parts.nodes.findIndex(({ classes }) => classes?.includes("arrow-button"));
  const [button, , label, arrow] = facts.case(NAMED).parts.nodes.slice(at).map(({ frame }) => frame);
  return {
    name: "section",
    only: ["slot:section"],
    type: "bold",
    ...own,
    style: { alignItems: "center", width: button.width, height: button.height, paddingX: label.x - button.x - (own?.style?.border ?? 0), gap: arrow.x - label.x - label.width, ...own?.style },
    parts: [{ name: "word", style: { grow: 1, justifyContent: "center", whiteSpace: "nowrap" }, slot: "section" }, mark("arrow", "down")],
  };
}

/// `bar` and `controls` are the look of the theme's title bar and of its window buttons, `find` a
/// button with an icon, `page` what a button of the pages looks like, `sections` that of the button in the header, and `line` the color of the
/// window's edges, with `inside` between them.
export function shortcutsWindow(facts, { bar, controls, find, page, sections, line, inside }) {
  const { room } = places(facts);
  const [body, above] = [facts.node(PAGES, "stack"), facts.node(PAGES, "headerbar")];
  // The buttons may stand a little below the middle of the header.
  const [middle, sought] = [above, facts.node(PAGES, "button", 3)].map(({ y, height }) => y + height / 2);
  const pages = facts.case(PAGES).parts.nodes.filter(({ classes }) => classes?.includes("text-button")).map(({ frame }) => frame);
  const frame = framed(facts, PAGE, { above, line, inside });
  const parts = bar.parts.map((part) => {
    if (part.name === "start") return { ...part, parts: [find] };
    if (part.name === "end") return { ...part, parts: [{ ...controls, name: "buttons", parts: controls.parts.filter(({ name }) => !["maximize", "restore"].includes(name)) }] };
    return { ...part, parts: [{ ...part.parts[0], only: ["!slot:section"], text: "Shortcuts" }, sectionButton(facts, sections)] };
  });
  return look(
    {
      name: "window",
      type: "body",
      ...frame,
      parts: [
        ...frame.parts,
        { ...bar, name: "header", style: { ...bar.style, position: "relative" }, when: [...(bar.when ?? []), { if: ["has:solid"], style: { height: above.height, paddingTop: Math.max(0, 2 * (sought - middle)) } }], parts },
        { name: "content", style: { grow: 1, padding: room }, when: [{ if: ["has:solid"], style: { paddingStart: room + body.x - above.x } }], slot: "content" },
        {
          name: "pages",
          only: ["slot:pages"],
          style: { justifyContent: "center", gap: pages[1].x - right(pages[0]), paddingBottom: low(body) - low(pages[0]) },
          parts: [{ name: "page", style: { alignItems: "center", justifyContent: "center", square: pages[0].width, borderRadius: pages[0].width / 2, ...page.style }, when: [{ if: ["first"], style: page.on }, ...(page.away ?? [])], repeat: "slot:pages", parts: [{ name: "number", type: page.type, slot: "item" }] }],
        },
      ],
    },
    ["The exact shadow of a window", "The outline of the symbolic icon; an equivalent simple shape is drawn"],
  );
}
