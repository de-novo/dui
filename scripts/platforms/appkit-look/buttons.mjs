// Buttons: a flat bezel around a title.
import { round, sized } from "./facts.mjs";
import { plain, text, without } from "./shared.mjs";
import { DRAWN, markParts } from "./marks.mjs";
import { chevron, question } from "../shapes.mjs";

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
export function shapeRadius(facts, id) {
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

/// Bezels that draw a box inside their frame: an outline around a fill, read from the
/// picture's edges. A fill that is the window's own color is not drawn.
const OUTLINED = ["toolbar", "small-square"];

/// The corner of an outlined bezel, read from its fill in its own and its pressed picture:
/// a bezel whose own fill is the window's shows its corner only once pressed. A light
/// outline next to the fill leaves pixels half covered, so the smaller corner is the one to
/// trust.
function outlineRadius(facts, id) {
  const seen = [id(), id("pressed")].flatMap((one) =>
    ["light", "dark"].map((scheme) => facts.case(one).scenes[scheme].measured.corner),
  );
  return round(Math.min(...seen.filter((value) => value !== undefined)));
}

/// The box an outlined bezel draws, as one part: its inset from the frame on each side,
/// outline and fill in each state, and corner in each size.
function outlinedVariant(facts, name) {
  const window = facts.colors.windowBackgroundColor;
  const id = (size, ...states) => [`button.${name}`, size, ...states].join("-");
  const variant = `variant:${name}`;
  const edge = (side, size = "regular") => facts.probe(id(size), `${side}Edge`);
  const { regular, entries } = sized((size) => ({
    left: edge("left", size).inset,
    top: edge("top", size).inset,
    right: edge("right", size).inset,
    bottom: edge("bottom", size).inset,
    borderRadius: outlineRadius(facts, (...states) => id(size, ...states)),
  }));
  const token = camel(name);
  // A state whose outline or fill shows as in the plain picture keeps the plain token.
  const seen = (one, name, field) =>
    ["light", "dark", "light-inactive", "dark-inactive"]
      .map((scheme) => {
        const value = facts.probe(one, name, scheme);
        return field ? value[field] : value;
      })
      .join();
  const paint = (suffix, ...states) => {
    const one = id("regular", ...states);
    const changed = (probe, field) => !states.length || seen(one, probe, field) !== seen(id("regular"), probe, field);
    const own = (scheme) => facts.probe(one, "fill", scheme);
    const style = states.length ? {} : { borderWidth: edge("left").width, borderStyle: "solid" };
    if ((own("light") !== window.light || own("dark") !== window.dark) && changed("fill")) {
      style.background = facts.color(`${token}${suffix}Fill`, one, "fill");
    }
    // An outline in the fill's own color, as a pressed toolbar bezel draws, is the fill.
    if (changed("leftEdge", "color")) {
      style.borderColor =
        style.background && seen(one, "leftEdge", "color") === seen(one, "fill")
          ? style.background
          : facts.color(`${token}${suffix}Edge`, one, "leftEdge", "color");
    }
    return style;
  };
  const states = [
    ["Pressed", "pressed"],
    ["Disabled", "disabled"],
  ].filter(([, state]) => facts.cases[id("regular", state)]);
  return {
    root: { if: [variant], style: { background: "#00000000" } },
    part: {
      name: "outline",
      source: "measured",
      only: [variant],
      style: { position: "absolute", ...regular, ...paint("") },
      when: [
        ...entries,
        ...states
          .map(([suffix, state]) => ({ if: [state], style: paint(suffix, state) }))
          .filter((entry) => Object.keys(entry.style).length),
      ],
    },
  };
}

/// The question mark of a help button, from its box and the runs of ink down its middle.
function helpMark(facts) {
  const id = (size, ...states) => ["button.help", size, ...states].join("-");
  return markParts(facts, {
    name: "help-mark",
    id,
    probe: "symbol",
    draw: (mark, size) => question(mark, facts.probe(id(size), "symbolRuns"), "drawn"),
    style: { color: facts.color("helpMark", id("regular"), "symbol", "color") },
    conditions: ["variant:help"],
    when: [
      { if: ["disabled"], style: { color: facts.color("helpMarkDisabled", id("regular", "disabled"), "symbol", "color") } },
    ],
  });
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
  const outlined = OUTLINED.map((name) => outlinedVariant(facts, name));
  return {
    source: "button",
    plain: plain(entries),
    open: [
      ...["pressed", "disabled"].map((state) => ({ if: ["variant:destructive", state], what: `The ${state} look of a destructive button of an alert` })),
      DRAWN("The help button's question mark"),
      DRAWN("The push-disclosure chevron"),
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
        // Only an alert tints it: in a window AppKit draws it like any other button.
        {
          if: ["variant:destructive"],
          style: {
            background: fill("destructiveFill", "alert-dialog-swiftui-destructive", "action"),
            color: facts.color("destructiveText", "alert-dialog-swiftui-destructive", "actionInk", "color"),
          },
        },
        ...defaultCorners.entries.map((entry) => ({ if: ["variant:default", ...entry.if], style: entry.style })),
        // An inactive window draws the default button with the push button's bezel and title.
        {
          if: ["variant:default", "inactive"],
          style: { borderRadius: facts.probe("button.default-regular", "corner", "light-inactive"), color: "$controlText" },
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
        ...outlined.map((one) => one.root),
      ],
      parts: [
        ...outlined.map((one) => one.part),
        text("content", "content"),
        text("label", "label"),
        ...disclosure(facts),
        ...helpMark(facts),
      ],
    },
  };
}

/// Chevrons that AppKit draws in a bezel, in the color of its arrows: `marks` names each
/// probe with the direction of its chevron. A control whose arrows dim otherwise in an
/// inactive window names its own `token`.
function arrows(facts, kind, marks, token = "arrow") {
  const id = (size, ...states) => [kind, size, ...states].join("-");
  const [first] = Object.keys(marks);
  const color = facts.color(token, id("regular"), first, "color");
  const disabled = facts.color(`${token}Disabled`, id("regular", "disabled"), first, "color");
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
    open: [{ if: ["checked", "disabled"], what: "The color of the title, which AppKit dims on the accent" }],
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
        { if: ["checked", "inactive"], style: { color: "$controlText" } },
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

/// A stepper: one bezel that holds both arrows, its corner from the filled shape, which a
/// title does not cover.
export function stepper(facts) {
  const id = (size) => ["stepper", size].join("-");
  const { regular, entries } = sized((size) => ({
    width: facts.frame(id(size)).width,
    height: facts.frame(id(size)).height,
    borderRadius: shapeRadius(facts, id(size)),
  }));
  // The line between the arrows, read just above the bezel's middle.
  const line = sized((size) => {
    const { x, y, width, height } = facts.probe(id(size), "middle");
    return { left: x, top: y, width, height };
  });
  const divider = {
    name: "divider",
    source: "measured",
    style: { position: "absolute", background: facts.color("stepperDivider", id("regular"), "middle", "color"), ...line.regular },
    when: [
      ...line.entries,
      { if: ["disabled"], style: { background: facts.color("stepperDividerDisabled", "stepper-regular-disabled", "middle", "color") } },
    ],
  };
  return {
    source: "stepper",
    plain: plain([...entries, ...line.entries]),
    open: [DRAWN("The arrow")],
    root: {
      name: "bezel",
      source: "measured",
      style: { position: "relative", background: "$buttonFill", ...regular },
      when: [...entries, { if: ["disabled"], style: { background: "$buttonDisabled" } }],
      parts: [divider, ...arrows(facts, "stepper", { upArrow: "up", downArrow: "down" }, "stepperArrow")],
    },
  };
}
