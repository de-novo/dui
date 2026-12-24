// Buttons: a flat bezel around a title.
import { round, SIZES, sized } from "./facts.mjs";
import { castShadow, glassEdge, wordColor } from "./paint.mjs";
import { arrowless, capsule, hoverBorder, tinted } from "./button-options.mjs";
import { bordered, clearGlass, likeSystem, paleGlass, prominentGlass, swiftUIButtons } from "./swiftui-buttons.mjs";
import { SWIFTUI, toggleHeights } from "./swiftui-choices.mjs";
import { plain, text, without } from "./shared.mjs";
import { DRAWN, markParts, only } from "./marks.mjs";
import { chevron, question } from "../shapes.mjs";

/// The room of a bezel around its title: AppKit places a title on whole points, or above the
/// middle, and the rest of the room is on its other side.
function titleRoom(facts, id) {
  const [{ cellSize, titleRect: title }, { height }] = [facts.cell(id), facts.frame(id)];
  const below = height - 2 * title.y - title.height;
  // Some bezels keep room inside the box of the title, which is wider there than in a push button.
  const own = facts.cell(`button-${id.split("-").at(-1)}`).titleRect.width;
  const inside = Math.max(0, Math.floor((title.width - own) / 2));
  return { height, paddingX: round((cellSize.width - title.width) / 2) + inside, paddingTop: Math.max(0, -below), paddingBottom: Math.max(0, below) };
}

/// A push button and the bezels that draw like it: a flat fill around a centered title.
export function bezel(facts, kind, prefix = kind) {
  const id = (size, ...states) => [prefix, size, ...states].join("-");
  const { regular, entries } = sized((size) => ({
    ...titleRoom(facts, id(size)),
    borderRadius: facts.probe(id(size), "corner"),
    fontSize: facts.cell(id(size)).font.pointSize,
  }));
  return { regular, entries, id };
}

/// Bezels drawn as one filled shape, which the host measured whole.
const FILLED = ["circular", "help", "push-disclosure", "badge"];

/// AppKit draws the words of a badge in this font whatever font the button names: the room it
/// gives them fits no other, and stays the same in every size.
const BADGE_FONT = { fontSize: 11, fontWeight: 600 };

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
      ? { paddingX: round((cell.cellSize.width - cell.titleRect.width) / 2), ...BADGE_FONT }
      : { width: frame.width, paddingX: 0 };
    return { height: frame.height, ...room, borderRadius: shapeRadius(facts, id(size)) };
  });
  const fill = (suffix, ...states) => ({
    background: facts.color(`${camel(name)}${suffix}`, id("regular", ...states), "fill"),
    ...(titled ? { color: wordColor(facts, `${camel(name)}Text${suffix}`, id("regular", ...states)) } : {}),
  });
  // The words of a badge pale in an inactive window, where a system color gives them too.
  const idle = titled ? wordColor(facts, `${camel(name)}TextIdle`, id("regular"), "-inactive") : undefined;
  const states = [
    ["Pressed", "pressed"],
    ["Disabled", "disabled"],
  ].filter(([, state]) => facts.cases[id("regular", state)]);
  return [
    { if: [variant], style: { ...regular, ...fill("Fill") } },
    ...entries.map((entry) => ({ if: [variant, ...entry.if], style: entry.style })),
    ...states.map(([suffix, state]) => ({ if: [variant, state], style: fill(suffix, state) })),
    ...(idle ? [{ if: [variant, "inactive"], style: { color: idle } }] : []),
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
  const room = sized((size) => titleRoom(facts, id(size)));
  return {
    root: [
      { if: [variant], style: { ...room.regular, background: "#00000000", color: wordColor(facts, `${token}Text`, id("regular")) } },
      ...room.entries.map((entry) => ({ if: [variant, ...entry.if], style: entry.style })),
      ...states.map(([suffix, state]) => ({ if: [variant, state], style: { color: wordColor(facts, `${token}Text${suffix}`, id("regular", state)) } })),
    ],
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

/// The bezels that AppKit draws like a push button.
const PUSHED = "variant:push|flexible-push|accessory-bar|accessory-bar-action";

/// A button in the accent color: the default one, and the prominent one of SwiftUI.
const PROMINENT = "variant:default|bordered-prominent";

/// A button without a bezel: its title alone, in a color that the press deepens.
function bareVariant(facts) {
  const id = (size, ...states) => ["button.borderless", size, ...states].join("-");
  const variant = "variant:borderless";
  const { regular, entries } = sized((size) => titleRoom(facts, id(size)));
  const color = (suffix, ...states) => ({ color: likeSystem(facts, `borderless${suffix}`, wordColor(facts, `borderless${suffix}Seen`, id("regular", ...states))) });
  return [
    { if: [variant], style: { ...regular, borderRadius: 0, background: "#00000000", ...color("Text") } },
    ...entries.map((entry) => ({ if: [variant, ...entry.if], style: entry.style })),
    // SwiftUI keeps no room around the words.
    { if: [variant, "has:close"], style: { paddingX: 0 } },
    { if: [variant, "pressed"], style: color("TextPressed", "pressed") },
    { if: [variant, "disabled"], style: color("TextDisabled", "disabled") },
  ];
}

/// A glass button in a window without content behind it: a fill, the light along its edge and a
/// soft shadow, both of which an inactive window leaves out.
function glassVariant(facts) {
  const id = (size, ...states) => ["button.glass", size, ...states].join("-");
  const variant = "variant:glass|prominent-glass";
  const { regular, entries } = sized((size) => {
    const cell = facts.cell(id(size));
    return {
      height: facts.frame(id(size)).height,
      paddingX: round((cell.cellSize.width - cell.titleRect.width) / 2),
      // Pressed in an inactive window, the shape has no light or shadow around it.
      borderRadius: facts.probe(id(size, "pressed"), "corner", "dark-inactive"),
    };
  });
  const paint = (suffix, ...states) => {
    const color = (name, probe) => facts.color(`glassButton${name}${suffix}`, id("regular", ...states), probe);
    return { background: color("Fill", "fill"), color: color("Text", "wordColor"), boxShadow: castShadow(facts, id("wide-regular")), ...glassEdge(facts, `glassButton${suffix}`, id("regular", ...states), "fill", "rim") };
  };
  return [
    { if: [variant], style: { ...regular, ...paint("") } },
    ...entries.map((entry) => ({ if: [variant, ...entry.if], style: entry.style })),
    { if: ["variant:glass", "pressed"], style: paint("Pressed", "pressed") },
    prominentGlass(facts),
    { if: [variant, "disabled"], style: paint("Disabled", "disabled") },
    ...paleGlass(facts),
    ...clearGlass(facts),
    { if: [variant, "inactive"], style: { boxShadow: "none" } },
  ];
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

/// The bezels that keep room inside the box of the title.
const ROOMY = ["borderless", "toolbar", "small-square"];

/// Where a picture and a title stand in these bezels: the picture has no such room beside it.
function roomy(facts) {
  const inside = 2;
  return ROOMY.flatMap((variant) => {
    const { cellSize, imageRect: image, titleRect: title } = facts.cell(`button.${variant}-dimmed-disabled`);
    const own = titleRoom(facts, `button.${variant}-regular`).paddingX;
    const gaps = { start: image.x - own, end: cellSize.width - title.x - title.width + inside - own };
    const only = ["slot:icon", "slot:label|content", `variant:${variant}`];
    const room = sized((size) => {
      const { paddingX } = titleRoom(facts, `button.${variant}-${size}`);
      return { paddingStart: paddingX + gaps.start, paddingEnd: paddingX + gaps.end };
    });
    return [{ if: only, style: room.regular }, ...room.entries.map((entry) => ({ if: [...only, ...entry.if], style: entry.style }))];
  });
}

/// Beside a title the picture stands closer there, and in a toolbar button lower.
function closer(facts) {
  const [{ imageRect: image, titleRect: title }, { height }] = [facts.cell("button.toolbar-dimmed-disabled"), facts.frame("button.toolbar-dimmed-disabled")];
  const { paddingTop, paddingBottom } = titleRoom(facts, "button.toolbar-regular");
  const top = round(image.y - paddingTop - (height - paddingTop - paddingBottom - image.height) / 2);
  return [
    { if: ["slot:label|content", `variant:${ROOMY.join("|")}`], style: { marginEnd: title.x + 2 - image.x - image.width } },
    { if: ["slot:label|content", "variant:toolbar"], style: { top } },
  ];
}

/// How much of its picture a disabled button shows, whose color over the ground the host measured.
function paled(facts) {
  const left = (variant) => {
    const id = `button${variant ? `.${variant}` : ""}-dimmed-disabled`;
    const [ground, seen] = [variant ? "#ffffff" : facts.probe(id, "shape").color, facts.probe(id, "fill")].map((color) => Number.parseInt(color.slice(1, 3), 16));
    return Math.round(10 * (1 - seen / ground)) / 10;
  };
  return [
    { if: ["disabled"], style: { opacity: left() } },
    { if: ["disabled", `variant:${ROOMY.join("|")}`], style: { opacity: left(ROOMY[0]) } },
  ];
}

/// A picture and the title after it. In a wide button the picture stays at the start and the
/// title is centered in the room that is left. AppKit leaves the same gap in every size.
function pictured(facts) {
  const { imageRect, titleRect } = facts.cell("button-picture-regular");
  const gap = round(titleRect.x - imageRect.x - imageRect.width);
  // Beside a title AppKit places the picture by itself: in whole points across, where the button
  // is wider than what it holds, and down at the half points of the smallest size.
  const beside = "slot:label|content";
  const shift = (size) => {
    const name = `button-picture-${size}`;
    const [{ imageRect: image, cellSize }, { width, height }] = [facts.cell(name), facts.frame(name)];
    const { paddingTop, paddingBottom } = titleRoom(facts, name);
    return { top: round(image.y - paddingTop - (height - paddingTop - paddingBottom - image.height) / 2), left: round((width - cellSize.width) / 2) };
  };
  const shifted = SIZES.filter((size) => facts.cell(`button-picture-${size}`).imageRect.y % 1).map((size) => ({ if: [beside, only(size)], style: { ...shift(size), pixelSnapping: "none" } }));
  // Side by side in the middle of a wider button, each of them goes to its own whole point.
  const hugging = "has:hugging";
  const [close, { width }] = [facts.cell("button-hugging"), facts.frame("button-hugging")];
  const start = (width - close.imageRect.width - gap - Math.ceil(close.titleRect.width)) / 2;
  const nudged = (rect, before) => ({ if: ["slot:icon", hugging], style: { left: round(rect.x - start - before), pixelSnapping: "none" } });
  const title = (slot) => ({ ...text(slot, slot), when: [{ if: ["slot:icon"], style: { textWidthRounding: "device-pixel" } }, { if: ["slot:icon", `!${hugging}`], style: { grow: 1, justifyContent: "center" } }, nudged(close.titleRect, close.imageRect.width + gap)] });
  return [
    { name: "icon", source: "measured", when: [{ if: [beside], style: { marginEnd: gap } }, ...shifted, nudged(close.imageRect, 0), ...closer(facts), ...paled(facts)], slot: "icon" },
    title("content"),
    title("label"),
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
        { if: [PUSHED], style: { background: "$buttonFill" } },
        ...entries,
        {
          if: ["disabled"],
          style: { background: fill("buttonDisabled", id("regular", "disabled")), color: "$disabledControlText" },
        },
        ...bordered(facts),
        { if: ["pressed"], style: { background: fill("buttonPressed", id("regular", "pressed")) } },
        {
          if: [PROMINENT],
          style: {
            background: fill("defaultFill", "button.default-regular"),
            color: "$accentInk",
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
        ...defaultCorners.entries.map((entry) => ({ if: [PROMINENT, ...entry.if], style: entry.style })),
        // An inactive window draws the default button with the push button's bezel and title.
        {
          if: [PROMINENT, "inactive"],
          style: { borderRadius: facts.probe("button.default-regular", "corner", "light-inactive"), color: "$controlText" },
        },
        ...inactiveCorners.entries.map((entry) => ({
          if: [PROMINENT, "inactive", ...entry.if],
          style: entry.style,
        })),
        {
          if: [PROMINENT, "pressed"],
          style: { background: fill("defaultPressed", "button.default-regular-pressed") },
        },
        {
          if: [PROMINENT, "disabled"],
          style: { background: "$buttonDisabled", color: "$disabledControlText" },
        },
        ...FILLED.flatMap((name) => filledVariant(facts, name)),
        ...outlined.flatMap((one) => one.root),
        ...bareVariant(facts),
        { if: ["variant:push|flexible-push|bordered-prominent", "size:mini"], style: { height: facts.frame("button.flexible-push-mini").height } },
        ...roomy(facts),
        ...swiftUIButtons(facts),
        ...glassVariant(facts),
        ...tinted(facts),
        ...capsule(facts),
        ...hoverBorder,
      ],
      parts: [
        ...outlined.map((one) => one.part),
        ...pictured(facts),
        ...disclosure(facts),
        ...helpMark(facts),
      ],
    },
  };
}

/// Chevrons that AppKit draws in a bezel, in the color of its arrows: `marks` names each
/// probe with the direction of its chevron. A control whose arrows dim otherwise in an
/// inactive window names its own `token`; `dims` holds, for each probe, the further conditions
/// that dim its chevron alone.
export function arrows(facts, kind, marks, token = "arrow", dims = {}, conditions = []) {
  const id = (size, ...states) => [kind, size, ...states].join("-");
  const [first] = Object.keys(marks);
  const color = facts.color(token, id("regular"), first, "color");
  const disabled = facts.color(`${token}Disabled`, id("regular", "disabled"), first, "color");
  return Object.entries(marks).flatMap(([probe, direction]) =>
    markParts(facts, {
      name: `${kind}-${probe}`,
      id,
      probe,
      atEnd: true,
      conditions,
      draw: (mark) => chevron(mark, direction, "drawn"),
      style: { color },
      when: [["disabled"], ...(dims[probe] ? [dims[probe]] : [])].map((conditions) => ({ if: conditions, style: { color: disabled } })),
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
  const bare = kind === "drop-down-list" ? arrowless(facts) : [];
  return {
    source: "popup",
    plain: plain([...entries, ...ends.entries]),
    open: [bare.length ? { if: ["!has:no-arrow"], ...DRAWN("The arrow") } : DRAWN("The arrow")],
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
        ...bare,
        { if: ["pressed"], style: { background: "$buttonPressed" } },
        { if: ["disabled"], style: { background: "$buttonDisabled", color: "$disabledControlText" } },
      ],
      parts: [text("content", "content"), text("label", "label"), ...arrows(facts, kind, marks, "arrow", {}, bare.length ? ["!has:no-arrow"] : [])],
    },
  };
}


/// A push button that stays on: AppKit fills it like the default button while it is on.
export function toggleButton(facts) {
  const { regular, entries, id } = bezel(facts, "toggle-button");
  return {
    source: "button",
    plain: plain(entries),
    root: {
      name: "bezel",
      source: "measured",
      style: { alignItems: "center", justifyContent: "center", color: "$controlText", background: "$buttonFill", ...regular },
      when: [
        ...entries,
        ...bordered(facts),
        ...toggleHeights(facts),
        { if: ["pressed"], style: { background: facts.color("buttonPressed", "toggle-button-checked-gray-pressed", "fill") } },
        {
          if: ["checked"],
          style: { background: facts.color("toggleOn", id("regular", "checked"), "fill"), color: likeSystem(facts, "toggleOnInk", "$onAccent") },
        },
        { if: ["checked", "inactive"], style: { color: "$controlText" } },
        // A checked button stays on the accent when disabled, paler.
        {
          if: ["checked", "disabled"],
          style: {
            background: facts.color("toggleOnDisabled", id("regular", "checked", "disabled"), "fill"),
            color: facts.color("toggleOnTextDisabled", id("regular", "checked", "disabled"), "wordColor"),
          },
        },
        // In SwiftUI its words are half as strong as on a chosen one.
        { if: [SWIFTUI, "checked", "disabled"], style: { color: facts.color("toggleOnInkDisabled", "toggle-button.swiftui-swiftui-regular-checked-disabled", "ink") } },
      ],
      parts: [text("content", "content"), text("label", "label")],
    },
  };
}

/// The menus of SwiftUI without a bezel: the words with a little room, and an arrow after them
/// unless the style shows none.
const BARE_MENUS = "variant:borderless|borderless-plain";
function bareMenu(facts, name) {
  const { regular, entries } = sized((size) => ({ height: facts.frame(`menu-button.${name}-swiftui-${size}`).height }));
  const shown = "menu-button.borderless-swiftui-regular";
  const words = facts.probe(shown, "words");
  const start = words.x - words.bearing;
  const width = facts.frame(shown).width - facts.frame("menu-button.borderless-plain-swiftui-regular").width;
  const paddingEnd = name === "borderless" ? start + width : start;
  const own = `variant:${name}`;
  return [
    { if: [own], style: { ...regular, borderRadius: 0, paddingStart: start, paddingEnd, background: "#00000000" } },
    ...entries.map((entry) => ({ if: [own, ...entry.if], style: entry.style })),
  ];
}

/// A pull-down button draws like a pop-up button with its menu's first item as title.
export function pullDown(facts) {
  const look = popup(facts, "menu-button", { arrow: "down" });
  const { root } = look;
  root.when.push(...["borderless", "borderless-plain"].flatMap((name) => bareMenu(facts, name)));
  root.parts = [
    ...root.parts.map((part) => (part.glyph ? { ...part, only: [`!${BARE_MENUS}`, ...part.only] } : part)),
    ...arrows(facts, "menu-button.borderless-swiftui", { arrow: "down" }, "menuArrow", {}, ["variant:borderless"]),
  ];
  return look;
}
