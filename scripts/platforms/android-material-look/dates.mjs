// The ways to choose a date: a dialog with one month, the page of months for a range, and the
// fields of both to type into (`MaterialDatePicker`).
import { CENTRED, Window, formed, ground, rule } from "./dialogs.mjs";

const ONE = "date-picker";
const RANGE = "date-picker.range";
const RANGES = "variant:range|range-input";
const TYPED = "variant:input|range-input";
const [QUIET, INK] = ["$onSurfaceVariant", "$onSurface"];
const COLUMNS = 7;
/// The share of a column, cut so that seven of them never need more than there is.
const COLUMN = Math.floor(100000 / COLUMNS) / 1000;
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
function days(window, cell, circle, { days: count, index, end, first }) {
  const room = (cell - circle) / 2;
  const chosen = { background: "$primary", color: window.font("10", "$onPrimary").color };
  const { color: _, ...font } = window.font("11", INK);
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
              background: "$secondaryContainer",
            },
            when: [
              rule([`current:${index}`], { left: "50%" }),
              rule([`current:${end}`], { right: "50%" }),
            ],
          },
          {
            name: "number",
            style: { ...CENTRED, ...font, square: circle, borderRadius: 9999, color: INK },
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
function weekdays(window, { x, y, height }) {
  const day = {
    name: "weekday",
    style: { ...CENTRED, width: `${COLUMN}%`, height, ...window.font("W", INK) },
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

/// The title and the chosen date, with the button that changes the way to choose it.
function head(window, title, headline, fallback) {
  const toggle = window.named("mtrl_picker_header_toggle");
  const at = window.text(title, QUIET);
  const [edit, calendar] = ["materialEdit", "materialCalendar"].map((glyph) =>
    window.picture("toggle", toggle, glyph, QUIET, "right"),
  );
  return [
    { ...at, name: "title", only: ["!slot:title"], text: title },
    { ...at, name: "title", only: ["slot:title"], slot: "title" },
    { ...window.text(headline, QUIET), name: "headline", slot: "headline", text: fallback },
    { ...edit, only: [`!${TYPED}`] },
    { ...calendar, only: [TYPED] },
  ];
}

/// The arrows and the name of the month over one month.
function month(facts, window) {
  const grid = window.named("month_grid");
  const cell = window.view("MaterialTextView", 2).height;
  const [name, previous, next] = ["fragment_toggle", "previous", "next"].map((one) =>
    window.named(`month_navigation_${one}`),
  );
  const label = window.words("January 2025").frame;
  return [
    {
      name: "month-row",
      style: {
        alignItems: "center",
        gap: 4,
        position: "absolute",
        left: label.x,
        top: name.y,
        height: name.height,
        color: QUIET,
      },
      parts: [
        { name: "month", style: window.font("January 2025", QUIET), slot: "month" },
        { name: "years", style: { square: 24 }, glyph: "dropDown" },
      ],
    },
    window.picture("previous", previous, "materialChevronLeft", QUIET, "right"),
    window.picture("next", next, "materialChevronRight", QUIET, "right"),
    weekdays(window, window.named("mtrl_calendar_days_of_week")),
    {
      name: "calendar",
      style: { position: "absolute", left: grid.x, right: grid.x, top: grid.y },
      parts: [days(window, cell, mark(facts, ONE), numbersOf(""))],
    },
  ];
}

/// The months of a range below each other, from the first one on as far as the page reaches.
function months(facts, window) {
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
          ...window.font("January 2025", QUIET),
        },
        slot: `${prefix}month`,
      },
      {
        name: "rows",
        style: { width: "fill", paddingTop: first.y - list.y },
        parts: [days(window, cell, mark(facts, RANGE), numbersOf(prefix))],
      },
    ],
  });
  return [
    weekdays(window, window.named("mtrl_calendar_days_of_week")),
    {
      name: "line",
      style: {
        position: "absolute",
        left: line.x,
        right: line.x,
        top: line.y,
        height: line.height,
        background: INK,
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

/// The outlined fields to type the dates into.
const fields = (window, names) =>
  names.map(([label, slot], at) => {
    const { x, y } = window.view("TextInputLayout", at);
    return {
      name: "field",
      style: { position: "absolute", left: x, right: x, top: y },
      parts: [
        {
          name: "box",
          style: { grow: 1 },
          use: { kind: "text-field", variant: "outlined", slots: { text: slot }, texts: { label } },
        },
      ],
    };
  });

export function datePicker({ facts }) {
  const [one, input, range, both] = [ONE, `${ONE}.input`, RANGE, `${RANGE}-input`].map(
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
      style: { width: one.frame.width, height: one.frame.height, ...ground(facts, ONE) },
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
        ...formed([`!${RANGES}`], head(one, "Select Date", "Jan 10, 2025", "Selected date")),
        ...formed([`!${RANGES}`, `!${TYPED}`], [...month(facts, one), ...actions(one)]),
        ...formed(["variant:input"], [...fields(input, [["Date", "text"]]), ...actions(input)]),
        ...formed(
          [RANGES],
          [
            range.picture("close", range.named("cancel_button"), "materialClose", QUIET),
            ...range.action("confirm", "confirm_button", "Save", "has:index"),
            ...head(range, "Select Range", "Jan 10 – Jan 16, 2025", "Start date – End date"),
          ],
        ),
        ...formed(["variant:range"], months(facts, range)),
        ...formed(
          ["variant:range-input"],
          fields(both, [
            ["Start date", "text"],
            ["End date", "text-end"],
          ]),
        ),
      ],
    },
  };
}
