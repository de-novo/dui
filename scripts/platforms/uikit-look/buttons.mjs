// Buttons: UIButton.Configuration in its styles and sizes. The sizes, insets, font and corner
// come from the configuration; the fill, the light along the edge of glass and the title's color
// come from the host's pictures.
import { round } from "../look-facts.mjs";
import { chevron } from "../shapes.mjs";
import { groundWash, groundWords } from "./button-grounds.mts";
import { styledOpen, styledRows, toggleButton } from "./styled-buttons.mjs";
import { glassEdge, pair, placed, text, unmeasured } from "./shared.mjs";

const SIZES = ["mini", "small", "medium", "large"];
/// The configuration styles, the plain one first: a button that names no style is plain.
const STYLES = ["plain", "gray", "tinted", "filled", "bordered", "bordered-prominent", "glass", "prominent-glass"];
const STATES = ["", "disabled", "pressed"];

/// How far apart the host reads the light under a touched button.
const GLOW_STEP = 5;

const id = (style, size, state) => [`button.${style}-${size}`, state].filter(Boolean).join("-");
const camel = (name) => name.replace(/-([a-z])/g, (_, letter) => letter.toUpperCase());
const suffix = (state) => (state ? state[0].toUpperCase() + state.slice(1) : "");

/// The geometry of one size. A capsule's corner is half its height.
function geometry(facts, size) {
  const one = facts.case(id("filled", size));
  const glass = facts.case(id("glass", size));
  const inset = one.parts.contentInsets;
  return {
    box: {
      minHeight: one.geometry.frame.height,
      paddingTop: inset.top,
      paddingBottom: inset.bottom,
      paddingStart: inset.leading,
      paddingEnd: inset.trailing,
      fontSize: one.parts.font.pointSize,
      borderRadius: one.parts.cornerRadius,
    },
    capsule: glass.parts.cornerStyle === "capsule" ? glass.geometry.frame.height / 2 : null,
  };
}

/// Whether a color probe shows the window in both schemes: nothing is drawn there.
const bare = (facts, at) => {
  const window = facts.system.window;
  const fill = pair(facts, at, "fill");
  return fill.light === window.light && fill.dark === window.dark;
};

/// Whether the host saw the title in the pictures of an inactive window: a title that
/// differs from its fill by less than the mark limit is not seen.
const titleInactive = (facts, at) =>
  ["light-inactive", "dark-inactive"].every((scene) => facts.case(at).scenes[scene].measured.title);

/// The colors of one style in one state.
function paint(facts, style, state) {
  const at = id(style, "medium", state);
  const name = `${camel(style)}${suffix(state)}`;
  const out = {};
  if (!bare(facts, at)) out.background = facts.color(`${name}Fill`, at, "fill");
  const inactive = titleInactive(facts, at);
  out.color = facts.color(`${name}Title`, at, "title", "color", pair(facts, at, "fill"), { inactive });
  const edge = pair(facts, at, "edge");
  const fill = pair(facts, at, "fill");
  if (style.endsWith("glass")) return { ...out, ...glassEdge(facts, `${name}Light`, edge, fill) };
  if (edge.light !== fill.light || edge.dark !== fill.dark) {
    out.borderWidth = 1;
    out.borderStyle = "solid";
    out.borderColor = facts.color(`${name}Edge`, at, "edge");
  }
  return out;
}

/// The light a touch leaves under the title of a button that asks for it. It is white in both
/// schemes, so how strong it is at each distance from its middle is read over the dark window.
export function glow(facts) {
  const at = "button.touch-pressed";
  const window = parseInt(facts.system.window.dark.slice(1, 3), 16);
  const seen = (distance) => parseInt(facts.case(at).scenes.dark.measured[`glow.${distance}`].slice(1, 3), 16);
  const stop = (distance) => {
    const alpha = Math.round((255 * (seen(distance) - window)) / (255 - window));
    return { color: `#ffffff${alpha.toString(16).padStart(2, "0")}`, start: { value: distance, unit: "dp" } };
  };
  // It ends where the window is seen again.
  let radius = 0;
  while (seen(radius) !== window) radius += GLOW_STEP;
  const middle = { alignment: 0.5 };
  const length = { value: radius, unit: "dp" };
  const paint = {
    kind: "radialGradient", shape: "circle", extent: "farthestSide", radius: { x: length, y: length }, center: { x: middle, y: middle },
    stops: Array.from({ length: radius / GLOW_STEP + 1 }, (_, step) => stop(GLOW_STEP * step)),
  };
  return {
    name: "glow",
    only: ["has:glow", "pressed"],
    style: {
      position: "absolute", left: { percent: 50 }, top: { percent: 50 }, width: 2 * radius, height: 2 * radius, marginStart: -radius, marginTop: -radius,
      fillLayers: { kind: "fillLayers", layers: [{ paint }] },
    },
  };
}

/// The second line, under the title.
function subtitle(facts) {
  const [title, second] = facts.case("button.filled.subtitle-medium").parts.labels;
  const marginTop = round(second.frame.y - title.frame.y - title.frame.height);
  return text("subtitle", "subtitle", { fontSize: second.font.pointSize, lineHeight: second.frame.height, marginTop });
}

/// The arrows of a button that opens a list, at the end of its title: the button is wider by
/// their room, which starts where the title ends.
function indicator(facts) {
  const at = "button.filled.indicator-medium";
  const plain = facts.frame(id("filled", "medium"));
  const { box: insets } = geometry(facts, "medium");
  const box = { x: plain.width - insets.paddingEnd, y: insets.paddingTop };
  const arrow = (name, direction) => {
    const mark = facts.probe(at, name);
    return placed(facts, `button-${name}`, mark, chevron(mark, direction, "drawn"), box);
  };
  return {
    name: "indicator",
    only: ["has:indicator"],
    style: { position: "relative", width: round(facts.frame(at).width - plain.width), height: plain.height - insets.paddingTop - insets.paddingBottom },
    parts: [arrow("up", "up"), arrow("down", "down")],
  };
}

/// A button. Its title starts at the configuration's content insets; the bezel is as tall as
/// the insets and the title's line.
export function button(facts) {
  const medium = geometry(facts, "medium");
  const when = [];
  for (const size of SIZES.filter((one) => one !== "medium")) {
    const own = geometry(facts, size).box;
    const changed = Object.fromEntries(Object.entries(own).filter(([key, value]) => value !== medium.box[key]));
    if (Object.keys(changed).length) when.push({ if: [`size:${size}`], style: changed });
  }
  for (const style of STYLES) {
    for (const state of STATES) {
      const conditions = [...(style === "plain" ? [] : [`variant:${style}`]), ...(state ? [state] : [])];
      const colors = paint(facts, style, state);
      if (conditions.length) when.push({ if: conditions, style: colors });
    }
    // The medium size first: a narrower condition that follows it wins.
    const order = ["medium", ...SIZES.filter((size) => size !== "medium")];
    const capsules = order.map((size) => [size, geometry(facts, size).capsule]).filter(([, radius]) => radius);
    if (style.endsWith("glass")) {
      for (const [size, radius] of capsules) {
        when.push({ if: [`variant:${style}`, ...(size === "medium" ? [] : [`size:${size}`])], style: { borderRadius: radius } });
      }
    }
  }
  when.push(...styledRows(facts, (size) => geometry(facts, size).box.fontSize), ...groundWords(facts));
  const plainColors = paint(facts, "plain", "");
  const unseen = STYLES.flatMap((style) =>
    STATES.filter((state) => !titleInactive(facts, id(style, "medium", state))).map((state) => ({
      if: [...(style === "plain" ? [] : [`variant:${style}`]), ...(state ? [state] : []), "inactive"],
      what: "The title's color in an inactive window, too close to the fill for the host's marks; the active color is drawn",
    })),
  );
  return {
    source: "button",
    plain: ["medium", "plain"],
    open: [
      { if: ["variant:glass|prominent-glass"], what: "The glass material: its blur; one measured fill is drawn, with the light along its edge" },
      { if: ["variant:prominent-glass"], what: "The title blends with the glass under it; its color over the measured fill is drawn" },
      unmeasured("The second line and the arrows in the other sizes", "slot:subtitle", "!size:medium"),
      ...styledOpen,
      ...unseen,
    ],
    root: {
      name: "bezel",
      source: "measured",
      style: { position: "relative", alignItems: "center", justifyContent: "center", gap: 0, ...medium.box, ...plainColors },
      when,
      parts: [
        groundWash(facts),
        glow(facts),
        { name: "icon", style: { position: "relative" }, slot: "icon" },
        { name: "texts", style: { position: "relative", direction: "column" }, parts: [text("content", "content"), text("label", "label"), subtitle(facts)] },
        indicator(facts),
        // The rows of a menu show when the button is touched.
        { name: "menu", style: { display: "none" }, slot: "menu" },
      ],
    },
  };
}

export const buttonToggle = (facts) => toggleButton(facts, (size) => geometry(facts, size).box);
