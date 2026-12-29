// Controls that show a number as a length.
import { FAINT, HALF_ON, KNOB_EDGE, KNOB_SHADOW, look, ringOutside } from "./shared.mjs";
import { round } from "../../../target/look-tools/look-facts.cjs";
import { disabled } from "./buttons.mjs";
import { bouncingBlock, cellWheel } from "./cells.mjs";

const VALUES = ["top", "bottom", "left", "right"];
const caseOf = (side) => `slider-value-${side}-value-${side}-1`;
const share = { times: "value", percent: 100 };

/// A bar that grows from its other end: the same picture seen in a mirror.
export const INVERTED = "has:inverted";
export const fromEnd = { if: [INVERTED], style: { justifyContent: "end" } };
/// A part that starts at `side`, for a control that grows from the other end.
const swapped = (side, value = 0) => ({ if: [INVERTED], style: { [side]: "auto", [{ left: "right", top: "bottom" }[side]]: value } });

/// How far the middle of the knob, and a mark, stays inside the ends of the trough.
const inset = (facts) => facts.node("slider-marks", "indicator").x - facts.node("slider-marks", "trough").x;
/// A place along the trough: `name` is the share of the range.
const along = (facts, name, less = 0) => ({ times: name, percent: 100, by: -2 * inset(facts), plus: inset(facts) - less });
/// The middle of the knob. GTK puts it on a whole point, rounded down.
const middle = (facts, less = 0) => ({ ...along(facts, "value", less), floor: true });

/// A slider that is held looks like one that is pointed at.
const moved = (style) => ["hovered", "pressed"].map((state) => ({ if: [state], style: style(state) }));

/// How libadwaita paints a slider: its trough, how much of it has loaded and is done, its knob,
/// a knob that points at marks, and the ring around the knob.
function plainPaint(facts) {
  const knob = facts.node("slider", "slider").width / 2;
  const shadow = `${KNOB_EDGE}, ${KNOB_SHADOW}`;
  return {
    trough: { style: { background: facts.share("slider", "trough") }, when: moved((state) => ({ background: facts.share(`slider-${state}`, "trough") })) },
    level: { style: { background: facts.paint("slider-fill", "level", "$text/0.15", { ground: facts.share("slider", "trough") }) } },
    fill: { style: { background: facts.paint("slider", "highlight", "$accent") }, when: moved((state) => ({ background: facts.paint(`slider-${state}`, "highlight", "#ffffff/0.1 over $accent") })) },
    knob: {
      style: { background: facts.paint("slider", "knob", "$knob"), boxShadow: shadow },
      when: [
        ...moved((state) => ({ background: facts.paint(`slider-${state}`, "knob", "#ffffff") })),
        { if: ["disabled"], style: { boxShadow: KNOB_EDGE } },
      ],
      pointed: CORNERS.map(([sides, corner]) => ({ if: sides, style: pointed(corner) })),
    },
    knobRing: { ...ringOutside("$accentText/0.5", knob), style: { inset: -2, border: 2, borderColor: "$accentText/0.5", borderRadius: knob + 2 }, when: CORNERS.map(([sides, corner]) => ({ if: sides, style: { [corner]: 0 } })) },
    off: [disabled],
  };
}

/// The trough with the part that is done and the knob, `top` below the edge of its row.
function track(facts, paint, conditions, top) {
  const [trough, knob] = [facts.node("slider", "trough"), facts.node("slider", "slider")];
  const height = trough.height;
  const bar = { position: "absolute", left: 0, top, height, borderRadius: height / 2 };
  return {
    name: "area",
    only: conditions,
    style: { grow: 1 },
    parts: [
      { name: "track", style: { ...bar, right: 0, ...paint.trough.style }, when: paint.trough.when },
      { name: "level", only: ["has:secondary"], style: { ...bar, width: { times: "secondaryShare", percent: 100 }, ...paint.level.style }, when: [...(paint.level.when ?? []), swapped("left")] },
      { name: "fill", style: { ...bar, width: middle(facts), ...paint.fill.style }, when: [...(paint.fill.when ?? []), swapped("left")] },
      { name: "knob", style: { position: "absolute", top: top + (height - knob.height) / 2, left: middle(facts, knob.width / 2), square: knob.width, borderRadius: knob.width / 2, ...paint.knob.style }, when: [...paint.knob.pointed, ...paint.knob.when, swapped("left", middle(facts, knob.width / 2))], parts: paint.knobRing ? [paint.knobRing] : undefined },
      ...(paint.ring ? [paint.ring(top)] : []),
    ],
  };
}

export const CORNERS = [
  [["has:mark-after-1", "!has:mark-before-1"], "borderBottomRightRadius"],
  [["has:mark-before-1", "!has:mark-after-1"], "borderTopLeftRadius"],
];
/// Marks on one side give the knob a corner that points at them: a square with one sharp corner,
/// turned by an eighth. Its shadow still falls down, so it is turned back.
const pointed = (corner) => ({ [corner]: 0, transform: { rotate: 45 }, boxShadow: `${KNOB_EDGE}, ${KNOB_SHADOW.replace("0px 2px", `${round(2 * Math.SQRT1_2)}px ${round(2 * Math.SQRT1_2)}px`)}` });

/// The marks on one side of the trough: a line at each number `mark-after-N` or `mark-before-N`
/// and its text beyond it.
function marks(facts, side) {
  const [plain, worded] = MARKED[side];
  const [trough, line] = [facts.node(plain, "trough"), facts.node(plain, "indicator")];
  const [label, mark] = [facts.label(worded).frame, facts.node(worded, "indicator")];
  const lower = facts.node("slider-marks-both", "indicator", -1).y - facts.node(MARKED["mark-after"][0], "indicator").y;
  const ink = { background: "$text", opacity: FAINT };
  const words = { name: "words", only: ["slot:each"], type: "body", style: { position: "absolute", left: 0, top: label.y - mark.y, height: label.height, width: 0, justifyContent: "center", whiteSpace: "nowrap", opacity: FAINT }, slot: "each" };
  return {
    name: side,
    only: [`has:${side}-1`, "!variant:vertical"],
    style: { position: "absolute", left: trough.x, right: trough.x, top: line.y },
    // The marks and the texts above the trough move everything down.
    when: [
      ...(side === "mark-after" && lower ? [{ if: ["has:mark-before-1"], style: { top: line.y + lower } }] : []),
      { if: ["slot:each:mark-before"], style: { top: line.y + (side === "mark-after" ? lower : 0) + wordsAbove(facts) } },
    ],
    parts: [{ name: "mark", repeat: `each:${side}`, style: { position: "absolute", left: along(facts, "each"), width: line.width, height: line.height }, parts: [{ name: "line", style: { inset: 0, ...ink } }, words] }],
  };
}
const wordsAbove = (facts) => facts.node(MARKED["mark-before"][1], "trough").y - facts.node(MARKED["mark-before"][0], "trough").y;
/// The measured sliders with marks on a side: without texts, and with them.
const MARKED = { "mark-after": ["slider-marks", "slider-marks-labels"], "mark-before": ["slider-marks-before", "slider-marks-before-labels"] };

/// The number above or below the knob, centered on it.
const following = (facts, side) => ({
  name: `value-${side}`,
  only: [`variant:value-${side}`],
  style: { position: "absolute", left: facts.node("slider", "trough").x, right: facts.node("slider", "trough").x, top: facts.node(caseOf(side), "value").y },
  parts: [{ name: "at", style: { position: "absolute", left: middle(facts), width: 0, justifyContent: "center" }, when: [swapped("left", middle(facts))], parts: [{ name: "value", type: "body", style: { whiteSpace: "nowrap", opacity: FAINT, pixelSnapping: HALF_ON }, slot: "value" }] }],
});

/// The number at one end of the trough, a fixed gap away from it.
function beside(facts, side) {
  const [value, trough] = [facts.node(caseOf(side), "value"), facts.node(caseOf(side), "trough")];
  const gap = side === "left" ? { marginEnd: trough.x - value.x - value.width } : { marginStart: value.x - trough.x - trough.width };
  return { name: `value-${side}`, only: [`variant:value-${side}`], type: "body", style: { whiteSpace: "nowrap", opacity: FAINT, ...gap }, slot: "value" };
}

/// The trough of an upright slider starts at the top.
function upright(facts, paint) {
  const [trough, knob] = [facts.node("slider-vertical", "trough"), facts.node("slider-vertical", "slider")];
  const bar = { position: "absolute", top: 0, left: trough.x, width: trough.width, borderRadius: trough.width / 2 };
  return {
    name: "upright",
    only: ["variant:vertical"],
    style: { position: "absolute", left: 0, right: 0, top: trough.y, bottom: trough.y },
    parts: [
      { name: "track", style: { ...bar, bottom: 0, ...paint.trough.style }, when: paint.trough.when },
      { name: "level", only: ["has:secondary"], style: { ...bar, height: { times: "secondaryShare", percent: 100 }, ...paint.level.style }, when: [...(paint.level.when ?? []), swapped("top")] },
      { name: "fill", style: { ...bar, height: middle(facts), ...paint.fill.style }, when: [...(paint.fill.when ?? []), swapped("top")] },
      { name: "knob", style: { position: "absolute", left: knob.x, top: middle(facts, knob.width / 2), square: knob.width, borderRadius: knob.width / 2, ...paint.knob.style }, when: [...paint.knob.when, swapped("top", middle(facts, knob.width / 2))], parts: paint.knobRing ? [paint.knobRing] : undefined },
    ],
  };
}

export function slider(facts, paint = plainPaint(facts)) {
  const frame = facts.size("slider");
  const trough = facts.node("slider", "trough");
  const [after, before] = Object.values(MARKED).map(([plain]) => facts.node(plain, "trough").y);
  const above = wordsAbove(facts);
  const ANY = "has:mark-after-1|mark-before-1";
  const BOTH = ["has:mark-after-1", "has:mark-before-1"];
  const WORDS = "slot:each:mark-after|each:mark-before";
  // Marks and their texts move the trough, those above it down.
  const moves = [
    { if: [ANY], style: { marginTop: after - trough.y } },
    ...(before === after ? [] : [{ if: ["has:mark-before-1"], style: { marginTop: before - trough.y } }]),
    { if: ["slot:each:mark-before"], style: { marginTop: before + above - trough.y } },
  ];
  const [one, both] = [facts.size(MARKED["mark-after"][0]).height, facts.size("slider-marks-both").height];
  const heights = [
    [[ANY], one],
    ...(both === one ? [] : [[BOTH, both]]),
    [[WORDS], one + above],
    ...(both === one ? [] : [[[...BOTH, WORDS], both + above]]),
    [["slot:each:mark-after", "slot:each:mark-before"], both + 2 * above],
  ].map(([conditions, height]) => ({ if: conditions, style: { height } }));
  const tops = Object.fromEntries(VALUES.map((side) => [side, facts.node(caseOf(side), "trough").y]));
  const root = {
    name: "root",
    style: { height: frame.height, width: "fill", minWidth: 100, paddingX: trough.x, color: "$text" },
    when: [
      ...paint.off,
      ...VALUES.map((side) => ({ if: [`variant:value-${side}`], style: { height: facts.size(caseOf(side)).height, ...(side === "left" || side === "right" ? { alignItems: "stretch" } : {}) } })),
      ...heights,
      { if: ["variant:vertical"], style: { width: facts.size("slider-vertical").width, minWidth: 0, height: "fill", minHeight: 100, paddingX: 0 } },
    ],
    parts: [
      // The knob and the ring lie over the marks.
      ...Object.keys(MARKED).map((side) => marks(facts, side)),
      centered(beside(facts, "left"), tops.left),
      { ...track(facts, paint, ["!variant:vertical|value-top|value-bottom|value-left|value-right"], trough.y), when: moves },
      ...VALUES.map((side) => track(facts, paint, [`variant:value-${side}`], tops[side])),
      centered(beside(facts, "right"), tops.right),
      following(facts, "top"),
      following(facts, "bottom"),
      upright(facts, paint),
    ],
  };
  return { ...look(root), defaults: { value: 0 } };
}

/// The number beside a trough lies in the middle of the row.
const centered = (part) => ({ ...part, style: { ...part.style, alignSelf: "center" } });

/// A filled part of a rounded trough.
function bar(facts, id, conditions, whens = []) {
  const { height } = facts.node(id, "trough");
  const radius = facts.radius(id);
  return {
    name: "track",
    only: conditions,
    style: { height, borderRadius: radius, background: facts.share(id, "track"), overflow: "hidden" },
    when: [fromEnd],
    parts: [{ name: "fill", only: ["has:value", "!indeterminate"], style: { height, width: share, background: facts.paint(id, "fill", "$accent"), borderRadius: radius }, when: whens }],
  };
}

/// The bar in a cell of a tree view fills the cell but for a gap at its sides. Its text stands
/// where the app puts it: two shares of the room that is left, across and down.
export function cellBar(facts) {
  const id = "tree-progress-center";
  const cover = { position: "absolute", top: 0, bottom: 0, left: 0 };
  const room = (name, after) => ({ name: `${after ? "after" : "before"}-${name}`, style: { grow: after ? { times: name, by: -1, plus: 1 } : { times: name } } });
  const words = { name: "words", type: "body", style: { whiteSpace: "nowrap" }, slot: "text", copies: true };
  const place = [room("textY", false), { name: "line", parts: [room("textX", false), words, room("textX", true)] }, room("textY", true)];
  // The text again in white, as wide as the cell, cut where the part that is done ends.
  const white = { name: "white", style: { ...cover, direction: "column", width: { times: "whole", percent: 100 }, color: "$onAccent" }, when: [swapped("left")], parts: place };
  return [
    { name: "cell", only: [CELL], style: { ...cover, right: 0, background: facts.paint(id, "track", "$text/0.1", { ground: "$view" }) } },
    { name: "place", only: [CELL], style: { direction: "column", grow: 1 }, parts: place },
    { name: "done", only: [CELL, "has:value|complete", "!has:pulsing", "!indeterminate"], style: { ...cover, width: share, overflow: "hidden", background: facts.paint(id, "fill", "$accent") }, when: [swapped("left"), { if: ["has:complete"], style: { width: "100%" } }], parts: [white] },
    { ...bouncingBlock(cover, "$accent", place), only: [CELL, "has:bounce"] },
  ];
}
export const CELL = "variant:cell";

/// A cell without a size of its own is as high as its text. In a row that is higher the bar fills
/// the row.
export const cellHeight = (facts) => facts.label("tree").frame.height;

export function progress(facts) {
  const id = "progress-bar-text";
  const label = facts.label(id);
  return {
    ...look(
      {
        name: "box",
        style: { direction: "column", width: "fill", minWidth: 150, color: "$text" },
        when: [disabled, { if: [CELL], style: { width: "auto", grow: 1, minWidth: 0, minHeight: cellHeight(facts), marginX: facts.probe("tree-progress-natural", "bar.start") - facts.label("tree", 1).frame.x } }],
        parts: [{ name: "text", only: [`!${CELL}`], type: "small", style: { justifyContent: "center", height: label.frame.height, opacity: FAINT }, slot: "text" }, bar(facts, "progress-bar", [`!${CELL}`]), ...cellBar(facts)],
      },
      [
        { if: ["indeterminate"], what: "The moving block of an unknown progress is motion" },
      ],
    ),
    // GTK documents the middle as the place of a cell's text.
    defaults: { maximum: 1, textX: 0.5, textY: 0.5 },
  };
}

/// A gauge of whole steps is a row of blocks with a gap after each but the rightmost. Every block has
/// whole points with its gap, and the first ones get one more of what is left.
const RIGHTMOST = { width: "auto", grow: 1 };
function blocks(facts, full) {
  const id = "gauge-discrete";
  const [first, second] = [facts.node(id, "block"), facts.node(id, "block", 1)];
  const gap = second.x - first.x - first.width;
  const block = {
    name: "block",
    style: { width: { times: "unit", percent: 100, plus: { times: "later", plus: -gap }, floor: true }, background: facts.share(id, "track") },
    when: [{ if: ["last", `!${INVERTED}`], style: RIGHTMOST }, { if: ["first", INVERTED], style: RIGHTMOST }, { if: ["filled"], style: { background: facts.paint(id, "fill", "$accent") } }, { ...full, if: ["filled", ...full.if] }],
    repeat: "maximum",
  };
  return { name: "blocks", only: ["variant:discrete"], style: { height: first.height, gap, borderRadius: facts.radius(id), overflow: "hidden" }, when: [{ if: [INVERTED], style: { direction: "row-reverse" } }], parts: [block] };
}

export function gauge(facts) {
  const full = { if: ["is:value=1"], style: { background: facts.paint("gauge-100", "fill", "$success") } };
  return look(
    {
      name: "box",
      style: { direction: "column", width: "fill", minWidth: 150, gap: 4, color: "$text" },
      when: [disabled],
      parts: [{ name: "text", type: "body", style: { justifyContent: "center" }, slot: "text" }, bar(facts, "gauge-20", ["!variant:discrete"], [full]), blocks(facts, full)],
    },
    [{ if: ["!has:value"], what: "The level is not known" }],
  );
}

/// A spinner that does not turn shows nothing.
const TURNING = [`!${CELL}`, "!has:off"];

/// The spinner at one moment: an arc on a track, from one share of the turn to another.
/// In a cell of a tree view it is a wheel of spokes instead.
export function ring(facts, { from = 0.72, to = 0.97, ends = "round", trackInk = "$text/0.15" } = {}) {
  const { width } = facts.size("progress-ring");
  const arc = (from, to) => ({ size: width, stroke: 2, from, to });
  return look(
    {
      name: "ring",
      style: { square: width, color: "$text" },
      when: [disabled],
      parts: [
        { name: "track", only: TURNING, style: { inset: 0, color: trackInk }, arc: arc(0, 1) },
        { name: "arc", only: TURNING, style: { inset: 0 }, arc: { ...arc(from, to), round: ends === "round" } },
        cellWheel(facts),
      ],
    },
    [{ if: TURNING, what: "The turning of the spinner is motion; one moment is drawn" }],
  );
}

/// The thumb of an upright scroll bar, away from the edge of the content by its margin.
export function scrollbar(facts) {
  const [frame, thumb] = [facts.size("scrollbar"), facts.case("scrollbar").parts.nodes.find(({ name }) => name === "slider").content];
  const trough = facts.node("scrollbar", "trough");
  return look(
    {
      name: "box",
      style: { width: "fill", direction: "column" },
      parts: [
        { name: "content", style: { direction: "column" }, slot: "content" },
        {
          name: "trough",
          only: ["has:extent"],
          style: { position: "absolute", right: frame.width - thumb.x - thumb.width, top: trough.y, bottom: frame.height - trough.y - trough.height, width: thumb.width },
          parts: [{ name: "thumb", style: { width: thumb.width, minHeight: 40, height: { times: "extent", percent: 100 }, borderRadius: facts.radius("scrollbar"), background: facts.share("scrollbar", "thumb") } }],
        },
      ],
    },
    ["Where the thumb stands follows the scroll position; the thumb fades away when nothing scrolls"],
  );
}
