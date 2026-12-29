import { android } from "../../../adapters/native-map/rust.mts";
// The ways to choose a date: a dialog with one month, the page of months for a range, and the
// fields of both to type into (`MaterialDatePicker`).
import { CENTRED, Window, formed, ground, inks, rule } from "./dialogs.mjs";
const { agrees } = android.material;

const ONE = "date-picker";
const RANGE = "date-picker.range";
const RANGES = "variant:range|range-input";
const TYPED = "variant:input|range-input";
const YEARS = "variant:years";
const [QUIET, INK] = ["$onSurfaceVariant", "$onSurface"];

/// What a design gives the picker: its ground, the colors of its texts and the kind of its
/// fields. `header` is the ground behind the title, if it has one of its own; it covers the
/// upper corners, so `corner` tells what they are. `arrow` is how far the arrows of the months
/// stand before the middle of their buttons.
const MATERIAL_3 = {
  ground: "$surfaceContainerHigh",
  title: { ink: QUIET },
  quiet: QUIET,
  weekday: INK,
  day: INK,
  year: QUIET,
  thisYear: "$primary",
  bar: "$secondaryContainer",
  line: INK,
  field: "outlined",
  touched: { colors: inks("$primary", [0.08, 0.09, 0.1]), corner: 9999 },
};
/// The button at the title has the highlight of the framework, which reaches 20dp around it.
const HEADER = { colors: ["$rowHovered", "$rowPressed", "$rowFocused"], size: 40 };
const COLUMNS = 7;
/// The share of a column, cut so that seven of them never need more than there is.
const COLUMN = Math.floor(1000000 / COLUMNS) / 10000;
const WEEKDAYS = ["S", "M", "T", "W", "T", "F", "S"];

const numbersOf = (prefix) => ({
  days: `${prefix}days`,
  index: `${prefix}index`,
  end: `${prefix}range-end`,
  first: `${prefix}firstWeekday`,
});

/// The circle of a chosen day. It stands in the middle of its cell.
const mark = (facts, id) => facts.run(id, "row", "$primary").length;

/// The days of a month in seven columns with the circle of a chosen day and the bar of a range.
function days(window, design, cell, circle, { days: count, index, end, first }) {
  const room = (cell - circle) / 2;
  const chosen = { background: "$primary", color: window.font("10", "$onPrimary").color };
  const { color: _, ...font } = window.font("11", design.day);
  return {
    name: "days",
    style: { width: "fill", wrap: "wrap", alignContent: "start", height: cell * 6 },
    parts: [
      {
        name: "day",
        style: { ...CENTRED, width: `${COLUMN}%`, height: cell },
        when: [rule(["first"], { marginStart: { times: first, percent: COLUMN } })],
        repeat: count,
        parts: [
          {
            name: "bar",
            only: [`has:${end}`, `!before:${index}`, `!after:${end}`],
            style: {
              position: "absolute",
              top: room,
              height: circle,
              left: 0,
              right: 0,
              background: design.bar,
            },
            when: [
              rule([`current:${index}`], { left: "50%" }),
              rule([`current:${end}`], { right: "50%" }),
            ],
          },
          {
            name: "number",
            style: { ...CENTRED, ...font, square: circle, borderRadius: 9999, color: design.day },
            when: [
              rule([`current:${index}`], chosen),
              rule([`has:${end}`, `current:${end}`], chosen),
            ],
            text: "{n}",
          },
        ],
      },
    ],
  };
}

/// The names of the days of a week, at the width of the days below them.
function weekdays(window, design, { x, y, height }) {
  const day = {
    name: "weekday",
    style: { ...CENTRED, width: `${COLUMN}%`, height, ...window.font("W", design.weekday) },
  };
  return {
    name: "weekdays",
    style: { position: "absolute", left: x, right: x, top: y, height },
    parts: [
      { ...day, only: ["!slot:weekdays"], repeat: COLUMNS, texts: WEEKDAYS },
      { ...day, only: ["slot:weekdays"], repeat: "slot:weekdays", slot: "item" },
    ],
  };
}

/// The ground behind the title, over the whole width.
const behind = ({ facts, id, frame }, color) => {
  if (!color) return [];
  const { height } = facts.case(id).parts.nodes.find((one) => one.id?.endsWith("header")).frame;
  if (height >= frame.height) throw new Error(`${id} has no header`);
  const place = { position: "absolute", left: 0, right: 0, top: 0, height };
  return [{ name: "header", style: { ...place, background: color } }];
};

/// The title and the chosen date, with the button that changes the way to choose it.
function head(window, { title: { ink, upper } }, title, headline, fallback) {
  const toggle = window.named("mtrl_picker_header_toggle");
  const at = window.text(title, ink, {}, { upper });
  const [edit, calendar] = ["materialEdit", "materialCalendar"].map((glyph) =>
    window.picture("toggle", toggle, glyph, ink, "right"),
  );
  const room = (toggle.width - HEADER.size) / 2;
  const circle = { x: toggle.x + room, y: toggle.y + room, width: HEADER.size, height: HEADER.size };
  return [
    window.highlight("toggle", circle, HEADER.colors, 9999, "right"),
    { ...at, name: "title", only: ["!slot:title"], text: title },
    { ...at, name: "title", only: ["slot:title"], slot: "title" },
    { ...window.text(headline, ink), name: "headline", slot: "headline", text: fallback },
    { ...edit, only: [`!${TYPED}`] },
    { ...calendar, only: [TYPED] },
  ];
}

/// The name of the month, which opens the list of the years.
function monthName(window, design) {
  const name = window.named("month_navigation_fragment_toggle");
  const label = window.words("January 2025").frame;
  const [gap, arrow] = [4, 24];
  const { colors, corner: borderRadius } = design.touched;
  return (
    {
      name: "month-row",
      style: {
        alignItems: "center",
        gap,
        position: "absolute",
        left: label.x,
        top: name.y,
        height: name.height,
        color: design.quiet,
      },
      parts: [
        {
          ...window.highlight("month", name, colors, borderRadius),
          style: {
            position: "absolute",
            top: 0,
            bottom: 0,
            left: name.x - label.x,
            right: label.x + label.width + gap + arrow - name.x - name.width,
            borderRadius,
          },
        },
        {
          name: "month",
          style: window.font("January 2025", design.quiet, { upper: design.title.upper }),
          slot: "month",
        },
        { name: "years", style: { square: arrow }, glyph: "dropDown" },
      ],
    }
  );
}

/// The arrows and the name of the month over one month.
function month(facts, window, design) {
  const grid = window.named("month_grid");
  const cell = window.view("MaterialTextView", 2).height;
  const [previous, next] = ["previous", "next"].map((one) =>
    window.named(`month_navigation_${one}`),
  );
  const { corner } = design.touched;
  const colors = window.touched("next", design.touched.colors, design.ground);
  window.touched("month", colors, design.ground);
  return [
    monthName(window, design),
    window.highlight("previous", previous, colors, corner, "right"),
    window.highlight("next", next, colors, corner, "right"),
    window.picture("previous", previous, "materialChevronLeft", design.quiet, "right", design.arrow),
    window.picture("next", next, "materialChevronRight", design.quiet, "right", design.arrow),
    weekdays(window, design, window.named("mtrl_calendar_days_of_week")),
    {
      name: "calendar",
      style: { position: "absolute", left: grid.x, right: grid.x, top: grid.y },
      parts: [days(window, design, cell, mark(facts, ONE), numbersOf(""))],
    },
  ];
}

/// The years in three columns, from the row of the chosen one on: a list over the calendar.
function years(facts, window, design) {
  const list = window.named("mtrl_calendar_year_selector_frame");
  const [first, , third, fourth] = [0, 1, 2, 3].map((at) => window.view("MaterialTextView", at + 2));
  // The pixels at the round ends of the mark are painted partly.
  const { start, length } = facts.run(`${ONE}.years`, "chosen", "$primary");
  const room = agrees(8, start - third.x, "the room around the mark of a year");
  agrees(third.width - 2 * room, length + 1, "the width of the mark of a year");
  const { color: _, ...font } = window.font("2023", design.year);
  return [
    monthName(window, design),
    {
      name: "list",
      style: {
        position: "absolute",
        left: list.x,
        width: third.x + third.width - first.x,
        top: list.y,
        height: list.height,
        overflow: "hidden",
        wrap: "wrap",
        alignContent: "start",
      },
      parts: [
        {
          name: "year",
          style: { ...CENTRED, width: first.width, height: fourth.y - first.y },
          repeat: "slot:years",
          parts: [
            {
              name: "number",
              style: {
                ...CENTRED,
                ...font,
                width: first.width - 2 * room,
                height: fourth.y - first.y - 2 * room,
                borderRadius: 9999,
                color: design.year,
              },
              when: [
                rule(["has:today", "current:today"], {
                  border: 1,
                  borderColor: design.thisYear,
                  color: window.font("2026", design.thisYear).color,
                }),
                rule(["current:index"], {
                  border: 0,
                  background: "$primary",
                  color: window.font("2025", "$onPrimary").color,
                }),
              ],
              slot: "item",
            },
          ],
        },
      ],
    },
  ];
}

/// The months of a range below each other, from the first one on as far as the page reaches.
function months(facts, window, design) {
  const [first, second] = [0, 1].map((at) => window.view("MaterialCalendarGridView", at));
  const list = window.named("mtrl_calendar_months");
  const line = window.view("View");
  const label = window.words("January 2025").frame;
  const cell = window.view("MaterialTextView", 2).height;
  const one = (prefix, top, only) => ({
    name: "calendar",
    ...(only && { only }),
    style: { position: "absolute", left: 0, right: 0, top },
    parts: [
      {
        name: "month",
        style: {
          position: "absolute",
          left: label.x - list.x,
          top: label.y - list.y,
          ...window.font("January 2025", design.quiet),
        },
        slot: `${prefix}month`,
      },
      {
        name: "rows",
        style: { width: "fill", paddingTop: first.y - list.y },
        parts: [days(window, design, cell, mark(facts, RANGE), numbersOf(prefix))],
      },
    ],
  });
  return [
    weekdays(window, design, window.named("mtrl_calendar_days_of_week")),
    {
      name: "line",
      style: {
        position: "absolute",
        left: line.x,
        right: line.x,
        top: line.y,
        height: line.height,
        background: design.line,
      },
    },
    {
      name: "months",
      style: {
        position: "absolute",
        left: list.x,
        right: list.x,
        top: list.y,
        bottom: 0,
        overflow: "hidden",
      },
      parts: [one("", 0), one("next-", second.y - first.y, ["has:next-days"])],
    },
  ];
}

/// The fields to type the dates into.
const fields = (window, variant, names) =>
  names.map(([label, slot], at) => {
    const { x, y } = window.view("TextInputLayout", at);
    return {
      name: "field",
      style: { position: "absolute", left: x, right: x, top: y },
      parts: [
        {
          name: "box",
          style: { grow: 1 },
          use: { kind: "text-field", ...(variant && { variant }), slots: { text: slot }, texts: { label } },
        },
      ],
    };
  });

export function datePicker({ facts }, design = MATERIAL_3) {
  const { title, header, field } = design;
  const [one, input, chosen, range, both] = [
    ONE,
    `${ONE}.input`,
    `${ONE}.years`,
    RANGE,
    `${RANGE}-input`,
  ].map(
    (id) => new Window(facts, id),
  );
  const actions = (window) => [
    ...window.action("cancel", "cancel_button", "Cancel"),
    ...window.action("confirm", "confirm_button", "OK", "has:index"),
  ];
  return {
    source: "measured",
    defaults: { firstWeekday: 0, days: 30 },
    open: [
      { if: ["!slot:month", `!${TYPED}`], what: "The month to show is not known" },
      { if: ["variant:range"], what: "The months after the second one" },
    ],
    root: {
      name: "picker",
      style: { width: one.frame.width, height: one.frame.height, ...ground(facts, ONE, design.ground, design.corner) },
      when: [
        rule(["variant:input"], { height: input.frame.height }),
        // The picker of a range is a page of a phone, not a window over it.
        rule([RANGES], {
          width: "fill",
          minWidth: range.frame.width,
          height: "fill",
          minHeight:
            both.view("FragmentContainerView").y + both.view("FragmentContainerView").height,
          borderRadius: 0,
          elevation: 0,
        }),
      ],
      parts: [
        ...formed([`!${RANGES}`], [...behind(one, header), ...head(one, design, "Select Date", "Jan 10, 2025", "Selected date")]),
        ...formed([YEARS], [...years(facts, chosen, design), ...actions(chosen)]),
        ...formed([`!${RANGES}`, `!${TYPED}`, `!${YEARS}`], [...month(facts, one, design), ...actions(one)]),
        ...formed(["variant:input"], [...fields(input, field, [["Date", "text"]]), ...actions(input)]),
        ...formed(
          [RANGES],
          [
            ...behind(range, header),
            range.picture("close", range.named("cancel_button"), "materialClose", title.ink),
            ...range.action("confirm", "confirm_button", "Save", "has:index", header && title.ink),
            ...head(range, design, "Select Range", "Jan 10 – Jan 16, 2025", "Start date – End date"),
          ],
        ),
        ...formed(["variant:range"], months(facts, range, design)),
        ...formed(
          ["variant:range-input"],
          fields(both, field, [
            ["Start date", "text"],
            ["End date", "text-end"],
          ]),
        ),
      ],
    },
  };
}
