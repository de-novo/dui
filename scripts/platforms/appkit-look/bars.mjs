// The bar of a window: its three buttons, the title, and the items of a toolbar on glass.
// AppKit answers where the texts and buttons stand; the pictures give every fill and ink.
import { round } from "./facts.mjs";
import { DRAWN } from "./marks.mjs";
import { shadowOf } from "../soft-shadow.mjs";
import { chevron, cross, magnifier } from "../shapes.mjs";

const PLAIN = "navigation-bar";
const id = (name) => `${PLAIN}-${name}`;
/// What makes AppKit draw the tall bar.
const TOOLS = ["slot:leading|trailing|toolbar"];
/// The radius of a filled box from the area it covers.
const radius = ({ width, height, area }) => round(Math.sqrt((width * height - area) / (4 - Math.PI)));
const labelled = (facts, name, text) => facts.case(name).parts.labels.find((label) => label.text === text);

const GLASS = { what: "The glass of the items: the content behind the bar that shows through it, the light along its edge, of which one measured color is drawn, and a shadow that keeps its strength around a small item" };

/// The shadow of the glass as the picture has it over and under a wide item, 8 to 44 points
/// from the top. An inactive window has none.
function shadow(facts) {
  const { points, scenes } = facts.case(id("swiftui-wide"));
  const profile = Object.entries(points).filter(([name]) => name.startsWith("shadow"));
  const dark = (name) => 1 - parseInt(scenes.light.measured[name].slice(1, 3), 16) / 255;
  const { down, blur, alpha } = shadowOf(profile.map(([name, { y }]) => ({ y, dark: dark(name) })), { top: 8, bottom: 44 });
  return `0px ${down}px ${blur}px 0px #000000${Math.round(alpha * 255).toString(16).padStart(2, "0")}`;
}

/// The glass under an item: its fill, and the light at its edge as a line half a point wide.
const glass = (facts, name = "texts", token = "glass") => ({
  shadow: shadow(facts),
  fill: facts.color(`${token}Fill`, id(name), "iconFill"),
  rim: facts.color(`${token}Rim`, id(name), "iconRim"),
});
const rim = (color, corner, only, when = []) => ({
  name: "rim",
  source: "measured",
  ...(only ? { only } : {}),
  style: { inset: 0, border: 0.5, borderColor: color, borderRadius: corner },
  when,
});

/// The close, minimize and zoom buttons, each a disc on a rim half a point wide.
function lights(facts) {
  const at = (name) => facts.case(name).parts.buttons.filter((button) => button.frame.width === 14).map((button) => button.frame).sort((a, b) => a.x - b.x);
  const [low, tall] = [at(PLAIN), at(id("icon"))];
  const [side, face] = [low[0].width, low[0].width / 2 - 0.5];
  const [top, bottom] = [0.5, side - 0.5].map((y) => `${side / 2} ${y}`);
  facts.glyph("window-button", { viewBox: `0 0 ${side} ${side}`, d: `M${top}A${face} ${face} 0 1 1 ${bottom}A${face} ${face} 0 1 1 ${top}Z`, source: "drawn" });
  return {
    name: "window-buttons",
    style: { position: "absolute", left: low[0].x, top: low[0].y, gap: low[1].x - low[0].x - low[0].width },
    when: [{ if: TOOLS, style: { left: tall[0].x, top: tall[0].y } }],
    parts: ["close", "minimize", "zoom"].map((name) => ({
      name,
      source: "measured",
      style: {
        square: side,
        borderRadius: side / 2,
        background: facts.color(`${name}ButtonRim`, PLAIN, `${name}Rim`),
        color: facts.color(`${name}Button`, PLAIN, name),
      },
      glyph: "window-button",
    })),
  };
}

/// The title and what stands under it. Without items AppKit writes both in one line.
function title(facts) {
  const low = labelled(facts, PLAIN, "Notes");
  const tall = labelled(facts, id("icon"), "Notes");
  const [over, under] = ["Notes", "3 notes"].map((text) => labelled(facts, id("texts"), text));
  const after = labelled(facts, id("leading"), "Notes").frame.x - facts.case(id("leading")).parts.buttons[1].frame.x - 36;
  const words = { whiteSpace: "nowrap", fontSize: low.font.pointSize, lineHeight: low.frame.height };
  return {
    name: "titles",
    source: "measured",
    style: { grow: 1, height: facts.frame(PLAIN).height, alignItems: "center", marginStart: low.frame.x, color: facts.color("lowTitle", PLAIN, "title", "color") },
    when: [
      { if: TOOLS, style: { height: facts.frame(id("icon")).height, direction: "column", alignItems: "start", justifyContent: "center", minWidth: 140, marginStart: tall.frame.x, color: facts.color("barTitle", id("texts"), "title", "color") } },
      { if: ["slot:leading"], style: { marginStart: after } },
    ],
    parts: [
      {
        name: "title",
        style: { ...words, fontWeight: low.font.weight },
        when: [{ if: [...TOOLS, "!slot:subtitle"], style: { fontSize: tall.font.pointSize, lineHeight: tall.frame.height } }],
        slot: "title",
      },
      { name: "dash", only: ["slot:title", "slot:subtitle", `!${TOOLS[0]}`], style: { ...words, whiteSpace: "pre", fontWeight: low.font.weight }, text: " – " },
      {
        name: "subtitle",
        style: { ...words, fontWeight: low.font.weight },
        when: [{ if: TOOLS, style: { fontWeight: under.font.weight, fontSize: under.font.pointSize, lineHeight: under.frame.height, color: facts.color("barSubtitle", id("texts"), "subtitle", "color") } }],
        slot: "subtitle",
      },
    ].map((part) => ({ ...part, source: over ? "measured" : undefined })),
  };
}

/// The items of one end of the bar.
const items = (name, slot, style) => ({ name, style: { gap: 8, paddingTop: 8, paddingBottom: 5, alignItems: "start", minWidth: 0, ...style }, slot });

/// The row with the buttons, the title and the items.
const row = (facts) => ({
  name: "bar",
  style: { position: "relative", alignItems: "start", alignSelf: "stretch", minHeight: facts.frame(PLAIN).height },
  when: [{ if: TOOLS, style: { minHeight: facts.frame(id("icon")).height } }],
  parts: [
    lights(facts),
    items("leading", "leading", { paddingStart: 96 }),
    title(facts),
    items("trailing", "trailing", { shrink: 1, justifyContent: "end", paddingX: 8 }),
    { name: "toolbar", style: { shrink: 1, minWidth: 0 }, slot: "toolbar" },
    { name: "accessory", style: { alignSelf: "stretch" }, slot: "accessory" },
  ],
});

/// A row of buttons under the bar, for the places a search looks in.
const scopes = { name: "scopes", style: { gap: 2, paddingX: 8, paddingTop: 8, paddingBottom: 8 }, slot: "scopes" };

export function navigationBar(facts) {
  return {
    source: "bar",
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
        row(facts),
        { name: "below", style: { direction: "column", alignSelf: "stretch" }, slot: "below", stretch: true },
        scopes,
        { name: "content", style: { direction: "column", alignSelf: "stretch" }, slot: "content" },
      ],
    },
  };
}

/// A window: its bar, once something stands in it, over its content.
export function window() {
  const inBar = ["title", "subtitle", "toolbar", "accessory", "below"];
  return {
    source: "window",
    open: [
      { what: "The shadow and the round corners of the window, which the window server draws" },
      { if: [`!slot:${inBar.join("|")}`], what: "The title bar and its buttons" },
    ],
    root: {
      name: "window",
      style: { direction: "column", background: "$window", color: "$label" },
      parts: [
        { name: "bar", only: [`slot:${inBar.join("|")}`], use: { kind: "navigation-bar", slots: Object.fromEntries(inBar.map((slot) => [slot, slot])), inherit: ["inactive"] } },
        { name: "content", style: { direction: "column" }, slot: "content" },
      ],
    },
  };
}

/// The items of a toolbar on their own, at the trailing end of its width.
export function toolbar(facts) {
  const { style } = items("items", "content", { width: "fill", justifyContent: "end", paddingX: 8, minHeight: facts.frame(id("icon")).height });
  return { source: "toolbar", root: { name: "items", source: "measured", style, parts: [{ name: "content", style: { gap: 8, alignItems: "start" }, slot: "content" }] } };
}

/// A badge at the item's top trailing corner.
function badge(facts) {
  const { font, frame } = labelled(facts, id("badges"), "New");
  return {
    name: "badge",
    source: "measured",
    style: {
      position: "absolute", top: 0, right: 0, height: 12, minWidth: 12, paddingX: 2.5, borderRadius: 6,
      alignItems: "center", justifyContent: "center", whiteSpace: "nowrap", fontSize: font.pointSize, lineHeight: frame.height,
      background: facts.color("barBadge", id("badges"), "badge"), color: facts.color("barBadgeText", id("badges"), "badgeInk", "color"),
    },
    slot: "badge",
  };
}

/// One item. The variants are what the item stands on: glass of its own, the glass it shares
/// with its neighbors (`joined`), the part of a group (`segment`), the plate of a chosen item
/// (`selectable`), the row of search scopes (`scope`), or nothing (`plain`).
export function toolbarButton(facts) {
  const own = glass(facts);
  const prominent = glass(facts, "prominent", "prominent");
  const text = labelled(facts, id("texts"), "Save");
  const plate = facts.probe(id("selected-texts"), "shape", "dark");
  const chosen = facts.probe(id("swiftui-scopes"), "shape");
  const none = { background: "#00000000", boxShadow: "none" };
  const ink = facts.color("barInk", id("texts"), "ink", "color");
  const onGlass = ["!variant:joined|segment|plain|scope|selectable"];
  const caption = labelled(facts, PLAIN, "Notes") && facts.probe(id("labels"), "caption");
  const captionInk = facts.color("barCaption", id("labels"), "caption", "color");
  return {
    source: "toolbar",
    open: [{ if: onGlass, ...GLASS }, { if: ["pressed"], what: "The glass of a pressed item, which lights up under the pointer" }, { if: ["slot:icon"], what: "AppKit pales a picture with colors of its own in a disabled item and an inactive window; only an icon in the color of the text is drawn so" }],
    root: {
      name: "item",
      source: "measured",
      style: { direction: "column", alignItems: "center" },
      when: [
        { if: ["slot:caption"], style: { marginStart: 4 } },
        { if: ["variant:selectable"], style: { marginX: -4, marginTop: plate.y - 8 } },
        { if: ["variant:segment"], style: { width: "fill" } },
      ],
      parts: [
        {
          name: "glass",
          source: "measured",
          style: {
            position: "relative", alignItems: "center", justifyContent: "center", height: 36, minWidth: 36, paddingX: 8,
            borderRadius: 18, background: own.fill, boxShadow: own.shadow, color: ink, fontSize: 13, lineHeight: text.frame.height,
          },
          when: [
            { if: ["inactive"], style: { boxShadow: "none" } },
            { if: ["disabled"], style: { color: facts.color("barInkDisabled", id("disabled"), "ink", "color") } },
            { if: ["variant:prominent"], style: { background: prominent.fill, color: facts.color("prominentInk", id("prominent"), "iconInk") } },
            { if: ["variant:joined"], style: none },
            { if: ["variant:plain"], style: { ...none, minWidth: 0, paddingX: 0 } },
            { if: ["variant:segment"], style: { ...none, height: 28, minWidth: 31, paddingX: 7.5, borderRadius: 14, alignSelf: "stretch" } },
            { if: ["variant:segment", "slot:label"], style: { paddingX: 10 } },
            { if: ["variant:segment", "selected"], style: { background: facts.color("segmentChosen", id("select-one"), "chosenFill"), color: facts.color("segmentInk", id("select-one"), "chosenInk") } },
            { if: ["variant:selectable"], style: { ...none, height: plate.height, minWidth: plate.width, borderRadius: radius(plate) } },
            { if: ["variant:selectable", "selected"], style: { background: own.fill } },
            { if: ["variant:selectable", "selected", "!inactive"], style: { boxShadow: own.shadow } },
            {
              if: ["variant:scope"],
              style: { ...none, height: chosen.height, minWidth: 0, paddingX: 10, borderRadius: radius(chosen), fontSize: 11, lineHeight: 14, color: facts.color("scopeInk", id("swiftui-scopes"), "otherInk", "color") },
            },
            { if: ["variant:scope", "selected"], style: { background: facts.color("scopeChosen", id("swiftui-scopes"), "chosenFill"), color: "$label" } },
          ],
          parts: [
            rim(own.rim, 18, onGlass, [{ if: ["variant:prominent"], style: { borderColor: prominent.rim } }]),
            rim(own.rim, radius(plate), ["variant:selectable", "selected"]),
            { name: "icon", source: "measured", when: [{ if: ["disabled"], style: { color: facts.color("barIconDisabled", id("disabled"), "iconInk") } }], slot: "icon" },
            { name: "label", style: { whiteSpace: "nowrap" }, when: [{ if: ["slot:icon"], style: { marginStart: 4 } }], slot: "label" },
            { name: "content", slot: "content" },
            badge(facts),
          ],
        },
        {
          name: "caption",
          source: "measured",
          style: { whiteSpace: "nowrap", fontSize: 11, lineHeight: 14, marginTop: Math.round(caption.y) - 3 - 44, paddingX: 1.5, color: captionInk },
          slot: "caption",
        },
      ],
    },
  };
}

/// Items on one piece of glass: `joined` neighbors, or the parts of a group, of which one can
/// be chosen (`select-one`) or which a line sets apart (`momentary`). `collapsed` shows the
/// chosen part with the arrows of a menu. A group that holds items of the application draws
/// icons on one piece of glass (`items`) and texts on their own (`apart`).
export function buttonGroup(facts) {
  const own = glass(facts);
  const line = facts.probe(id("momentary"), "line");
  const arrow = (name, direction) => {
    const mark = facts.probe(id("collapsed"), name);
    facts.glyph(`group-${direction}`, chevron(mark, direction, "drawn"));
    return { name, source: "measured", only: ["variant:collapsed"], glyph: `group-${direction}`, style: { position: "absolute", left: mark.x - 428, top: mark.y - 8, width: mark.width, height: mark.height, color: "$barInk" } };
  };
  const joined = "variant:joined";
  return {
    source: "group",
    plain: ["select-one"],
    open: [GLASS, { if: ["variant:collapsed"], ...DRAWN("The arrows") }],
    root: {
      name: "group",
      source: "measured",
      style: {
        position: "relative", display: "grid", gridAutoFlow: "column", gridAutoColumns: { kind: "tracks", tracks: [{ fr: 1 }] },
        alignItems: "center", height: 36, padding: 4, gap: 4, borderRadius: 18, background: own.fill, boxShadow: own.shadow,
      },
      when: [
        { if: ["inactive"], style: { boxShadow: "none" } },
        { if: [joined], style: { display: "flex", padding: 0, gap: 0, marginX: 2 } },
        { if: ["variant:items"], style: { display: "flex", padding: 0, gap: 8 } },
        { if: ["variant:apart"], style: { display: "flex", padding: 0, gap: 4.5, marginEnd: -1.5, background: "#00000000", boxShadow: "none" } },
        // AppKit's own bar places the group in from the end in dark, and past it in light.
        { if: ["variant:apart", "scheme:dark"], style: { gap: 5, marginEnd: 1.5 } },
        { if: ["variant:collapsed"], style: { paddingStart: 0.5, paddingEnd: 12.5 } },
      ],
      parts: [
        rim(own.rim, 18, ["!variant:apart"]),
        {
          name: "part",
          style: { position: "relative", direction: "column", minWidth: 0 },
          when: [
            { if: [joined, "!first", "!more:content=2"], style: { marginStart: -2 } },
            { if: [joined, "!first", "more:content=2", "!more:content=3"], style: { marginStart: -0.5 } },
          ],
          repeat: "slot:content",
          parts: [
            {
              name: "line",
              source: "measured",
              only: ["variant:momentary", "!first"],
              style: { position: "absolute", left: -2 - line.width / 2, top: 4, width: line.width, height: line.height, background: facts.color("groupLine", id("momentary"), "lineFill") },
            },
            { name: "item", style: { direction: "column" }, slot: "item" },
          ],
        },
        arrow("upArrow", "up"),
        arrow("downArrow", "down"),
      ],
    },
  };
}

/// The search field of a toolbar, as the variant `toolbar` of the search field.
export function withToolbarSearch(look, facts) {
  const inBar = "variant:toolbar";
  const own = glass(facts);
  const [glassMark, clear, x] = [["search", "magnifier"], ["search-text", "clear"], ["search-text", "cross"]].map(([name, probe]) => facts.probe(id(name), probe));
  const [field, end] = [256, 472];
  facts.glyph("magnifier-toolbar", magnifier(glassMark, "drawn"));
  facts.glyph("clear-toolbar", cross(x, "drawn"));
  const token = facts.probe(id("swiftui-tokens"), "shape");
  const mark = facts.color("barMark", id("search"), "magnifier", "color");
  const at = ({ width, height }, left, top) => ({ position: "absolute", left: round(left), top: round(top), width, height });
  const only = (part) => ({ ...part, only: [...(part.only ?? []), `!${inBar}`] });
  const [marks, others] = [look.root.parts.filter((part) => part.glyph), look.root.parts.filter((part) => !part.glyph)];
  look.open = [...look.open, { if: [inBar], ...GLASS }, { if: [inBar], ...DRAWN("The clear button") }, { if: [inBar], what: "AppKit writes the text of its own toolbar item paler than SwiftUI, whose color is drawn" }];
  look.root.when = [
    ...look.root.when,
    { if: [inBar], style: { width: 325, shrink: 1, minWidth: 0, height: 36, paddingStart: 32.5, paddingEnd: 30, borderRadius: 18, boxShadow: own.shadow, background: own.fill, color: "$label" } },
    { if: [inBar, "inactive"], style: { boxShadow: "none" } },
  ];
  look.root.parts = [
    ...marks.map(only),
    { ...rim(own.rim, 18, [inBar]) },
    { name: "magnifier", source: "measured", only: [inBar], glyph: "magnifier-toolbar", style: { ...at(glassMark, glassMark.x - field, glassMark.y - 8), color: mark } },
    {
      name: "token",
      source: "measured",
      style: { height: token.height, paddingX: 5, marginX: 3, borderRadius: radius(token), alignItems: "center", lineHeight: token.height, whiteSpace: "nowrap", background: facts.color("searchToken", id("swiftui-tokens"), "tokenFill") },
      repeat: "slot:tokens",
      slot: "item",
    },
    ...others,
    {
      name: "clear",
      source: "measured",
      only: [inBar, "slot:text"],
      style: { ...at(clear, 0, clear.y - 8), left: "auto", right: end - clear.x - clear.width, borderRadius: clear.width / 2, background: mark },
      parts: [{ name: "cross", source: "measured", glyph: "clear-toolbar", style: { ...at(x, x.x - clear.x, x.y - clear.y), color: own.fill } }],
    },
  ];
  return look;
}
