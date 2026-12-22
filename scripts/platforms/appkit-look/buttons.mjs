// Buttons: a flat bezel around a title.
import { round, sized } from "./facts.mjs";
import { inactiveTitle, plain, text, without } from "./shared.mjs";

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

export function button(facts) {
  const { regular, entries, id } = bezel(facts, "button");
  const fill = (token, one, name = "fill") => facts.color(token, one, name);
  return {
    source: "button",
    plain: plain(entries),
    open: [inactiveTitle("variant:default")],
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
        // An inactive window draws the default button with the push button's bezel.
        {
          if: ["variant:default", "inactive"],
          style: { borderRadius: facts.probe("button.default-regular", "corner", "light-inactive") },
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

/// A pop-up button: the push button's bezel, with room for the arrows after the title.
export function popup(facts, kind = "drop-down-list") {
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
    open: [{ what: "The up and down arrows, a symbol AppKit draws, of which the table has no copy" }],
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


/// A push button that stays on: AppKit fills it like the default button while it is on.
export function toggleButton(facts) {
  const { regular, entries, id } = bezel(facts, "toggle-button");
  return {
    source: "button",
    plain: plain(entries),
    open: [inactiveTitle("checked")],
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
      ],
      parts: [text("content", "content"), text("label", "label")],
    },
  };
}

/// A pull-down button draws like a pop-up button with its menu's first item as title.
export function pullDown(facts) {
  const look = popup(facts, "menu-button");
  look.open = [{ what: "The down arrow, a symbol AppKit draws, of which the table has no copy" }];
  return look;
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
    open: [{ what: "The up and down arrows, symbols AppKit draws, of which the table has no copy" }],
    root: {
      name: "bezel",
      source: "measured",
      style: { background: "$buttonFill", ...regular },
      when: [...entries, { if: ["disabled"], style: { background: "$buttonDisabled" } }],
    },
  };
}
