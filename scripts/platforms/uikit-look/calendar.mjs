// The month of UICalendarView, which UIDatePicker shows too. The texts, their fonts, colors and places are the labels'
// answers; the discs and the chevrons come from the host's pictures.
import { round } from "../look-facts.mjs";
import { sideChevron } from "../shapes.mjs";
import { font, ink, label, placed, text, type, unmeasured } from "./shared.mjs";

const DAYS = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
/// A seventh of the width, rounded down so that seven of them never exceed the line.
const COLUMN = Math.floor(10000 / 7) / 100;
const middle = ({ frame }) => round(frame.y + frame.height / 2);
const centered = { alignItems: "center", justifyContent: "center" };

/// The height of one row of days: from a day to the one a week later.
export const rowHeight = (facts, id) => round(label(facts, id, "9").frame.y - label(facts, id, "2").frame.y);

/// The name of the month and the chevrons to its neighbours.
export function header(facts, { id, limited }, height) {
  const title = label(facts, id, "January 2026");
  const { width } = facts.frame(id);
  const menu = facts.probe(id, "menu");
  if (!facts.glyphs.calendarMenu) facts.glyph("calendarMenu", sideChevron(menu, "right", "drawn"));
  const color = facts.color("tint", id, "menu", "color");
  const arrow = (name, direction, limit) => {
    const mark = facts.probe(id, name);
    const part = placed(facts, `calendar-${name}`, mark, sideChevron(mark, direction, "drawn"));
    const { left, ...style } = part.style;
    return {
      ...part,
      style: { ...style, right: round(width - left - mark.width), color },
      when: [{ if: [`has:${limit}`], style: { color: facts.color("calendarArrowOff", limited, name, "color") } }],
    };
  };
  return {
    name: "header",
    style: { height },
    parts: [
      {
        name: "title",
        style: { position: "absolute", left: title.frame.x, top: title.frame.y, height: title.frame.height, alignItems: "center", gap: round(menu.x - title.frame.x - title.frame.width) },
        parts: [
          text("month", "month", type(facts, "calendarTitle", title)),
          { name: "menu", glyph: "calendarMenu", style: { width: menu.width, height: menu.height, color } },
        ],
      },
      arrow("previous", "left", "first-enabled"),
      arrow("next", "right", "last-enabled"),
    ],
  };
}

/// The names of the weekdays, each `width` wide.
export function weekdays(facts, id, height, width = `${COLUMN}%`, style = {}) {
  const part = {
    name: "weekday",
    style: { ...centered, width, height: label(facts, id, "SUN").frame.height, whiteSpace: "nowrap", ...type(facts, "calendarWeekday", label(facts, id, "SUN")) },
  };
  return {
    name: "weekdays",
    style: { height, alignItems: "start", ...style },
    parts: [
      { ...part, only: ["!slot:weekdays"], repeat: 7, texts: DAYS },
      { ...part, only: ["slot:weekdays"], repeat: "slot:weekdays", slot: "item" },
    ],
  };
}

/// The number of a day on its disc, `size` wide: the chosen one has a fill.
export function day(facts, { id, limited, chosen: name, plain }, size) {
  const chosen = label(facts, id, name);
  const off = { color: ink(facts, "calendarDayOff", label(facts, limited, "31")) };
  return {
    name: "disc",
    style: { ...centered, ...size, ...type(facts, "calendarDay", label(facts, id, plain)) },
    when: [
      { if: ["before:first-enabled"], style: off },
      { if: ["after:last-enabled"], style: off },
      { if: ["current"], style: { ...font(chosen), color: ink(facts, "calendarChosen", chosen, { own: true, author: "accentColor" }), background: facts.color("calendarDisc", id, "selected", "color") } },
    ],
    text: "{n}",
  };
}

function days(facts, month) {
  const { id } = month;
  const { width } = facts.probe(id, "selected");
  return {
    name: "days",
    style: { wrap: "wrap" },
    parts: [
      {
        name: "day",
        style: { ...centered, width: `${COLUMN}%`, height: rowHeight(facts, id) },
        when: [
          { if: ["is:rows=4"], style: { height: rowHeight(facts, "calendar.four-rows") } },
          { if: ["is:rows=6"], style: { height: rowHeight(facts, "calendar.six-rows") } },
          { if: ["first"], style: { marginStart: { times: "firstWeekday", percent: COLUMN } } },
        ],
        repeat: "days",
        parts: [day(facts, month, { width, height: width, borderRadius: width / 2 })],
      },
    ],
  };
}

export function calendar(facts) {
  const month = { id: "calendar", limited: "calendar.limited", chosen: "15", plain: "14" };
  const { id } = month;
  const weekday = label(facts, id, "SUN").frame.y;
  const grid = round(middle(label(facts, id, "2")) - rowHeight(facts, id) / 2);
  return {
    source: "calendar",
    defaults: { firstWeekday: 0, rows: 5 },
    open: [
      { if: ["!slot:month"], what: "The month to show is not known" },
      { what: "The chevrons are our own drawing from plain geometry at the measured box and stroke" },
      { what: "Today's number, which UIKit draws in the tint color: the model does not say which day it is" },
      unmeasured("The rows of a calendar whose height the app sets"),
    ],
    root: {
      name: "calendar",
      source: "measured",
      style: { direction: "column", width: "fill", height: facts.frame(id).height },
      parts: [header(facts, month, weekday), weekdays(facts, id, round(grid - weekday)), days(facts, month)],
    },
  };
}
