// One builder per control kind. Each reads the measured cases of the AppKit host and
// returns the control's entry of rules/controls/appkit.v1.json.
import { SIZES, round, sized } from "./facts.mjs";

/// The sizes that no `when` entry names, which the plain style draws.
const plain = (entries) => SIZES.filter((size) => !entries.some((entry) => entry.if.includes(`size:${size}`)));

const INACTIVE = {
  what: "The look of a control in an inactive window, where AppKit draws accent colors in gray",
};

const text = (name, slot) => ({ name, style: { whiteSpace: "nowrap" }, slot });

/// A push button and the bezels that draw like it: a flat fill around a centered title.
function bezel(facts, kind, prefix = kind) {
  const id = (size, ...states) => [prefix, size, ...states].join("-");
  const { regular, entries } = sized((size) => {
    const cell = facts.cell(id(size));
    return {
      height: facts.frame(id(size)).height,
      paddingX: round((cell.cellSize.width - cell.titleRect.width) / 2),
      borderRadius: facts.probe(id(size), "corner"),
      fontSize: cell.font.pointSize,
    };
  });
  return { regular, entries, id };
}

function button(facts) {
  const { regular, entries, id } = bezel(facts, "button");
  const fill = (token, one, name = "fill") => facts.color(token, one, name);
  return {
    source: "button",
    plain: plain(entries),
    open: [INACTIVE],
    root: {
      name: "bezel",
      source: "measured",
      style: {
        alignItems: "center",
        justifyContent: "center",
        color: "$controlText",
        background: fill("buttonFill", id("regular")),
        ...regular,
      },
      when: [
        ...entries,
        { if: ["pressed"], style: { background: fill("buttonPressed", id("regular", "pressed")) } },
        {
          if: ["disabled"],
          style: { background: fill("buttonDisabled", id("regular", "disabled")), color: "$disabledControlText" },
        },
        {
          if: ["variant:default"],
          style: {
            background: fill("defaultFill", "button.default-regular"),
            color: "$onAccent",
            borderRadius: facts.probe("button.default-regular", "corner"),
          },
        },
        {
          if: ["variant:default", "pressed"],
          style: { background: fill("defaultPressed", "button.default-regular-pressed") },
        },
        {
          if: ["variant:default", "disabled"],
          style: { background: "$buttonDisabled", color: "$disabledControlText" },
        },
      ],
      parts: [text("content", "content"), text("label", "label")],
    },
  };
}

/// A checkbox or radio button: a box or circle, then its title.
function choice(facts, kind, token) {
  const id = (size, ...states) => [kind, size, ...states].join("-");
  const box = sized((size) => {
    const image = facts.cell(id(size)).imageRect;
    return { square: image.width, borderRadius: facts.probe(id(size), "corner"), marginTop: image.y };
  });
  const row = sized((size) => {
    const cell = facts.cell(id(size));
    return {
      height: facts.frame(id(size)).height,
      gap: cell.titleRect.x - cell.imageRect.width,
      fontSize: cell.font.pointSize,
    };
  });
  const fill = (name, ...states) => facts.color(token + name, id("regular", ...states), "fill");
  const states = [
    { if: ["checked"], style: { background: fill("On", "checked") } },
    { if: ["pressed"], style: { background: fill("Pressed", "pressed") } },
    { if: ["disabled"], style: { background: fill("Disabled", "disabled") } },
    { if: ["checked", "disabled"], style: { background: fill("OnDisabled", "checked", "disabled") } },
  ];
  return { id, box, row, fill, states };
}

function choiceLook(facts, kind, token, mark) {
  const { box, row, fill, states } = choice(facts, kind, token);
  return {
    source: kind === "checkbox" ? "checkbox" : "radio",
    plain: plain([...box.entries, ...row.entries]),
    open: [INACTIVE, ...mark.open],
    root: {
      name: "root",
      style: { alignItems: "start", color: "$controlText", ...row.regular },
      when: [...row.entries, { if: ["disabled"], style: { color: "$disabledControlText" } }],
      parts: [
        {
          name: "box",
          source: "measured",
          style: {
            alignItems: "center",
            justifyContent: "center",
            background: fill("Fill"),
            ...box.regular,
          },
          when: [...box.entries, ...states],
          parts: mark.parts,
        },
        text("content", "content"),
        text("label", "label"),
      ],
    },
  };
}

function checkbox(facts) {
  const dash = facts.probe("checkbox-regular-mixed", "mark");
  return choiceLook(facts, "checkbox", "check", {
    open: [{ if: ["checked"], what: "The check mark, a symbol AppKit draws, of which the table has no copy" }],
    parts: [
      {
        name: "dash",
        source: "measured",
        only: ["mixed"],
        style: { width: dash.width, height: dash.height, background: "$onAccent" },
      },
    ],
  });
}

function radio(facts) {
  const dot = facts.probe("radio-button-regular-checked", "mark");
  return choiceLook(facts, "radio-button", "radio", {
    open: [],
    parts: [
      {
        name: "dot",
        source: "measured",
        only: ["checked"],
        style: { square: dot.width, borderRadius: dot.width / 2, background: "$onAccent" },
      },
    ],
  });
}

/// The track is a capsule: its top edge leaves the corner where a circle of half its
/// height does, which the host's `edgeStart` probe records.
function toggle(facts) {
  const id = (size, ...states) => ["switch", size, ...states].join("-");
  const track = sized((size) => {
    const frame = facts.frame(id(size));
    return { width: frame.width, height: frame.height, borderRadius: frame.height / 2 };
  });
  const knob = sized((size) => {
    const found = facts.probe(id(size), "knob");
    const width = facts.frame(id(size)).width;
    return {
      top: found.y,
      left: found.x,
      width: found.width,
      height: found.height,
      borderRadius: found.height / 2,
      checkedLeft: width - found.x - found.width,
    };
  });
  const knobStyle = (style) => Object.fromEntries(Object.entries(style).filter(([key]) => key !== "checkedLeft"));
  const fill = (token, name, ...states) => facts.color(token, id("regular", ...states), name);
  return {
    source: "switch",
    plain: plain([...track.entries, ...knob.entries]),
    open: [INACTIVE, { what: "The shadow and rim of the knob" }],
    root: {
      name: "track",
      source: "measured",
      style: { position: "relative", background: fill("switchOff", "trackEnd"), ...track.regular },
      when: [
        ...track.entries,
        { if: ["checked"], style: { background: fill("switchOn", "trackStart", "checked") } },
        { if: ["disabled"], style: { background: fill("switchOffDisabled", "trackEnd", "disabled") } },
        {
          if: ["checked", "disabled"],
          style: { background: fill("switchOnDisabled", "trackStart", "checked", "disabled") },
        },
      ],
      parts: [
        {
          name: "knob",
          source: "measured",
          style: { position: "absolute", background: facts.color("switchKnob", id("regular"), "knob", "color"), ...knobStyle(knob.regular) },
          when: [
            ...knob.entries.map((entry) => ({ if: entry.if, style: knobStyle(entry.style) })),
            { if: ["checked"], style: { left: knob.regular.checkedLeft } },
            ...knob.entries.map((entry) => ({
              if: [...entry.if, "checked"],
              style: { left: entry.style.checkedLeft ?? knob.regular.checkedLeft },
            })),
          ],
        },
      ],
    },
  };
}

/// The bar under the knob, the filled part up to the knob's center, and the knob at the
/// value. `knobRect` and `barRect` are AppKit's.
function slider(facts) {
  const id = (size, ...states) => ["slider", size, ...states].join("-");
  const parts = (size) => facts.case(id(size)).parts;
  const bar = sized((size) => {
    const { barRect } = parts(size);
    return { top: barRect.y, height: barRect.height, borderRadius: barRect.height / 2 };
  });
  const knob = sized((size) => {
    const { knobRect } = parts(size);
    return { top: knobRect.y, width: knobRect.width, height: knobRect.height, borderRadius: knobRect.height / 2 };
  });
  const root = sized((size) => ({ height: facts.frame(id(size)).height }));
  const width = parts("regular").knobRect.width;
  const along = (plus) => ({ times: "value", percent: 100, dp: -width, plus });
  const color = (token, name) => facts.color(token, id("regular"), name);
  return {
    source: "slider",
    defaults: { minimum: 0, maximum: 1, value: 0 },
    plain: plain([...bar.entries, ...knob.entries, ...root.entries]),
    open: [INACTIVE, { what: "The shadow of the knob" }],
    root: {
      name: "track",
      style: { position: "relative", width: "fill", ...root.regular },
      when: root.entries,
      parts: [
        {
          name: "bar",
          source: "measured",
          style: { position: "absolute", left: 0, right: 0, background: color("sliderRest", "rest"), ...bar.regular },
          when: bar.entries,
        },
        {
          name: "filled",
          source: "measured",
          style: { position: "absolute", left: 0, width: along(width / 2), background: color("sliderFilled", "filled"), ...bar.regular },
          when: bar.entries,
        },
        {
          name: "knob",
          source: "measured",
          style: { position: "absolute", left: along(0), background: facts.color("sliderKnob", id("regular"), "knob", "color"), ...knob.regular },
          when: knob.entries,
        },
      ],
    },
  };
}

/// A determinate bar: the track, and the filled part as long as the value.
function progress(facts) {
  const id = (size) => ["progress-bar", size].join("-");
  const track = sized((size) => {
    const ink = facts.case(id(size)).scenes.light.ink;
    return { top: ink.y, height: ink.height, borderRadius: facts.probe(id(size), "corner") };
  });
  const root = sized((size) => ({ height: facts.frame(id(size)).height }));
  const color = (token, name) => facts.color(token, id("regular"), name);
  return {
    source: "progress",
    defaults: { minimum: 0, maximum: 100, value: 0 },
    plain: plain([...track.entries, ...root.entries]),
    open: [INACTIVE],
    root: {
      name: "root",
      style: { position: "relative", width: "fill", ...root.regular },
      when: root.entries,
      parts: [
        {
          name: "track",
          source: "measured",
          style: { position: "absolute", left: 0, right: 0, background: color("progressRest", "rest"), ...track.regular },
          when: track.entries,
        },
        {
          name: "filled",
          source: "measured",
          style: {
            position: "absolute",
            left: 0,
            width: { times: "value", percent: 100 },
            background: color("progressFilled", "filled"),
            ...track.regular,
          },
          when: track.entries,
        },
      ],
    },
  };
}

/// The radius of a circle whose edge, half a point inside its top, lies `inset` points
/// from where the circle's box begins: r − √(r − ¼) = inset.
function radiusAt(inset) {
  let radius = inset;
  for (let step = 0; step < 50; step++) radius = inset + Math.sqrt(Math.max(0, radius - 0.25));
  return round(radius);
}

/// A bezeled field. Its 1-point border lies outside the frame, as a spread shadow does.
function field(facts, kind = "text-field") {
  const id = (size, ...states) => [kind, size, ...states].join("-");
  const { regular, entries } = sized((size) => {
    const cell = facts.cell(id(size));
    return { height: facts.frame(id(size)).height, paddingX: cell.titleRect.x, fontSize: cell.font.pointSize };
  });
  // The border starts one point outside the frame; the field's own corner is one less.
  const corner = radiusAt(facts.probe(id("regular"), "edgeStart") + 1) - 1;
  return {
    source: "field",
    plain: plain(entries),
    open: [{ if: ["focused"], what: "The focus ring and the text cursor" }],
    root: {
      name: "field",
      source: "measured",
      style: {
        alignItems: "center",
        width: "fill",
        color: "$text",
        background: "$textBackground",
        borderRadius: corner,
        boxShadow: `0px 0px 0px 1px ${facts.color("fieldBorder", id("regular"), "border")}`,
        ...regular,
      },
      when: [...entries, { if: ["disabled"], style: { color: "$disabledControlText" } }],
      parts: [
        text("text", "text"),
        { name: "placeholder", style: { whiteSpace: "nowrap", color: "$placeholderText" }, slot: "placeholder" },
        text("content", "content"),
      ],
    },
  };
}

/// A label: text with AppKit's two-point inset on each side.
function label(facts) {
  const id = (size) => ["text-label", size].join("-");
  const { regular, entries } = sized((size) => ({
    paddingX: facts.case(id(size)).geometry.alignmentRectInsets.left,
    fontSize: facts.cell(id(size)).font.pointSize,
  }));
  return {
    source: "field",
    plain: plain(entries),
    root: {
      name: "text",
      style: { color: "$label", ...regular },
      when: [...entries, { if: ["disabled"], style: { color: "$disabledControlText" } }],
      parts: [text("text", "text"), text("content", "content")],
    },
  };
}

/// A separator box: one line in the separator color, inside its alignment insets.
function divider(facts) {
  const line = facts.probe("divider", "line");
  const frame = facts.frame("divider");
  return {
    source: "box",
    root: {
      name: "divider",
      style: { width: "fill", height: frame.height },
      parts: [
        {
          name: "line",
          source: "measured",
          style: { position: "absolute", left: 0, right: 0, top: line.y, height: line.height, background: "$separator" },
        },
      ],
    },
  };
}

/// A pop-up button: the push button's bezel, with room for the arrows after the title.
function popup(facts) {
  const { regular, entries, id } = bezel(facts, "drop-down-list");
  const end = (size) => {
    const cell = facts.cell(id(size));
    return round(cell.cellSize.width - cell.titleRect.x - cell.titleRect.width);
  };
  const ends = sized((size) => ({ paddingStart: facts.cell(id(size)).titleRect.x, paddingEnd: end(size) }));
  const strip = ({ paddingX, ...rest }) => rest;
  return {
    source: "popup",
    plain: plain([...entries, ...ends.entries]),
    open: [INACTIVE, { what: "The up and down arrows, a symbol AppKit draws, of which the table has no copy" }],
    root: {
      name: "bezel",
      source: "measured",
      style: {
        alignItems: "center",
        color: "$controlText",
        background: "$buttonFill",
        ...strip(regular),
        ...ends.regular,
      },
      when: [
        ...entries.map((entry) => ({ if: entry.if, style: strip(entry.style) })),
        ...ends.entries,
        { if: ["pressed"], style: { background: "$buttonPressed" } },
        { if: ["disabled"], style: { background: "$buttonDisabled", color: "$disabledControlText" } },
      ],
      parts: [text("content", "content"), text("label", "label")],
    },
  };
}

/// A table row: AppKit fills a selected row with the selected content color.
function row(facts) {
  const frame = facts.frame("list-row");
  return {
    source: "row",
    open: [INACTIVE],
    root: {
      name: "row",
      style: { alignItems: "center", width: "fill", minHeight: frame.height, color: "$label" },
      when: [{ if: ["selected"], style: { background: "$selectedContent" } }],
      parts: [text("content", "content")],
    },
  };
}

function window() {
  return {
    source: "window",
    open: [{ what: "The title bar, its buttons and the window shadow" }],
    root: {
      name: "window",
      style: { direction: "column", background: "$window", color: "$label" },
      parts: [{ name: "content", style: { direction: "column" }, slot: "content" }],
    },
  };
}

export const CONTROLS = {
  button,
  checkbox,
  divider,
  "drop-down-list": popup,
  "list-row": row,
  "progress-bar": progress,
  "radio-button": radio,
  slider,
  switch: toggle,
  "text-field": (facts) => field(facts),
  "text-label": label,
  window,
};
