// The page of recent files that iOS shows in its panel of files and under a launch screen: a clock
// over two lines, and the three ways to files below.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { clock, folder, sharedFolder } from "./file-marks.mjs";
import { placed } from "./shared.mjs";
import { bent, floats, words } from "./sheets.mjs";

const [PANEL, LAUNCH] = ["file-picker", "document-launch-screen"];
/// The capsule of the ways, and the one of the chosen way inside it.
const BAR = { width: 274, height: 62, bottom: 21 };
const CHOSEN = { x: 4, y: 4, width: 94, height: 54 };
const STEP = 86;
/// A smaller page keeps the names of the ways this much lower than its scale says.
const DROP = 0.67;
const WAYS = [["recents", "Recents", clock], ["shared", "Shared", sharedFolder], ["browse", "Browse", folder]];

/// What stays open wherever this page stands.
export const FILES_OPEN = { what: "The files of the user: the simulated iPhone has none, and no API gives what another device shows" };

/// The three ways to files. `scale` is that of the page, and `prefix` names its colors.
function ways(facts, id, prefix, scale) {
  const size = (value) => round(value * scale);
  const panel = facts.frame(PANEL).height;
  const bar = { x: 64, y: panel - BAR.bottom - BAR.height };
  const color = (name) => facts.color(`${prefix}${name[0].toUpperCase()}${name.slice(1)}`, id, name);
  const [tint, ink] = [color("tint"), color("ink")];
  const way = ([name, text, draw], at) => {
    const mark = facts.probe(PANEL, name);
    const shape = placed(facts, `files-${name}`, mark, draw(mark), bar);
    const { left, top, width, height } = shape.style;
    return {
      name: "way",
      style: { position: "absolute", inset: 0, color: at ? ink : tint },
      parts: [
        { ...shape, style: { position: "absolute", left: size(left), top: size(top), width: size(width), height: size(height) } },
        { name: "name", text, style: { ...words({ fontSize: size(10), lineHeight: size(12), letterSpacing: 0, fontWeight: at ? 500 : 600 }), position: "absolute", left: size(CHOSEN.x + at * STEP), width: size(CHOSEN.width), top: size(38.67) + (scale === 1 ? 0 : DROP), justifyContent: "center" } },
      ],
    };
  };
  return {
    name: "ways",
    source: "measured",
    style: { position: "absolute", left: "50%", marginStart: size(-BAR.width / 2), bottom: size(BAR.bottom), width: size(BAR.width), height: size(BAR.height), ...bent(size(BAR.height / 2)), background: color("tabs"), ...(id === LAUNCH ? {} : { boxShadow: floats("14") }) },
    parts: [
      { name: "chosen", style: { position: "absolute", left: size(CHOSEN.x), top: size(CHOSEN.y), width: size(CHOSEN.width), height: size(CHOSEN.height), ...bent(size(CHOSEN.height / 2)), background: color("chosen") } },
      ...WAYS.map(way),
    ],
  };
}

/// The whole page. `at` places the clock and the lines under it.
export function filesPage(facts, { id, prefix, at, scale = 1 }) {
  const size = (value) => round(value * scale);
  const second = facts.color(`${prefix}Second`, id, "clock", "color");
  const mark = facts.probe(PANEL, "clock");
  if (!facts.glyphs["files-clock"]) facts.glyph("files-clock", clock(mark));
  return [
    {
      name: "none",
      source: "measured",
      style: { position: "absolute", left: 0, right: 0, ...at, direction: "column", alignItems: "center" },
      parts: [
        { name: "clock", glyph: "files-clock", style: { width: size(mark.width), height: size(mark.height), color: second } },
        { name: "nothing", text: "No Recents", style: words({ fontSize: size(22), lineHeight: size(28), fontWeight: 700, marginTop: size(17.5) }) },
        { name: "told", text: "Recently opened documents will appear here.", style: words({ fontSize: size(15), lineHeight: size(20), color: second, marginTop: size(0.67) }) },
      ],
    },
    ways(facts, id, prefix, scale),
  ];
}
