// Which items of a row give way where they do not fit, where the platforms differ from CSS:
// `shrinkOrder: last-first` (Compose `Row`) lets each item take what it wants of the room
// those before it leave, down to nothing, with the space after it part of that room
// (source model, `shrinkOrder`). The reference places the items in grid tracks of the sizes
// that rule gives the scene's row: 70, 50 and 40px wide with 6px between them in 140px take
// 70, 6, 50, 6 and the 8px left, where flex layout shrinks all three by their widths.
import type { Json } from "../cells.js";
import { div, row, stage, target, type CellRow } from "./kit.js";

const ROOM = 140;
const SPACE = 6;
const WIDTHS = [70, 50, 40];

/** What each item of the scene's row gets, served one after the other. */
function served(): number[] {
  let left = ROOM;
  const take = (wanted: number) => {
    const given = Math.min(wanted, left);
    left -= given;
    return given;
  };
  return WIDTHS.map((width, index) => {
    const size = take(width);
    if (index < WIDTHS.length - 1) take(SPACE);
    return size;
  });
}

const isLastFirst = (input: Json) => input.kind === "keyword" && input.value === "last-first";
const isFlex = (values: Record<string, Json>) =>
  values.display?.kind === "keyword" && values.display.value === "flex";

/** A row of three boxes too wide together for their room. */
const crowdedRow = () =>
  stage([
    target(
      div({ display: "flex", width: `${ROOM}px`, height: "30px", columnGap: `${SPACE}px` }, [
        div({ width: `${WIDTHS[0]}px`, background: "#d04020" }),
        div({ width: `${WIDTHS[1]}px`, background: "#2060d0" }),
        div({ width: `${WIDTHS[2]}px`, background: "#20a040" }),
      ]),
    ),
  ]);

export function shrinkRows(): Record<string, CellRow> {
  return {
    shrinkOrder: {
      ...row({
        value: "last-first",
        contrast: "together",
        scene: crowdedRow,
        css: (input, _view, values) =>
          // The winning value, where the contrast is declared first on the same element.
          isLastFirst(values.shrinkOrder ?? input) && isFlex(values)
            ? [
                "display: grid",
                `grid-template-columns: ${served()
                  .map((size) => `${size}px`)
                  .join(" ")}`,
              ]
            : [],
        // An item fills its track.
        childCss: (input, parent) =>
          isLastFirst(input) && isFlex(parent) ? ["width: auto", "min-width: 0"] : [],
      }),
      mapping:
        "construction of the items at the sizes they get one after the other, as their largest",
    },
  };
}
