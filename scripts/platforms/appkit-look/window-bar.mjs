// The bar of a window: its three buttons, the title, the places of the items, and the line under
// it. AppKit answers where the texts and buttons stand; the pictures give the colors.
import { BESIDE, HANDED, PLAIN, STYLE_NUMBERS, TOOLS, TWO_ROWS, UNTITLED, id, itemsOf, labelled, perStyle, roomsOf } from "./bar-styles.mjs";
import { lightDisc, windowLights } from "./paint.mjs";
import { CELL, LABEL } from "./rounding.mjs";
import { round } from "../../../target/look-tools/look-facts.cjs";

const SIDE = 14;
const heightOf = (facts, name) => facts.frame(name).height;
/// The number that says what the user can do with the window, by its button. A window that says
/// nothing can do all.
const DOES = { close: "closable", minimize: "miniaturizable", zoom: "resizable" };
const BUTTONLESS = ["has:titled", `!has:${Object.values(DOES).join("|")}`];

/// The close, minimize and zoom buttons, each a disc on a rim half a point wide. A window without
/// any of them shows none; else the ones it lacks are gray.
function lights(facts) {
  const at = (name) => facts.case(name).parts.buttons.map(({ frame }) => frame).filter(({ width }) => width === SIDE).sort((a, b) => a.x - b.x);
  const place = ([{ x, y }]) => ({ left: x, top: y });
  const [low, tall] = [at(PLAIN), at(id("icon"))];
  facts.glyph("window-button", lightDisc(SIDE));
  const off = { background: facts.color("buttonOffRim", id("closable"), "zoomRim"), color: facts.color("buttonOff", id("closable"), "zoom") };
  const discs = windowLights(facts, { glyph: "window-button", side: SIDE, token: "Button", from: PLAIN });
  return {
    name: "window-buttons",
    style: { position: "absolute", ...place(low), gap: low[1].x - low[0].x - SIDE },
    when: [{ if: BESIDE, style: place(tall) }, { if: [...TOOLS, "has:compact"], style: place(at(id("compact"))) }, { if: BUTTONLESS, style: { display: "none" } }],
    parts: discs.map((disc) => ({ ...disc, when: [{ if: ["has:titled", `!has:${DOES[disc.name]}`], style: off }] })),
  };
}

const font = ({ font: { pointSize }, frame: { height } }) => ({ fontSize: pointSize, lineHeight: height });

/// How much room AppKit keeps for a title beside items.
const TITLE_ROOM = 140;
const iconOf = (facts, name) => itemsOf(facts, name).icon;

/// The title and what stands under it. Without items beside them AppKit writes both in one line.
function title(facts) {
  const [low, tall] = [PLAIN, id("icon")].map((name) => labelled(facts, name, "Notes"));
  const under = labelled(facts, id("texts"), "3 notes");
  const start = (name) => labelled(facts, id(name), "Notes").frame.x;
  // How far the title stands from an icon before it.
  const after = (name) => round(start(name) - iconOf(facts, name).x - iconOf(facts, name).width);
  const words = { whiteSpace: "nowrap", ...font(low), fontWeight: low.font.weight };
  const centered = labelled(facts, id("preference"), "Notes").frame;
  const dash = { source: "measured", style: { ...words, whiteSpace: "pre" }, text: " – " };
  const both = ["slot:title", "slot:subtitle"];
  return {
    name: "titles",
    source: "measured",
    style: { ...CELL, grow: 1, height: heightOf(facts, PLAIN), alignItems: "center", marginStart: low.frame.x, color: facts.color("lowTitle", PLAIN, "title", "color") },
    when: [
      { if: BUTTONLESS, style: { marginStart: start("titled") } },
      { if: BESIDE, style: { textWidthRounding: LABEL, height: heightOf(facts, id("icon")), direction: "column", alignItems: "start", justifyContent: "center", minWidth: TITLE_ROOM, marginStart: tall.frame.x, color: facts.color("barTitle", id("texts"), "title", "color") } },
      { if: [...TOOLS, "has:compact"], style: { height: heightOf(facts, id("compact")), marginStart: start("compact") } },
      { if: [...TOOLS, "has:preference"], style: { justifyContent: "center", marginStart: 0, height: 2 * centered.y + centered.height } },
      { if: ["slot:leading", `!has:${TWO_ROWS.join("|")}`], style: { marginStart: after("leading") } },
      { if: ["slot:leading", "has:compact"], style: { marginStart: round(after("compact-leading") - roomsOf(facts, "compact").icon) } },
      { if: [...BESIDE, ...UNTITLED], style: { display: "none" } },
      { if: [...TOOLS, "has:clear-titlebar"], style: { color: facts.color("clearTitle", id("clear"), "title", "color") } },
    ],
    parts: [
      { name: "title", source: "measured", style: words, when: [{ if: [...BESIDE, "!slot:subtitle"], style: font(tall) }], slot: "title" },
      { name: "dash", only: [...both, `!${TOOLS[0]}`], ...dash },
      { name: "dash-over-items", only: [...both, ...TOOLS, `has:${TWO_ROWS.join("|")}`], ...dash },
      {
        name: "subtitle",
        source: "measured",
        style: words,
        when: [{ if: BESIDE, style: { fontWeight: under.font.weight, ...font(under), color: facts.color("barSubtitle", id("texts"), "subtitle", "color") } }],
        slot: "subtitle",
      },
    ],
  };
}

const gapOf = (facts, name) => ({ gap: roomsOf(facts, name).gap });
/// Where the items of a compact bar begin: an icon keeps some room before itself.
const compactStart = (facts, name) => ({ paddingStart: round(iconOf(facts, name).x - roomsOf(facts, "compact").icon) });

/// The items of one end of the bar.
const EDGE = 8;
const items = (facts, name, slot, style, when = []) => ({
  name,
  style: { gap: 8, paddingTop: 8, paddingBottom: 5, alignItems: "start", minWidth: 0, ...style },
  when: [...perStyle((one) => gapOf(facts, one)), ...when],
  slot,
});

const trailing = (facts) =>
  items(facts, "trailing", "trailing", { shrink: 1, justifyContent: "end", paddingX: EDGE }, [
    { if: UNTITLED, style: { grow: 1, justifyContent: "start" } },
    { if: [...UNTITLED, "!slot:leading"], style: { paddingStart: iconOf(facts, "unified-untitled").x } },
    { if: [...UNTITLED, "!slot:leading", "has:compact"], style: compactStart(facts, "compact-untitled") },
    { if: ["slot:center"], style: { grow: 1 } },
  ]);

/// The item in the middle of the window, or right after the title where that takes the room.
function middle(facts) {
  const wide = id("swiftui-center-search-wide");
  const share = Math.round((facts.probe(wide, "field", "dark").width / facts.frame(wide).width) * 100);
  return {
    name: "middle",
    source: "measured",
    only: [...BESIDE, "slot:center"],
    repeat: "slot:center",
    style: { shrink: 0, marginX: 8, paddingTop: 8 },
    when: [{ if: ["item:search-field"], style: { width: `${share}%` } }],
    parts: [{ name: "item", style: { grow: 1, minWidth: 0 }, slot: "item" }],
  };
}

/// What stands beside the middle: items that lean on it, and those at the end of the bar. It is as
/// wide as the start, so that the middle stays in the middle.
const end = (facts) => ({
  name: "end",
  only: [...BESIDE, "slot:center"],
  style: { alignItems: "start", grow: 1, flexBasis: 0 },
  parts: [
    { ...items(facts, "following", "following", { shrink: 0 }), only: ["slot:following"] },
    { ...trailing(facts), only: ["slot:trailing"] },
    { name: "end-toolbar", only: ["slot:toolbar"], style: { grow: 1, shrink: 1, minWidth: 0 }, slot: "toolbar" },
  ],
});

/// The row with the buttons and the title, and with the items unless they have their own.
const row = (facts) => ({
  name: "bar",
  style: { position: "relative", alignItems: "start", alignSelf: "stretch", minHeight: heightOf(facts, PLAIN) },
  when: [
    { if: BESIDE, style: { minHeight: heightOf(facts, id("icon")) } },
    { if: [...TOOLS, "has:compact"], style: { minHeight: heightOf(facts, id("compact")) } },
  ],
  parts: [
    lights(facts),
    {
      name: "start",
      style: { alignItems: "start", grow: 1, minWidth: 0 },
      when: [{ if: BESIDE, style: { minWidth: TITLE_ROOM + labelled(facts, id("icon"), "Notes").frame.x } }, { if: ["slot:center"], style: { flexBasis: 0 } }, { if: ["slot:preceding"], style: { minWidth: "auto" } }, { if: [...BESIDE, ...UNTITLED], style: { grow: 0, minWidth: 0 } }],
      parts: [{ ...items(facts, "leading", "leading", { paddingStart: iconOf(facts, "leading").x }, [{ if: ["has:compact"], style: compactStart(facts, "compact-leading") }]), only: BESIDE }, title(facts), { ...items(facts, "preceding", "preceding", { marginStart: EDGE }), only: [...BESIDE, "slot:preceding"] }],
    },
    middle(facts),
    end(facts),
    { ...trailing(facts), only: [...BESIDE, "!slot:center"] },
    { name: "toolbar", only: [...BESIDE, "!slot:center"], style: { shrink: 1, minWidth: 0 }, when: [{ if: UNTITLED, style: { grow: 1 } }], slot: "toolbar" },
    { name: "accessory", style: { alignSelf: "stretch" }, slot: "accessory" },
  ],
});

/// The items in a row of their own: from the start of an `expanded` bar, in the middle of the bar
/// of a settings window.
function ownRow(facts) {
  const [expanded, preference] = TWO_ROWS.map((name) => {
    const { icon } = itemsOf(facts, name);
    return { icon, height: round(heightOf(facts, id(name)) - heightOf(facts, PLAIN)), top: icon.y - heightOf(facts, PLAIN) };
  });
  const { gap } = gapOf(facts, "expanded");
  return {
    name: "items",
    source: "measured",
    only: [...TOOLS, `has:${TWO_ROWS.join("|")}`],
    style: { alignSelf: "stretch", alignItems: "start", gap, height: expanded.height, paddingTop: expanded.top, paddingStart: round(expanded.icon.x - roomsOf(facts, "expanded").icon) },
    when: [{ if: ["has:preference"], style: { ...gapOf(facts, "preference"), height: preference.height, paddingTop: preference.top, paddingStart: 0, justifyContent: "center" } }],
    parts: ["leading", "preceding", "center", "following", "trailing", "toolbar"].map((slot) => ({ name: `${slot}-items`, style: { gap }, when: [{ if: ["has:preference"], style: gapOf(facts, "preference") }], slot })),
  };
}

/// The line between the bar and what is under it. A clear bar and one over the content have none.
const line = (facts) => ({
  name: "line",
  source: "measured",
  only: ["!has:clear-titlebar|full-size-content"],
  style: { position: "absolute", left: 0, right: 0, bottom: 0, height: 1, background: facts.color("barLine", id("line"), "lineColor") },
});

/// A row of buttons under the bar, for the places a search looks in.
const scopes = { name: "scopes", style: { gap: 2, paddingX: 8, paddingTop: 8, paddingBottom: 8 }, slot: "scopes" };

export function navigationBar(facts) {
  return {
    source: "bar",
    hands: HANDED,
    open: [
      { what: "The material of the bar, which shows the content behind it; only the window server draws it" },
      { if: TOOLS, what: "AppKit gives an item a whole number of points, so one with a text can stand half a point apart" },
      { if: TOOLS, what: "Items that find no room in the bar go into a menu at its end" },
    ],
    root: {
      name: "window-bar",
      source: "measured",
      style: { direction: "column", alignItems: "stretch", width: "fill" },
      parts: [
        { name: "head", only: ["!has:frameless"], style: { position: "relative", direction: "column", alignSelf: "stretch" }, parts: [row(facts), ownRow(facts), { name: "below", style: { direction: "column", alignSelf: "stretch" }, slot: "below", stretch: true }, scopes, line(facts)] },
        { name: "content", style: { direction: "column", alignSelf: "stretch" }, slot: "content" },
      ],
    },
  };
}

const PASSED = [...STYLE_NUMBERS.map((name) => name.replace("number:", "")), "clear-titlebar", "full-size-content", "titled", ...Object.values(DOES)];

/// A window: its bar, once something stands in it, over its content.
export function window() {
  const inBar = ["title", "subtitle", "leading", "preceding", "center", "following", "toolbar", "accessory", "below"];
  return {
    source: "window",
    open: [
      { what: "The shadow and the round corners of the window, which the window server draws" },
      { if: [`!slot:${inBar.join("|")}`], what: "The title bar and its buttons" },
    ],
    root: {
      name: "window",
      style: { position: "relative", direction: "column", background: "$window", color: "$label" },
      parts: [
        {
          name: "bar",
          only: [`slot:${inBar.join("|")}`],
          style: { direction: "column", alignSelf: "stretch" },
          when: [{ if: ["has:full-size-content"], style: { position: "absolute", left: 0, right: 0, top: 0 } }],
          parts: [{ name: "bar-parts", use: { kind: PLAIN, slots: Object.fromEntries(inBar.map((slot) => [slot, slot])), inherit: ["inactive"], shared: PASSED } }],
        },
        { name: "content", style: { direction: "column" }, slot: "content" },
      ],
    },
  };
}

/// The items of a toolbar on their own, at the trailing end of its width.
export function toolbar(facts) {
  const { style } = items(facts, "items", "content", { width: "fill", justifyContent: "end", paddingX: 8, minHeight: heightOf(facts, id("icon")) });
  const own = (name) => ({ ...gapOf(facts, name), minHeight: 0, ...(TWO_ROWS.includes(name) ? { padding: 0, justifyContent: name === "preference" ? "center" : "start" } : {}) });
  const untitled = [
    { if: ["has:untitled", `!has:${TWO_ROWS.join("|")}`], style: { justifyContent: "start", paddingStart: iconOf(facts, "unified-untitled").x } },
    { if: ["has:untitled", "has:compact"], style: compactStart(facts, "compact-untitled") },
  ];
  return {
    source: "toolbar",
    hands: STYLE_NUMBERS,
    root: { name: "items", source: "measured", style, when: [...perStyle(own), ...untitled], parts: [{ name: "content", style: { gap: 8, alignItems: "start" }, when: perStyle((name) => gapOf(facts, name)), slot: "content" }] },
  };
}
