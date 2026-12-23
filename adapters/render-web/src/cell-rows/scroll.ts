// Scrolling: where a scroller starts when it snaps, the snapport's padding, the snap area's
// margin and alignment, and the box a scroller starts at (CSS Scroll Snap 1 and 2). The scenes
// are those of `src/scroll-anchor-pictures.ts`: a scroller whose settled offset shows.
import type { SceneNode } from "../fixturelib.js";
import { div, simple, SMALL_LENGTHS, stage, target, type CellRow, type Style } from "./kit.js";

const mark = (background: string, left: number, top: number) =>
  div({
    position: "absolute",
    width: "20px",
    height: "20px",
    left: `${left}px`,
    top: `${top}px`,
    background,
  });

/**
 * A 120x80 scroller over a 300x200 page with corner marks, so that its offset shows, and one
 * 40x30 box that is the snap area or the scroll target, at `left`, `top` of the page. The box's
 * parent has `display: contents`: an inherit cell's parent hands the value on without being a
 * snap area or a scroll target of its own. `which` is the cell's element.
 */
function scroller(
  which: "scroller" | "box",
  own: Style,
  area: Style,
  [left, top] = [60, 50],
): () => SceneNode {
  const box = div({
    position: "absolute",
    left: `${left}px`,
    top: `${top}px`,
    width: "40px",
    height: "30px",
    background: "#8888cc",
    ...area,
  });
  const port = div(
    {
      overflowX: "hidden",
      overflowY: "hidden",
      width: "120px",
      height: "80px",
      background: "#eeeeee",
      ...own,
    },
    [
      div({ position: "relative", width: "300px", height: "200px" }, [
        mark("#cc4444", 0, 0),
        mark("#44aa44", 100, 0),
        mark("#4444cc", 0, 100),
        mark("#ccaa22", 200, 150),
        div({ display: "contents" }, [which === "box" ? target(box) : box]),
      ]),
    ],
  );
  return () => stage([which === "scroller" ? target(port) : port]);
}

const SNAPPED = { scrollSnapType: "both mandatory" };

function sideRows(): Record<string, CellRow> {
  const rows: Record<string, CellRow> = {};
  // The area snaps at its start to the top left sides and at its end to the others; it
  // stands where either offset stays inside the scroll range, whatever the side's length.
  const places: Record<string, [number, number]> = {
    Top: [60, 50],
    Left: [60, 50],
    Right: [160, 50],
    Bottom: [60, 100],
  };
  for (const side of ["Top", "Right", "Bottom", "Left"]) {
    const align = side === "Top" || side === "Left" ? "start start" : "end end";
    const css = side.toLowerCase();
    // Padding of the scroller moves the snapport in. Small lengths keep it inside the port.
    rows[`scrollPadding${side}`] = simple(`scroll-padding-${css}`, {
      value: "20px",
      contrast: "auto",
      ...SMALL_LENGTHS,
      scene: scroller("scroller", SNAPPED, { scrollSnapAlign: align }, places[side]),
    });
    // Margin of the area moves the area out.
    rows[`scrollMargin${side}`] = simple(`scroll-margin-${css}`, {
      value: "10px",
      contrast: "-10px",
      ...SMALL_LENGTHS,
      scene: scroller("box", SNAPPED, { scrollSnapAlign: align }, places[side]),
    });
  }
  return rows;
}

export function scrollRows(): Record<string, CellRow> {
  return {
    scrollSnapType: simple("scroll-snap-type", {
      value: "both mandatory",
      contrast: "none",
      scene: scroller("scroller", {}, { scrollSnapAlign: "start start" }),
    }),
    scrollSnapAlign: simple("scroll-snap-align", {
      value: "end end",
      contrast: "start start",
      keywordContrast: {
        "none none": "start start",
        "none end": "start start",
        "end none": "start start",
      },
      scene: scroller("box", SNAPPED, {}),
    }),
    initialScrollTarget: simple("scroll-initial-target", {
      value: "nearest",
      contrast: "none",
      scene: scroller("box", {}, {}),
    }),
    ...sideRows(),
  };
}
