// Controls that show a number as a length.
import { FAINT, KNOB_EDGE, KNOB_SHADOW, look, ringOutside } from "./shared.mjs";
import { disabled } from "./buttons.mjs";

const VALUES = ["top", "bottom", "left", "right"];
const caseOf = (side) => `slider-value-${side}-value-${side}-1`;
const share = { times: "value", percent: 100 };

/// A slider that is held looks like one that is pointed at.
const moved = (style) => ["hovered", "pressed"].map((state) => ({ if: [state], style: style(state) }));

/// The trough with the part that is done and the knob, `top` below the edge of its row.
function track(facts, conditions, top) {
  const [trough, knob] = [facts.node("slider", "trough"), facts.node("slider", "slider")];
  const height = trough.height;
  const bar = { position: "absolute", left: 0, top, height, borderRadius: height / 2 };
  return {
    name: "area",
    only: conditions,
    style: { grow: 1 },
    parts: [
      { name: "track", style: { ...bar, right: 0, background: facts.share("slider", "trough") }, when: moved((state) => ({ background: facts.share(`slider-${state}`, "trough") })) },
      { name: "level", only: ["has:secondary"], style: { ...bar, width: { times: "secondaryShare", percent: 100 }, background: facts.paint("slider-fill", "level", "$text/0.15", { ground: facts.share("slider", "trough") }) } },
      { name: "fill", style: { ...bar, width: share, background: facts.paint("slider", "highlight", "$accent") }, when: moved((state) => ({ background: facts.paint(`slider-${state}`, "highlight", "#ffffff/0.1 over $accent") })) },
      {
        name: "knob",
        style: { position: "absolute", top: top + (height - knob.height) / 2, left: { ...share, plus: -knob.width / 2 }, square: knob.width, borderRadius: knob.width / 2, background: facts.paint("slider", "knob", "$knob"), boxShadow: `${KNOB_EDGE}, ${KNOB_SHADOW}` },
        when: [
          ...moved((state) => ({ background: facts.paint(`slider-${state}`, "knob", "#ffffff") })),
          { if: ["disabled"], style: { boxShadow: "none" } },
        ],
      },
    ],
  };
}

/// The number above or below the knob, centered on it.
const following = (facts, side) => ({
  name: `value-${side}`,
  only: [`variant:value-${side}`],
  style: { position: "absolute", left: 0, right: 0, top: facts.node(caseOf(side), "value").y },
  parts: [{ name: "at", style: { position: "absolute", left: share, width: 0, justifyContent: "center" }, parts: [{ name: "value", type: "body", style: { whiteSpace: "nowrap", opacity: FAINT }, slot: "value" }] }],
});

/// The number at one end of the trough, a fixed gap away from it.
function beside(facts, side) {
  const [value, trough] = [facts.node(caseOf(side), "value"), facts.node(caseOf(side), "trough")];
  const gap = side === "left" ? { marginEnd: trough.x - value.x - value.width } : { marginStart: value.x - trough.x - trough.width };
  return { name: `value-${side}`, only: [`variant:value-${side}`], type: "body", style: { whiteSpace: "nowrap", opacity: FAINT, ...gap }, slot: "value" };
}

/// The trough of an upright slider starts at the top.
function upright(facts) {
  const [trough, knob] = [facts.node("slider-vertical", "trough"), facts.node("slider-vertical", "slider")];
  const bar = { position: "absolute", top: 0, left: trough.x, width: trough.width, borderRadius: trough.width / 2 };
  return {
    name: "upright",
    only: ["variant:vertical"],
    style: { position: "absolute", left: 0, right: 0, top: trough.y, bottom: trough.y },
    parts: [
      { name: "track", style: { ...bar, bottom: 0, background: "$text/0.15" } },
      { name: "level", only: ["has:secondary"], style: { ...bar, height: { times: "secondaryShare", percent: 100 }, background: "$text/0.15" } },
      { name: "fill", style: { ...bar, height: share, background: "$accent" } },
      { name: "knob", style: { position: "absolute", left: knob.x, top: { ...share, plus: -knob.width / 2 }, square: knob.width, borderRadius: knob.width / 2, background: "$knob", boxShadow: `${KNOB_EDGE}, ${KNOB_SHADOW}` } },
    ],
  };
}

export function slider(facts) {
  const frame = facts.size("slider");
  const trough = facts.node("slider", "trough");
  const tops = Object.fromEntries(VALUES.map((side) => [side, facts.node(caseOf(side), "trough").y]));
  const root = {
    name: "root",
    style: { height: frame.height, width: "fill", minWidth: 100, paddingX: trough.x, color: "$text" },
    when: [
      disabled,
      ...VALUES.map((side) => ({ if: [`variant:value-${side}`], style: { height: facts.size(caseOf(side)).height, ...(side === "left" || side === "right" ? { alignItems: "stretch" } : {}) } })),
      { if: ["variant:vertical"], style: { width: facts.size("slider-vertical").width, minWidth: 0, height: "fill", minHeight: 100, paddingX: 0 } },
    ],
    parts: [
      centered(beside(facts, "left"), tops.left),
      track(facts, ["!variant:vertical|value-top|value-bottom|value-left|value-right"], trough.y),
      ...VALUES.map((side) => track(facts, [`variant:value-${side}`], tops[side])),
      centered(beside(facts, "right"), tops.right),
      following(facts, "top"),
      following(facts, "bottom"),
      upright(facts),
    ],
  };
  const knob = facts.node("slider", "slider").width / 2;
  for (const part of [...root.parts.filter(({ name }) => name === "area"), root.parts.at(-1)]) {
    part.parts.find(({ name }) => name === "knob").parts = [{ ...ringOutside("$accentText/0.5", knob), style: { inset: -2, border: 2, borderColor: "$accentText/0.5", borderRadius: knob + 2 } }];
  }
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
    parts: [{ name: "fill", only: ["has:value", "!indeterminate"], style: { height, width: share, background: facts.paint(id, "fill", "$accent"), borderRadius: radius }, when: whens }],
  };
}

/// The bar in a cell of a tree view fills the cell but for a gap at its sides. Its text stands
/// where the app puts it: two shares of the room that is left, across and down.
function cellBar(facts) {
  const id = "tree-progress-center";
  const cover = { position: "absolute", top: 0, bottom: 0, left: 0 };
  const room = (name, after) => ({ name: `${after ? "after" : "before"}-${name}`, style: { grow: after ? { times: name, by: -1, plus: 1 } : { times: name } } });
  const row = { name: "line", parts: [room("textX", false), { name: "words", type: "body", style: { whiteSpace: "nowrap" }, slot: "text" }, room("textX", true)] };
  return [
    { name: "cell", only: [CELL], style: { ...cover, right: 0, background: facts.paint(id, "track", "$text/0.1", { ground: "$view" }) } },
    { name: "done", only: [CELL, "has:value", "!indeterminate"], style: { ...cover, width: share, background: facts.paint(id, "fill", "$accent") } },
    { name: "place", only: [CELL], style: { direction: "column", grow: 1 }, parts: [room("textY", false), row, room("textY", true)] },
  ];
}
const CELL = "variant:cell";

/// A tree view with a header and two rows gives a cell without a size of its own this height.
function cellHeight(facts) {
  const id = "tree-progress-natural";
  return (facts.size(id).height - facts.node(id, "button").height) / 2;
}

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
        { if: [CELL, "slot:text"], what: "GTK draws the text white where it lies on the part that is done" },
      ],
    ),
    // GTK documents the middle as the place of a cell's text.
    defaults: { maximum: 1, textX: 0.5, textY: 0.5 },
  };
}

/// A gauge of whole steps is a row of blocks.
function blocks(facts, full) {
  const id = "gauge-discrete";
  const [first, second] = [facts.node(id, "block"), facts.node(id, "block", 1)];
  const block = {
    name: "block",
    style: { grow: 1, flexBasis: 0, background: facts.share(id, "track") },
    when: [{ if: ["filled"], style: { background: facts.paint(id, "fill", "$accent") } }, { ...full, if: ["filled", ...full.if] }],
    repeat: "maximum",
  };
  return { name: "blocks", only: ["variant:discrete"], style: { height: first.height, gap: second.x - first.x - first.width, borderRadius: facts.radius(id), overflow: "hidden" }, parts: [block] };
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

export function ring(facts) {
  const { width } = facts.size("progress-ring");
  const arc = (from, to) => ({ size: width, stroke: 2, from, to });
  return look(
    {
      name: "ring",
      style: { square: width, color: "$text" },
      when: [disabled],
      parts: [
        { name: "track", style: { inset: 0, color: "$text/0.15" }, arc: arc(0, 1) },
        { name: "arc", style: { inset: 0 }, arc: { ...arc(0.72, 0.97), round: true } },
      ],
    },
    ["The turning of the spinner is motion; one moment is drawn"],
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
