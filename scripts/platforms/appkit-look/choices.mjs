// Checkboxes, radio buttons and switches.
import { round, sized } from "./facts.mjs";
import { DRAWN, markParts } from "./marks.mjs";
import { layerShadows, shadowsOf } from "./paint.mjs";
import { check } from "../shapes.mjs";
import { plain, text, without } from "./shared.mjs";
import { checkboxRoom, gapOf } from "./swiftui-choices.mjs";
import { cardSwitch } from "./swiftui-forms.mjs";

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
  // A larger control is higher than its title, which stands in the middle.
  const title = sized((size) => ({ marginTop: facts.cell(id(size)).titleRect.y }));
  const fill = (name, ...states) => facts.color(token + name, id("regular", ...states), "fill");
  const states = [
    { if: ["checked"], style: { background: fill("On", "checked") } },
    // Only a checkbox has a mixed state.
    ...(facts.cases[id("regular", "mixed")] ? [{ if: ["mixed"], style: { background: fill("On", "mixed") } }] : []),
    { if: ["pressed"], style: { background: fill("Pressed", "pressed") } },
    { if: ["disabled"], style: { background: fill("Disabled", "disabled") } },
    { if: ["checked", "disabled"], style: { background: fill("OnDisabled", "checked", "disabled") } },
  ];
  return { id, box, row, title, fill, states };
}

function choiceLook(facts, kind, token, mark) {
  const { box, row, title, fill, states } = choice(facts, kind, token);
  const hosted = kind === "checkbox" ? checkboxRoom(facts, (size) => facts.cell(`checkbox-${size}`).imageRect.width) : { row: [], box: [] };
  return {
    source: kind === "checkbox" ? "checkbox" : "radio",
    plain: plain([...box.entries, ...row.entries]),
    open: [...mark.open],
    root: {
      name: "root",
      style: { alignItems: "start", color: "$controlText", ...row.regular },
      when: [...row.entries, ...hosted.row, { if: ["disabled"], style: { color: "$disabledControlText" } }],
      parts: [
        {
          name: "box",
          source: "measured",
          style: {
            position: "relative",
            alignItems: "center",
            justifyContent: "center",
            background: fill("Fill"),
            ...box.regular,
          },
          when: [...box.entries, ...hosted.box, ...states],
          parts: mark.parts,
        },
        { name: "title", style: title.regular, when: title.entries, parts: [text("content", "content"), text("label", "label")] },
      ],
    },
  };
}

export function checkbox(facts) {
  const dash = sized((size) => {
    const { width, height } = facts.probe(`checkbox-${size}-mixed`, "mark");
    return { width, height, borderRadius: height / 2 };
  });
  return choiceLook(facts, "checkbox", "check", {
    open: [{ if: ["checked"], ...DRAWN("The check") }],
    parts: [
      ...markParts(facts, {
        name: "check",
        id: (size) => `checkbox-${size}-checked`,
        probe: "check",
        draw: (mark) => check(mark, "drawn"),
        origin: (size) => facts.cell(`checkbox-${size}-checked`).imageRect,
        conditions: ["checked", "!mixed"],
        style: { color: facts.color("checkTick", "checkbox-regular-checked", "check", "color") },
        when: [
          {
            if: ["disabled"],
            style: { color: facts.color("checkTickDisabled", "checkbox-regular-checked-disabled", "check", "color") },
          },
        ],
      }),
      {
        name: "dash",
        source: "measured",
        only: ["mixed"],
        style: {
          ...dash.regular,
          background: facts.color("checkMark", "checkbox-regular-mixed", "mark", "color"),
        },
        when: dash.entries,
      },
    ],
  });
}

export function radio(facts) {
  const dot = facts.probe("radio-button-regular-checked", "mark");
  return choiceLook(facts, "radio-button", "radio", {
    open: [],
    parts: [
      {
        name: "dot",
        source: "measured",
        only: ["checked"],
        style: {
          square: dot.width,
          borderRadius: round(dot.width / 2),
          background: facts.color("radioMark", "radio-button-regular-checked", "mark", "color"),
        },
        when: [
          {
            if: ["disabled"],
            style: {
              background: facts.color("radioMarkDisabled", "radio-button-regular-checked-disabled", "mark", "color"),
            },
          },
        ],
      },
    ],
  });
}

/// The white that a knob has in the dark, as see-through as its color over the track says.
function whiteOver(facts, id) {
  const { knob, trackStart } = facts.case(id).scenes.dark.measured;
  const [shown, under] = [knob.color, trackStart].map((color) => parseInt(color.slice(1, 3), 16));
  return `#ffffff${Math.round((255 * (shown - under)) / (255 - under)).toString(16)}`;
}

/// The track is a capsule: its top edge leaves the corner where a circle of half its
/// height does, which the host's `edgeStart` probe records.
function switchTrack(facts) {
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
      borderRadius: round(found.height / 2),
      checkedLeft: round(width - found.x - found.width),
    };
  });
  // In the dark the knob is a white through which the track shows, on or off, dimmed or tinted.
  facts.add("switchKnob", { light: "#ffffff", dark: whiteOver(facts, id("regular", "checked")), source: "measured" });
  const knobStyle = (style) => without(style, "checkedLeft");
  // In the dark AppKit draws the knob in one layer with its shadow, which then no layer names. That
  // layer is as much larger than the knob as the light shadow reaches, and the picture darkens by
  // the same tenth.
  const [cast] = shadowsOf(facts, id("regular"));
  const fill = (token, name, ...states) => facts.color(token, id("regular", ...states), name);
  return {
    sizes: plain([...track.entries, ...knob.entries]),
    part: {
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
          style: { position: "absolute", background: "$switchKnob", boxShadow: layerShadows(facts, "switchShadow", id("regular"), [cast, cast]), ...knobStyle(knob.regular) },
          when: [
            ...knob.entries.map((entry) => ({ if: entry.if, style: knobStyle(entry.style) })),
            {
              if: ["checked"],
              style: { left: knob.regular.checkedLeft },
            },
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

/// A switch, and before it the words that SwiftUI gives it: they keep their color when it is disabled.
export function toggle(facts) {
  const { sizes, part } = switchTrack(facts);
  const { row, track } = cardSwitch(facts);
  // The words and the gap after them are as large before a switch of any size.
  const gap = gapOf(facts, "switch-swiftui-regular-checked", "regular", part.style.width);
  return {
    source: "switch",
    plain: sizes,
    root: {
      name: "root",
      style: { alignItems: "center", color: "$controlText" },
      when: [{ if: ["slot:label|content"], style: { gap } }, row],
      parts: [text("content", "content"), text("label", "label"), { ...part, when: [...(part.when ?? []), track] }],
    },
  };
}

