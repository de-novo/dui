// Buttons: a flat bezel around a title.
import { round, sized } from "./facts.mjs";
import { inactiveTitle, plain, text, without } from "./shared.mjs";
import { DRAWN, markParts } from "./marks.mjs";
import { chevron } from "../shapes.mjs";

/// A push button and the bezels that draw like it: a flat fill around a centered title.
export function bezel(facts, kind, prefix = kind) {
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

/// Bezels drawn as one filled shape, which the host measured whole.
const FILLED = ["circular", "help", "push-disclosure", "badge"];

const camel = (name) => name.replace(/-([a-z])/g, (_, letter) => letter.toUpperCase());

/// The corner of a filled shape from the area it covers: a rounded rect of w × h with radius
/// r leaves (4 − π)r² of its box uncovered. A title lighter than the window also leaves
/// pixels uncovered, so the scheme that gives the smaller corner is the one to trust.
function shapeRadius(facts, id) {
  const radius = (scheme) => {
    const box = facts.probe(id, "shape", scheme);
    return Math.sqrt(Math.max(0, (box.width * box.height - box.area) / (4 - Math.PI)));
  };
  return round(Math.min(radius("light"), radius("dark")));
}

/// The `when` entries of one filled bezel variant: its size, corner and fills in each size
/// and state the host measured.
function filledVariant(facts, name) {
  const id = (size, ...states) => [`button.${name}`, size, ...states].join("-");
  const variant = `variant:${name}`;
  const titled = Boolean(facts.case(id("regular")).texts?.title);
  const { regular, entries } = sized((size) => {
    const frame = facts.frame(id(size));
    const cell = facts.cell(id(size));
    const room = titled
      ? { paddingX: round((cell.cellSize.width - cell.titleRect.width) / 2), fontSize: cell.font.pointSize }
      : { width: frame.width, paddingX: 0 };
    return { height: frame.height, ...room, borderRadius: shapeRadius(facts, id(size)) };
  });
  const fill = (suffix, ...states) => facts.color(`${camel(name)}${suffix}`, id("regular", ...states), "fill");
  const states = [
    ["Pressed", "pressed"],
    ["Disabled", "disabled"],
  ].filter(([, state]) => facts.cases[id("regular", state)]);
  return [
    { if: [variant], style: { ...regular, background: fill("Fill") } },
    ...entries.map((entry) => ({ if: [variant, ...entry.if], style: entry.style })),
    ...states.map(([suffix, state]) => ({ if: [variant, state], style: { background: fill(suffix, state) } })),
  ];
}

/// The chevron of a push-disclosure button: down, and up once expanded.
function disclosure(facts) {
  const id = (size, ...states) => ["button.push-disclosure", size, ...states].join("-");
  const color = facts.color("disclosureArrow", id("regular"), "symbol", "color");
  const disabled = facts.color("disclosureArrowDisabled", id("regular", "disabled"), "symbol", "color");
  const when = [{ if: ["disabled"], style: { color: disabled } }];
  return [
    ...markParts(facts, {
      name: "disclosure-down",
      id,
      probe: "symbol",
      draw: (mark) => chevron(mark, "down", "drawn"),
      style: { color },
      conditions: ["variant:push-disclosure", "!expanded"],
      when,
    }),
    ...markParts(facts, {
      name: "disclosure-up",
      id: (size) => id(size, "expanded"),
      probe: "symbol",
      draw: (mark) => chevron(mark, "up", "drawn"),
      style: { color },
      conditions: ["variant:push-disclosure", "expanded"],
      when,
    }),
  ];
}

export function button(facts) {
  const { regular, entries, id } = bezel(facts, "button");
  const fill = (token, one, name = "fill") => facts.color(token, one, name);
  const corner = (scheme) => (size) => ({ borderRadius: facts.probe(`button.default-${size}`, "corner", scheme) });
  const defaultCorners = sized(corner("light"));
  const inactiveCorners = sized(corner("light-inactive"));
  return {
    source: "button",
    plain: plain(entries),
    open: [
      inactiveTitle("variant:default"),
      { if: ["variant:help"], what: "The question mark, a symbol AppKit draws" },
      DRAWN("The push-disclosure chevron"),
      {
        if: ["variant:toolbar|small-square"],
        what: "The 1-point outline these bezels draw; they show the push button's fill",
      },
    ],
    root: {
      name: "bezel",
      source: "measured",
      style: {
        position: "relative",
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
        ...defaultCorners.entries.map((entry) => ({ if: ["variant:default", ...entry.if], style: entry.style })),
        // An inactive window draws the default button with the push button's bezel.
        {
          if: ["variant:default", "inactive"],
          style: { borderRadius: facts.probe("button.default-regular", "corner", "light-inactive") },
        },
        ...inactiveCorners.entries.map((entry) => ({
          if: ["variant:default", "inactive", ...entry.if],
          style: entry.style,
        })),
        {
          if: ["variant:default", "pressed"],
          style: { background: fill("defaultPressed", "button.default-regular-pressed") },
        },
        {
          if: ["variant:default", "disabled"],
          style: { background: "$buttonDisabled", color: "$disabledControlText" },
        },
        ...FILLED.flatMap((name) => filledVariant(facts, name)),
      ],
      parts: [text("content", "content"), text("label", "label"), ...disclosure(facts)],
    },
  };
}

/// Chevrons that AppKit draws in a bezel, in the color of its arrows: `marks` names each
/// probe with the direction of its chevron.
function arrows(facts, kind, marks) {
  const id = (size, ...states) => [kind, size, ...states].join("-");
  const [first] = Object.keys(marks);
  const color = facts.color("arrow", id("regular"), first, "color");
  const disabled = facts.color("arrowDisabled", id("regular", "disabled"), first, "color");
  return Object.entries(marks).flatMap(([probe, direction]) =>
    markParts(facts, {
      name: `${kind}-${probe}`,
      id,
      probe,
      draw: (mark) => chevron(mark, direction, "drawn"),
      style: { color },
      when: [{ if: ["disabled"], style: { color: disabled } }],
    }),
  );
}

/// A pop-up button: the push button's bezel, with room for the arrows after the title.
export function popup(facts, kind = "drop-down-list", marks = { upArrow: "up", downArrow: "down" }) {
  const { regular, entries, id } = bezel(facts, kind);
  const end = (size) => {
    const cell = facts.cell(id(size));
    return round(cell.cellSize.width - cell.titleRect.x - cell.titleRect.width);
  };
  const ends = sized((size) => ({ paddingStart: facts.cell(id(size)).titleRect.x, paddingEnd: end(size) }));
  const strip = (style) => without(style, "paddingX");
  return {
    source: "popup",
    plain: plain([...entries, ...ends.entries]),
    open: [DRAWN("The arrow")],
    root: {
      name: "bezel",
      source: "measured",
      style: {
        position: "relative",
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
      parts: [text("content", "content"), text("label", "label"), ...arrows(facts, kind, marks)],
    },
  };
}


/// A push button that stays on: AppKit fills it like the default button while it is on.
export function toggleButton(facts) {
  const { regular, entries, id } = bezel(facts, "toggle-button");
  return {
    source: "button",
    plain: plain(entries),
    open: [inactiveTitle("checked"), { if: ["checked", "disabled"], what: "The color of the title, which AppKit dims on the accent" }],
    root: {
      name: "bezel",
      source: "measured",
      style: { alignItems: "center", justifyContent: "center", color: "$controlText", background: "$buttonFill", ...regular },
      when: [
        ...entries,
        {
          if: ["checked"],
          style: { background: facts.color("toggleOn", id("regular", "checked"), "fill"), color: "$onAccent" },
        },
        { if: ["disabled"], style: { background: "$buttonDisabled", color: "$disabledControlText" } },
        // A checked button stays on the accent when disabled, paler.
        {
          if: ["checked", "disabled"],
          style: { background: facts.color("toggleOnDisabled", id("regular", "checked", "disabled"), "fill") },
        },
      ],
      parts: [text("content", "content"), text("label", "label")],
    },
  };
}

/// A pull-down button draws like a pop-up button with its menu's first item as title.
export function pullDown(facts) {
  return popup(facts, "menu-button", { arrow: "down" });
}

/// A stepper: one bezel that holds both arrows.
export function stepper(facts) {
  const id = (size) => ["stepper", size].join("-");
  const { regular, entries } = sized((size) => ({
    width: facts.frame(id(size)).width,
    height: facts.frame(id(size)).height,
    borderRadius: facts.probe(id(size), "corner"),
  }));
  return {
    source: "stepper",
    plain: plain(entries),
    open: [DRAWN("The arrow")],
    root: {
      name: "bezel",
      source: "measured",
      style: { position: "relative", background: "$buttonFill", ...regular },
      when: [...entries, { if: ["disabled"], style: { background: "$buttonDisabled" } }],
      parts: arrows(facts, "stepper", { upArrow: "up", downArrow: "down" }),
    },
  };
}
