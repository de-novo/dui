// UIDatePicker: a month with the time under it, the time alone, a set of wheels, and the
// compact capsules. The texts and rows are UIKit's answers, the fills come from the pictures.
import { controlBuilder, round } from "../../../target/look-tools/look-facts.cjs";
import { day, header, rowHeight, weekdays } from "./calendar.mjs";
import { evenDigits, ink, label, text, type, unmeasured } from "./shared.mjs";

const INLINE = "variant:inline";
const WHEELS = "variant:wheels";
const COMPACT = "variant:compact";
const MONTH = "date-picker.inline";
const TIMED = `${MONTH}.date-time`;
const month = { id: MONTH, limited: `${MONTH}.limited`, chosen: "2", plain: "3" };
const share = (part, whole) => `${Math.floor((10000 * part) / whole) / 100}%`;
const middle = ({ frame }) => frame.x + frame.width / 2;

/// The days under the names of the weekdays. A cell is square in a month of five rows, and
/// six rows share the height of five.
function days(facts, height) {
  const { width } = facts.frame(MONTH);
  const cell = middle(label(facts, MONTH, "9")) - middle(label(facts, MONTH, "8"));
  if (Math.abs(cell - rowHeight(facts, MONTH)) > 0.01) throw new Error("the days of a month are not square");
  const [disc, small] = [MONTH, `${MONTH}.six-rows`].map((id) => facts.probe(id, "selected", "dark").width);
  const column = Math.floor((10000 * cell) / width) / 100;
  return {
    name: "days",
    style: { wrap: "wrap", width: "fill", aspectRatio: 7 / 5, marginBottom: round(height - 5 * cell), alignContent: "start" },
    parts: [
      {
        name: "day",
        style: { alignItems: "center", justifyContent: "center", width: `${column}%`, height: "20%" },
        when: [
          { if: ["is:rows=6"], style: { height: share(1, 6) } },
          { if: ["first"], style: { marginStart: { times: "firstWeekday", percent: column } } },
        ],
        repeat: "days",
        parts: [
          { ...day(facts, month, { width: disc, height: disc, borderRadius: disc / 2 }), only: ["!is:rows=6"] },
          { ...day(facts, month, { width: small, height: small, borderRadius: small / 2 }), only: ["is:rows=6"], name: "disc-small" },
        ],
      },
    ],
  };
}

/// The names of the weekdays: the first and the last keep the margins, the others the space
/// between them.
function names(facts, height) {
  const cell = label(facts, MONTH, "MON").frame.width;
  const margin = (id) => {
    const [first, last] = ["SUN", "SAT"].map((name) => middle(label(facts, id, name)));
    return round((facts.frame(id).width - (last - first) - cell) / 2);
  };
  const row = weekdays(facts, MONTH, height, cell, { justifyContent: "spaceBetween", paddingX: margin(MONTH) });
  return { ...row, when: [{ if: ["slot:label"], style: { paddingX: margin(`${MONTH}.label`) } }] };
}

/// The capsule around a time or a date.
function capsule(facts, slot) {
  const time = label(facts, TIMED, TIME);
  const box = facts.probe(TIMED, "time");
  return {
    name: slot,
    style: {
      height: box.height, borderRadius: box.height / 2, paddingX: round(time.frame.x - box.x), alignItems: "center", whiteSpace: "nowrap", shrink: 0,
      fontSize: time.font.pointSize, fontWeight: 400, ...(slot === "time" ? evenDigits : {}), color: ink(facts, "dateText", time), background: facts.color("dateCapsule", TIMED, "time", "color"),
    },
    slot,
  };
}
/// UIKit sets a narrow space before the half of the day.
const TIME = "9:41\u202fAM";

/// The row of the time under a month.
function timeRow(facts) {
  const { width, height } = facts.frame(TIMED);
  const word = label(facts, TIMED, "Time");
  const box = facts.probe(TIMED, "time");
  const under = facts.frame(MONTH).height;
  return {
    name: "time-row",
    only: ["slot:month", "slot:time"],
    style: { height: height - under, alignItems: "start", justifyContent: "spaceBetween", marginTop: 0, paddingStart: word.frame.x, paddingEnd: round(width - box.x - box.width), marginBottom: 0 },
    parts: [
      { name: "time-word", style: { ...type(facts, "dateWord", word), lineHeight: word.frame.height, marginTop: round(word.frame.y - under), whiteSpace: "nowrap" }, text: "Time" },
      { name: "time-place", style: { marginTop: round(box.y - under) }, parts: [capsule(facts, "time")] },
    ],
  };
}

function monthParts(facts) {
  const { width, height } = facts.frame(MONTH);
  const names1 = label(facts, MONTH, "SUN").frame.y;
  const cell = rowHeight(facts, MONTH);
  const second = label(facts, MONTH, "2").frame;
  const grid = round(second.y + second.height / 2 - cell / 2);
  const alone = facts.probe(`${MONTH}.time`, "time");
  return [
    {
      name: "month",
      only: [INLINE, "slot:month"],
      style: { direction: "column", width },
      when: [{ if: ["slot:label"], style: { width: "fill" } }],
      parts: [header(facts, month, names1), names(facts, round(grid - names1)), days(facts, round(height - grid)), timeRow(facts)],
    },
    {
      name: "time-alone",
      only: [INLINE, "!slot:month"],
      style: { width, height: facts.frame(`${MONTH}.time`).height, justifyContent: "end", alignItems: "start", paddingTop: alone.y, paddingEnd: round(width - alone.x - alone.width) },
      parts: [capsule(facts, "time")],
    },
  ];
}

const wheels = controlBuilder("date-picker.wheels");

export function datePicker(facts) {
  return {
    source: "datePicker",
    defaults: { firstWeekday: 0, rows: 5, period: 0 },
    open: [
      { if: ["!slot:month|time|date|month-wheel|hour-wheel"], what: "The date to show is not known" },
      { if: [COMPACT], what: "Mac Catalyst draws the compact style as a Mac's text field: the date and the time have the capsule the inline style has around its time, and the space between them is the system's spacing" },
      { if: [WHEELS], what: "UIKit places the wheels by the widths of their texts, which are measured in English" },
      { if: [INLINE], what: "Today's number, which UIKit draws in the tint color: the model does not say which day it is" },
      unmeasured("The paler ink of the values outside the limits", WHEELS),
    ],
    root: {
      name: "picker",
      source: "measured",
      style: { alignItems: "center", color: "$label" },
      when: [{ if: ["slot:label"], style: { width: "fill", justifyContent: "spaceBetween", gap: SPACING } }],
      parts: [
        { name: "label", only: [`!${INLINE}`], style: { whiteSpace: "nowrap" }, slot: "label" },
        ...monthParts(facts),
        wheels(facts),
        { name: "compact", only: [`!${INLINE}`, `!${WHEELS}`], style: { gap: SPACING, shrink: 0 }, parts: [capsule(facts, "date"), capsule(facts, "time")] },
      ],
    },
  };
}
/// The standard distance between two views, which `NSLayoutConstraint` and SwiftUI stacks use.
const SPACING = 8;
