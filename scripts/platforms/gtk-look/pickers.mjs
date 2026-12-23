// The calendar and the palette of the color chooser.
import { look, mark } from "./shared.mjs";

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
  const edge = 1;
  const grid = { width: 7 * pitch, marginStart: sunday.x - edge - cell.marginX };
  return {
    ...look(
      {
        name: "box",
        type: "body",
        style: { direction: "column", width: frame.width, minHeight: frame.height, border: edge, borderColor: facts.paint(id, "edge", "$border"), background: facts.paint(id, "view", "$view"), color: facts.ink(id, "label", "$text") },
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
              {
                name: "day",
                style: { ...cell, borderRadius: facts.radius(id, "currentRadius") },
                when: [
                  { if: ["first"], style: { marginStart: { times: "firstWeekday", by: pitch, plus: cell.marginX } } },
                  { if: ["current"], style: { background: facts.paint(id, "current", "$accent"), color: "$onAccent" } },
                ],
                repeat: "days",
                text: "{n}",
              },
            ],
          },
        ],
      },
      [{ if: ["!slot:month"], what: "The month to show is not known" }, "The days of the months before and after"],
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

export function palette(facts) {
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
  const chosen = (color) => ({ ...mark("chosen", "check", { square: 20, color }) });
  const hue = (colors, column) => ({ name: "column", style: { direction: "column", gap: below.y - first.y - first.height }, source: "palette", parts: colors.map((background, at) => ({ name: "color", style: { ...swatch, ...centered, background, ...corners(at, colors.length - 1) }, parts: [{ ...chosen(inks[column * colors.length + at]), only: [`accent:${background}`] }] })) });
  const last = { borderRadius: [0, radius, radius, 0] };
  const picked = { name: "picked", only: ["accent:any", OTHER], style: { ...centered, width: first.width, height: own.height, ...last, background: { author: "accentColor", else: "#00000000" } }, parts: [chosen("#ffffff")] };
  const gap = beside.x - first.x - first.width;
  const add = { name: "add", style: { alignItems: "center", justifyContent: "center", width: first.width, height: own.height, borderRadius: radius, background: facts.share(id, "add"), color: "$text" }, when: [{ if: ["accent:any", OTHER], style: { borderTopRightRadius: 0, borderBottomRightRadius: 0 } }], parts: [{ name: "plus", style: { square: 14 }, glyph: "addColor" }] };
  return look(
    {
      name: "chooser",
      style: { direction: "column", color: "$text" },
      parts: [
        { name: "palette", style: { gap }, parts: HUES.map(hue) },
        { name: "custom", type: "body", style: { marginTop: word.y - grid.height, marginBottom: own.y - word.y - word.height }, text: "Custom" },
        { name: "own", style: { gap }, parts: [add, picked, { name: "content", style: { gap }, slot: "content" }] },
      ],
    },
    ["The colors the user saved", { if: ["accent:any", OTHER], what: "GTK marks a light color of the app's own in a dark tone" }],
  );
}
