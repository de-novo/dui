// The box of a window with a title bar of its own: round corners over a shadow, and where nothing
// composes the windows of the screen, a frame of two lines in place of both.
const [EDGE, INNER] = [1, 3];
const SOLID = "has:solid";
/// What the frame takes from each side of the window.
export const FRAME = EDGE + INNER + EDGE;

/// `above` is the frame of the header in the case `id`, `line` the color of the lines and `inside`
/// that between them. The parts go before those of the window: the header lies over the inner line.
export function framed(facts, id, { above, line, inside }) {
  facts.paint(id, "frame.0.2", line, { ground: inside });
  facts.paint(id, "frame.1.2", inside);
  facts.paint(id, "frame.2.2", line, { ground: "$window" });
  const frame = (name, at, border, borderColor) => ({
    name,
    only: [SOLID],
    style: { position: "absolute", inset: at, border, borderColor },
  });
  return {
    style: {
      direction: "column",
      background: "$window",
      color: "$text",
      overflow: "hidden",
      boxShadow: "0px 3px 9px 1px #00000080",
      borderTopLeftRadius: 15,
      borderTopRightRadius: 15,
    },
    when: [
      {
        if: [SOLID],
        style: {
          boxShadow: "none",
          borderTopLeftRadius: 0,
          borderTopRightRadius: 0,
          paddingX: above.x,
          paddingTop: above.y,
          paddingBottom: FRAME,
        },
      },
    ],
    parts: [
      frame("edge", 0, EDGE, `${line} over ${inside}`),
      frame("inside", EDGE, INNER, inside),
      frame("line", EDGE + INNER, EDGE, `${line} over $window`),
    ],
  };
}
