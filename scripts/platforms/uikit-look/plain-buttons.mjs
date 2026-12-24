// The buttons that have no configuration: `UIButton(type:)`. Each part is what the application sets
// one by one: a title, a picture, a picture behind them and the shadow of the title. The frames, the
// font and the colors of the title are UIKit's answers; how a disabled or a touched button changes
// its pictures is read from the host's pictures.
import { round } from "../look-facts.mjs";
import { FULL } from "../appkit-look/colors.mjs";
import { glow } from "./buttons.mjs";
import { opacity, seen, unmeasured } from "./shared.mjs";

const SIDES = ["top", "left", "bottom", "right"];
const at = (name) => `plain-button.${name}`;
/// A button with a picture or with one behind it is as tall as they are; around a title alone UIKit
/// leaves some room.
const HELD = "slot:icon|background";
/// The pictures of a custom button that change with its state; an application can turn that off.
const adjusts = (state, ...more) => ["!variant:system", state, `!has:steady-${state}`, ...more];

const red = (color) => Number.parseInt(color.slice(1, 3), 16);

/// How much of its brightness a touched picture keeps.
const kept = (facts) => Math.round((10_000 * red(seen(facts, at("custom.icon-pressed"), "icon"))) / red(seen(facts, at("custom.icon"), "icon"))) / 10_000;

/// What the states make of a picture. A button of the system fades as a whole when it is touched.
function changes(facts) {
  const { background } = facts.case(at("custom.icon")).given;
  const [own, disabled] = ["custom.icon", "custom.icon-disabled"].map((name) => seen(facts, at(name), "icon"));
  return [
    { if: adjusts("disabled"), style: { opacity: opacity(own, disabled, background) } },
    { if: adjusts("pressed"), style: { filter: { kind: "filters", operations: [{ kind: "brightness", amount: kept(facts) }] } } },
  ];
}

/// The room of the title on both sides, and that above and below it.
function line(facts, name) {
  const { titleFrame: title, font } = facts.case(at(name)).parts;
  const { height } = facts.frame(at(name));
  return { paddingTop: title.y, paddingBottom: round(height - title.y - title.height), fontSize: font.pointSize, lineHeight: title.height };
}

const number = (name, by, plus) => ({ times: name, by, ...(plus === undefined ? {} : { plus }) });
/// What the insets of the title take of its room, which moves all of the content by half of it.
const taken = (by) => ({ ...number("title-left", by, number("title-right", by)), least: 0 });
/// A part moves by half of what its insets at one side have more than those at the other.
const moved = (part) => ({
  if: [`has:${["icon", "title"].flatMap((one) => SIDES.map((side) => `${one}-${side}`)).join("|")}`],
  style: { left: number(`${part}-left`, 0.5, number(`${part}-right`, -0.5, taken(0.5))), top: number(`${part}-top`, 0.5, number(`${part}-bottom`, -0.5)) },
});
/// What the insets of a part take of the button at two sides, of all of it.
const without = (part, side, other) => ({ percent: 100, plus: number(`${part}-${side}`, -1, number(`${part}-${other}`, -1)) });
const NO_INSETS = Object.fromEntries(["title", "icon"].flatMap((part) => SIDES.map((side) => [`${part}-${side}`, 0])));

/// UIKit takes the middle out of a title that is too long.
const ONE_LINE = { display: "block", minWidth: 0, whiteSpace: "nowrap", overflow: "hidden", inlineTruncation: "ellipsis", truncationPosition: "middle" };

/// The title, over its shadow.
function title() {
  const words = (name, slot, style) => ({ name, slot, style: { ...ONE_LINE, ...style } });
  const aside = (by) => ({ position: "absolute", left: number("shadow-x", by), top: number("shadow-y", by) });
  const shadow = { ...words("shadow", "shadow", aside(1)), only: ["slot:shadow"], when: [{ if: ["pressed", "has:shadow-reverses"], style: aside(-1) }] };
  return {
    name: "title",
    only: ["slot:label"],
    style: { position: "relative", shrink: 1, minWidth: 0 },
    when: [moved("title")],
    parts: [shadow, words("label", "label", { position: "relative" })],
  };
}

export function plainButton(facts) {
  const [custom, system] = ["custom", "system"].map((name) => line(facts, name));
  const color = (name) => facts.case(at(name)).parts.titleColor;
  facts.add("bareTitle", { ...color("custom"), source: "button" });
  facts.add("bareTitleDisabled", { ...color("system-disabled"), source: "button" });
  const states = changes(facts);
  return {
    source: "plainButton",
    plain: ["custom"],
    defaults: { ...NO_INSETS, "shadow-x": 0, "shadow-y": 0 },
    open: [
      unmeasured("A button without a configuration that is selected or has the focus", "selected or focused"),
      { if: ["has:icon-left|icon-right", "slot:label"], what: "The place of the picture where the button has no room for its insets: UIKit then moves it by the whole inset at its start; half of the difference is drawn" },
    ],
    root: {
      name: "button",
      source: "button",
      style: { position: "relative", direction: "overlay", alignItems: "center", justifyContent: "center", fontSize: custom.fontSize, lineHeight: custom.lineHeight, color: "$bareTitle" },
      when: [
        { if: ["variant:system"], style: { fontSize: system.fontSize, lineHeight: system.lineHeight, color: "$tint" } },
        { if: ["variant:system", "disabled"], style: { color: "$bareTitleDisabled" } },
        { if: ["variant:system", "pressed"], style: { opacity: opacity(facts.probe(at("system.icon"), "icon"), seen(facts, at("system.icon-pressed"), "icon"), facts.system.window.light) } },
      ],
      parts: [
        { name: "background", only: ["slot:background"], source: "measured", slot: "background", style: { width: "100%", height: "100%", alignItems: "stretch" }, when: states },
        {
          name: "content",
          style: { position: "relative", width: "100%", height: "100%", alignItems: "center", justifyContent: "center", paddingTop: custom.paddingTop, paddingBottom: custom.paddingBottom },
          when: [{ if: ["variant:system"], style: { paddingTop: system.paddingTop, paddingBottom: system.paddingBottom } }, { if: [HELD], style: { paddingTop: 0, paddingBottom: 0 } }],
          parts: [
            glow(facts),
            {
              name: "icon",
              only: ["slot:icon"],
              source: "measured",
              slot: "icon",
              style: { position: "relative", shrink: 0, maxWidth: without("icon", "left", "right"), maxHeight: without("icon", "top", "bottom") },
              when: [moved("icon"), ...states],
            },
            title(),
            { name: "taken", only: ["has:title-left|title-right"], style: { shrink: 0, width: { percent: 0, plus: taken(1) } } },
          ],
        },
      ],
    },
  };
}
