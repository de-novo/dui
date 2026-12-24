// Transforms in depth: perspective, its origin, the depth of a transform's origin, shared 3D
// rendering contexts and hidden back faces (CSS Transforms 2). The scenes are those of the
// pictures in `src/pictures.ts`.
import type { Json } from "../cells.js";
import type { View } from "../fixturelib.js";
import { cssValue, div, row, simple, stage, target, type CellRow, type Style } from "./kit.js";

/** A turn about an axis in the plane, as the pictures write it. */
const turn = (x: number, y: number, degrees: number): Json => ({
  kind: "transforms",
  operations: [{ rotate3d: { x, y, z: 0, degrees } }],
});

const CARD: Style = {
  width: "90px",
  height: "60px",
  background: "#8888ff",
  borderWidth: "2px",
  borderStyle: "solid",
};

/** `perspective-origin` of both axes, from the element's winning values. */
function originCss(values: Record<string, Json>, view: View): string[] {
  const axis = (property: string) => {
    const own = values[property];
    return own ? cssValue(own, view) : "50%";
  };
  const [x, y] = [axis("perspectiveOriginX"), axis("perspectiveOriginY")];
  if (x === undefined || y === undefined) return [];
  return [`perspective-origin: ${x} ${y}`];
}

/** `transform-origin` of all three axes, from the element's winning values. */
function depthOriginCss(values: Record<string, Json>, view: View): string[] {
  const axis = (property: string, initial: string) => {
    const own = values[property];
    return own ? cssValue(own, view) : initial;
  };
  const parts = [
    axis("transformOriginX", "50%"),
    axis("transformOriginY", "50%"),
    axis("transformOriginZ", "0px"),
  ];
  if (parts.some((part) => part === undefined)) return [];
  return [`transform-origin: ${parts.join(" ")}`];
}

/** The perspective origin rows. */
const ORIGIN = {
  value: "0%",
  contrast: "100%",
  // The shared `+ 13` puts both origins far past the box; a third keeps the contrast near it.
  lengthContrast: (amount: number) => amount / 3,
  css: (_input: Json, view: View, values: Record<string, Json>) => originCss(values, view),
};

export function depthRows(): Record<string, CellRow> {
  // Chrome rasterizes a box turned in 3D by where it stands on the page, so every depth cell
  // captures its reference and baseline in turn at the target's place.
  return Object.fromEntries(
    Object.entries(depthTable()).map(([property, entry]) => [
      property,
      { ...entry, stagesInTurn: true },
    ]),
  );
}

function depthTable(): Record<string, CellRow> {
  const deep = (style: Style) => () =>
    stage([
      target(
        div({ width: "160px", height: "100px", background: "#eeeeee", ...style }, [
          div({ ...CARD, transform: turn(0, 1, 50) }),
        ]),
      ),
    ]);
  const turned =
    (degrees: number, style: Style = {}) =>
    () =>
      stage([target(div({ ...CARD, transform: turn(0, 1, degrees), ...style }))]);
  return {
    perspectiveDistance: simple("perspective", {
      value: "120px",
      contrast: "none",
      scene: deep({}),
    }),
    perspectiveOriginX: row({ ...ORIGIN, scene: deep({ perspectiveDistance: "120px" }) }),
    perspectiveOriginY: row({ ...ORIGIN, scene: deep({ perspectiveDistance: "120px" }) }),
    // The parent's perspective shows how far the turned box's origin lies from its plane.
    transformOriginZ: row({
      value: "40px",
      contrast: "-40px",
      scene: () =>
        stage([
          div({ width: "160px", height: "100px", perspectiveDistance: "200px" }, [
            target(div({ ...CARD, marginStart: "30px", transform: turn(0, 1, 60) })),
          ]),
        ]),
      css: (_input, view, values) => depthOriginCss(values, view),
    }),
    // Shared: the child turned back keeps the parent's depth instead of being flattened.
    transformDepthMode: simple("transform-style", {
      value: "shared",
      contrast: "flat",
      words: { shared: "preserve-3d" },
      scene: () =>
        stage([
          target(
            div(
              { width: "120px", height: "70px", background: "#dddddd", transform: turn(0, 1, 60) },
              [
                div(
                  {
                    width: "80px",
                    height: "50px",
                    background: "#8888ff",
                    transform: turn(0, 1, -60),
                  },
                  "Ag",
                ),
              ],
            ),
          ),
        ]),
    }),
    backFaceVisibility: simple("backface-visibility", {
      value: "hidden",
      contrast: "visible",
      scene: turned(180),
    }),
  };
}
