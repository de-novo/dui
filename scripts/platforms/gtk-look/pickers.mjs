// The calendar and the palette of the color chooser.
import { KNOB_EDGE, KNOB_SHADOW, TABULAR, look, mark } from "./shared.mjs";

const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

export function calendar(facts) {
  const id = "calendar";
  const [frame, head] = [facts.size(id), facts.node(id, "header")];
  const [previous, months] = [facts.node(id, "button"), facts.node(id, "stack")];
  const labels = facts.case(id).parts.nodes.filter(({ name }) => name === "label").map((node) => node.frame);
  const [, year, sunday, monday, , , , , , early] = labels;
  const [pitch, rows] = [monday.x - sunday.x, early.y - sunday.y];
  const step = (name, glyph) => ({ name, style: { alignItems: "center", justifyContent: "center", square: previous.width }, parts: [mark("mark", glyph)] });
  const name = (slot, width) => ({ name: slot, style: { width, justifyContent: "center", whiteSpace: "nowrap" }, slot });
  const cell = { alignItems: "center", justifyContent: "center", width: sunday.width, height: sunday.height, marginX: (pitch - sunday.width) / 2, marginY: (rows - sunday.height) / 2 };
  // The days of the months around this one, in the text color dimmed.
  const around = (slot) => ({ name: slot, style: { ...cell, color: facts.ink(id, "label", "$text/0.3", 9) }, repeat: `slot:${slot}`, slot: "item" });
  const edge = 1;
  const grid = { width: 7 * pitch, marginStart: sunday.x - edge - cell.marginX };
  return {
    ...look(
      {
        name: "box",
        type: "body",
        style: { direction: "column", width: frame.width, minHeight: frame.height, border: edge, borderColor: facts.paint(id, "edge", "$border"), background: facts.paint(id, "view", "$view"), color: facts.ink(id, "label", "$text"), ...TABULAR },
        parts: [
          {
            name: "head",
            style: { alignItems: "center", justifyContent: "spaceBetween", height: head.height, borderBottom: 1, borderBottomColor: facts.paint(id, "headerLine", "$border", { ground: "$view" }) },
            parts: [
              { name: "months", style: { alignItems: "center" }, parts: [step("previous", "left"), name("month", months.width), step("next", "right")] },
              { name: "years", only: ["slot:year"], style: { alignItems: "center" }, parts: [step("previous", "left"), name("year", year.width), step("next", "right")] },
            ],
          },
          { name: "weekdays", style: { ...grid, marginTop: sunday.y - head.y - head.height - cell.marginY }, parts: [{ name: "weekday", style: cell, repeat: 7, texts: WEEKDAYS }] },
          {
            name: "days",
            style: { ...grid, wrap: "wrap" },
            parts: [
              around("before"),
              {
                name: "day",
                style: { ...cell, borderRadius: facts.radius(id, "currentRadius") },
                when: [
                  { if: ["first", "!slot:before"], style: { marginStart: { times: "firstWeekday", by: pitch, plus: cell.marginX } } },
                  { if: ["current"], style: { background: facts.paint(id, "current", "$accent"), color: "$onAccent" } },
                ],
                repeat: "days",
                text: "{n}",
              },
              around("after"),
            ],
          },
        ],
      },
      [{ if: ["!slot:month"], what: "The month to show is not known" }, { if: ["!slot:before|after"], what: "The days of the months before and after" }],
    ),
    defaults: { firstWeekday: 0, days: 30 },
  };
}

/// The palette: nine columns of five colors, each column one hue of the GNOME palette.
export const HUES = [
  ["#99c1f1", "#62a0ea", "#3584e4", "#1c71d8", "#1a5fb4"],
  ["#8ff0a4", "#57e389", "#33d17a", "#2ec27e", "#26a269"],
  ["#f9f06b", "#f8e45c", "#f6d32d", "#f5c211", "#e5a50a"],
  ["#ffbe6f", "#ffa348", "#ff7800", "#e66100", "#c64600"],
  ["#f66151", "#ed333b", "#e01b24", "#c01c28", "#a51d2d"],
  ["#dc8add", "#c061cb", "#9141ac", "#813d9c", "#613583"],
  ["#cdab8f", "#b5835a", "#986a44", "#865e3c", "#63452c"],
  ["#ffffff", "#f6f5f4", "#deddda", "#c0bfbc", "#9a9996"],
  ["#77767b", "#5e5c64", "#3d3846", "#241f31", "#000000"],
];

/// The app's color is none of the palette.
const OTHER = `!accent:${HUES.flat().join("|")}`;
const centered = { alignItems: "center", justifyContent: "center" };

/// The color GTK gives the mark on each color of the palette, dark on a light one.
function markInks(facts, id) {
  const { parts, scenes } = facts.case(id);
  return parts.nodes.flatMap(({ name }, at) => (name === "overlay" ? [scenes.light.colors[at]] : []));
}

/// A background of one gradient. Its line runs down at 180 degrees and to the right at 90.
const gradient = (angle, colors) => ({ kind: "fillLayers", layers: [{ paint: { kind: "linearGradient", angle, stops: colors.map((color) => ({ color })) } }] });
/// The hues of the color circle, a sixth of a turn apart.
const CIRCLE = ["#ff0000", "#ffff00", "#00ff00", "#00ffff", "#0000ff", "#ff00ff", "#ff0000"];
const EDITOR = "variant:editor";

/// The plane of the editor: the hue of the color gets whiter downwards and darker to the left.
/// Two lines one pixel wide cross at the color.
function plane(facts, id, corner) {
  const { x, y, width, height } = facts.node(id, "plane");
  const cover = (name, fillLayers) => ({ name, style: { inset: 0, fillLayers } });
  const line = { position: "absolute", background: facts.paint(id, "line", "#cccccc/0.8", { ground: "#000000" }) };
  // A line is drawn on the edge between two pixels, half of it on each side. For a gray that
  // edge is the last one inside the plane.
  const middle = (x, y) => ({ transform: { kind: "transforms", operations: [{ translate: { x: { value: x, unit: "dp" }, y: { value: y, unit: "dp" } } }] } });
  return {
    name: "plane",
    style: { position: "absolute", left: x - corner, top: y, width, height, background: { author: "accentColor", as: "hue", else: "#ff0000" } },
    parts: [
      cover("white", gradient(180, ["#ffffff00", "#ffffff"])),
      cover("black", gradient(90, ["#000000", "#00000000"])),
      { name: "across", only: ["accent:any"], style: { ...line, left: 0, right: 0, height: 1, ...middle(0, -0.5), top: { times: "saturation", by: -height, plus: height, most: height - 1, floor: true } } },
      { name: "down", only: ["accent:any"], style: { ...line, top: 0, bottom: 0, width: 1, ...middle(-0.5, 0), left: { times: "brightness", by: width, floor: true } } },
    ],
  };
}

/// How libadwaita draws the boxes of the chooser: its swatches, the button that adds a color, the
/// field with the text of the color and the knob on the hues.
const plainBoxes = (facts) => ({
  swatch: {},
  chosen: "check",
  add: { background: facts.share("color-picker-custom", "add") },
  field: { background: facts.share("color-picker-editor-dark", "entry") },
  knob: { background: "#ffffff/0.8", boxShadow: `${KNOB_EDGE}, ${KNOB_SHADOW}` },
});

/// The editor of the color chooser: the hue as a slider that runs down, the color, its text and
/// the plane of its saturation and brightness.
function editor(facts, boxes) {
  const id = "color-picker-editor-dark";
  const [frame, grid] = [facts.size(id), facts.node(id, "grid")];
  const [color, entry, scale, knob] = ["colorswatch", "entry", "trough", "slider"].map((name) => facts.node(id, name));
  const text = facts.node(id, "text");
  const at = ({ x, y, width, height }) => ({ position: "absolute", left: x - grid.x, top: y, width, height });
  const round = facts.radius(id, "swatchRadius");
  return {
    name: "editor",
    only: [EDITOR],
    style: { width: frame.width, height: frame.height, justifyContent: "center", color: "$text" },
    parts: [
      {
        name: "grid",
        style: { width: grid.width, height: grid.height },
        parts: [
          { name: "color", style: { ...at(color), borderRadius: round, background: { author: "accentColor", else: "#00000000" }, ...boxes.swatch } },
          { name: "entry", type: "body", style: { ...at(entry), alignItems: "center", paddingX: text.x - entry.x - (boxes.field.border ?? 0), borderRadius: facts.radius(id, "entryRadius"), ...boxes.field, whiteSpace: "nowrap", textTransform: "uppercase" }, text: "{accent}" },
          {
            name: "hues",
            style: { ...at(scale), borderRadius: scale.width / 2, fillLayers: gradient(180, CIRCLE) },
            parts: [{ name: "knob", only: ["accent:any"], style: { position: "absolute", left: 0, top: { times: "hue", by: scale.height - knob.height, floor: true }, square: knob.width, borderRadius: knob.width / 2, ...boxes.knob } }],
          },
          plane(facts, id, grid.x),
        ],
      },
    ],
  };
}

export function palette(facts, boxes = plainBoxes(facts)) {
  const id = "color-picker-custom";
  const [first, below, beside] = [facts.node(id, "overlay"), facts.node(id, "overlay", 1), facts.node(id, "overlay", 5)];
  const [word, own] = [facts.label(id).frame, facts.node(id, "box", 1)];
  const grid = facts.node(id, "grid");
  const radius = facts.radius(id);
  const corners = (at, last) => ({
    ...(at === 0 ? { borderTopLeftRadius: radius, borderTopRightRadius: radius } : {}),
    ...(at === last ? { borderBottomLeftRadius: radius, borderBottomRightRadius: radius } : {}),
  });
  const swatch = { width: first.width, height: first.height };
  const inks = markInks(facts, id);
  const chosen = (color) => ({ ...mark("chosen", boxes.chosen, { square: 20, color }) });
  const hue = (colors, column) => ({ name: "column", style: { direction: "column", gap: below.y - first.y - first.height }, source: "palette", parts: colors.map((background, at) => ({ name: "color", style: { ...swatch, ...centered, background, ...corners(at, colors.length - 1), ...boxes.swatch }, parts: [{ ...chosen(inks[column * colors.length + at]), only: [`accent:${background}`] }] })) });
  const last = { borderRadius: [0, radius, radius, 0] };
  const picked = { name: "picked", only: ["accent:any", OTHER], style: { ...centered, width: first.width, height: own.height, ...last, background: { author: "accentColor", else: "#00000000" }, ...boxes.swatch }, parts: [chosen("#ffffff")] };
  const gap = beside.x - first.x - first.width;
  const add = { name: "add", style: { alignItems: "center", justifyContent: "center", width: first.width, height: own.height, borderRadius: radius, ...boxes.add, color: "$text" }, when: [{ if: ["accent:any", OTHER], style: { borderTopRightRadius: 0, borderBottomRightRadius: 0 } }], parts: [{ name: "plus", style: { square: 14 }, glyph: "addColor" }] };
  return look(
    {
      name: "chooser",
      style: { direction: "column", color: "$text" },
      parts: [
        editor(facts, boxes),
        { name: "palette", only: [`!${EDITOR}`], style: { gap }, parts: HUES.map(hue) },
        { name: "custom", only: [`!${EDITOR}`], type: "body", style: { marginTop: word.y - grid.height, marginBottom: own.y - word.y - word.height }, text: "Custom" },
        { name: "own", only: [`!${EDITOR}`], style: { gap }, parts: [add, picked, { name: "content", style: { gap }, slot: "content" }] },
      ],
    },
    [{ if: [`!${EDITOR}`], what: "The colors the user saved" }, { if: [`!${EDITOR}`, "accent:any", OTHER], what: "GTK marks a light color of the app's own in a dark tone" }],
  );
}
