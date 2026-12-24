// Date pickers: the field for a date with its stepper, and the month with its days.
import { round, sized } from "./facts.mjs";
import { hairline } from "./paint.mjs";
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

/// The spaces of a mark take their room too.
const LINE = { whiteSpace: "pre" };
const FIELD = "variant:field";
const LESS = "has:bordered|borderless";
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
  const besideIn = (size) => {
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
  };
  const beside = sized(besideIn);
  const own = sized((size) => {
    const { words } = fieldBox(facts, alone(size));
    const { height } = facts.frame(alone(size));
    return { height, paddingBottom: round(height - words), fontSize: facts.cell(alone(size)).font.pointSize };
  });
  // With a plain line, or none, the words stand a point higher beside a stepper.
  const linedIn = (size) => {
    const one = `date-picker-bordered-${size}`;
    const [{ inset }, inside, digits] = ["outline", "inside", "digits"].map((name) => facts.probe(one, name));
    // The line reaches into the place where the picture is read for the stepper.
    const stepper = facts.probe(`date-picker-borderless-${size}`, "stepper");
    const words = digits.y + digits.height + Math.round(-facts.cell(one).font.descender);
    const { height } = facts.frame(one);
    return { marginTop: inset, marginEnd: round(stepper.x - inside.x - inside.width - 1), height: height - inset, paddingBottom: round(height - 1 - words) };
  };
  const lined = sized(linedIn);
  // The width that the picker asks for lets its last number reach into the end of the field, or
  // keeps some room after it.
  const after = (field) =>
    sized((size) => {
      const one = id(size);
      const { frame } = facts.case(one).parts.labels.at(-1);
      const stepper = facts.frame(one).width - facts.probe(one, "stepper").x;
      return { marginStart: round(facts.cell(one).cellSize.width - frame.x - frame.width - 1 - field(size).marginEnd - stepper) };
    });
  const [end, linedEnd] = [after(besideIn), after(linedIn)];
  const line = facts.color("dateLine", "date-picker.field-bordered-regular", "outline", "color");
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
      paddingStart: 1.5,
      ...beside.regular,
    },
    when: [
      ...beside.entries,
      ...aligned(facts, id, (size, { top }) => ({ marginTop: round(fieldBox(facts, id(size)).top - top) })),
      { if: [FIELD], style: { marginTop: 0, marginStart: 0, marginEnd: 0, border: 0, boxShadow: `0px 0px 0px 1px ${aloneOutline}`, borderRadius: facts.probe(alone("regular"), "edgeStart") + 3, paddingStart: 2.5, paddingEnd: 2.5, ...own.regular } },
      ...own.entries.map((entry) => ({ if: [FIELD, ...entry.if], style: entry.style })),
      { if: [LESS], style: { borderRadius: 0, borderColor: "#00000000", boxShadow: "none" } },
      { if: [LESS, `!${FIELD}`], style: lined.regular },
      ...lined.entries.map((entry) => ({ if: [LESS, `!${FIELD}`, ...entry.if], style: entry.style })),
      { if: ["has:bordered"], style: { borderColor: line } },
      { if: ["has:bordered", FIELD], style: { boxShadow: `inset 0px 0px 0px 1px ${line}` } },
      { if: ["has:borderless"], style: { background: "#00000000" } },
      { if: ["disabled"], style: { color: "$disabledControlText" } },
    ],
    parts: [
      { name: "text", style: { ...LINE, shrink: 0 }, repeat: "slot:text", slot: "item" },
      {
        name: "end",
        source: "measured",
        only: [`!${FIELD}`, "slot:text"],
        style: { width: 0, shrink: 0, ...end.regular },
        when: [...end.entries, { if: [LESS], style: linedEnd.regular }, ...linedEnd.entries.map((entry) => ({ if: [LESS, ...entry.if], style: entry.style }))],
      },
    ],
  };
  return {
    source: "datePicker",
    hands: ["size", "number:equal-digits"],
    plain: plain([...beside.entries, ...own.entries]),
    open: [
      { if: [LESS, LABELLED], what: "A field without its bezel beside a label of SwiftUI" },
      { if: ["!slot:text"], what: "The date to show is not known" },
      { if: ["variant:compact"], what: "The compact style, which the host has not measured" },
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
        { name: "label", only: [LABELLED], style: { alignSelf: "center", whiteSpace: "nowrap", textWidthRounding: "whole", marginEnd: 8 }, slot: "label" },
        field,
        dateStepper(facts, id),
      ],
    },
  };
}

/// SwiftUI asks for digits of one width, so every room is as wide as its digits.
const EQUAL = "has:equal-digits";
const DIGITS = { month: 2, day: 2, year: 4, hour: 2, "hour-24": 2, minute: 2, second: 2 };

const feature = (tag) => ({ fontFeatures: { kind: "fontFeatures", settings: [{ tag, value: 1 }] } });

/// Which case shows each part of a date in the sizes of the control, and where in the line.
const PIECES = {
  month: ["", 0], day: ["", 2], year: ["", 4], hour: ["seconds", 0], minute: ["seconds", 2], second: ["seconds", 4], period: ["seconds", 6], "hour-24": ["german-both", 6],
};

/// One part of a date: a number at the end of a room for the widest one it may be, or the mark
/// between two of them, as wide as it is.
export function dateField(facts) {
  const room = (size, [part, at]) => ({ minWidth: round(facts.case(["date-picker", part, size].filter(Boolean).join("-")).parts.labels[at].frame.width) });
  // The line is that of the system font, also for a word in a script the font does not have.
  const fonts = sized((size) => {
    const { pointSize, ascender, descender } = facts.cell(`date-picker-${size}`).font;
    return { fontSize: pointSize, lineHeight: Math.round(ascender) + Math.round(-descender) };
  });
  const rooms = Object.entries(PIECES).map(([name, piece]) => ({ name, ...sized((size) => room(size, piece)) }));
  const digit = facts.case("date-picker-swiftui").parts.labels[5].frame.width / DIGITS.year;
  const equal = Object.entries(DIGITS).map(([name, digits]) => ({ if: [EQUAL, `variant:${name}`], style: { minWidth: round(digits * digit) } }));
  return {
    source: "datePicker",
    open: ["mini", "small", "large", "extra-large"].map((size) => ({ if: [EQUAL, `size:${size}`], what: "The width of the numbers of SwiftUI in the other sizes" })),
    // A mark is as wide as it is.
    plain: [...plain([...fonts.entries, ...rooms.flatMap(({ entries }) => entries)]), "mark"],
    root: {
      name: "field",
      source: "measured",
      style: { ...LINE, justifyContent: "end", ...fonts.regular },
      when: [
        ...fonts.entries,
        ...rooms.flatMap(({ name, regular, entries }) => [
          { if: [`variant:${name}`], style: regular },
          ...entries.map((entry) => ({ if: [`variant:${name}`, ...entry.if], style: entry.style })),
        ]),
        { if: [EQUAL], style: feature("tnum") },
        // Between two numbers the font raises a colon, as beside capitals.
        { if: ["variant:time-mark"], style: feature("case") },
        ...equal,
      ],
      parts: [{ name: "content", style: LINE, slot: "content" }],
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
  // The second of January 2026 is a Friday, the sixth day of its row.
  const left = round(box.x - MARGIN - 5 * COLUMN);
  return [
    { name: "chosen", source: "measured", only: ["current", "!has:range-end"], style: { ...common, left, width: box.width, borderRadius: radius } },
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
    facts.add(`calendarBottom${suffix}`, { light: bottom("light").color, dark: bottom("dark").color, source: "measured" });
    facts.add(`calendarFoot${suffix}`, { light: bottom("light").inside, dark: bottom("dark").inside, source: "measured" });
  }
  const pale = (token, name, field) => facts.color(`calendar${token}Disabled`, "calendar-disabled", name, field);
  const weekday = { ...cell, height: 13, fontWeight: 700, color: "$secondaryLabel" };
  const small = { fontSize: 10, lineHeight: "normal" };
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
            boxShadow: hairline(facts.color("calendarEdge", id, "leftEdge", "color")),
          },
          when: [
            { if: ["scheme:dark"], style: { inset: inset("leftEdge", "dark") } },
            { if: ["disabled"], style: { background: pale("Fill", "fill"), boxShadow: hairline(pale("Edge", "leftEdge", "color")) } },
          ],
        },
        {
          name: "foot",
          style: { position: "absolute", left: inset("leftEdge", "light"), right: inset("leftEdge", "light"), bottom: inset("bottomEdge", "light"), height: 0.5, background: "$calendarBottom", boxShadow: "0px -0.5px 0px 0px $calendarFoot" },
          when: [
            { if: ["scheme:dark"], style: { left: inset("leftEdge", "dark"), right: inset("leftEdge", "dark"), bottom: inset("bottomEdge", "dark") } },
            { if: ["disabled"], style: { background: "$calendarBottomDisabled", boxShadow: "0px -0.5px 0px 0px $calendarFootDisabled" } },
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
