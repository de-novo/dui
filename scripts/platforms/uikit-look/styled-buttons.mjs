// The button styles of SwiftUI that no configuration of UIButton has, and the toggle that looks
// like a button. They have the sizes of the configurations; their colors do not change with the
// window.
import { uikitApart as apart, uikitPair as pair, uikitText as text, uikitTinted as tinted, uikitOpen as unmeasured } from "../../../target/look-tools/look-facts.cjs";

/// The styles that are a title and nothing around it.
const BARE = "borderless|undecorated";
const CONTINUOUS = Object.fromEntries(["TopLeft", "TopRight", "BottomRight", "BottomLeft"].map((corner) => [`corner${corner}Shape`, "continuous"]));
const STYLED = `variant:${BARE}|bordered-accent|prominent`;
const WORDS = "words.label";
/// The sizes other than the medium one.
const SIZES = ["small", "large"];

/// The color of the words of a case, which stand on its fill or, `bare`, on the window.
const words = (facts, token, id, { bare = false } = {}) => ({ color: facts.color(token, id, WORDS, "color", bare ? undefined : pair(facts, id, "fill")) });
/// The same for words in the tint.
const accent = (facts, token, id) => ({ color: tinted(facts, token, id, WORDS, "color") });

/// The corner of the rounded rectangle an application can ask for. What a corner cuts off grows
/// with the square of its radius, and one case has a radius that is given.
function rectangles(facts) {
  const cut = (example) => {
    const { width, height, area } = facts.probe(`button.bordered-accent.${example}`, "shape");
    return width * height - area;
  };
  const { radius } = facts.case("button.bordered-accent.radius").numbers;
  const corner = (size) => Math.round(radius * Math.sqrt(cut(`rectangle-${size}`) / cut("radius")));
  return [
    { if: ["has:rectangle"], style: { borderRadius: corner("medium"), ...CONTINUOUS } },
    ...SIZES.map((size) => ({ if: ["has:rectangle", `size:${size}`], style: { borderRadius: corner(size) } })),
    { if: ["has:rectangle", "has:radius"], style: { borderRadius: { times: "radius", dp: 1 } } },
  ];
}

/// The box of a style that is only a title: the line of its words. Its font is the one of the
/// size, or stays the medium one where a size changes nothing.
function titles(facts, fontOf) {
  const at = (variant, size) => ["button", variant, ...(size === "medium" ? [] : [size])].join(".");
  const line = (variant, size) => {
    const { width, height } = facts.frame(at(variant, size));
    return { minHeight: height, fontSize: fontOf(width === facts.frame(at(variant, "medium")).width ? "medium" : size) };
  };
  return [
    { if: [`variant:${BARE}`], style: { ...line("borderless", "medium"), paddingTop: 0, paddingBottom: 0, paddingStart: 0, paddingEnd: 0, borderRadius: 0 } },
    ...BARE.split("|").flatMap((variant) => SIZES.map((size) => ({ if: [`variant:${variant}`, `size:${size}`], style: line(variant, size) }))),
  ];
}

/// The rows of the button's bezel for these styles.
export function styledRows(facts, fontOf) {
  const [bordered, prominent] = ["button.bordered-accent", "button.prominent"];
  const gray = { background: facts.color("styledFill", bordered, "fill") };
  const only = (variant, ...conditions) => [`variant:${variant}`, ...conditions];
  return [
    ...titles(facts, fontOf),
    { if: only("undecorated"), style: { color: "$label" } },
    { if: only("undecorated", "disabled"), style: words(facts, "undecoratedTitleDisabled", "button.undecorated-disabled", { bare: true }) },
    { if: only("borderless"), style: accent(facts, "borderlessTitle", "button.borderless") },
    { if: only("bordered-accent"), style: { background: apart(facts, "borderedAccentFill", bordered, "fill"), ...accent(facts, "borderedAccentTitle", bordered) } },
    { if: only("prominent"), style: { background: tinted(facts, "prominentFill", prominent, "fill"), color: "#ffffff" } },
    { if: only("borderless|bordered-accent", "has:destructive"), style: words(facts, "destructiveTitle", "button.borderless.destructive", { bare: true }) },
    { if: only("prominent", "has:destructive"), style: { background: facts.color("destructiveFill", "button.prominent.destructive", "fill") } },
    { if: only("borderless", "disabled"), style: words(facts, "borderlessTitleDisabled", "button.borderless-disabled", { bare: true }) },
    { if: only("bordered-accent|prominent", "disabled"), style: { ...gray, ...words(facts, "styledTitleDisabled", `${bordered}-disabled`) } },
    ...rectangles(facts),
  ];
}

export const styledOpen = [unmeasured("A button of SwiftUI while it is touched", STYLED, "pressed")];

/// A toggle that looks like a button: filled with a pale tint while it is on. `boxOf` gives the
/// box of a button in a size.
export function toggleButton(facts, boxOf) {
  const at = (...states) => ["toggle-button", ...states].join("-");
  return {
    source: "toggleButton",
    open: [unmeasured("A toggle button while it is touched", "pressed")],
    root: {
      name: "bezel",
      source: "catalyst",
      style: { alignItems: "center", justifyContent: "center", ...boxOf("medium"), ...accent(facts, "toggleTitle", at()) },
      when: [
        ...SIZES.map((size) => ({ if: [`size:${size}`], style: boxOf(size) })),
        { if: ["checked"], style: { background: tinted(facts, "toggleFill", at("checked"), "fill") } },
        { if: ["disabled"], style: words(facts, "toggleTitleDisabled", at("disabled"), { bare: true }) },
      ],
      parts: [{ name: "icon", slot: "icon" }, text("label", "label")],
    },
  };
}
