// The chooser of a font: a search, the list of the fonts, a line of text in the chosen one and its
// size. The dialog puts the same chooser under a header with two buttons.
import { look, mark } from "./shared.mjs";

const ID = "font-picker";
const DIALOG = "variant:dialog";
/// The slider of the size ends at the first and the last mark, whose sizes the pictures of the
/// slider and the number beside it tell.
const [LEAST, MOST] = [6, 72];
const low = ({ y, height }) => y + height;
const right = ({ x, width }) => x + width;
const share = (value) => Math.round(value * 1e5) / 1e5;

/// The marks below the slider, as shares of the way from the first to the last one.
function marks(facts) {
  const places = facts.case(ID).parts.nodes.filter(({ name }) => name === "mark").map(({ frame }) => frame.x);
  const [first, last] = [places[0], places.at(-1)];
  // A mark stands on a whole pixel and its size is a whole number of points.
  const sizes = places.map((x) => Math.round(LEAST + ((x - first) / (last - first)) * (MOST - LEAST)));
  return Object.fromEntries(sizes.map((size, at) => [`mark-after-${at + 1}`, share((size - LEAST) / (MOST - LEAST))]));
}

/// The row of the size: its name, a slider with marks and a field with the number.
function size(facts, above) {
  const [scale, trough, spin, name] = [facts.node(ID, "scale"), facts.node(ID, "trough", 1), facts.node(ID, "spinbutton"), facts.label(ID, facts.case(ID).parts.labels.length - 2).frame];
  // The chooser stretches the slider, whose line then stands elsewhere than in one of its own height.
  const down = trough.y - scale.y - facts.node("slider-marks", "trough").y;
  const span = MOST - LEAST;
  return {
    name: "size",
    style: { height: scale.height, marginTop: scale.y - low(above), shrink: 0 },
    parts: [
      { name: "label", style: { alignSelf: "center", whiteSpace: "nowrap", marginEnd: scale.x - right(name) }, text: "Size" },
      {
        name: "slider",
        style: { grow: 1, shrink: 1, flexBasis: 0, minWidth: 0, height: scale.height, marginTop: down, marginBottom: -down },
        use: { kind: "slider", numbers: { value: { times: "size", by: share(1 / span), plus: share(-LEAST / span), least: 0, most: 1 }, ...marks(facts) } },
      },
      { name: "number", style: { width: spin.width, alignSelf: "center", marginStart: spin.x - right(scale) }, use: { kind: "number-field", slots: { text: "size" }, texts: { text: "10" } } },
    ],
  };
}

/// The names of the fonts, each in its own font as far as the app says, and the chosen one.
function list(facts, above, { edge, ink, chosen }) {
  const [frame, row, name] = [facts.node(ID, "scrolledwindow"), facts.node(ID, "row"), facts.label(ID, 2).frame];
  return {
    name: "list",
    style: { direction: "column", grow: 1, shrink: 1, flexBasis: 0, minHeight: 0, marginTop: frame.y - low(above), border: 1, borderColor: edge, background: "$view", color: ink, overflow: "hidden" },
    parts: [
      {
        name: "row",
        repeat: "slot:content",
        style: { alignItems: "center", shrink: 0, height: row.height, paddingX: name.x - row.x, whiteSpace: "nowrap" },
        when: [{ if: ["current:chosen"], style: chosen }],
        slot: "item",
      },
    ],
  };
}

/// `edge` is the color of the line around the list, `ink` that of its texts, `chosen` the style of
/// the chosen font, `field` and `filter` those of the two ends of the search, and `bar` the header
/// of the theme's windows.
export function fontPicker(facts, { edge, ink, chosen, field, filter, bar }) {
  const [search, button, frame, entry] = [facts.node(ID, "entry"), facts.node(ID, "button"), facts.node(ID, "scrolledwindow"), facts.node(ID, "entry", 1)];
  // `borderRadius` counts after `borderBottomLeftRadius`, so the round corners are named alone.
  const { borderRadius: corner, ...plain } = filter.style;
  const overlap = right(search) - button.x;
  const named = (name) => bar.parts.find((part) => part.name === name);
  const act = (name, label, variant) => ({ name, use: { kind: "button", texts: { label }, ...(variant && { variant }) } });
  return look(
    {
      name: "picker",
      type: "body",
      style: { direction: "column", color: "$text" },
      when: [{ if: [DIALOG], style: { width: 249, height: 300, background: "$window", overflow: "hidden", borderTopLeftRadius: 15, borderTopRightRadius: 15, boxShadow: "0px 3px 9px 1px #00000080" } }],
      parts: [
        {
          ...bar,
          name: "header",
          only: [DIALOG],
          parts: [
            { ...named("start"), parts: [act("cancel", "Cancel")] },
            { name: "title", type: "bold", style: { whiteSpace: "nowrap" }, slot: "title", text: "Pick a Font" },
            { ...named("end"), parts: [act("select", "Select", "suggested")] },
          ],
        },
        {
          name: "chooser",
          style: { direction: "column", grow: 1, minHeight: 0 },
          when: [{ if: [DIALOG], style: { padding: 5 } }],
          parts: [
            {
              name: "search",
              style: { height: search.height, shrink: 0 },
              parts: [
                { name: "field", style: { grow: 1, minWidth: 0, borderTopRightRadius: 0, borderBottomRightRadius: 0, ...field }, use: { kind: "search-field", texts: { placeholder: "Search font name" } } },
                {
                  name: "filter",
                  style: { ...plain, minWidth: 0, width: button.width, height: button.height, paddingX: 0, marginStart: -overlap, borderTopRightRadius: corner, borderBottomRightRadius: corner },
                  ...(filter.when && { when: filter.when }),
                  parts: [mark("arrow", "down")],
                },
              ],
            },
            list(facts, search, { edge, ink, chosen }),
            { name: "preview", style: { width: "fill", shrink: 0, marginTop: entry.y - low(frame) }, use: { kind: "text-field", slots: { text: "text" }, texts: { text: "The quick brown fox jumps over the lazy dog." } } },
            size(facts, entry),
          ],
        },
      ],
    },
    [
      { if: ["!has:every-font"], what: "The fonts that are installed" },
      { if: ["!slot:size"], what: "The size of the font" },
      { if: [DIALOG], what: "The reference host draws the chooser without the window of its dialog" },
      "The face of each font in the list; the names stand in the font of the app",
      "The thumb beside the list, which follows the scroll position",
    ],
  );
}
