import { android } from "../../../adapters/native-map/rust.mts";
const { answer, described, middle, styled } = android.compose;
// The ways to choose a date in the `compose` look: a calendar for one day or for a range, and
// the fields to type the dates into (`DatePicker`, `DateRangePicker`), under one kind of head.

const RANGE = "variant:range|range-input";
const INPUT = "variant:input|range-input";
const PICKER = "date-picker-compose";
const RANGE_PICKER = "date-picker.range-compose";

const COLUMNS = 7;
/// The width of a column in percent of all, cut so that seven of them never need more.
const COLUMN = Math.floor(1e7 / COLUMNS) / 1e5;
/// A text also stands in the middle of the whole pixels it takes.
const CENTRED = { alignItems: "center", justifyContent: "center", textAlign: "center" };
const ICON = 24;
/// The circle of a chosen day and the bar of a range in its cell, and the line under the head
/// (date-picker.range-compose-dark@2x, column 760; date-picker-compose-dark@2x, column 20).
const MARK = 40;
const LINE = 1;

/// The room beside the weeks, and over and under the name of a day in its cell.
const SIDE = 12;
const MONTH = "January 2025";
const NEXT_MONTH = "February 2025";
/// How an empty field with the focus says a date is written, in the host's American English.
const DATE_PATTERN = "MM/DD/YYYY";
/// The room over the arrows to the other months, under the line of the head.
const ABOVE = 8;

/// Where a case has a text, a button or a day.
function placesOf(facts, id) {
  const at = (pick) => described(facts, id, pick).frame;
  const buttons = facts.cases[id].parts.described.filter((one) => one.role === "Button" && !one.text).map((one) => one.frame);
  return { frame: facts.cases[id].geometry.frame, buttons, text: (words) => at((one) => one.text === words), day: (number) => at((one) => one.text?.includes(`January ${number},`)) };
}

const iconButton = (name, size, glyph, color) => ({ name, style: { ...CENTRED, square: size, color }, parts: [{ name: "i", style: { square: ICON }, glyph }] });

/// The head: the title, and under it the chosen dates with the button that changes the way to
/// choose them. Its line is part of its height.
function head(paint, text, place, { only, height, titles, dates }) {
  const title = place.text(titles[0].words);
  const toggle = place.buttons[0];
  const { type, style } = text(titles[0].words);
  const big = text(dates.words);
  return [
    {
      name: "head",
      only,
      style: { direction: "column", height: height - LINE, paddingStart: title.x, paddingEnd: place.frame.width - toggle.x - toggle.width, paddingTop: title.y },
      parts: [
        { name: "title", type, style: { ...style, height: title.height, color: paint("title") }, parts: titles.map(({ words, only: when }) => ({ name: "words", only: [...when, "!slot:title"], text: words })).concat({ name: "own", slot: "title" }) },
        {
          name: "dates",
          style: { alignItems: "center", height: toggle.height, marginTop: toggle.y - title.y - title.height },
          parts: [
            { name: "headline", type: big.type, style: { ...big.style, gap: dates.gap, color: paint("headline") }, parts: dates.parts },
            { name: "space", style: { grow: 1 } },
            ...[["edit", `!${INPUT}`], ["composeCalendar", INPUT]].map(([glyph, when]) => ({ ...iconButton("toggle", toggle.width, glyph, paint("navigation")), only: [when, "!is:mode-toggle=0"] })),
          ],
        },
      ],
    },
    { name: "line", only, style: { height: LINE, background: paint("divider") } },
  ];
}

/// The names of the numbers of a month: its days, the chosen one, the end of a range, the column
/// its first day is in, the present day and the days that the app does not allow. The parts of
/// its days, the mark and the bar behind it, have names of their own too: an app that dresses
/// a day by its state must not reach the same day of the other month.
const numbersOf = (prefix) => ({ mark: `${prefix}number`, bar: `${prefix}bar`, today: `${prefix}today`, closed: `${prefix}closed`, days: `${prefix}days`, index: `${prefix}index`, end: `${prefix}range-end`, first: `${prefix}firstWeekday` });

/// The bar of a range in the cell of a day: whole inside the range, half at its ends, and at
/// both ends of a week up to the edge of the calendar. The room beside a week is half of what
/// is between two days.
function bar(color, cell, { bar: name, index, end, first }) {
  const top = (cell - MARK) / 2;
  const beside = middle(cell / 2);
  const outside = { kind: "lengthExpression", expression: { kind: "sum", terms: beside.expression.terms.map((term) => ({ ...term, value: term.unit === "percent" ? -term.value : term.value })) } };
  return {
    name,
    only: [`has:${end}`, `!before:${index}`, `!after:${end}`],
    style: { position: "absolute", top, height: MARK, left: 0, right: 0, background: color },
    when: [
      { if: [`column:${first}/7=0`], style: { left: outside } },
      { if: [`column:${first}/7=${COLUMNS - 1}`], style: { right: outside } },
      { if: [`current:${index}`], style: { left: "50%" } },
      { if: [`current:${end}`], style: { right: "50%" } },
    ],
  };
}

/// The names of the days of a week and the days of a month in seven columns, which share the
/// width as `Arrangement.SpaceEvenly` does. `names` are those of the numbers of the month.
function columns(paint, text, height, names = numbersOf("")) {
  const { mark, days: count, index, end, first, today, closed } = names;
  const { type, style } = text("W");
  const cell = { ...CENTRED, width: `${COLUMN}%`, height };
  const weekday = (more) => ({ name: "weekday", type, style: { ...cell, ...style, color: paint("weekday") }, ...more });
  const ends = [[`current:${index}`], [`has:${end}`, `current:${end}`]];
  const isClosed = `current:${closed}`;
  const inRange = [`has:${end}`, `after:${index}`, `before:${end}`];
  const paints = [
    { if: [`current:${today}`], style: { color: paint("today"), border: LINE, borderColor: paint("todayBorder") } },
    { if: inRange, style: { color: paint("range") } },
    { if: [isClosed], style: { color: paint("disabledDay") } },
    ...ends.map((when) => ({ if: when, style: { background: paint("selectedDayContainer"), color: paint("selectedDay"), border: 0 } })),
    ...ends.map((when) => ({ if: [...when, isClosed], style: { background: paint("disabledSelectedDayContainer"), color: paint("disabledSelectedDay") } })),
  ];
  const day = {
    name: "day",
    style: { ...cell },
    when: [{ if: ["first"], style: { marginStart: { times: first, percent: COLUMN } } }],
    repeat: count,
    parts: [
      bar(paint("rangeContainer"), height, names),
      {
        name: mark,
        type,
        style: { ...CENTRED, ...style, square: MARK, borderRadius: MARK / 2, color: paint("day") },
        when: paints,
        text: "{n}",
      },
    ],
  };
  // Every column has as much room on both sides as half of what is between two of them, so the
  // rows grow by fourteen halves and the room beside them by one each.
  const beside = (at) => ({ name: at, style: { grow: 1, flexBasis: 0 } });
  const evenly = (name, style, parts) => ({
    name,
    style: { width: "fill" },
    parts: [beside("start"), { name: "rows", style: { grow: COLUMNS * 2, flexBasis: COLUMNS * height, minWidth: 0, ...style }, parts }, beside("end")],
  });
  return {
    weekdays: evenly("weekdays", {}, [weekday({ only: ["!slot:weekdays"], repeat: COLUMNS, texts: ["S", "M", "T", "W", "T", "F", "S"] }), weekday({ only: ["slot:weekdays"], repeat: "slot:weekdays", slot: "item" })]),
    days: evenly("days", { wrap: "wrap", alignContent: "start", minHeight: height * 6 }, [day]),
  };
}

/// The calendar of one month, with the arrows to the others.
function month(paint, text, place, headHeight) {
  const label = place.text(MONTH);
  const [, , previous, next] = place.buttons;
  const cell = place.day(1).height;
  const { weekdays, days } = columns(paint, text, cell);
  const { type, style } = text(MONTH);
  const row = {
    name: "month-row",
    style: { alignItems: "center", height: place.text("S").y - SIDE - headHeight, paddingStart: label.x, paddingEnd: place.frame.width - next.x - next.width, gap: next.x - previous.x - previous.width },
    parts: [
      { name: "month", type, style: { ...style, color: paint("subhead") }, slot: "month" },
      { name: "years", style: { square: ICON }, glyph: "dropDown" },
      { name: "space", style: { grow: 1 } },
      iconButton("previous", previous.width, "chevronLeft", paint("navigation")),
      iconButton("next", next.width, "chevronRight", paint("navigation")),
    ],
  };
  return [row, { name: "calendar", style: { direction: "column", paddingX: SIDE }, parts: [weekdays, days] }].map((one) => ({ ...one, only: [`!${RANGE}`, `!${INPUT}`] }));
}

/// The months of a range one below the other, as far as the picker reaches: it is as high as
/// the first one unless the application says otherwise. The second one is in its place from
/// the start of the list.
function months(paint, text, place, headHeight) {
  const label = place.text(MONTH);
  const cell = place.day(1).height;
  const { type, style } = text(MONTH);
  const top = headHeight + cell;
  const month = (prefix) => [
    { name: "month", type, style: { ...style, color: paint("subhead"), paddingStart: label.x, paddingTop: label.y - top, paddingBottom: place.day(1).y - label.y - label.height }, slot: `${prefix}month` },
    { name: "calendar", style: { paddingX: SIDE }, parts: [columns(paint, text, cell, numbersOf(prefix)).days] },
  ];
  const next = { name: "next", only: ["has:next-days"], style: { position: "absolute", left: 0, right: 0, top: place.text(NEXT_MONTH).y - label.y, direction: "column" }, parts: month("next-") };
  return [
    { name: "week", style: { paddingX: SIDE }, parts: [columns(paint, text, cell).weekdays] },
    { name: "months", style: { direction: "column", grow: 1, overflow: "hidden" }, parts: [...month(""), next] },
  ].map((one) => ({ ...one, only: ["variant:range"] }));
}

/// The outlined fields to type the dates into. The first takes the focus as soon as the picker
/// is there, and an empty one with the focus says how to write a date.
function fields(place, headHeight, only, names) {
  const boxes = names.map(({ words }) => place.text(words));
  const field = ({ label, slot }, at) => ({
    name: slot, style: { grow: 1, flexBasis: 0, minWidth: 0 },
    use: {
      kind: "text-field", variant: "outlined", slots: { text: slot }, numbers: { date: 1 },
      ...(at === 0 ? { state: ["focused"], texts: { label, placeholder: DATE_PATTERN } } : { texts: { label } }),
    },
  });
  const [first] = boxes;
  const last = boxes.at(-1);
  return {
    name: "fields",
    only: [only],
    style: { gap: boxes.length > 1 ? last.x - first.x - first.width : 0, paddingX: first.x, paddingTop: first.y - headHeight, height: place.frame.height - headHeight, alignItems: "start" },
    parts: names.map(field),
  };
}

export function datePicker(_, facts, tokens, base) {
  const paint = (name) => tokens.of(answer(facts, PICKER, (one) => one.colors[name]));
  const [one, range, input, rangeInput] = [PICKER, RANGE_PICKER, "date-picker.input-compose", "date-picker.range-input-compose"].map((id) => placesOf(facts, id));
  const text = (id) => (words) => styled(base, described(facts, id, (found) => found.text === words).style);
  const [start, dash] = ["Jan 10, 2025", "-"].map(range.text);
  // The head ends with its line, a row of the month above the names of the days.
  const heights = { one: one.buttons[2].y - ABOVE, range: range.text("W").y - SIDE };
  // A picker is at least as wide as the dialog for it.
  const { width } = facts.cases["dialog.date-picker-compose"].geometry.frame;
  const heads = [
    head(paint, text(PICKER), one, { only: [`!${RANGE}`], height: heights.one, titles: [{ words: "Select date", only: [] }], dates: { words: "Jan 10, 2025", gap: 0, parts: [{ name: "date", only: [`!${INPUT}`], slot: "headline", text: "Selected date" }, { name: "date", only: [INPUT], slot: "headline", text: "Entered date" }] } }),
    head(paint, text(RANGE_PICKER), range, {
      only: [RANGE],
      height: heights.range,
      titles: [{ words: "Select dates", only: [`!${INPUT}`] }, { words: "Enter dates", only: [INPUT] }],
      dates: { words: "Jan 10, 2025", gap: dash.x - start.x - start.width, parts: [{ name: "start", slot: "headline", text: "Start date" }, { name: "dash", style: { minWidth: dash.width }, text: "-" }, { name: "end", slot: "headline-end", text: "End date" }] },
    }),
  ].flat();
  return {
    source: "measured",
    defaults: { firstWeekday: 0, days: 30, index: -1 },
    open: [
      { if: ["!slot:month", `!${INPUT}`], what: "The month to show is not known" },
      { if: ["variant:range"], what: "The months after the second one" },
    ],
    root: {
      name: "picker",
      style: { direction: "column", width: "fill", minWidth: width, background: paint("container"), color: paint("day") },
      parts: [
        ...heads,
        ...month(paint, text(PICKER), one, heights.one),
        ...months(paint, text(RANGE_PICKER), range, heights.range),
        fields(input, heights.one, "variant:input", [{ words: "01/10/2025", label: "Date", slot: "text" }]),
        fields(rangeInput, heights.range, "variant:range-input", [{ words: "01/10/2025", label: "Start date", slot: "text" }, { words: "01/16/2025", label: "End date", slot: "text-end" }]),
      ],
    },
  };
}
