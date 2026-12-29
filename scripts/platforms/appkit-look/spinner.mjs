// The spinner of an unknown progress. AppKit shows the frames of one picture in turn: spokes that
// stay where they are, each with an opacity of its own in every frame. The host measures them.
import { SIZES, channels, sizeName } from "../../../target/look-tools/look-facts.cjs";

const id = (size) => `progress-ring-at-10-${size}-indeterminate`;
const percent = (share) => `${Math.round(share * 1e4) / 100}%`;

/// The sizes whose spinner is not as large as the ring of a known progress.
export function spinnerSizes(facts, ring) {
  const square = (size) => facts.frame(id(size)).width;
  if (square("regular") !== ring) throw new Error("the spinner is not as large as the ring");
  return SIZES.filter((size) => square(size) !== ring).map((size) => ({ if: ["indeterminate", `size:${sizeName(size)}`], style: { square: square(size) } }));
}

/// The ink that `share` of it over the window shows as the measured color.
function ink(facts, share) {
  const of = (scheme) => {
    const [shown] = channels(facts.probe(id("regular"), "spoke", scheme));
    const [window] = channels(facts.colors.windowBackgroundColor[scheme]);
    const value = Math.min(255, Math.round((shown - window * (1 - share)) / share));
    return `#${value.toString(16).padStart(2, "0").repeat(3)}`;
  };
  return { light: of("light"), dark: of("dark"), source: "measured" };
}

/// How much of the ink is left in an inactive window.
function dimmed(facts) {
  const away = (scheme) => channels(facts.colors.windowBackgroundColor.light)[0] - channels(facts.probe(id("regular"), "spoke", scheme))[0];
  return Math.round((away("light-inactive") / away("light")) * 100) / 100;
}

export function spinner(facts) {
  const { duration, opacities, spoke } = facts.case(id("regular")).motion;
  facts.add("spinnerInk", ink(facts, opacities[0][0]));
  return {
    name: "spokes",
    source: "measured",
    only: ["indeterminate"],
    style: { inset: 0 },
    when: [{ if: ["inactive"], style: { opacity: dimmed(facts) } }],
    parts: opacities.map((frames, at) => ({
      name: "spoke",
      source: "measured",
      style: {
        position: "absolute",
        left: percent(spoke.x),
        top: percent(spoke.y),
        width: percent(spoke.width),
        height: percent(spoke.height),
        borderRadius: 999,
        background: "$spinnerInk",
        transform: { rotate: (at * 360) / opacities.length },
        // Around the middle of the spinner.
        transformOriginY: percent((0.5 - spoke.y) / spoke.height),
        opacity: frames[0],
      },
      moves: [
        {
          timing: { durationMs: duration * 1000, iterations: "infinite" },
          keyframes: frames.map((opacity, frame) => ({ offset: Math.round((frame / frames.length) * 1e6) / 1e6, style: { opacity }, easing: { kind: "steps", count: 1, position: "jumpEnd" } })),
        },
      ],
    })),
  };
}
