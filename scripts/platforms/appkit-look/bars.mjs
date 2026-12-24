// The items of a toolbar on glass; window-bar.mjs has the bar they stand in.
// AppKit answers where the texts and buttons stand; the pictures give every fill and ink.
import { round } from "./facts.mjs";
import { DRAWN } from "./marks.mjs";
import { castShadow, glassEdge } from "./paint.mjs";
import { PLAIN, id, itemsOf, labelled, perStyle } from "./bar-styles.mjs";
import { chevron, cross, magnifier } from "../shapes.mjs";

/// The radius of a filled box from the area it covers.
export const radius = ({ width, height, area }) => round(Math.sqrt((width * height - area) / (4 - Math.PI)));

const GLASS = { what: "The glass of the items: the content behind the bar that shows through it, and a shadow that keeps its strength around a small item" };

/// The shadow of the glass as the picture has it over and under a wide item, 8 to 44 points
/// from the top. An inactive window has none.
const shadow = (facts) => castShadow(facts, id("swiftui-wide"), { top: 8, bottom: 44 });

/// The glass under an item: its fill and the light along its edge.
export const glass = (facts, name = "texts", token = "glass") => ({
  shadow: shadow(facts),
  fill: facts.color(`${token}Fill`, id(name), "iconFill"),
  light: glassEdge(facts, token, id(name), "iconFill", "iconRim"),
});
/// The light as a part behind what stands on the glass, where a badge can reach the edge.
const edge = (light, only, when = []) => ({ name: "edge", source: "measured", only, style: { position: "absolute", inset: 0, borderRadius: "inherit", ...light }, when });
/// A badge at the item's top trailing corner.
function badge(facts) {
  const { font, frame } = labelled(facts, id("badges"), "New");
  return {
    name: "badge",
    source: "measured",
    style: {
      position: "absolute", top: 0, right: 0, height: 12, minWidth: 12, paddingX: 2, borderRadius: 6,
      alignItems: "center", justifyContent: "center", whiteSpace: "nowrap", fontSize: font.pointSize, lineHeight: frame.height,
      background: facts.color("barBadge", id("badges"), "badge"), color: facts.color("barBadgeText", id("badges"), "badgeInk", "color"),
    },
    slot: "badge",
  };
}

/// The glass of an item in another style of the bar, which leaves less room around a text.
function itemSize(facts, name) {
  const { icon, words, text } = itemsOf(facts, name);
  return { height: icon.height, minWidth: icon.width, paddingX: (words.width - text.width) / 2, borderRadius: icon.height / 2 };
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
        { if: ["variant:selectable", "!slot:caption"], style: { marginBottom: 44 - plate.y - plate.height } },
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
            ...perStyle((name) => itemSize(facts, name)),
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
            edge(own.light, onGlass, [{ if: ["variant:prominent"], style: prominent.light }]),
            edge(own.light, ["variant:selectable", "selected"]),
            { name: "icon", source: "measured", when: [{ if: ["disabled"], style: { color: facts.color("barIconDisabled", id("disabled"), "iconInk") } }], slot: "icon" },
            { name: "label", style: { whiteSpace: "nowrap" }, when: [{ if: ["slot:icon"], style: { marginStart: 4 } }], slot: "label" },
            { name: "content", slot: "content" },
            badge(facts),
          ],
        },
        {
          name: "caption",
          source: "measured",
          style: { textWidthRounding: "whole", textAlign: "center", whiteSpace: "nowrap", fontSize: 11, lineHeight: 14, marginTop: Math.round(caption.y) - 3 - 44, paddingX: 1, color: captionInk },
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
  const slots = ["!variant:joined|items|apart|collapsed"];
  return {
    source: "group",
    plain: ["select-one"],
    open: [GLASS, { if: ["variant:collapsed"], ...DRAWN("The arrows") }],
    root: {
      name: "group",
      source: "measured",
      style: {
        position: "relative", display: "grid", gridAutoFlow: "column", gridAutoColumns: { kind: "tracks", tracks: [{ fr: 1 }] },
        alignItems: "center", height: 36, borderRadius: 18, background: own.fill, ...own.light, boxShadow: own.shadow,
      },
      when: [
        { if: ["inactive"], style: { boxShadow: "none" } },
        { if: [joined], style: { display: "flex", marginX: 2 } },
        { if: ["variant:items"], style: { display: "flex", gap: 8 } },
        { if: ["variant:apart"], style: { display: "flex", gap: 4.5, marginEnd: -1.5, background: "#00000000", boxShadow: "none", surfaceLighting: "none" } },
        // AppKit's own bar places the group in from the end in dark, and past it in light.
        { if: ["variant:apart", "scheme:dark"], style: { gap: 5, marginEnd: 1.5 } },
        { if: ["variant:collapsed"], style: { paddingStart: 0.5, paddingEnd: 12.5 } },
      ],
      parts: [
        {
          name: "part",
          style: { position: "relative", direction: "column", minWidth: 0 },
          // A part is as wide as the widest one with the room beside it: 4 points at an end of the
          // group, elsewhere a line and a point before the part and a point after it.
          when: [
            { if: slots, style: { paddingStart: 2, paddingEnd: 1 } },
            { if: [...slots, "first"], style: { paddingStart: 4 } },
            { if: [...slots, "last"], style: { paddingEnd: 4 } },
            { if: [joined, "!first", "!more:content=2"], style: { marginStart: -2 } },
            { if: [joined, "!first", "more:content=2", "!more:content=3"], style: { marginStart: -0.5 } },
          ],
          repeat: "slot:content",
          parts: [
            {
              name: "line",
              source: "measured",
              only: ["variant:momentary", "!first"],
              style: { position: "absolute", left: 0, top: 4, width: line.width, height: line.height, background: facts.color("groupLine", id("momentary"), "lineFill") },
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
  facts.glyph("magnifier-toolbar", magnifier(glassMark, "drawn", 0.5));
  facts.glyph("clear-toolbar", cross(x, "drawn"));
  const token = facts.probe(id("swiftui-tokens"), "shape");
  const mark = facts.color("barMark", id("search"), "magnifier", "color");
  const at = ({ width, height }, left, top) => ({ position: "absolute", left: round(left), top: round(top), width, height });
  const only = (part) => ({ ...part, only: [...(part.only ?? []), `!${inBar}`] });
  const [marks, others] = [look.root.parts.filter((part) => part.glyph), look.root.parts.filter((part) => !part.glyph)];
  look.open = [...look.open, { if: [inBar], ...GLASS }, { if: [inBar], ...DRAWN("The clear button") }];
  look.root.when = [
    ...look.root.when,
    { if: [inBar], style: { width: 325, shrink: 1, minWidth: 0, height: 36, paddingStart: 32.5, paddingEnd: 30, borderRadius: 18, boxShadow: own.shadow, background: own.fill, ...own.light, color: "$label" } },
    { if: [inBar, "inactive"], style: { boxShadow: "none" } },
    { if: [inBar, "has:pale-text"], style: { color: facts.color("searchItemText", id("search-text"), "ink", "color") } },
  ];
  look.root.parts = [
    ...marks.map(only),
    { name: "magnifier", source: "measured", only: [inBar], glyph: "magnifier-toolbar", style: { ...at(glassMark, glassMark.x - field, glassMark.y - 8), color: mark } },
    {
      name: "token",
      source: "measured",
      style: { position: "relative", top: token.y - 8 - (36 - token.height) / 2, height: token.height, paddingStart: 5, paddingEnd: 4, textWidthRounding: "whole", marginX: 3, borderRadius: radius(token), alignItems: "center", lineHeight: token.height, whiteSpace: "nowrap", background: facts.color("searchToken", id("swiftui-tokens"), "tokenFill") },
      repeat: "slot:tokens",
      slot: "item",
    },
    // AppKit writes the placeholder there in the medium weight.
    ...others.map((part) => (part.name === "placeholder" ? { ...part, when: [...part.when, { if: [inBar], style: { fontWeight: 500 } }] } : part)),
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
