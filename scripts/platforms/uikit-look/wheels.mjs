// The rolling wheel of UIPickerView, of which UIDatePicker sets several side by side. UIKit
// answers where it projects the corners of every row; four corners name one projection.
import { round } from "../look-facts.mjs";
import { opacity } from "./shared.mjs";

/// How many rows show on each side of the chosen one.
export const SIDE = 4;
const LINES = Array.from({ length: 2 * SIDE + 1 }, (_, at) => at - SIDE);
const precise = (value) => Number(value.toPrecision(7));

/// The projection that sends the corners of a box `width` × `height`, whose left edge is at
/// `left`, to four points: x' = (ax + cy + e) / (gx + hy + 1), y' = (bx + dy + f) / (…).
export function projection({ left, width, height }, corners) {
  const box = [[left, 0], [left + width, 0], [left + width, height], [left, height]];
  const rows = corners.flatMap(([u, v], at) => {
    const [x, y] = box[at];
    return [[x, y, 1, 0, 0, 0, -u * x, -u * y, u], [0, 0, 0, x, y, 1, -v * x, -v * y, v]];
  });
  const [a, c, e, b, d, f, g, h] = solve(rows);
  return { a, b, c, d, e, f, g, h };
}

/// The solution of a full linear system, each row of which ends with its right side.
function solve(rows) {
  const size = rows.length;
  for (let at = 0; at < size; at += 1) {
    const best = rows.slice(at).reduce((found, row, index) => (Math.abs(row[at]) > Math.abs(rows[found][at]) ? at + index : found), at);
    [rows[at], rows[best]] = [rows[best], rows[at]];
    if (Math.abs(rows[at][at]) < 1e-12) throw new Error("the corners of a row lie on one line");
    for (let other = 0; other < size; other += 1) {
      if (other === at) continue;
      const share = rows[other][at] / rows[at][at];
      rows[other] = rows[other].map((value, index) => value - share * rows[at][index]);
    }
  }
  return rows.map((row, at) => row[size] / row[at]);
}

const applied = ({ a, b, c, d, e, f, g, h }, [x, y]) => {
  const depth = g * x + h * y + 1;
  return [(a * x + c * y + e) / depth, (b * x + d * y + f) / depth];
};

/// The rows of each wheel of a case: the rolling ones with their distance from the chosen
/// row, and the chosen one, which UIKit draws in a table of its own.
export function wheelsOf(facts, id) {
  const tables = facts.case(id).parts.wheels;
  const middle = facts.frame(id).height / 2;
  const line = ({ corners }) => corners.reduce((sum, [, y]) => sum + y, 0) / 4;
  const wheels = [];
  for (let at = 0; at < tables.length; at += 3) {
    const [above, below, chosen] = tables.slice(at, at + 3);
    const flat = chosen.find((row) => Math.abs(line(row) - middle) < 1);
    const lines = (rows) => [...new Set(rows.map(line))];
    const rows = [
      ...above.map((row) => ({ ...row, step: lines(above).indexOf(line(row)) - lines(above).length + 1 })),
      ...below.map((row) => ({ ...row, step: lines(below).indexOf(line(row)) })),
    ];
    wheels.push({ rows, chosen: chosen.filter((row) => line(row) === line(flat)) });
  }
  return wheels;
}

/// Where the unprojected row of a wheel begins.
const leftOf = ({ rows }) => rows.find(({ step }) => step === 0).corners[0][0];

/// The projection of the rows at each distance, the same for every wheel of a picker.
function projections(facts, id) {
  const wheels = wheelsOf(facts, id);
  return Object.fromEntries(LINES.filter(Boolean).map((step) => {
    const boxes = wheels.map((wheel) => {
      const row = wheel.rows.find((one) => one.step === step);
      return { box: { left: leftOf(wheel), ...row.row }, corners: row.corners };
    });
    const found = projection(boxes[0].box, boxes[0].corners);
    for (const { box, corners } of boxes) {
      const [x, y] = applied(found, [box.left, box.height]);
      if (Math.hypot(x - corners[3][0], y - corners[3][1]) > 0.1) throw new Error(`${id}: the wheels do not share the projection of row ${step}`);
    }
    return [step, found];
  }));
}

const matrix = ({ a, b, c, d, e, f, g, h }) => ({
  kind: "transforms",
  operations: [{ matrix3d: [a, b, 0, g, c, d, 0, h, 0, 0, 1, 0, e, f, 0, 1].map(precise) }],
});

const [CENTER, RIGHT] = [1, 2];
const isSame = (values) => values.every((value) => Math.abs(value - values[0]) < 0.1);

/// The edge at which UIKit keeps the texts of a wheel, or their middle.
function anchorOf(rows) {
  const isRight = rows[0].alignment === RIGHT;
  if (isRight && isSame(rows.map(({ frame }) => frame.width))) return "end";
  if (rows[0].alignment === CENTER) return "middle";
  return isSame(rows.map(({ frame }) => frame.x)) ? "start" : "end";
}

/// The space the picker leaves on both sides of a text, for the edge that stays.
function room(anchor, { corners: [[left]], frame }, width) {
  const before = left + frame.x;
  const after = width - before - frame.width;
  if (anchor === "start") return { before: round(before) };
  if (anchor === "end") return { after: round(after) };
  return before > after ? { before: round(before - after), after: 0 } : { before: 0, after: round(after - before) };
}

/// Where one kind of text of a wheel stands, in the rolling rows and in the chosen one.
export function place(facts, id, wheel, isOne = () => true) {
  const { width } = facts.frame(id);
  const rows = wheel.rows.filter(({ text }) => isOne(text));
  const anchor = anchorOf(rows);
  const { before, after } = room(anchor, wheel.chosen.find(({ text }) => isOne(text)), width);
  const rolling = room(anchor, rows.find(({ step }) => step === 0), width);
  return { ...rolling, ...(before === undefined ? {} : { chosenBefore: before }), ...(after === undefined ? {} : { chosenAfter: after }) };
}

const BAND = "date-picker.wheels";
/// A label higher than its line has the line in its middle. The line is as high as what the font
/// has over and under it, to the next point.
const lineOf = ({ ascender, descender }) => Math.ceil(ascender - descender);
const middleOf = ({ frame, font }) => ({ paddingTop: round(frame.y + (frame.height - lineOf(font)) / 2) });
const type = (one) => ({ ...middleOf(one), lineHeight: lineOf(one.font), fontSize: one.font.pointSize });

function row(facts) {
  const id = BAND;
  const [wheel] = wheelsOf(facts, id);
  const [{ frame, font, row: box }] = wheel.rows;
  const [chosen] = wheel.chosen;
  const label = facts.system.tokens.label;
  const window = facts.system.tokens.systemBackground.light;
  const ink = facts.probe("list-row", "title").color;
  const seen = (step, on = window) => opacity(ink, facts.probe(id, `row.${step}`).color, on);
  const shapes = projections(facts, id);
  // The labels of a picker of its own fill their rows; those of a date do not.
  const [own] = wheelsOf(facts, "picker-wheel");
  if (!label) throw new Error("the wheel's rows need the label color");
  return {
    name: "row",
    style: {
      display: "none", position: "absolute", left: 0, top: 0, width: facts.frame(id).width, height: box.height,
      alignItems: "start", justifyContent: "center", whiteSpace: "nowrap", color: "$label",
      paddingStart: { times: "before" }, paddingEnd: { times: "after" }, ...type({ frame, font }),
      transformOriginX: 0, transformOriginY: 0,
    },
    when: [
      { if: ["has:before", "!has:after"], style: { justifyContent: "start" } },
      { if: ["has:after", "!has:before"], style: { justifyContent: "end" } },
      ...LINES.filter(Boolean).map((step) => ({ if: [`from:index=${step}`], style: { display: "flex", opacity: seen(step), transform: matrix(shapes[step]) } })),
      {
        if: ["from:index=0"],
        style: {
          display: "flex", opacity: seen(0, facts.probe(id, "band").color), top: chosen.corners[0][1],
          paddingStart: { times: "chosenBefore" }, paddingEnd: { times: "chosenAfter" }, ...type(chosen),
        },
      },
      { if: ["has:equal-digits"], style: { fontFeatures: { kind: "fontFeatures", settings: [{ tag: "tnum", value: 1 }] } } },
      { if: ["!variant:column"], style: middleOf(own.rows[0]) },
      { if: ["!variant:column", "from:index=0"], style: middleOf(own.chosen[0]) },
    ],
    repeat: "slot:content",
    slot: "item",
  };
}

/// The band behind the chosen row. The probe reads its left edge and its height on that row;
/// it is a capsule as far from the right edge.
function band(facts) {
  const { x, y, height, color } = facts.probe(BAND, "band");
  if (color !== facts.probe("date-picker.wheels.time", "band").color) throw new Error("the band differs between wheels");
  return { name: "band", only: ["!variant:column"], style: { position: "absolute", left: x, right: x, top: y, height, borderRadius: height / 2, background: facts.color("wheelBand", BAND, "band", "color") } };
}

export function pickerWheel(facts) {
  const { width, height } = facts.frame(BAND);
  return {
    source: "picker",
    defaults: { index: 0, before: 0, after: 0, chosenBefore: 0, chosenAfter: 0 },
    open: [
      { what: "The rows fade towards both ends of the wheel without steps; each row has the ink of its middle" },
      { if: ["!has:index"], what: "The selected row is not known" },
    ],
    root: {
      name: "wheel",
      source: "measured",
      style: { height, width: "fill", overflow: "hidden" },
      parts: [
        band(facts),
        { name: "rows", style: { position: "absolute", top: 0, left: "50%", marginStart: -width / 2, width, height }, parts: [row(facts)] },
        { name: "selection", style: { position: "absolute", left: 0, right: 0, top: facts.probe(BAND, "band").y, height: facts.probe(BAND, "band").height }, slot: "selection", stretch: true },
      ],
    },
  };
}
