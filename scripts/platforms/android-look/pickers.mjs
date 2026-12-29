import { android } from "../../../adapters/native-map/rust.mts";
// Wheels, calendars and clocks.
import { nodeOf } from "./probes.mjs";
const { centred, look, rule, text } = android.views;

/// What a view draws as text itself, or in a view that asks for it, has no room of the font.
const BARE = { fontExtentPadding: "none" };

/// The numbers of a day and the marks around them, as the host's pictures show them. The view
/// draws them itself and answers no frames for them.
const WEEKDAYS = ["S", "M", "T", "W", "T", "F", "S"];

export function wheel(facts) {
  const { width, height } = facts.size("picker-wheel");
  const rows = 60;
  const line = facts.run("picker-wheel", "column", "$control/0.875");
  const thick = 2;
  // The lines stand as far from both ends; the edge of the upper one is painted partly.
  const last = line.start + line.length - thick;
  const first = height - last - thick;
  const divider = (name, top) => ({ name, style: { position: "absolute", left: 0, right: 0, top, height: thick, background: "$control/0.875" } });
  return {
    defaults: { index: 0 },
    ...look(
      {
        name: "picker",
        style: { direction: "column", alignItems: "center", height, minWidth: width, overflow: "hidden", color: facts.textColor("picker-wheel", "$textPrimary") },
        parts: [
          {
            name: "row",
            type: "body1",
            style: { ...centred, height: rows, width: "fill", color: "$textPrimary/0.4" },
            when: [rule(["current"], { color: "$textPrimary" }), rule(["first"], { marginTop: { times: "index", by: -rows, plus: (height - rows) / 2 } })],
            repeat: "slot:content",
            parts: [{ name: "item", slot: "item" }],
          },
          divider("top", first),
          divider("bottom", last),
        ],
      },
      [{ if: ["!has:index"], what: "The selected row is not known" }],
    ),
  };
}

export function calendar(facts) {
  const { width, height } = facts.size("calendar");
  const button = facts.view("calendar", "ImageButton");
  const chosen = facts.run("calendar", "chosen", "$accent");
  const [side, columns, rows] = [20, 7, 40];
  const step = (width - 2 * side) / columns;
  const circle = rows;
  const arrow = (name, glyph, edge, condition) => ({
    name,
    only: [condition],
    style: { ...centred, position: "absolute", [edge]: button.x - side, top: button.y - 6, square: button.width, color: "$textPrimary" },
    parts: [{ name: "i", style: { square: 24 }, glyph }],
  });
  if (Math.abs(chosen.start + chosen.length / 2 - side - 3.5 * step) > 0.5) throw new Error("the chosen day stands elsewhere");
  const weekday = { name: "weekday", type: "caption", style: { ...centred, width: step, height: 36, color: "$textSecondary" } };
  return {
    defaults: { firstWeekday: 0, days: 30 },
    ...look(
      {
        name: "calendar",
        style: { direction: "column", width, height, paddingX: side, paddingTop: 6, color: "$textPrimary", ...BARE },
        parts: [
          {
            name: "month-row",
            style: { ...centred, height: 56, width: "fill" },
            parts: [arrow("previous", "chevronLeft", "left", "!has:first-enabled"), text("month", "body2"), arrow("next", "chevronRight", "right", "!has:last-enabled")],
          },
          { name: "weekdays", parts: [{ ...weekday, only: ["!slot:weekdays"], repeat: columns, texts: WEEKDAYS }, { ...weekday, only: ["slot:weekdays"], repeat: "slot:weekdays", slot: "item" }] },
          {
            name: "days",
            style: { wrap: "wrap" },
            parts: [
              {
                name: "day",
                style: { ...centred, width: step, height: rows },
                when: [rule(["first"], { marginStart: { times: "firstWeekday", by: step } })],
                repeat: "days",
                parts: [
                  {
                    name: "number",
                    type: "caption",
                    style: { ...centred, square: circle, borderRadius: circle / 2 },
                    when: [
                      rule(["current"], { background: "$accent", color: "$inverse" }),
                      rule(["before:first-enabled"], { color: "$disabled" }),
                      rule(["after:last-enabled"], { color: "$disabled" }),
                    ],
                    text: "{n}",
                  },
                ],
              },
            ],
          },
        ],
      },
      [{ if: ["!slot:month"], what: "The month to show is not known" }],
    ),
  };
}

/// The wheels of a picker in its `spinner` mode, at the places the host answers for them. The
/// platform draws each as a wheel of its own.
function wheels(facts, id, names, more = {}) {
  return names.map((name, at) => {
    const { x, y, width } = facts.view(id, "NumberPicker", at);
    const style = { position: "absolute", left: x, top: y, width };
    return { name: `${name}-wheel`, only: ["variant:spinner", ...(more[name] ?? [])], style, parts: [{ name: "wheel", use: { kind: "picker-wheel", numbers: { index: { times: `${name}-row` } }, slots: { content: name } } }] };
  });
}

/// The wheels of a date stand in the order of its language, each a step after the one before.
function dateWheels(facts, id) {
  const names = ["month", "day", "year"];
  const [first, second, third] = names.map((_, at) => facts.view(id, "NumberPicker", at).x);
  if (third - second !== second - first) throw new Error("the wheels stand unevenly");
  const placed = (name) => ({ times: `${name}-place`, by: second - first, plus: first });
  return wheels(facts, id, names).map((wheel, at) => ({ ...wheel, style: { ...wheel.style, left: placed(names[at]) } }));
}

const inWheels = (facts, id) => ({ width: facts.size(id).width, height: facts.size(id).height });

export function datePicker(facts) {
  const { width } = facts.size("date-picker");
  const header = nodeOf(facts.case("date-picker"), "LinearLayout", 1).frame;
  const [year, date] = [facts.label("date-picker").frame, facts.label("date-picker", 1).frame];
  const spinner = "date-picker.spinner";
  const places = { "month-place": 0, "day-place": 1, "year-place": 2 };
  return { defaults: places, ...look({
    name: "picker",
    style: { direction: "column", width, color: "$textPrimary" },
    when: [rule(["variant:spinner"], inWheels(facts, spinner))],
    parts: [
      ...dateWheels(facts, spinner),
      {
        name: "header",
        only: ["!variant:spinner"],
        style: { direction: "column", height: header.height, paddingTop: year.y, paddingX: date.x, gap: date.y - year.y - year.height, background: "$header", color: "$onHeader", ...BARE },
        parts: [text("year", "ampm", { color: "$onHeaderFaint" }), text("headline", "date")],
      },
      { name: "month-view", only: ["!variant:spinner"], use: { kind: "calendar", shared: ["days", "firstWeekday", "index", "first-enabled", "last-enabled"], slots: { month: "month", weekdays: "weekdays" } } },
    ],
  }) };
}

/// The rings of the dial, from its middle: the hours, and those after noon in a 24-hour one.
const DIAL = { radius: 112, hours: 90, later: 54, circle: 40, dot: 6 };

function hours(from, radius, type, prefix, more) {
  return Array.from({ length: 12 }, (_, at) => {
    const hour = at + 1;
    const turn = (hour * Math.PI) / 6;
    const [x, y] = [Math.sin(turn) * radius, -Math.cos(turn) * radius].map((value) => Math.round(value * 100) / 100);
    const shown = (from + hour) % 24;
    const number = (name, condition, style) => ({
      name: prefix + name,
      type,
      only: [...(more?.only ?? []), condition],
      style: { ...centred, position: "absolute", square: DIAL.circle, borderRadius: DIAL.circle / 2, left: DIAL.radius + x - DIAL.circle / 2, top: DIAL.radius + y - DIAL.circle / 2, ...style },
      text: shown === 0 ? "00" : String(shown),
    });
    return [number("number", `!is:hour=${shown}`, more?.style), number("chosen-number", `is:hour=${shown}`, { background: "$accent", color: "$inverse" })];
  }).flat();
}

function dial(facts, top) {
  const { radius, hours: ring, circle, dot } = DIAL;
  const long = ring - circle / 2;
  return {
    name: "dial",
    style: { square: 2 * radius, alignSelf: "center", marginTop: top, borderRadius: radius, background: facts.paint("time-picker", "dial", "$dial"), ...BARE },
    parts: [
      { name: "hand", only: ["has:hour"], style: { position: "absolute", left: radius - 1, top: circle / 2 + radius - ring, width: 2, height: long, background: "$accent", transformOriginX: "50%", transformOriginY: "100%", transform: { rotate: { times: "hour", by: 30 } } } },
      { name: "centre", style: { position: "absolute", left: radius - dot / 2, top: radius - dot / 2, square: dot, borderRadius: dot / 2, background: "$accent" } },
      ...hours(0, ring, "subhead", ""),
      ...hours(12, DIAL.later, "caption", "inner-", { only: ["variant:twenty-four"], style: { color: "$textSecondary" } }),
    ],
  };
}

export function timePicker(facts) {
  const { width, height } = facts.size("time-picker");
  const header = facts.view("time-picker", "RelativeLayout");
  const area = facts.view("time-picker", "RadialTimePickerView");
  const [am, pm] = [facts.label("time-picker", 3).frame, facts.label("time-picker", 4).frame];
  const [hour, minute] = ["NumericTextView", "NumericTextView"].map((name, at) => facts.view("time-picker", name, at));
  const separator = facts.label("time-picker", 1).frame;
  const keys = facts.view("time-picker", "ImageButton");
  const [spinner, whole] = ["time-picker.spinner", "time-picker.spinner-twenty-four"];
  const between = facts.view(spinner, "TextView");
  const number = (name, at, more) => ({ ...text(name, "time", { ...centred, position: "absolute", left: at.x, top: at.y, width: at.width, ...more }) });
  const period = (name, at, other, words) => ({ name, type: "ampm", style: { position: "absolute", left: at.x, top: at.y, ...BARE }, when: [rule([other], { color: "$onHeaderFaint" })], text: words });
  return look(
    {
      name: "picker",
      style: { direction: "column", width, height, color: "$textPrimary" },
      when: [rule(["variant:spinner"], inWheels(facts, spinner)), rule(["variant:spinner", "!slot:period"], inWheels(facts, whole))],
      parts: [
        ...wheels(facts, spinner, ["hour", "minute", "period"], { period: ["slot:period"] }),
        { name: "divider", only: ["variant:spinner"], type: "body1", style: { position: "absolute", left: between.x, top: between.y, color: facts.textColor(spinner, "$textTertiary", 1) }, text: ":" },
        {
          name: "header",
          only: ["!variant:spinner"],
          style: { height: header.height, background: "$header", color: "$onHeader" },
          parts: [
            number("hour", hour, { justifyContent: "end" }),
            { name: "separator", type: "time", style: { position: "absolute", left: separator.x, top: separator.y, color: "$onHeaderFaint" }, text: ":" },
            number("minute", minute, { color: "$onHeaderFaint" }),
            { name: "period", only: ["!variant:twenty-four"], parts: [period("am", am, "variant:pm", "AM"), period("pm", pm, "!variant:pm", "PM")] },
          ],
        },
        { ...dial(facts, area.y - header.height), only: ["!variant:spinner"] },
        { name: "keyboard", only: ["!variant:spinner"], style: { ...centred, position: "absolute", left: keys.x, top: keys.y, square: keys.width, color: "$control" }, parts: [{ name: "i", style: { square: 24 }, glyph: "keyboard" }] },
      ],
    },
    [{ if: ["!has:hour", "!variant:spinner"], what: "The hand of the dial; the hour is not known" }],
  );
}
