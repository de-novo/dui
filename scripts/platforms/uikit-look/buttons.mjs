// Buttons: UIButton.Configuration in its styles and sizes. The sizes, insets, font and corner
// come from the configuration; the fill, the edge of a glass bezel and the title's color come
// from the host's pictures.
import { pair, text, unmeasured } from "./shared.mjs";

const SIZES = ["mini", "small", "medium", "large"];
/// The configuration styles, the plain one first: a button that names no style is plain.
const STYLES = ["plain", "gray", "tinted", "filled", "bordered", "bordered-prominent", "glass", "prominent-glass"];
const STATES = ["", "disabled", "pressed"];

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
  if (edge.light !== fill.light || edge.dark !== fill.dark) {
    out.borderWidth = 1;
    out.borderStyle = "solid";
    out.borderColor = facts.color(`${name}Edge`, at, "edge");
  }
  return out;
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
      { if: ["variant:glass|prominent-glass"], what: "The glass material: its blur, its shadow and the light along its edge; one measured fill and edge color are drawn" },
      { if: ["variant:prominent-glass"], what: "The title blends with the glass under it; its color over the measured fill is drawn" },
      unmeasured("The space between an image and the title", "slot:icon"),
      ...unseen,
    ],
    root: {
      name: "bezel",
      source: "measured",
      style: { alignItems: "center", justifyContent: "center", gap: 0, ...medium.box, ...plainColors },
      when,
      parts: [{ name: "icon", slot: "icon" }, text("content", "content"), text("label", "label")],
    },
  };
}
