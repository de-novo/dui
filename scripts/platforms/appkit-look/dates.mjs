// Date pickers: the field for a date with its stepper, and the month with its days.
import { round, sized } from "./facts.mjs";
import { plain, text } from "./shared.mjs";
import { DRAWN, markParts } from "./marks.mjs";
import { chevron, disc, triangle } from "../shapes.mjs";

const radiusOf = (box) => round(Math.sqrt(Math.max(0, (box.width * box.height - box.area) / (4 - Math.PI))));

/// Where the host saw the field of one case: the middle of its outline on each side, and what
/// stays free under the words, which AppKit does not center.
function fieldBox(facts, id) {
  const { inset, width: line } = facts.probe(id, "outline");
  const inside = facts.probe(id, "inside");
  const digits = facts.probe(id, "digits");
  const { height } = facts.frame(id);
  // A line of text keeps a whole point under its baseline.
  const words = digits.y + digits.height + Math.round(-facts.cell(id).font.descender);
  // The outline is a point wide. Beside a stepper it lies inside the box, and its outer half,
  // which the picture shows apart, counts as the inset.
  const own = line < 1;
  return { left: 0, top: inset + (own ? 0 : 1), right: round(inside.x + inside.width + (own ? 1.75 : 0.75)), bottom: height + (own ? 1 : 0), words };
}

const FIELD = "variant:field";
/// SwiftUI, which gives the picker its label, places it by its alignment rect.
const LABELLED = "slot:label";

/// `when` entries that take the alignment insets of each size off a style made of them.
const aligned = (facts, id, style) => {
  const { regular, entries } = sized((size) => style(size, facts.case(id(size)).geometry.alignmentRectInsets));
  return [{ if: [LABELLED], style: regular }, ...entries.map((entry) => ({ if: [LABELLED, ...entry.if], style: entry.style }))];
};

/// The field and its stepper. The two styles differ in the outline: with a stepper it lies on
/// the edge of the field, without one around it.
export function datePicker(facts) {
  const id = (size, ...states) => ["date-picker", size, ...states].join("-");
  const alone = (size, ...states) => ["date-picker.field", size, ...states].join("-");
  const outline = facts.color("dateOutline", id("regular"), "outline", "inside");
  const aloneOutline = facts.color("dateFieldOutline", alone("regular"), "outline", "color");
  const beside = sized((size) => {
    const box = fieldBox(facts, id(size));
    const stepper = facts.probe(id(size), "stepper");
    return {
      marginStart: box.left,
      marginTop: box.top,
      marginEnd: round(stepper.x - box.right),
      height: round(box.bottom - box.top),
      paddingBottom: round(box.bottom - 1 - box.words),
      fontSize: facts.cell(id(size)).font.pointSize,
    };
  });
  const own = sized((size) => {
    const { words } = fieldBox(facts, alone(size));
    const { height } = facts.frame(alone(size));
    return { height, paddingBottom: round(height - words), fontSize: facts.cell(alone(size)).font.pointSize };
  });
  const field = {
    name: "field",
    source: "measured",
    style: {
      alignItems: "end",
      grow: 1,
      shrink: 1,
      minWidth: 0,
      color: "$controlText",
      background: facts.color("dateField", id("regular"), "inside", "color"),
      border: 1,
      borderColor: outline,
      borderRadius: facts.probe(id("regular"), "edgeStart") + 3,
      paddingStart: 2,
      ...beside.regular,
    },
    when: [
      ...beside.entries,
      ...aligned(facts, id, (size, { top }) => ({ marginTop: round(fieldBox(facts, id(size)).top - top) })),
      { if: [FIELD], style: { marginTop: 0, marginStart: 0, marginEnd: 0, border: 0, boxShadow: `0px 0px 0px 1px ${aloneOutline}`, borderRadius: facts.probe(alone("regular"), "edgeStart") + 3, paddingStart: 3, paddingEnd: 3, ...own.regular } },
      ...own.entries.map((entry) => ({ if: [FIELD, ...entry.if], style: entry.style })),
      { if: ["disabled"], style: { color: "$disabledControlText" } },
    ],
    parts: [text("text", "text")],
  };
  return {
    source: "datePicker",
    plain: plain([...beside.entries, ...own.entries]),
    open: [
      { if: ["!slot:text"], what: "The date to show is not known" },
      { if: ["variant:compact"], what: "The compact style, which the host has not measured" },
      { what: "AppKit sets each number of the date at the end of a room as wide as its widest digits; dui sets the date as one text" },
      DRAWN("The arrow"),
    ],
    root: {
      name: "picker",
      style: { alignItems: "start", height: facts.frame(id("regular")).height, color: "$label" },
      when: [
        ...sized((size) => ({ height: facts.frame(id(size)).height })).entries,
        ...aligned(facts, id, (size, { top, bottom }) => ({ height: facts.frame(id(size)).height - top - bottom })),
        { if: [FIELD], style: { height: facts.frame(alone("regular")).height } },
        ...sized((size) => ({ height: facts.frame(alone(size)).height })).entries.map((entry) => ({ if: [FIELD, ...entry.if], style: entry.style })),
        { if: ["disabled"], style: { color: "$disabledControlText" } },
      ],
      parts: [
        // SwiftUI sets the label before the field, centered on it.
        { name: "label", only: [LABELLED], style: { alignSelf: "center", whiteSpace: "nowrap", marginEnd: 7.5 }, when: [{ if: [FIELD], style: { marginEnd: 8 } }], slot: "label" },
        field,
        dateStepper(facts, id),
      ],
    },
  };
}

/// The stepper of a date field, which has its own sizes.
function dateStepper(facts, id) {
  const probe = (size) => facts.probe(id(size), "stepper");
  const { regular, entries } = sized((size) => {
    const box = probe(size);
    return { marginTop: box.y, marginEnd: round(facts.frame(id(size)).width - box.x - box.width), width: box.width, height: box.height, borderRadius: radiusOf(box) };
  });
  const line = sized((size) => {
    const { x, y, width, height } = facts.probe(id(size), "middle");
    return { left: round(x - probe(size).x), top: round(y - probe(size).y), width, height };
  });
  const color = (token, name, field = "color") => [
    facts.color(token, id("regular"), name, field),
    facts.color(`${token}Disabled`, id("regular", "disabled"), name, field),
  ];
  const [fill, paleFill] = color("dateStepper", "stepper");
  const [middle, paleMiddle] = color("dateStepperLine", "middle");
  const [arrow, paleArrow] = color("dateArrow", "upArrow");
  const arrows = { upArrow: "up", downArrow: "down" };
  return {
    name: "stepper",
    source: "measured",
    only: [`!${FIELD}`],
    style: { position: "relative", background: fill, ...regular },
    when: [
      ...entries,
      ...aligned(facts, id, (size, { top, right }) => ({
        marginTop: round(probe(size).y - top),
        marginEnd: round(facts.frame(id(size)).width - probe(size).x - probe(size).width - right),
      })),
      { if: ["disabled"], style: { background: paleFill } },
    ],
    parts: [
      {
        name: "middle",
        style: { position: "absolute", background: middle, ...line.regular },
        when: [...line.entries, { if: ["disabled"], style: { background: paleMiddle } }],
      },
      ...Object.entries(arrows).flatMap(([name, direction]) =>
        markParts(facts, {
          name: `date-${name}`,
          id,
          probe: name,
          draw: (mark) => chevron(mark, direction, "drawn"),
          origin: probe,
          style: { color: arrow },
          when: [{ if: ["disabled"], style: { color: paleArrow } }],
        }),
      ),
    ],
  };
}

// A month is seven columns between equal margins, and six rows of days under its head.
const COLUMN = 18.5;
const ROW = 18;
const MARGIN = 4;

const cell = { alignItems: "center", justifyContent: "end", width: COLUMN, height: ROW, paddingEnd: 2 };
const IN_RANGE = ["has:range-end", "!before:index", "!after:range-end"];

/// The box behind the chosen day, or behind each day of a range, whose ends in a row are round.
function chosen(facts) {
  const box = facts.probe("calendar", "chosen");
  const radius = radiusOf(box);
  const [start, end] = [
    { borderTopLeftRadius: radius, borderBottomLeftRadius: radius },
    { borderTopRightRadius: radius, borderBottomRightRadius: radius },
  ];
  const common = { position: "absolute", left: 0, top: round((ROW - box.height) / 2), height: box.height, background: "$unemphasizedSelectedContent" };
  return [
    { name: "chosen", source: "measured", only: ["current", "!has:range-end"], style: { ...common, width: box.width, borderRadius: radius } },
    {
      name: "range",
      source: "measured",
      only: IN_RANGE,
      style: { ...common, width: COLUMN },
      when: [
        { if: ["current"], style: start },
        { if: ["column:firstWeekday/7=0"], style: start },
        { if: ["!before:range-end"], style: end },
        { if: ["column:firstWeekday/7=6"], style: end },
      ],
    },
  ];
}

/// The days of the month, after those of the month before and before those of the next.
function days(facts) {
  const around = (slot, limit) => ({
    name: slot,
    style: { ...cell, color: "$tertiaryLabel" },
    when: [{ if: [`has:${limit}`], style: { color: "$quaternaryLabel" } }],
    repeat: `slot:${slot}`,
    slot: "item",
  });
  return {
    name: "days",
    style: { wrap: "wrap", width: 7 * COLUMN, marginStart: MARGIN },
    parts: [
      around("before", "first-enabled"),
      {
        name: "day",
        style: { ...cell, position: "relative" },
        when: [
          { if: ["first", "!slot:before"], style: { marginStart: { times: "firstWeekday", by: COLUMN } } },
          { if: ["before:first-enabled"], style: { color: "$tertiaryLabel" } },
          { if: ["after:last-enabled"], style: { color: "$tertiaryLabel" } },
        ],
        repeat: "days",
        parts: [...chosen(facts), { name: "number", style: { position: "relative" }, text: "{n}" }],
      },
      around("after", "last-enabled"),
    ],
  };
}

/// The name of the month, and the arrows to the other months around the dot for today.
function head(facts) {
  const id = "calendar";
  const color = facts.color("calendarArrow", id, "previous", "color");
  const pale = facts.color("calendarArrowDisabled", "calendar-disabled", "previous", "color");
  const mark = (name, draw) => {
    const box = facts.probe(id, name);
    facts.glyph(`month-${name}`, draw(box));
    return {
      name,
      source: "measured",
      glyph: `month-${name}`,
      style: { position: "absolute", left: box.x, top: box.y, width: box.width, height: box.height, color },
      when: [{ if: ["disabled"], style: { color: pale } }],
    };
  };
  const year = facts.probe(id, "year");
  const { ascender, descender } = facts.cell(id).font;
  return [
    {
      name: "head",
      style: { alignItems: "center", fontWeight: 700, paddingStart: 2.5, marginTop: round(year.y + year.height - ascender), height: round(ascender - descender) },
      when: [{ if: ["disabled"], style: { color: "$disabledControlText" } }],
      parts: [text("month", "month")],
    },
    mark("previous", (box) => triangle(box, "left", "drawn")),
    mark("today", (box) => disc(box, "drawn")),
    mark("next", (box) => triangle(box, "right", "drawn")),
  ];
}

/// A month: its head, the names of the weekdays over a line, and six weeks of days.
export function calendar(facts) {
  const id = "calendar";
  const { width, height } = facts.case(id).cell.cellSize;
  const line = facts.probe(id, "line");
  // The dark frame lies half a point further in than the light one.
  const inset = (side, scheme) => facts.probe(id, side, scheme).inset;
  for (const suffix of ["", "Disabled"]) {
    const bottom = (scheme) => facts.probe(suffix ? "calendar-disabled" : id, "bottomEdge", scheme);
    facts.add(`calendarBottom${suffix}`, { light: bottom("light").inside, dark: bottom("dark").color, source: "measured" });
  }
  const pale = (token, name, field) => facts.color(`calendar${token}Disabled`, "calendar-disabled", name, field);
  const weekday = { ...cell, height: 13, fontWeight: 700, color: "$secondaryLabel" };
  const small = { fontSize: 10 };
  return {
    source: "datePicker",
    defaults: { firstWeekday: 0 },
    open: [
      { if: ["!slot:month"], what: "The month to show is not known" },
      { if: ["variant:clock"], what: "The clock beside the month" },
      { if: ["has:range-end"], what: "The days of the next month in a range that goes on there" },
      { if: ["has:today"], what: "The blue number of today, which the host's fixed dates never show" },
    ],
    root: {
      name: "month",
      source: "measured",
      style: { position: "relative", direction: "column", width, height, color: "$label" },
      parts: [
        {
          name: "page",
          style: {
            position: "absolute",
            inset: inset("leftEdge", "light"),
            background: facts.color("calendarFill", id, "fill"),
            border: 0.5,
            borderColor: facts.color("calendarEdge", id, "leftEdge", "color"),
          },
          when: [
            { if: ["scheme:dark"], style: { inset: inset("leftEdge", "dark") } },
            { if: ["disabled"], style: { background: pale("Fill", "fill"), borderColor: pale("Edge", "leftEdge", "color") } },
          ],
        },
        {
          name: "foot",
          style: { position: "absolute", left: inset("leftEdge", "light"), right: inset("leftEdge", "light"), bottom: inset("bottomEdge", "light"), height: 1, background: "$calendarBottom" },
          when: [
            { if: ["scheme:dark"], style: { left: inset("leftEdge", "dark"), right: inset("leftEdge", "dark"), bottom: inset("bottomEdge", "dark") } },
            { if: ["disabled"], style: { background: "$calendarBottomDisabled" } },
          ],
        },
        ...head(facts),
        {
          name: "weekdays",
          style: { ...small, position: "absolute", left: MARGIN, top: 23, width: 7 * COLUMN },
          parts: [
            { name: "weekday", style: weekday, only: ["slot:weekdays"], repeat: "slot:weekdays", slot: "item" },
            { name: "weekday", style: weekday, only: ["!slot:weekdays"], repeat: 7, texts: ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"] },
          ],
        },
        { name: "line", style: { position: "absolute", left: line.x, top: line.y, width: line.width, height: line.height, background: facts.color("calendarLine", id, "line", "color") } },
        { name: "weeks", style: { ...small, position: "absolute", left: 0, top: line.y + line.height }, parts: [days(facts)] },
      ],
    },
  };
}
