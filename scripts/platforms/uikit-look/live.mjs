// What iOS shows while somebody works with an application: the text cursor, the indicator of a scroll
// view and the ring of a page that loads anew. Frames, corners and how the ring fades are UIKit's own
// answers; the colors come from the host's pictures.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { film, tinted } from "./shared.mjs";

/// The bar stands in the middle of its frame, as wide as UIKit draws it.
export function textCursor(facts) {
  const { ink } = facts.case("text-cursor").scenes.light.measured;
  const color = tinted(facts, "cursor", "text-cursor", "ink", "color", undefined, { inactive: false });
  return {
    source: "textCursor",
    open: [{ what: "The height follows the text beside the cursor; that of a line in the font of the body is drawn" }, { what: "The blinking is motion" }],
    root: {
      name: "cursor",
      source: "measured",
      style: { justifyContent: "center", alignItems: "stretch", ...facts.frame("text-cursor") },
      parts: [{ name: "bar", style: { width: ink.width, borderRadius: ink.width / 2, background: color } }],
    },
  };
}

const STYLES = { default: "", black: ".black", white: ".white" };

/// The indicator along the side. It shows only while the page scrolls, so a page at rest has none.
export function scrollIndicator(facts) {
  const { frame, cornerRadius } = facts.case("scrollbar.on-white").parts.indicators[0];
  const { width } = facts.frame("scrollbar.on-white");
  const [least] = facts.case("scrollbar.long").parts.indicators;
  const color = (style) => film(facts, `scrollIndicator${style === "default" ? "" : style[0].toUpperCase() + style.slice(1)}`, ["black", "white"].map((ground) => ({ id: `scrollbar${STYLES[style]}.on-${ground}`, name: "bar" })));
  const right = round(width - frame.x - frame.width);
  return {
    source: "scrollView",
    open: [{ if: ["has:extent"], what: "Where the indicator stands follows the scroll position; it fades away when nothing scrolls" }, { if: ["has:extent"], what: "The indicator along the bottom of a page that is wider than its view" }],
    root: {
      name: "view",
      style: { position: "relative", direction: "column", width: "fill" },
      parts: [
        { name: "content", style: { direction: "column" }, slot: "content" },
        {
          name: "indicator",
          source: "measured",
          only: ["has:extent"],
          style: {
            position: "absolute",
            right,
            top: frame.y,
            width: frame.width,
            minHeight: least.frame.height,
            // Its share of what the view leaves it between the two ends.
            height: { times: "extent", percent: 100, dp: -2 * frame.y },
            borderRadius: cornerRadius,
            background: color("default"),
          },
          when: ["black", "white"].map((style) => ({ if: [`variant:${style}`], style: { background: color(style) } })),
        },
      ],
    },
  };
}

/// The room over a page that loads anew: a ring of bars, each with more of the color than the one
/// before, and the title under it.
export function loadingRing(facts) {
  const [plain, titled] = ["", ".titled"].map((name) => `refresh-indicator${name}-indeterminate`);
  const { square, bar, cornerRadius, count, turn, first, step, color } = facts.case(plain).parts.ring;
  const [label] = facts.case(titled).parts.labels;
  const reach = square / 2 - bar.y;
  const top = (id) => round(facts.case(id).parts.ring.middle.y - reach);
  // UIKit paints the bars black in the light, where a tint of the application does not show.
  facts.add("loadingBar", { ...color, source: "measured" });
  facts.add("loadingTint", { ...color, source: "measured", author: "accentColor" });
  const faded = (token, at) => `$${token}/${round(first + at * step)}`;
  const tick = (at) => ({
    name: "bar",
    style: {
      position: "absolute",
      left: round(reach + bar.x - square / 2),
      top: 0,
      width: bar.width,
      height: bar.height,
      borderRadius: cornerRadius,
      background: faded("loadingBar", at),
      transformOriginX: "50%",
      transformOriginY: reach,
      transform: { rotate: at * turn },
    },
    when: [{ if: ["scheme:dark"], style: { background: faded("loadingTint", at) } }],
  });
  const seen = Array.from({ length: count }, (_, at) => at).filter((at) => first + at * step > 0);
  return {
    source: "refresh",
    open: [{ if: ["indeterminate"], what: "The turning of the bars is motion; the ring is drawn as it begins" }],
    root: {
      name: "room",
      source: "measured",
      style: { direction: "column", alignItems: "center", width: "fill" },
      when: [
        { if: ["indeterminate"], style: { height: facts.frame(plain).height, paddingTop: top(plain) } },
        { if: ["indeterminate", "slot:content"], style: { height: facts.frame(titled).height, paddingTop: top(titled) } },
      ],
      parts: [
        { name: "ring", only: ["indeterminate"], style: { position: "relative", shrink: 0, square: 2 * reach }, parts: seen.map(tick) },
        {
          name: "content",
          only: ["indeterminate"],
          style: { whiteSpace: "nowrap", color: "$label", fontSize: label.font.pointSize, lineHeight: label.frame.height, marginTop: round(label.frame.y - top(titled) - 2 * reach) },
          slot: "content",
        },
      ],
    },
  };
}
