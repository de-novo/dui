// The launch screen of an application of documents (DocumentLaunchView, UIDocumentViewController):
// a page with the title and the buttons of the application, over it the files on a sheet of glass.
import { FULL } from "../appkit-look/colors.mjs";
import { DRAWN } from "../appkit-look/marks.mjs";
import { SHRINK } from "../ios-panels-places.mjs";
import { round } from "../look-facts.mjs";
import { magnifier } from "../shapes.mjs";
import { more } from "./file-panel.mjs";
import { FILES_OPEN, filesPage } from "./files-page.mjs";
import { chosen } from "./shared.mjs";
import { bent, floats, sheetCorners, words } from "./sheets.mjs";
import { apart } from "./shared.mjs";

const ID = "document-launch-screen";
/// The same screen of a DocumentGroup, as it is and with a color of the application.
const [PLAIN, STYLED] = ["launch-group", "launch-group-style"];
/// The room below the safe area. A DocumentLaunchView leaves it to its window, and so do the views of
/// the application behind and before the page.
const BELOW = 34;
/// The top of the page, of the one behind it, and how far they stand from the sides.
const [PAGE, BEHIND] = [{ top: 36, side: 36 }, { top: 67, side: 12 }];
/// The sheet of files: higher where the application offers no button.
const SHEET = { side: 8, buttons: 406, alone: 530.67 };
const TOOL = { side: 42.25, end: 15.4, gap: 11.5 };
const HAS_BUTTONS = "slot:actions";
/// The glass of the sheet, from pictures of it over a white page and over one strong color: what is
/// behind is blurred, gets stronger colors, and shows through a fill of this share.
const BEHIND_GLASS = { kind: "filters", operations: [{ kind: "blur", radius: { value: 4, unit: "dp" } }, { kind: "saturate", amount: 2 }] };
const SHARE = { light: 0.69, dark: 0.75 };
const page = ({ top, side }, style) => ({ position: "absolute", left: side, right: side, top, bottom: SHEET.side, ...bent(32), ...style });

/// The fill is what the sheet shows over the page, less the page.
function glass(facts) {
  const channels = (name, scheme) => [1, 3, 5].map((from) => Number.parseInt(facts.probe(ID, name, scheme).slice(from, from + 2), 16));
  const fill = (scheme) => {
    const share = SHARE[scheme];
    const page = channels("page", scheme);
    const own = channels("sheet", scheme).map((shown, at) => Math.min(255, Math.round((shown - (1 - share) * page[at]) / share)));
    return `#${[...own, Math.round(255 * share)].map((value) => value.toString(16).padStart(2, "0")).join("")}`;
  };
  facts.add("launchSheet", { light: fill("light"), dark: fill("dark"), source: "measured" });
  return { background: "$launchSheet", backdropBlur: BEHIND_GLASS };
}

/// The page behind the first one lets the screen through: what it shows over two different screens
/// tells its share and its color.
function behindPage(facts) {
  const channels = (id, name, scheme) => [1, 3, 5].map((from) => Number.parseInt(facts.probe(id, name, scheme).slice(from, from + 2), 16));
  const see = (scheme) => {
    const [usual, own] = [PLAIN, STYLED].map((id) => ({ shown: channels(id, "behind", scheme), screen: channels(id, "window", scheme) }));
    const sum = (one) => one.reduce((all, value) => all + value, 0);
    const lets = (sum(own.shown) - sum(usual.shown)) / (sum(own.screen) - sum(usual.screen));
    const color = usual.shown.map((shown, at) => Math.min(255, Math.round((shown - lets * usual.screen[at]) / (1 - lets))));
    return `#${[...color, Math.round(255 * (1 - lets))].map((value) => value.toString(16).padStart(2, "0")).join("")}`;
  };
  facts.add("launchBehind", { light: see("light"), dark: see("dark"), source: "measured" });
  return "$launchBehind";
}

/// The title in the middle of the page and the buttons under it, the first one filled.
function offer(facts) {
  const button = {
    name: "action",
    repeat: "slot:actions",
    source: "measured",
    style: { ...words({ fontWeight: 500 }), width: 280, height: 50, shrink: 0, marginBottom: 12, alignItems: "center", justifyContent: "center", ...bent(25), background: "$launchPage", color: facts.color("launchInk", ID, "ink"), boxShadow: floats("14") },
    when: [{ if: ["first"], style: { background: facts.color("launchAction", ID, "action"), color: facts.color("launchActionInk", ID, "words.action", "color") } }],
    slot: "item",
  };
  return {
    name: "offer",
    style: { direction: "column", alignItems: "center", justifyContent: "center", position: "absolute", left: 0, right: 0, top: PAGE.top, bottom: SHEET.buttons },
    when: [{ if: [`!${HAS_BUTTONS}`], style: { bottom: SHEET.alone } }],
    parts: [
      { name: "title", slot: "title", source: "measured", style: { ...words({ fontSize: 64, lineHeight: 72.7, fontWeight: 600, letterSpacing: "normal" }), position: "relative", top: -12, color: "$launchTitle" } },
      { name: "actions", only: [HAS_BUTTONS], style: { direction: "column", position: "relative", top: -4, marginTop: 31, marginBottom: -12 }, parts: [button] },
    ],
  };
}

function tools(facts) {
  const glass = facts.probe(ID, "magnifier");
  if (!facts.glyphs["launch-magnifier"]) facts.glyph("launch-magnifier", magnifier(glass, "drawn"));
  const tool = (name, right, mark) => ({ name, source: "measured", style: { position: "absolute", top: TOOL.end, right: round(right), width: TOOL.side, height: TOOL.side, borderRadius: round(TOOL.side / 2), alignItems: "center", justifyContent: "center", background: facts.color("launchTool", ID, "tool"), color: facts.color("launchInk", ID, "ink") }, parts: [mark] });
  const dots = more(facts);
  const { width, height } = dots.style;
  return [
    tool("options", TOOL.end + TOOL.side + TOOL.gap, { ...dots, style: { ...dots.style, width: round(width * SHRINK), height: round(height * SHRINK) } }),
    tool("search", TOOL.end, { name: "magnifier", glyph: "launch-magnifier", style: { width: glass.width, height: glass.height, shrink: 0 } }),
  ];
}

export function launchScreen(facts) {
  apart(facts, "launchPage", ID, "page");
  apart(facts, "launchTitle", ID, "words.title", "color");
  const { height } = facts.frame(ID);
  const fills = (name, slot, bottom = 0) => ({ name, only: [`slot:${slot}`], style: { ...FULL, bottom }, slot });
  const inSafeArea = "has:in-safe-area";
  return {
    source: "launchScreen",
    open: [
      FILES_OPEN,
      DRAWN("Every mark"),
      { if: ["!slot:title"], what: "The name of the application, which iOS writes where it gives no title" },
      { what: "The height of the sheet of files on a screen of another size" },
      { what: "The glass material: the light on its edges, and how it goes beyond the strongest colors" },
    ],
    root: {
      name: "screen",
      source: "measured",
      style: { position: "relative", width: "fill", height, overflow: "hidden", background: chosen("background", facts.color("launchScreen", ID, "window")) },
      parts: [
        { name: "below", only: [inSafeArea, "slot:background or styled:background"], source: "measured", style: { position: "absolute", left: 0, right: 0, bottom: 0, height: BELOW, background: "$systemBackground" } },
        { ...fills("background", "background"), when: [{ if: [inSafeArea], style: { bottom: BELOW } }] },
        { name: "behind", only: ["!slot:background"], source: "measured", style: page(BEHIND, { background: behindPage(facts) }) },
        fills("behind-page", "background-accessory", BELOW),
        { name: "page", source: "measured", style: page(PAGE, { background: "$launchPage", boxShadow: floats("14") }) },
        offer(facts),
        fills("over-page", "foreground-accessory", BELOW),
        {
          name: "sheet",
          source: "measured",
          style: { position: "absolute", left: SHEET.side, right: SHEET.side, bottom: SHEET.side, height: SHEET.buttons, ...sheetCorners(38.4, 62.5), ...glass(facts), color: "$launchTitle", boxShadow: floats("14") },
          when: [{ if: [`!${HAS_BUTTONS}`], style: { height: SHEET.alone } }],
          parts: [...tools(facts), ...filesPage(facts, { id: ID, prefix: "launch", scale: SHRINK, at: { top: "50%", marginTop: -66.2 } })],
        },
      ],
    },
  };
}
