// Anchor positioning: naming an anchor and scoping the name, a box placed against it, the area
// around the anchor it takes, the areas it falls back to and in which order, and when it is
// hidden (CSS Anchor Positioning 1). The scenes are those of `src/scroll-anchor-pictures.ts`.
import type { SceneNode } from "../fixturelib.js";
import { div, simple, stage, target, type CellRow, type Style } from "./kit.js";

const box = (background: string, style: Style) =>
  div({ position: "absolute", width: "40px", height: "20px", background, ...style });

/**
 * A 160x100 containing block with the anchor `--a` at `at` and a red box placed against it.
 * `which` is the cell's element: the anchor or the placed box.
 */
function anchored(
  which: "anchor" | "placed",
  anchor: Style,
  placed: Style,
  { at = [70, 40], size = "20px" }: { at?: [number, number]; size?: string } = {},
): () => SceneNode {
  const named = box("#8888cc", {
    left: `${at[0]}px`,
    top: `${at[1]}px`,
    anchorName: "--a",
    ...anchor,
  });
  const red = box("#cc4444", { width: size, height: size, placementAnchor: "--a", ...placed });
  return () =>
    stage([
      div({ position: "relative", width: "160px", height: "100px", background: "#eeeeee" }, [
        which === "anchor" ? target(named) : named,
        which === "placed" ? target(red) : red,
      ]),
    ]);
}

/**
 * Two anchors `--a`, the later in a group, and a box after the group placed against `--a`. An
 * anchor must come before the box; the box takes the later one unless the group scopes it.
 */
function scoped(): () => SceneNode {
  return () =>
    stage([
      div({ position: "relative", width: "160px", height: "100px", background: "#eeeeee" }, [
        box("#88cc88", { left: "90px", top: "50px", anchorName: "--a" }),
        target(
          div({ height: "50px" }, [
            box("#8888cc", { left: "10px", top: "10px", anchorName: "--a" }),
          ]),
        ),
        box("#cc4444", {
          width: "20px",
          height: "20px",
          placementAnchor: "--a",
          placementArea: "bottom right",
        }),
      ]),
    ]);
}

const AREA = { placementArea: "bottom right" };

export function anchorRows(): Record<string, CellRow> {
  return {
    anchorName: simple("anchor-name", {
      value: "--a",
      contrast: "none",
      scene: anchored("anchor", { anchorName: "none" }, AREA),
    }),
    anchorScope: {
      ...simple("anchor-scope", { value: "--a", contrast: "none", scene: scoped() }),
      // `all` scopes `--a` as the value does.
      keywordContrast: { all: { kind: "keyword", value: "none" } },
    },
    placementAnchor: simple("position-anchor", {
      value: "--a",
      contrast: "none",
      scene: anchored("placed", {}, AREA),
    }),
    placementArea: simple("position-area", {
      value: "bottom right",
      contrast: "top left",
      scene: anchored("placed", {}, {}),
    }),
    // The bottom right area of an anchor near the corner is too small for the 40px box; only
    // the area flipped in both axes holds it.
    placementFallbacks: simple("position-try-fallbacks", {
      value: "flip-block flip-inline",
      contrast: "none",
      scene: anchored("placed", {}, AREA, { at: [100, 60], size: "40px" }),
    }),
    // Above the anchor is too low for the 24px box. In order, the first fallback with room is
    // left of the anchor; by most height it is below.
    placementFallbackOrder: simple("position-try-order", {
      value: "most-height",
      contrast: "normal",
      // In horizontal writing the block size is the height.
      keywordContrast: { "most-block-size": "normal" },
      scene: anchored(
        "placed",
        { height: "30px" },
        {
          placementArea: "top center",
          placementFallbacks: "center left, center right, bottom center",
        },
        { at: [100, 20], size: "24px" },
      ),
    }),
    placementVisibility: simple("position-visibility", {
      value: "no-overflow",
      contrast: "always",
      scene: anchored("placed", {}, AREA, { at: [100, 60], size: "40px" }),
    }),
  };
}
