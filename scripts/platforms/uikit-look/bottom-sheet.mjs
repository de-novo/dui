// The sheet that an application opens over its page, from the pictures of a simulated iPhone. A
// sheet that does not reach the top of the screen (`height` or `fraction`) floats: iOS makes it
// smaller as a whole, with all it holds, so that it stands off the sides and the bottom. The page
// of a UIKit controller covers the whole sheet (`full`), a view of SwiftUI stands in the middle of
// what the home indicator leaves free. The glass behind it is drawn apart, at its own size, because
// iOS does not make the light in its edge thinner.
import { channels, round } from "../../../target/look-tools/look-facts.cjs";
import { apart, byte, film, veil } from "./shared.mjs";
import { SHEET, sheetCorners } from "./sheets.mjs";

const [LARGE, MEDIUM, PULLED] = ["sheet-large", "sheet-medium", "sheet-large-grabber"];
const FLOATING = "has:height|fraction";
const COVER = { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 };
/// The room of the home indicator, which a sheet adds under the height it is asked for.
const HOME = 34;
/// How much lower SwiftUI lets its largest sheet begin.
const SWIFTUI_LOWER = 10;
/// So many pixels of an iPhone in points, never past the edge of one.
const pixels = (count) => Math.floor((count / 3) * 1e4) / 1e4;
const SHADOW = "0px 8px 32px 0px #00000017";

/// How a sheet of UIKit stands on the screen: where the largest one begins, how much smaller a
/// floating one is, and how far that stands off the bottom.
function measures(facts) {
  const { width, height } = facts.frame(LARGE);
  const [largest, floating] = [LARGE, MEDIUM].map((id) => facts.case(id).parts.panel);
  return { top: largest.y, screen: height, scale: floating.width / width, off: round(height - floating.y - floating.height) };
}

/// The height for a share of the room between the top of the largest sheet and the home indicator.
const shareOf = (top, scale) => ({ times: "fraction", percent: 100 * scale, plus: { times: "fraction", dp: -(top + HOME) * scale, plus: HOME * scale } });

/// The heights of a floating sheet, or of its glass, which is drawn `scale` times as large.
const floatingHeights = (top, scale = 1) => [
  { if: ["has:fraction"], style: { height: shareOf(top + SWIFTUI_LOWER, scale) } },
  { if: ["has:fraction", "has:full"], style: { height: shareOf(top, scale) } },
  { if: ["has:height"], style: { height: { times: "height", dp: scale, plus: HOME * scale } } },
];

/// The lower corners of a floating sheet on the screen of the pictures: the taller the sheet, the
/// rounder. Four heights between 217 and 451 points lie on this line within a fifth of a point.
const LOWER = { at0: 45.95, slope: 0.01786 };

/// The lower corners of what is drawn `scale` times as large as on the screen, `by` points inside
/// the edge of the sheet, for each way to say the height. `screen` is the height of the screen.
function floatingCorners({ top, screen, scale: floats }, { scale = 1, by = 0 } = {}) {
  const slope = LOWER.slope * floats;
  const corners = (times, dp, from = 0) => {
    const radius = { times, dp: round4((dp * slope) / scale), plus: round4((LOWER.at0 + HOME * slope + from - by) / scale) };
    return { borderBottomLeftRadius: radius, borderBottomRightRadius: radius };
  };
  const room = (start) => screen - start - HOME;
  return [
    { if: ["has:fraction"], style: corners("fraction", room(top + SWIFTUI_LOWER)) },
    { if: ["has:fraction", "has:full"], style: corners("fraction", room(top)) },
    { if: ["has:height"], style: corners("height", 1) },
  ];
}
const round4 = (value) => Math.round(value * 1e4) / 1e4;

/// The two grounds that the pictures show the glass over, each by its color in light and in dark.
const over = (name) => [
  { id: MEDIUM, name, under: ["#cccccc", "#000000"] },
  { id: ["sheet-undimmed", "sheet-swiftui-medium"], name, under: ["#ffffff", "#858585"] },
];

/// The glass of a floating sheet. The light in its edge lets more of the page through than the
/// glass does, so each of the three pixels of it is a ring of its own around the fill.
function glass(facts, place) {
  const { top, scale, off } = place;
  const upper = (by) => sheetCorners(round(SHEET.above * scale - by), 0);
  const inside = (count, name, style) => {
    const by = pixels(count);
    return { name, style: { position: "absolute", left: by, top: by, right: by, bottom: by, ...upper(by), ...style }, when: floatingCorners(place, { by }) };
  };
  const ring = (at) => inside(at + 1, `rim${at}`, { boxShadow: `0px 0px 0px ${pixels(1)}px ${film(facts, `sheetEdge${at}`, over(`rim.${at}`))}` });
  return {
    name: "glass",
    only: [FLOATING, "!slot:background"],
    style: { position: "absolute", left: off, right: off, bottom: off, height: 0, ...upper(0), boxShadow: SHADOW },
    when: [...floatingHeights(top, scale), ...floatingCorners(place)],
    parts: [ring(0), ring(1), ring(2), inside(3, "fill", { background: film(facts, "sheetGlass", over("sheet")) })],
  };
}

/// What makes a sheet float: it is smaller with all it holds, and off the edges.
function floating({ scale, off }) {
  return {
    if: [FLOATING],
    style: {
      marginBottom: off,
      transformOriginX: "50%",
      transformOriginY: "100%",
      transform: { kind: "transforms", operations: [{ scale: { x: scale, y: scale } }] },
      background: "#00000000",
    },
  };
}

/// The bar that shows that the sheet can be pulled, on a sheet that fills the screen.
function grabber(facts, top) {
  const { x, y, width, height } = facts.probe(PULLED, "grabber");
  return {
    name: "grabber",
    only: ["has:grabber", `!${FLOATING}`],
    style: { position: "absolute", left: "50%", marginStart: round(x - facts.frame(PULLED).width / 2), top: round(y - top), width, height, borderRadius: height / 2, background: apart(facts, "sheetGrabber", PULLED, "grabber", "color") },
  };
}

/// The bar on a floating sheet. iOS adds light to what is behind it, and takes light away in the
/// light appearance: on black, on grey and on the blue page of an app the bar is as much lighter.
function floatingGrabber(facts, { top, scale, off }) {
  const { x, y, width, height } = facts.probe("sheet-grabber", "grabber");
  const change = (scheme) => {
    const [bar, ground] = [facts.case("sheet-grabber").scenes[scheme].measured.grabber.color, facts.case(MEDIUM).scenes[scheme].measured.sheet].map(channels);
    return [0, 1, 2].map((at) => bar[at] - ground[at]);
  };
  const color = (values) => `#${values.map(byte).join("")}`;
  facts.add("sheetGrabberLight", { light: color(change("light").map((value) => 255 + value)), dark: color(change("dark")), source: "measured" });
  const sheet = facts.case(MEDIUM).parts.panel;
  const added = { background: facts.tokens.sheetGrabberLight.dark, blendMode: "plus-lighter" };
  return {
    name: "pull",
    only: ["has:grabber", FLOATING],
    style: { position: "absolute", left: off, right: off, bottom: off, height: 0 },
    when: floatingHeights(top, scale),
    parts: [{
      name: "grabber",
      style: { position: "absolute", left: "50%", marginStart: round(x - facts.frame(MEDIUM).width / 2), top: round(y - sheet.y), width, height, borderRadius: height / 2, background: "$sheetGrabberLight", blendMode: "plus-darker" },
      when: [{ if: ["scheme:dark"], style: added }, { if: ["slot:background"], style: added }],
    }],
  };
}

const ownCorner = Object.fromEntries(["TopLeft", "TopRight", "BottomLeft", "BottomRight"].map((name) => [`border${name}Radius`, { times: "corner", dp: 1 }]));

export function bottomSheet(facts) {
  const place = measures(facts);
  const { top, scale } = place;
  return {
    source: "sheet",
    open: [
      { if: [FLOATING], what: "How far the glass of the sheet blurs what is behind it: the pictures have an even page there" },
      { if: ["has:grabber", "slot:background"], what: "The bar on a page of a light color, where iOS takes light away; the look adds light on every page of the application's own" },
      { what: "The size of the sheet on a screen of another width than the 402 points of the pictures" },
    ],
    root: {
      name: "screen",
      source: "measured",
      style: { position: "relative", direction: "column", justifyContent: "end", width: "fill", height: "fill" },
      parts: [
        { name: "scrim", only: ["!has:undimmed"], style: { ...COVER, background: veil(facts, "sheetScrim", "sheet-swiftui-medium", "scrim") } },
        glass(facts, place),
        {
          name: "sheet",
          style: { position: "relative", direction: "column", shrink: 0, width: "fill", height: { percent: 100, plus: -top }, overflow: "hidden", ...sheetCorners(SHEET.above, SHEET.below), background: apart(facts, "sheetPage", LARGE, "sheet") },
          when: [
            { if: ["!has:full"], style: { background: apart(facts, "sheetSwiftui", "sheet-swiftui", "sheet") } },
            { if: ["!has:full"], style: { height: { percent: 100, plus: -(top + SWIFTUI_LOWER) } } },
            ...floatingHeights(top),
            floating(place),
            ...floatingCorners(place, { scale }),
            // A page of the application's own color hides the glass and the light in its edge.
            { if: [FLOATING, "slot:background"], style: { boxShadow: SHADOW } },
            { if: ["has:corner"], style: ownCorner },
          ],
          parts: [
            { name: "background", style: { ...COVER, direction: "column" }, slot: "background" },
            {
              name: "content",
              style: { position: "relative", direction: "column", grow: 1, minHeight: 0, justifyContent: "center", alignItems: "center", paddingBottom: HOME },
              when: [{ if: ["has:full"], style: { justifyContent: "start", alignItems: "stretch", paddingBottom: 0 } }],
              slot: "content",
            },
            grabber(facts, top),
          ],
        },
        floatingGrabber(facts, place),
      ],
    },
  };
}
