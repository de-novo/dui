// The ways to choose a time in the `compose` look: the dial (`TimePicker`), the two fields to
// type into (`TimeInput`) and the two columns to scroll (`TimeScroll`). All three write the
// hour, a colon and the minute in a row, and beside them the half of the day.
import { caret } from "./caret.mjs";
import { android } from "../../../adapters/native-map/rust.mts";
const { answer, described, styled } = android.compose;

const HALF = "!variant:twenty-four";
const FULL = "variant:twenty-four";
/// The minutes are being chosen, not the hours.
const MINUTES = "is:minute-dial=1";
/// The dial stands beside the time.
const WIDE = "is:horizontal=1";

/// Corners the pictures show and `TimePickerDefaults` names only as shapes
/// (time-picker-compose-light@2x, time-scroll-compose-light@2x): of a field, of the chosen
/// half of the day, and of a column to scroll. The other half has round ends.
const CORNER = { field: 8, chosen: 12, column: 16 };
const ROUND = 9999;
const CENTRED = { alignItems: "center", justifyContent: "center" };

const of = (words) => (one) => one.text === words;

/// The box of the part of a role that comes after `at` others.
const boxAt = (facts, id, role, at) => {
  const boxes = facts.cases[id].parts.described.filter((one) => one.role === role);
  if (!boxes[at]) throw new Error(`${id} has no ${role} ${at}`);
  return boxes[at].frame;
};

/// What the builders of the three kinds read: a color of the kind, a text style, and where the
/// row of the time has its parts.
function reader(facts, tokens, base, id) {
  const paint = (name, pick = (one) => one.colors) => tokens.of(answer(facts, id, (one) => pick(one)[name]));
  const text = (words) => styled(base, described(facts, id, of(words)).style);
  return { paint, text, frame: (words) => described(facts, id, of(words)).frame };
}

/// The two halves of the day, one above the other, beside the minutes that end at `after`.
function period({ paint, text }, facts, id, after) {
  const [am, pm] = [0, 1].map((at) => boxAt(facts, id, "Checkbox", at));
  const [chosen, other] = [text("AM"), text("PM")];
  const half = (name, words, isChosen) => ({
    name,
    type: other.type,
    style: { ...CENTRED, width: am.width, height: am.height, ...other.style, borderRadius: ROUND, background: paint("periodContainer"), color: paint("periodContent") },
    when: [{ if: [isChosen], style: { fontWeight: chosen.style.fontWeight, borderRadius: CORNER.chosen, background: paint("periodSelectedContainer"), color: paint("periodSelectedContent") } }],
    text: words,
  });
  return {
    name: "period",
    only: [HALF],
    style: { direction: "column", gap: pm.y - am.y - am.height, marginStart: am.x - after },
    parts: [half("am", "AM", "!variant:pm"), half("pm", "PM", "variant:pm")],
  };
}

/// The two halves of the day beside each other, under the time.
function wideTime(read, facts, id, hour, minute) {
  const [am, pm] = [0, 1].map((at) => boxAt(facts, id, "Checkbox", at));
  const above = boxAt(facts, id, "RadioButton", 0);
  const [{ parts }] = [period(read, facts, id, 0)];
  const halves = parts.map((half) => ({ ...half, style: { ...half.style, width: am.width, height: am.height } }));
  return {
    name: "display",
    style: { direction: "column" },
    parts: [
      { name: "time", parts: [field(read, "hour", hour, "09"), colon(read, minute.x - hour.width), field(read, "minute", minute, "30")] },
      { name: "period", only: [HALF], style: { gap: pm.x - am.x - am.width, marginTop: am.y - above.y - above.height }, parts: halves },
    ],
  };
}

/// The field of the hour or the minute, in two colors: one for the part being chosen.
function field({ paint, text }, name, box, words) {
  const isChosen = name === "minute" ? MINUTES : `!${MINUTES}`;
  const { type, style } = text(words);
  return {
    name,
    type,
    style: { ...CENTRED, width: box.width, height: box.height, ...style, borderRadius: CORNER.field, background: paint("timeContainer"), color: paint("timeContent") },
    when: [{ if: [isChosen], style: { background: paint("timeSelectedContainer"), color: paint("timeSelectedContent") } }],
    slot: name,
  };
}

/// The colon between the hour and the minute. Its line is not in the middle of the row: the
/// box ends as far under it as the line starts under the top.
function colon({ paint, text, frame }, width) {
  const { type, style } = text(":");
  return { name: "separator", type, style: { ...CENTRED, width, height: frame(":").height + frame(":").y * 2, ...style, color: paint("timeContent") }, text: ":" };
}

/// A number of the dial in its place, under another name where the disc shows it.
const label = (words, { x, y, width: square }, color, only, name = "label") => ({
  name, type: "bodyLarge", ...(only.length && { only }), style: { ...CENTRED, position: "absolute", left: x, top: y, square, color }, text: words,
});

/// The numbers around the dial, measured from its corner, with the turn each stands at.
function ring(facts, id, dial, from, names) {
  return names.map((words, at) => {
    const { x, y, width } = boxAt(facts, id, "Button", from + at);
    return { words, at, box: { x: x - dial.x, y: y - dial.y, width } };
  });
}

/// The hand of the dial and the disc at its end, turned by `rotate`. The disc shows what lies
/// under it a second time in its own color, `under`: a copy of the dial, turned back by the
/// same angle and cut off at the disc.
export function selector(paint, only, dial, box, rotate, under = []) {
  const [hand, centre] = [2, 8];
  const middle = dial / 2;
  const color = { background: paint("selector") };
  const back = typeof rotate === "number" ? 0 - rotate : { ...rotate, by: -rotate.by };
  const disc = middle - box.width / 2;
  const copy = { name: "under", style: { position: "absolute", left: -disc, top: -box.y, square: dial, transformOriginX: "50%", transformOriginY: "50%", transform: { rotate: back } }, parts: under };
  return {
    name: "selector",
    only: [...only, `has:${rotate.times ?? "hour"}`],
    style: { inset: 0, transformOriginX: "50%", transformOriginY: "50%", transform: { rotate } },
    parts: [
      { name: "hand", style: { position: "absolute", left: middle - hand / 2, top: box.y + box.width / 2, width: hand, height: middle - box.y - box.width / 2, ...color } },
      { name: "centre", style: { position: "absolute", left: middle - centre / 2, top: middle - centre / 2, square: centre, borderRadius: centre / 2, ...color } },
      { name: "disc", style: { position: "absolute", left: disc, top: box.y, square: box.width, borderRadius: box.width / 2, overflow: "hidden", ...color }, ...(under.length && { parts: [copy] }) },
    ],
  };
}

const STEPS = 12;
const TURN = 360 / STEPS;
const HOURS = ["12", ...Array.from({ length: STEPS - 1 }, (_, hour) => `${hour + 1}`)];
const DAY_HOURS = [0, STEPS].map((from) => Array.from({ length: STEPS }, (_, hour) => `${from + hour}`));
const MINUTE_NAMES = Array.from({ length: STEPS }, (_, step) => `${step * 5}`);

/// The numbers and the selector of the dial for the hours of a half day, for those of a whole
/// day in two rings, and for the minutes.
function faces(facts, { paint }) {
  const [half, full, minute] = ["", ".twenty-four", "-minute30"].map((form) => (form.startsWith("-") ? `time-picker-compose${form}` : `time-picker${form}-compose`));
  const size = facts.cases["time-picker.twenty-four-compose"].geometry.frame.width;
  const place = (id) => {
    const twelve = boxAt(facts, id, "Button", 0);
    const six = boxAt(facts, id, "Button", STEPS / 2);
    return { x: twelve.x + twelve.width / 2 - size / 2, y: (twelve.y + six.y + six.height) / 2 - size / 2 };
  };
  const [content, chosen] = [paint("dialContent"), paint("dialSelectedContent")];
  const numbers = (all, only) => all.map(({ words, box }) => label(words, box, content, only));
  const inDisc = (all) => all.map(({ words, box }) => label(words, box, chosen, [], "chosen-label"));
  const plain = ring(facts, half, place(half), 0, HOURS);
  const [outer, inner] = DAY_HOURS.map((names, at) => ring(facts, full, place(full), at * STEPS, names));
  const steps = ring(facts, minute, place(minute), 0, MINUTE_NAMES);
  const hours = { rotate: { times: "hour", by: TURN } };
  const inside = Array.from({ length: STEPS }, (_, at) => `!is:hour=${at + STEPS}`);
  /// The selector over a ring of numbers.
  const select = (only, all, { rotate }) => selector(paint, only, size, all[0].box, rotate, inDisc(all));
  return {
    size,
    top: place(half).y,
    parts: [
      ...numbers(plain, [HALF, `!${MINUTES}`]), select([HALF, `!${MINUTES}`], plain, hours),
      ...numbers(outer, [FULL, `!${MINUTES}`]), ...numbers(inner, [FULL, `!${MINUTES}`]),
      select([FULL, `!${MINUTES}`, ...inside], outer, hours),
      ...inner.map(({ words, at }) => select([FULL, `!${MINUTES}`, `is:hour=${words}`], inner, { rotate: at * TURN })),
      ...numbers(steps, [MINUTES]), select([MINUTES], steps, { rotate: { times: "minute", by: TURN / 5 } }),
    ],
  };
}

export function timePicker(_, facts, tokens, base) {
  const id = "time-picker-compose";
  const read = reader(facts, tokens, base, id);
  const [hour, minute] = [0, 1].map((at) => boxAt(facts, id, "RadioButton", at));
  const { size, top, parts } = faces(facts, read);
  const { width, height } = facts.cases[id].geometry.frame;
  const wide = facts.cases[`${id}-horizontal`].geometry.frame;
  return {
    source: "measured",
    open: [
      { if: ["!has:hour"], what: "The hand of the dial; the hour is not known" },
    ],
    root: {
      name: "picker",
      style: { direction: "column", alignItems: "center", width, height },
      when: [
        { if: [FULL], style: { width: size } },
        { if: [WIDE], style: { direction: "row", width: wide.width, height: wide.height, gap: wide.width - minute.x - minute.width - size } },
      ],
      parts: [
        { ...wideTime(read, facts, `${id}-horizontal`, hour, minute), only: [WIDE] },
        {
          name: "time",
          only: [`!${WIDE}`],
          parts: [
            field(read, "hour", hour, "09"),
            colon(read, minute.x - hour.width),
            field(read, "minute", minute, "30"),
            period(read, facts, id, minute.x + minute.width),
          ],
        },
        { name: "dial", style: { square: size, marginTop: top - hour.height, borderRadius: ROUND, background: read.paint("dial") }, when: [{ if: [WIDE], style: { marginTop: 0 } }], parts },
      ],
    },
  };
}

/// The fields stand on their labels: `labelTop` is where the picture has them. The caret is
/// before the hour, `top` dp under the top of the field (time-input-compose-light@2x, row 47).
const INPUT = { labelTop: 7, border: 2, caret: { top: 15.5, height: 36.5 } };

export function timeInput(_, facts, tokens, base) {
  const id = "time-input-compose";
  const read = reader(facts, tokens, base, id);
  const { height } = facts.cases[id].geometry.frame;
  const [hour, minute] = [boxAt(facts, id, "Button", 0), boxAt(facts, id, "RadioButton", 0)];
  const typed = (name, frame, words, caption) => {
    const one = field(read, name, frame, words);
    const { slot, ...box } = one;
    const chosen = one.when[0];
    chosen.style = { ...chosen.style, border: INPUT.border, borderColor: read.paint("timeSelectedBorder") };
    const before = caret(read.paint("cursor"), INPUT.caret.height, { top: INPUT.caret.top - INPUT.border, only: chosen.if });
    const under = { name: "caption", type: "bodySmall", style: { color: "$onSurfaceVariant", marginTop: INPUT.labelTop }, text: caption };
    return { name: `${name}-column`, style: { direction: "column" }, parts: [{ ...box, parts: [before, { name: "digits", slot }] }, under] };
  };
  return {
    source: "measured",
    root: {
      name: "input",
      style: { alignItems: "start", height },
      parts: [
        typed("hour", hour, "09", "Hour"),
        colon(read, minute.x - hour.width),
        typed("minute", minute, "30", "Minute"),
        period(read, facts, id, minute.x + minute.width),
      ],
    },
  };
}

export function timeScroll(_, facts, tokens, base) {
  const id = "time-scroll-compose";
  const read = reader(facts, tokens, base, id);
  const paint = (name) => read.paint(name, (one) => one.field.colors);
  const { width, height } = facts.cases[id].geometry.frame;
  const full = facts.cases["time-scroll.twenty-four-compose"].geometry.frame.width;
  const [hour, minute] = [read.frame("09"), read.frame("30")];
  // A column is as far from the text on one side as on the other.
  const column = hour.x * 2 + hour.width;
  const gap = minute.x - hour.x - column;
  const lineOf = (words) => described(facts, id, of(words)).style.lineHeight;
  const line = (slot, words, top, more) => {
    const { type, style } = read.text(words);
    return { name: slot, type, style: { ...CENTRED, position: "absolute", left: 0, right: 0, top, height: lineOf(words), ...style, ...more }, slot };
  };
  // The column cuts the value above, whose frame ends where its line does.
  const [above, below] = [read.frame("08"), read.frame("10")];
  const scroll = (name) => ({
    name: `${name}-column`,
    style: { width: column, height, borderRadius: CORNER.column, background: paint("container"), color: paint("content"), overflow: "hidden" },
    parts: [
      line(`${name}-before`, "08", above.y + above.height - lineOf("08")),
      line(name, "09", hour.y, { color: paint("selectedContent") }),
      line(`${name}-after`, "10", below.y),
    ],
  });
  return {
    source: "measured",
    open: [{ if: ["!slot:hour-before"], what: "The values above and below the chosen ones" }],
    root: {
      name: "scroll",
      style: { alignItems: "start", width, height },
      when: [{ if: [FULL], style: { width: full } }],
      parts: [
        scroll("hour"),
        colon(read, gap),
        scroll("minute"),
        period(read, facts, id, full),
      ],
    },
  };
}

/// A column of numbers of its own (`ScrollField`), as high as the application makes it: the rows
/// run from its middle to both sides, and it cuts those at its ends.
export function wheel(_, facts, tokens, base) {
  const id = "picker-wheel-compose";
  const read = reader(facts, tokens, base, id);
  const paint = (name) => read.paint(name);
  const [above, chosen, below] = ["08", "09", "10"].map((words) => read.frame(words));
  const row = described(facts, id, of("08")).style.lineHeight;
  if (below.y - above.y - above.height !== row) throw new Error("the rows of a scroll field are not a line high");
  const { type, style } = read.text("08");
  const big = read.text("09");
  return {
    source: "measured",
    defaults: { index: 0 },
    open: [{ if: ["!has:index"], what: "The chosen number is not known" }],
    root: {
      name: "wheel",
      style: { minWidth: chosen.width, height: "100%", borderRadius: CORNER.column, background: paint("container"), color: paint("content"), overflow: "hidden" },
      when: [{ if: ["disabled"], style: { background: paint("disabledContainer"), color: paint("disabledContent") } }],
      parts: [
        {
          name: "rows",
          style: { direction: "column", position: "absolute", left: 0, right: 0, top: "50%" },
          parts: [
            {
              name: "row",
              type,
              style: { ...CENTRED, height: row, ...style },
              when: [
                { if: ["first"], style: { marginTop: { times: "index", by: -row, plus: -row / 2 } } },
                { if: ["current"], style: { ...base.text[big.type].style, ...big.style, color: paint("selectedContent") } },
                { if: ["current", "disabled"], style: { color: paint("disabledSelectedContent") } },
              ],
              repeat: "slot:content",
              parts: [{ name: "item", style: { shrink: 0 }, slot: "item" }],
            },
          ],
        },
      ],
    },
  };
}
