// Pictures of the scroll and anchor placement styles: every documented value in a scene
// whose settled picture shows it, a scroller that starts snapped or scrolled, a box placed
// against its anchor, a box in the top layer. dui-layout places them; Chrome decides.
import type { Json } from "./cells.js";
import type { SceneNode } from "./fixturelib.js";

type Style = Record<string, Json | string | number>;
type Values = (string | number | [name: string, value: Json | string | number])[];

/** The helpers of `pictures.ts` these scenes are written with. */
export type PictureKit = {
  pictures: (
    property: string,
    values: Values,
    scene: (style: Style) => SceneNode[],
    inherit?: boolean,
  ) => void;
  div: (style?: Style, content?: SceneNode[] | string, props?: Json) => SceneNode;
};

const box = (kit: PictureKit, background: string, style: Style) =>
  kit.div({ position: "absolute", width: "40px", height: "30px", background, ...style });

/**
 * A 120x80 scroller over a 300x200 page with four corner marks, so that its offset shows,
 * and one box at (60, 50) that is the snap area or the scroll target.
 */
function scroller(kit: PictureKit, own: Style, target: Style): SceneNode {
  const mark = (background: string, left: number, top: number) =>
    box(kit, background, { width: "20px", height: "20px", left: `${left}px`, top: `${top}px` });
  return kit.div(
    {
      overflowX: "hidden",
      overflowY: "hidden",
      width: "120px",
      height: "80px",
      background: "#eeeeee",
      ...own,
    },
    [
      kit.div({ position: "relative", width: "300px", height: "200px" }, [
        mark("#cc4444", 0, 0),
        mark("#44aa44", 100, 0),
        mark("#4444cc", 0, 100),
        mark("#ccaa22", 200, 150),
        box(kit, "#8888cc", { left: "60px", top: "50px", ...target }),
      ]),
    ],
  );
}

function scrollPictures(kit: PictureKit): void {
  const snapped = { scrollSnapType: "both mandatory" };
  kit.pictures(
    "scrollSnapType",
    [
      "none",
      "x mandatory",
      "y mandatory",
      "both mandatory",
      "block mandatory",
      "inline mandatory",
      "y proximity",
      "both proximity",
    ],
    (style) => [scroller(kit, style, { scrollSnapAlign: "start start" })],
    false,
  );
  kit.pictures(
    "scrollSnapAlign",
    [
      "none none",
      "none start",
      "none end",
      "none center",
      "start none",
      "start start",
      "start end",
      "start center",
      "end none",
      "end start",
      "end end",
      "end center",
      "center none",
      "center start",
      "center end",
      "center center",
    ],
    (style) => [scroller(kit, snapped, style)],
    false,
  );
  // Padding of the scroller moves the snapport in, margin of the area moves the area out.
  for (const side of ["Top", "Right", "Bottom", "Left"]) {
    const align = side === "Top" || side === "Left" ? "start start" : "end end";
    kit.pictures(
      `scrollPadding${side}`,
      ["auto", "20px", "25%"],
      (style) => [scroller(kit, { ...snapped, ...style }, { scrollSnapAlign: align })],
      false,
    );
    kit.pictures(
      `scrollMargin${side}`,
      ["0px", "10px", "-10px"],
      (style) => [scroller(kit, snapped, { scrollSnapAlign: align, ...style })],
      false,
    );
  }
  kit.pictures(
    "initialScrollTarget",
    ["none", "nearest"],
    (style) => [scroller(kit, {}, style)],
    false,
  );
  // Without `::scroll-marker` boxes the group is an empty box; the scroller keeps its place.
  kit.pictures(
    "scrollMarkerGroup",
    ["none", "before", "after"],
    (style) => [scroller(kit, style, {}), kit.div({ height: "20px", background: "#cc8888" })],
    false,
  );
}

/** A 200x120 containing block with the anchor `--a` at (80, 50). */
function anchored(kit: PictureKit, anchor: Style, target: Style, size = "20px"): SceneNode {
  return kit.div({ position: "relative", width: "200px", height: "120px", background: "#eeeeee" }, [
    box(kit, "#8888cc", {
      left: "80px",
      top: "50px",
      height: "20px",
      anchorName: "--a",
      ...anchor,
    }),
    box(kit, "#cc4444", { width: size, height: size, placementAnchor: "--a", ...target }),
  ]);
}

function anchorPictures(kit: PictureKit): void {
  const area = { placementArea: "bottom right" };
  kit.pictures(
    "anchorName",
    ["none", "--a", "--b, --a"],
    (style) => [anchored(kit, style, area)],
    false,
  );
  // Two groups with an anchor `--a` each; the box in the first one finds the later anchor
  // unless the groups scope the name.
  kit.pictures(
    "anchorScope",
    ["none", "all", "--a"],
    (style) => [
      kit.div({ position: "relative", width: "220px", height: "140px", background: "#eeeeee" }, [
        kit.div({ height: "60px", ...style }, [
          box(kit, "#8888cc", { left: "20px", top: "10px", height: "20px", anchorName: "--a" }),
          box(kit, "#cc4444", {
            width: "20px",
            height: "20px",
            placementAnchor: "--a",
            ...area,
          }),
        ]),
        kit.div({ height: "60px", ...style }, [
          box(kit, "#88cc88", { left: "120px", top: "80px", height: "20px", anchorName: "--a" }),
        ]),
      ]),
    ],
    false,
  );
  kit.pictures(
    "placementAnchor",
    ["normal", "none", "auto", "--a"],
    (style) => [anchored(kit, {}, { ...area, ...style })],
    false,
  );
  kit.pictures(
    "placementArea",
    [
      "none",
      "top left",
      "center center",
      "bottom right",
      "span-top span-left",
      "span-bottom span-right",
      "span-all span-all",
      "top span-all",
      "block-start inline-start",
      "block-end inline-end",
      "span-block-start span-inline-start",
      "span-block-end span-inline-end",
    ],
    (style) => [anchored(kit, {}, style)],
    false,
  );
  // The anchor sits near the bottom right corner, so the first area overflows.
  const corner = { left: "150px", top: "90px" };
  kit.pictures(
    "placementFallbacks",
    [
      "none",
      "flip-block",
      "flip-inline",
      "flip-start",
      "flip-x",
      "flip-y",
      "flip-block flip-inline",
      "top center",
      "top span-all, center left",
    ],
    (style) => [anchored(kit, corner, { ...area, ...style }, "40px")],
    false,
  );
  // Four areas with room of different shapes around an anchor at (130, 30).
  kit.pictures(
    "placementFallbackOrder",
    ["normal", "most-width", "most-height", "most-block-size", "most-inline-size"],
    (style) => [
      anchored(
        kit,
        { left: "130px", top: "30px" },
        {
          placementArea: "top center",
          placementFallbacks: "center left, center right, bottom center",
          ...style,
        },
        "24px",
      ),
    ],
    false,
  );
}

function layerPictures(kit: PictureKit): void {
  // A fixed box inside a transformed, clipping box, under a later box with a higher z-index.
  // In the top layer it is placed against the viewport and drawn over both.
  kit.pictures(
    "topLayer",
    ["none", "auto"],
    (style) => [
      kit.div(
        {
          transform: [{ translate: { x: px(10), y: px(10) } }],
          overflowX: "hidden",
          overflowY: "hidden",
          width: "100px",
          height: "60px",
          background: "#eeeeee",
        },
        [
          kit.div({
            position: "fixed",
            left: "80px",
            top: "40px",
            width: "60px",
            height: "40px",
            marginTop: "0px",
            marginEnd: "0px",
            marginBottom: "0px",
            marginStart: "0px",
            paddingTop: "0px",
            paddingEnd: "0px",
            paddingBottom: "0px",
            paddingStart: "0px",
            borderStyle: "none",
            background: "#cc4444",
            ...style,
          }),
        ],
      ),
      kit.div({
        position: "relative",
        zIndex: 10,
        width: "120px",
        height: "60px",
        marginTop: "-30px",
        background: "#8888cc",
      }),
    ],
    false,
  );
  // A fixed child, an absolute child and a child below the stacking context.
  kit.pictures(
    "willChange",
    [
      "auto",
      "transform",
      "translate",
      "rotate",
      "scale",
      "perspective",
      "transform-style",
      "offset-path",
      "filter",
      "backdrop-filter",
      "contain",
      "position",
      "view-transition-name",
      "-webkit-box-reflect",
      "opacity",
      "isolation",
      "mix-blend-mode",
      "clip-path",
      "mask",
      "z-index",
    ],
    (style) => [
      kit.div(
        {
          marginStart: "40px",
          marginTop: "30px",
          width: "120px",
          height: "70px",
          background: "#eeeeee",
          ...style,
        },
        [
          box(kit, "#cc4444", { position: "fixed", left: "10px", top: "10px" }),
          box(kit, "#44aa44", { right: "0px", top: "0px" }),
          kit.div({
            position: "relative",
            zIndex: -1,
            left: "60px",
            top: "30px",
            width: "40px",
            height: "40px",
            background: "#4444cc",
          }),
        ],
      ),
    ],
    false,
  );
}

const px = (amount: number): Json => ({ value: amount, unit: "px" });

/** Adds the scroll, anchor and layer pictures. */
export function scrollAnchorPictures(kit: PictureKit): void {
  scrollPictures(kit);
  anchorPictures(kit);
  layerPictures(kit);
}
