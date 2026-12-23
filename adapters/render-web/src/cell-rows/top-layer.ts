// Where a box of the top layer is painted, where the platforms differ from CSS:
// `topLayerScope: painted` (the overlay of a Compose `SharedTransitionLayout`) paints the
// boxes inside it with `topLayer: painted` at its own end, over its content and below what
// follows it, where without a scope they are painted after the whole document (source model,
// `topLayer` and `topLayerScope`). The reference writes the scope as a stacking context
// (CSS 2 Appendix E) and the painted box as positioned above everything in it.
import type { Json } from "../cells.js";
import { div, row, stage, target, type CellRow } from "./kit.js";

const isPainted = (input: Json | undefined) =>
  input?.kind === "keyword" && input.value === "painted";

/**
 * A scope with a painted box under the box after it, and a positioned box after the scope
 * over the lower half of both: the painted box shows over the second box where the last
 * does not cover them and, without the scope, over the last box as well.
 */
const coveredScope = () =>
  stage([
    target(
      div({}, [
        div({ width: "60px", height: "40px", background: "#d04020", topLayer: "painted" }),
        div({ width: "80px", height: "40px", marginTop: "-20px", background: "#2060d0" }),
      ]),
    ),
    div({
      position: "relative",
      width: "100px",
      height: "30px",
      marginTop: "-30px",
      background: "#20a040",
    }),
  ]);

export function topLayerRows(): Record<string, CellRow> {
  return {
    topLayerScope: {
      ...row({
        value: "painted",
        contrast: "none",
        scene: coveredScope,
        css: (input, _view, values) =>
          isPainted(values.topLayerScope ?? input) ? ["isolation: isolate"] : [],
        // A painted box is raised over every box of the stacking context it paints in.
        childCss: (_input, _parent, values) =>
          isPainted(values.topLayer) ? ["position: relative", "z-index: 2000000000"] : [],
      }),
      mapping:
        "construction of the painted boxes raised over the content of their scope, a stacking context",
    },
  };
}
