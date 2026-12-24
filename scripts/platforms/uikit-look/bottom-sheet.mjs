// The sheet that an application opens over its page, from the pictures of a simulated iPhone. A
// sheet that does not reach the top of the screen (`height` or `fraction`) floats: iOS makes it
// smaller as a whole, with all it holds, so that it stands off the sides and the bottom. The page
// of a UIKit controller covers the whole sheet (`full`), a view of SwiftUI stands in the middle of
// what the home indicator leaves free.
import { round } from "../look-facts.mjs";
import { apart, film, veil } from "./shared.mjs";
import { rim, SHEET, sheetCorners } from "./sheets.mjs";

const [LARGE, MEDIUM] = ["sheet-large", "sheet-medium"];
const FLOATING = "has:height|fraction";
const COVER = { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 };
/// The room of the home indicator, which a sheet adds under the height it is asked for.
const HOME = 34;
/// How much lower SwiftUI lets its largest sheet begin.
const SWIFTUI_LOWER = 10;
const SHADOW = "0px 8px 32px 0px #00000017";

/// How a sheet of UIKit stands on the screen: where the largest one begins, how much smaller a
/// floating one is, and how far that stands off the bottom.
function measures(facts) {
  const { width, height } = facts.frame(LARGE);
  const [largest, floating] = [LARGE, MEDIUM].map((id) => facts.case(id).parts.panel);
  return { top: largest.y, scale: floating.width / width, off: round(height - floating.y - floating.height) };
}

/// The height for a share of the room between the top of the largest sheet and the home indicator.
const shareOf = (top) => ({ times: "fraction", percent: 100, plus: { times: "fraction", dp: -(top + HOME), plus: HOME } });

function heights(top) {
  const lower = top + SWIFTUI_LOWER;
  return [
    { if: ["!has:full"], style: { height: { percent: 100, plus: -lower } } },
    { if: ["has:fraction"], style: { height: shareOf(lower) } },
    { if: ["has:fraction", "has:full"], style: { height: shareOf(top) } },
    { if: ["has:height"], style: { height: { times: "height", dp: 1, plus: HOME } } },
  ];
}

/// What makes a sheet float: it is smaller, and of glass.
function floating(facts, { scale, off }) {
  const glass = film(facts, "sheetGlass", [
    { id: MEDIUM, name: "sheet", under: ["#cccccc", "#000000"] },
    { id: ["sheet-undimmed", "sheet-swiftui-medium"], name: "sheet", under: ["#ffffff", "#858585"] },
  ]);
  return {
    if: [FLOATING],
    style: {
      // The corners below run beside those of the screen, whose radius is larger by the gap.
      ...sheetCorners(SHEET.above, round((SHEET.below - off) / scale)),
      marginBottom: off,
      transformOriginX: "50%",
      transformOriginY: "100%",
      transform: { kind: "transforms", operations: [{ scale: { x: scale, y: scale } }] },
      background: glass,
      boxShadow: `${rim(facts, "sheetRim", MEDIUM)}, ${SHADOW}`,
    },
  };
}

/// The bar that shows that the sheet can be pulled.
function grabber(facts, top) {
  const id = "sheet-large-grabber";
  const { x, y, width, height } = facts.probe(id, "grabber");
  const color = (token, of) => ({ background: apart(facts, token, of, "grabber", "color") });
  return {
    name: "grabber",
    only: ["has:grabber"],
    style: { position: "absolute", left: "50%", marginStart: round(x - facts.frame(id).width / 2), top: round(y - top), width, height, borderRadius: height / 2, ...color("sheetGrabber", id) },
    when: [
      { if: [FLOATING], style: color("sheetGrabberFloating", "sheet-grabber") },
      { if: [FLOATING, "slot:background"], style: color("sheetGrabberFilled", "sheet-filled") },
    ],
  };
}

const ownCorner = Object.fromEntries(["TopLeft", "TopRight", "BottomLeft", "BottomRight"].map((name) => [`border${name}Radius`, { times: "corner", dp: 1 }]));

export function bottomSheet(facts) {
  const { top, ...place } = measures(facts);
  return {
    source: "sheet",
    open: [
      { if: [FLOATING], what: "How far the glass of the sheet blurs what is behind it: the pictures have an even page there" },
      { if: ["has:grabber", "slot:background"], what: "The bar on a page of the application's own color, which iOS makes from that color; the look has the one on the measured blue" },
      { if: [FLOATING], what: "The light in the edge of a dark sheet over a page that is not black: it brightens what is behind it, by more than one color over the glass can" },
      { what: "The size of the sheet on a screen of another width than the 402 points of the pictures" },
    ],
    root: {
      name: "screen",
      source: "measured",
      style: { position: "relative", direction: "column", justifyContent: "end", width: "fill", height: "fill" },
      parts: [
        { name: "scrim", only: ["!has:undimmed"], style: { ...COVER, background: veil(facts, "sheetScrim", "sheet-swiftui-medium", "scrim") } },
        {
          name: "sheet",
          style: { position: "relative", direction: "column", shrink: 0, width: "fill", height: { percent: 100, plus: -top }, overflow: "hidden", ...sheetCorners(SHEET.above, SHEET.below), background: apart(facts, "sheetPage", LARGE, "sheet") },
          when: [
            { if: ["!has:full"], style: { background: apart(facts, "sheetSwiftui", "sheet-swiftui", "sheet") } },
            ...heights(top),
            floating(facts, place),
            // A page of the application's own color hides the glass and the light in its edge.
            { if: [FLOATING, "slot:background"], style: { background: "#00000000", boxShadow: SHADOW } },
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
      ],
    },
  };
}
