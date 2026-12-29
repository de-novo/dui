// UIActivityIndicatorView: eight capsules around the middle, in the color UIKit answers for the
// view, each at the opacity its picture shows. SwiftUI puts the words of a ring under it.
import { over, round, opacity, uikitSeen as seen, uikitText as text, uikitOpen as unmeasured, uikitWeight } from "../../../target/look-tools/look-facts.cjs";

/// The width of a capsule from its area and height: area = height·width − (1 − π/4)·width².
function capsule({ area, height }) {
  const corners = 1 - Math.PI / 4;
  return round((height - Math.sqrt(height * height - 4 * corners * area)) / (2 * corners));
}

/// The boxes of a ring as large as in one case and of its top tick. UIKit draws the largest
/// ring smaller than its view, from the view's corner.
function sizes(facts, id, frame) {
  const tick = facts.probe(id, "tick");
  const across = capsule(seen(facts, id, "tick"));
  const middle = tick.topX - frame.x;
  return {
    ring: { square: frame.width },
    tick: { left: round(middle - across / 2), top: round(tick.y - frame.y), width: across, height: tick.height, borderRadius: across / 2, transformOriginY: middle },
  };
}

export function progressRing(facts) {
  const own = (id) => sizes(facts, id, { x: 0, y: 0, ...facts.frame(id) });
  const [medium, large] = [own("progress-ring"), own("progress-ring.large")];
  const loading = sizes(facts, "empty-state.loading", facts.case("empty-state.loading").parts.pictures[0]);
  const others = Object.entries({ large, loading });
  const { color } = facts.case("progress-ring").parts;
  const window = facts.system.window.light;
  facts.add("ringTick", { ...color, source: "measured", author: "accentColor" });
  const tick = (turn) => ({
    name: "tick",
    style: {
      position: "absolute",
      ...medium.tick,
      background: `$ringTick/${opacity(over(color.light, window), seen(facts, "progress-ring", `tick${turn}`), window)}`,
      transformOriginX: "50%",
      transform: { rotate: turn * 45 },
    },
    when: others.map(([size, one]) => ({ if: [`size:${size}`], style: one.tick })),
  });
  const words = ["label", "value"].map((name) => facts.probe("progress-ring.value", `words.${name}`));
  /// A text under the ring, `above` points under what stands over it.
  const word = (slot, one, above) => text(slot, slot, { fontSize: one.fontSize, fontWeight: uikitWeight(one.weight), lineHeight: one.lineHeight, marginTop: round(one.y - one.top - above), color: "$secondaryLabel" });
  const end = (one) => one.y - one.top + one.lineHeight;
  return {
    source: "ring",
    open: [
      { if: ["has:value"], what: "The value, which a ring of UIKit does not show" },
      unmeasured("The words under a large ring", "slot:label|value-label", "size:large"),
      { what: "The turning of the ticks is motion; the frame UIKit shows at rest is drawn" },
    ],
    root: {
      name: "progress",
      style: { direction: "column", alignItems: "center" },
      parts: [
        {
          name: "ring",
          source: "measured",
          style: { position: "relative", shrink: 0, ...medium.ring },
          when: others.map(([size, one]) => ({ if: [`size:${size}`], style: one.ring })),
          parts: [0, 1, 2, 3, 4, 5, 6, 7].map(tick),
        },
        { name: "words", source: "measured", only: ["slot:label|value-label"], style: { direction: "column", alignItems: "center" }, parts: [word("label", words[0], medium.ring.square), word("value-label", words[1], end(words[0]))] },
      ],
    },
  };
}
