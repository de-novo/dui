// What a lens shows, where the platforms differ from CSS: `lensMagnification` (Flutter
// `ListWheelScrollView.magnification`) enlarges the row of a scroller whose center lies at the
// center of the viewport by that factor, around the viewport's center (source model,
// `lensMagnification`). The scene's scroller is 90px tall with three rows of 30px, so the
// middle one is under the lens; the reference scales it about its own center, which is there.
import type { Json } from "../cells.js";
import { div, row, stage, target, type CellRow } from "./kit.js";

/** The colour of the row under the lens, by which the reference knows it. */
const MIDDLE = "#2060d0";

const isMiddle = (values: Record<string, Json>) =>
  values.background?.kind === "color" && values.background.value === MIDDLE;

/** A scroller of three rows that fits them. */
const lensScroller = () =>
  stage([
    target(
      div({ width: "120px", height: "90px", overflowY: "auto", overflowX: "hidden" }, [
        div({ height: "30px", background: "#d04020" }),
        div({ height: "30px", background: MIDDLE }),
        div({ height: "30px", background: "#d0a020" }),
      ]),
    ),
  ]);

export function lensRows(): Record<string, CellRow> {
  return {
    lensMagnification: {
      ...row({
        value: 1.5,
        contrast: 1,
        numbers: [1.5, 1.25],
        scene: lensScroller,
        css: () => [],
        childCss: (input, _parent, values) =>
          input.kind === "number" && isMiddle(values) ? [`transform: scale(${input.value})`] : [],
      }),
      mapping: "construction of a scale of the row under the lens about the viewport's center",
    },
  };
}
