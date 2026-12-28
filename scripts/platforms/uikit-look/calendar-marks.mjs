// What UICalendarView draws at its days besides their numbers: the ground of a chosen week, the
// days of the months around it, and the decorations the application puts under a day.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { cornerAt, font, ink, label, opacity, seeThrough, seen, steadyTint, unmeasured } from "./shared.mjs";

const WEEK = "calendar.week";
const DOTS = "calendar.dots";
const HAS_WEEK = "has:range-end";
/// The days of the month that a chosen week holds.
export const IN_WEEK = [HAS_WEEK, "!before:index", "!after:range-end"];

/// The fill behind a chosen day: the tint, through which the page shows, also in an inactive window.
export const discOf = (facts, id, name) => `${steadyTint(facts)}/${opacity(facts.system.tokens.tint.light, seen(facts, id, name).color, facts.system.window.light)}`;

/// The ground of a day in a chosen week. It covers the column, but stays clear of both sides of
/// the calendar: `sides` are the conditions of the days there.
function ground(facts, only, sides) {
  const [side, corner] = [facts.probe(WEEK, "week"), facts.probe(WEEK, "week.corner")];
  const { height } = corner;
  // The host reads a pixel of half a point, so its middle is a quarter further.
  const borderRadius = cornerAt(round(corner.x - side.x), round(corner.at.y + 0.25 - corner.y));
  return {
    name: "week",
    only,
    style: {
      position: "absolute", left: 0, right: 0, top: "50%", marginTop: -height / 2, height, borderRadius,
      background: discOf(facts, WEEK, "week"),
    },
    when: Object.entries(sides).map(([edge, condition]) => ({ if: [condition], style: { [edge]: side.x } })),
  };
}

/// The font and the color of a day in a chosen week.
export const weekNumber = (facts) => {
  const day = label(facts, WEEK, "11");
  return { if: IN_WEEK, style: { ...font(day), color: ink(facts, "calendarWeek", day, { own: true, author: "accentColor" }) } };
};

export const weekGround = (facts) => ground(facts, IN_WEEK, { left: "column:firstWeekday/7=0", right: "column:firstWeekday/7=6" });

/// The days of the month before or after, in the place `cell` of a day. A chosen week that begins
/// before the month or ends after it holds all of them.
export function around(facts, cell, slot) {
  const chosen = slot === "before" ? "is:index=-1" : "!less:range-end=days";
  const day = label(facts, WEEK, "28");
  return {
    ...cell,
    name: slot,
    repeat: `slot:${slot}`,
    parts: [
      ground(facts, [HAS_WEEK, chosen], slot === "before" ? { left: "first" } : { right: "last" }),
      {
        name: "number",
        style: { position: "relative", ...font(day), color: ink(facts, "calendarAround", day) },
        when: [{ if: [HAS_WEEK, chosen], style: { fontWeight: font(label(facts, WEEK, "11")).fontWeight } }],
        slot: "item",
      },
    ],
  };
}

/// The room under a day for its decoration, which cuts what is larger.
const room = (facts) => {
  const { width, height } = facts.probe("calendar.views", "room");
  return { width, height };
};

/// The decoration of a day, at the end of its place.
export const decorationOf = (facts) => ({
  name: "decoration",
  style: { position: "absolute", left: "50%", marginStart: -room(facts).width / 2, bottom: 0 },
  slot: "decoration-{n}",
});
/// What the number of a day leaves free for it.
export const decorated = (facts) => ({ if: ["has:decorated"], style: { marginBottom: room(facts).height } });

/// One decoration: a dot in one of three sizes, a picture, or a view of the application.
export function decoration(facts) {
  const across = (size) => facts.probe(DOTS, `dot.${size}`).width;
  const color = seeThrough(facts, "calendarDecoration", "systemFill", DOTS, "dot.medium", "color");
  facts.tokens.calendarDecoration.author = "color";
  const dot = (width) => ({ width, height: width, borderRadius: width / 2 });
  return {
    source: "calendar",
    open: [unmeasured("A system image as a decoration, whose size UIKit takes from the size of the decoration", "slot:icon", "variant:small|medium|large")],
    root: {
      name: "decoration",
      source: "measured",
      style: { ...room(facts), overflow: "hidden", alignItems: "center", justifyContent: "center", color },
      parts: [
        {
          name: "dot",
          only: ["!slot:icon|content"],
          style: { shrink: 0, background: color, ...dot(across("medium")) },
          when: ["small", "large"].map((name) => ({ if: [`variant:${name}`], style: dot(across(name)) })),
        },
        { name: "icon", style: { shrink: 0 }, slot: "icon" },
        { name: "content", style: { shrink: 0, color: "$label" }, slot: "content" },
      ],
    },
  };
}
