// What the cells of a tree view draw while something goes on: a bar in which a block goes to and
// fro, and a wheel of spokes. The app moves both by the number `pulse` of its cell renderer.

import { round } from "../../../target/look-tools/look-facts.cjs";

/// A block is a fifth of its bar.
const BLOCK = 20;
/// The strokes of the wheel, each a step fainter than the one after it.
const SPOKES = 12;
/// Where a spoke begins and how long and wide it is, in a wheel of 16 points.
const SPOKE = { from: 3, length: 5, width: 2 };
const WHEEL = 16;

/// The block of a bar whose amount nobody knows, over the bar's text; `words` is that text again
/// in the color it has on the block. The block has whole points.
export function bouncingBlock(cover, color, words) {
  return {
    name: "block",
    style: {
      ...cover,
      left: { times: "bounce", percent: 100 - BLOCK, floor: true },
      width: { percent: BLOCK, floor: true },
      overflow: "hidden",
      background: color,
    },
    parts: [
      {
        name: "white",
        style: {
          ...cover,
          left: { times: "bounce", percent: (100 * (BLOCK - 100)) / BLOCK },
          direction: "column",
          width: `${(100 * 100) / BLOCK}%`,
          color: "$onAccent",
        },
        parts: words,
      },
    ],
  };
}

/// The wheel in a cell. The strongest spoke stands before the free place at a quarter past.
export function cellWheel(facts, id = "tree-spinner-0") {
  const spoke = (at) => {
    const share = round((SPOKES - at) / SPOKES);
    // The spokes at 12, 9 and 6 o'clock lie on whole pixels.
    if (at % 3 === 0)
      facts.paint(id, `spokes.${at / 3 - 1}`, `$spoke/${share}`, { ground: "$view" });
    return {
      name: `spoke-${at}`,
      style: {
        inset: 0,
        transformOriginX: "50%",
        transformOriginY: "50%",
        transform: { rotate: 90 - (360 / SPOKES) * at },
      },
      parts: [
        {
          name: "stroke",
          style: {
            position: "absolute",
            left: (WHEEL - SPOKE.width) / 2,
            top: WHEEL / 2 - SPOKE.from - SPOKE.length,
            width: SPOKE.width,
            height: SPOKE.length,
            background: `$spoke/${share}`,
          },
        },
      ],
    };
  };
  return {
    name: "wheel",
    only: ["variant:cell", "!has:off"],
    style: {
      position: "relative",
      square: WHEEL,
      transformOriginX: "50%",
      transformOriginY: "50%",
      transform: { rotate: { times: "turn", by: 360 } },
    },
    parts: [...Array(SPOKES - 1).keys()].map((at) => spoke(at + 1)),
  };
}
