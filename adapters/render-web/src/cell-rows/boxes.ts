// Boxes: corner shapes and radii, raised cards, border and mask images, reflections,
// border shapes, decoration breaks, table cells, resizers, clip margins and gap dividers
// (CSS Backgrounds 3/4, CSS Borders 4, CSS Overflow 4, CSS Gap Decorations 1).
import type { Json } from "../cells.js";
import { clipShapeCss, scalarCss, type View } from "../fixturelib.js";
import {
  SMALL_LENGTHS,
  smallLength,
  cssValue,
  div,
  el,
  row,
  simple,
  span,
  stage,
  target,
  value,
  type CellRow,
  type Style,
} from "./kit.js";

const px = (amount: number): Json => ({ value: amount, unit: "px" });
const CORNERS = ["TopLeft", "TopRight", "BottomRight", "BottomLeft"] as const;
const kebab = (name: string) => name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);

const card = (style: Style) => () =>
  stage([
    target(
      div({
        position: "absolute",
        left: "20px",
        top: "12px",
        width: "120px",
        height: "70px",
        background: "#ddddff",
        ...style,
      }),
    ),
  ]);

const framed = { borderWidth: "4px", borderStyle: "solid", borderColor: "#aa0000" };

function cornerRows(): Record<string, CellRow> {
  const out: Record<string, CellRow> = {};
  for (const corner of CORNERS) {
    // CSS Borders 4 §corner-shape: a number is the exponent of a superellipse.
    out[`corner${corner}Shape`] = row(
      {
        value: "notch",
        contrast: 1,
        numbers: [-1, 2],
        scene: card({ ...framed, borderRadius: "30px" }),
        css: (input) => {
          const shape =
            input.kind === "number" ? `superellipse(${input.value})` : String(input.value);
          return [`corner-${kebab(corner).slice(1)}-shape: ${shape}`];
        },
      },
      "corner shape",
    );
    // CSS Backgrounds 3 §4.1: a corner's vertical radius after its horizontal one.
    out[`border${corner}RadiusY`] = row(
      {
        value: "12px",
        contrast: "2px",
        scene: card({ ...framed, [`border${corner}Radius`]: "40px" }),
        css: (input, view, values) => {
          const horizontal = values[`border${corner}Radius`] ?? values.borderRadius ?? value("0px");
          const parts = [horizontal, input].map((part) => cssValue(part, view));
          if (parts.some((part) => part === undefined)) return [];
          const name = `border-${kebab(corner).slice(1)}-radius`;
          return [`${name}: ${parts[1] === "auto" ? parts[0] : parts.join(" ")}`];
        },
      },
      "border radius",
    );
  }
  return out;
}

/** Material 3 elevation levels (dp) and Material Web's key and ambient shadows of each. */
const LEVELS: [height: number, key: [number, number], ambient: [number, number, number]][] = [
  [1, [1, 2], [1, 3, 1]],
  [3, [1, 2], [2, 6, 2]],
  [6, [1, 3], [4, 8, 3]],
  [8, [2, 3], [6, 10, 4]],
  [12, [4, 4], [8, 12, 6]],
];

/**
 * CSS pixels per unit of the elevation units whose length is fixed in the cell's scene: `pt`
 * is 4/3 px (CSS Values 4 §6.2), `rem` the root's initial `medium` font size of 16px, `em` the
 * scene's 20px font, `dp` one CSS pixel and `sp` one CSS pixel times the font scale 1.5 every
 * cell renders at. The other font units depend on the font's metrics and the screen units on
 * the view, so the reference has no level for them.
 */
const ELEVATION_PX: Record<string, number> = { px: 1, dp: 1, sp: 1.5, pt: 4 / 3, rem: 16, em: 20 };

/**
 * The cell amount of an elevation unit: level 6, with the contrast twice as long at level 12.
 * A unit without a fixed length keeps the shared small length.
 */
function elevationAmount(unit: string): number {
  const factor = ELEVATION_PX[unit];
  return factor === undefined ? smallLength(unit) : 6 / factor;
}

/**
 * The shadows of the box's elevation level from the levels' light. CSS has no shadow of a
 * light source (`elevationLight: window` or `overhead`), whose band fades by a falloff of its
 * own rather than a blur, so a box under one gets no shadow of this row.
 */
function elevationCss(values: Record<string, Json>): string[] {
  const light = values.elevationLight;
  if (light && !(light.kind === "keyword" && light.value === "levels")) return [];
  const own = values.elevation;
  const factor = own?.kind === "length" ? ELEVATION_PX[own.unit] : undefined;
  if (factor === undefined) return [];
  const level = LEVELS.find(([height]) => Math.abs(height - Number(own.value) * factor) < 1e-3);
  if (!level) return [];
  const color = (property: string) =>
    values[property]?.kind === "color" ? String(values[property].value) : "#000000";
  const mix = (base: string, share: number) => `color-mix(in srgb, ${base} ${share}%, transparent)`;
  const [, [keyY, keyBlur], [y, blur, spread]] = level;
  return [
    `box-shadow: 0px ${y}px ${blur}px ${spread}px ${mix(color("elevationAmbientColor"), 15)}, 0px ${keyY}px ${keyBlur}px 0px ${mix(color("elevationSpotColor"), 30)}`,
  ];
}

function raisedRows(): Record<string, CellRow> {
  const raised = (style: Style) => card({ background: "#ffffff", borderRadius: "12px", ...style });
  const mapping = "reference page writes the published Material elevation level as two CSS box shadows";
  return {
    elevation: row({
      value: "6px",
      contrast: "12px",
      lengthAmount: elevationAmount,
      lengthContrast: (amount) => amount * 2,
      scene: raised({}),
      css: (_input, _view, values) => elevationCss(values),
      mapping,
    }),
    elevationSpotColor: row({
      value: "#0000ff",
      contrast: "#ff0000",
      scene: raised({ elevation: "12px" }),
      css: (_input, _view, values) => elevationCss(values),
      mapping,
    }),
    // The levels' light against a window's, which the reference cannot draw: the cells show
    // that an inherited or token light of levels draws the level's shadows.
    elevationLight: row({
      value: "levels",
      contrast: "window",
      scene: raised({ elevation: "12px" }),
      css: (_input, _view, values) => elevationCss(values),
      mapping,
    }),
    elevationAmbientColor: row({
      value: "#ff0000",
      contrast: "#00aa00",
      scene: raised({ elevation: "12px" }),
      css: (_input, _view, values) => elevationCss(values),
      mapping,
    }),
  };
}

const gradient = (angle: number, ...colors: string[]): Json => ({
  kind: "linearGradient",
  angle,
  stops: colors.map((color) => ({ color })),
});
const edges = (amount: number | string) => ({
  top: amount,
  right: amount,
  bottom: amount,
  left: amount,
});
const nineSlice = (source: Json, slice: number, repeat: string): Json => ({
  kind: "nineSlice",
  source,
  slice: edges(slice),
  width: edges(1),
  outset: edges(0),
  repeat: { x: repeat, y: repeat },
});

/** CSS Backgrounds 3 §6: the parts of a nine-slice image as border image longhands. */
function nineSliceCss(prefix: string, input: Json): string[] {
  if (input.kind === "keyword") return [`${prefix}: ${input.value}`];
  if (input.kind !== "nineSlice" || input.source?.kind !== "linearGradient") return [];
  const side = (amounts: Json) =>
    ["top", "right", "bottom", "left"].map((name) => amounts[name]).join(" ");
  const stops = (input.source.stops as Json[]).map((stop) => stop.color).join(", ");
  return [
    `${prefix}-source: linear-gradient(${input.source.angle}deg, ${stops})`,
    `${prefix}-slice: ${side(input.slice)}${input.fill ? " fill" : ""}`,
    `${prefix}-width: ${side(input.width)}`,
    `${prefix}-outset: ${side(input.outset)}`,
    `${prefix}-repeat: ${input.repeat.x} ${input.repeat.y}`,
  ];
}

function imageRows(): Record<string, CellRow> {
  const bordered = card({ borderWidth: "12px", borderStyle: "solid", borderColor: "#888888" });
  return {
    borderImage: row(
      {
        value: nineSlice(gradient(45, "#ff0000", "#0000ff"), 10, "stretch"),
        contrast: nineSlice(gradient(0, "#00aa00", "#ffcc00"), 4, "repeat"),
        scene: bordered,
        css: (input) => nineSliceCss("border-image", input),
      },
      "border-image",
    ),
    maskBorder: row(
      {
        // Filled: an unfilled mask hides the middle, and with it a whole parent of the inherit cell.
        value: { ...nineSlice(gradient(90, "#000000", "#00000000"), 10, "stretch"), fill: true },
        contrast: nineSlice(gradient(0, "#000000", "#00000020"), 4, "repeat"),
        scene: bordered,
        css: (input) => nineSliceCss("-webkit-mask-box-image", input),
      },
      "-webkit-mask-box-image",
    ),
    reflection: row(
      {
        value: { kind: "reflection", direction: "below", offset: px(4) },
        contrast: { kind: "reflection", direction: "right", offset: px(2) },
        scene: () =>
          stage([target(div({ width: "60px", height: "40px", background: "#ff8000" }, "Ag"))]),
        css: (input, view) =>
          input.kind === "reflection"
            ? [
                `-webkit-box-reflect: ${input.direction} ${scalarCss({ kind: "length", ...input.offset }, view)}`,
              ]
            : input.kind === "keyword"
              ? // Chrome's `-webkit-box-reflect` does not parse `none`, its initial value.
                [`-webkit-box-reflect: ${input.value === "none" ? "initial" : input.value}`]
              : [],
      },
      "-webkit-box-reflect",
    ),
    boxShape: row(
      {
        value: insetShape(16),
        contrast: insetShape(4),
        scene: card({ borderWidth: "6px", borderStyle: "solid", borderColor: "#0000aa" }),
        css: (input: Json, view: View) => {
          if (input.kind === "keyword") return [`border-shape: ${input.value}`];
          const shape = clipShapeCss(input, view);
          return shape ? [`border-shape: ${shape}`] : [];
        },
      },
      "border-shape",
    ),
  };
}

const insetShape = (amount: number): Json => ({
  kind: "clipShape",
  clips: [
    {
      shape: {
        inset: { top: px(amount), right: px(amount), bottom: px(amount), left: px(amount) },
      },
    },
  ],
});

function flowRows(): Record<string, CellRow> {
  const cell = {
    borderWidth: "2px",
    borderStyle: "solid",
    borderColor: "#0000aa",
    background: "#ddddff",
    width: "40px",
    height: "24px",
  };
  return {
    boxDecorationBreak: simple("box-decoration-break", {
      value: "clone",
      contrast: "slice",
      scene: () =>
        stage([
          div({ width: "120px", lineHeight: "36px" }, [
            target(
              span(
                {
                  background: "#ffdd88",
                  ...framed,
                  borderRadius: "8px",
                  paddingStart: "8px",
                  paddingEnd: "8px",
                },
                "one two three",
              ),
            ),
          ]),
        ]),
    }),
    emptyCells: simple("empty-cells", {
      value: "hide",
      contrast: "show",
      scene: () =>
        stage([
          target(
            el("table", { borderCollapse: "separate" }, [
              el("tbody", {}, [
                el("tr", {}, [el("td", cell, "A"), el("td", cell)]),
                el("tr", {}, [el("td", cell), el("td", cell, "B")]),
              ]),
            ]),
          ),
        ]),
    }),
    resizeHandle: simple("resize", {
      value: "both",
      contrast: "none",
      // Chrome draws the same corner grip for one axis as for both.
      keywordContrast: { horizontal: "none", vertical: "none" },
      scene: card({
        overflowX: "hidden",
        overflowY: "hidden",
        borderWidth: "1px",
        borderStyle: "solid",
      }),
    }),
  };
}

/** CSS Overflow 4 §overflow-clip-margin: a box, then a length. */
function clipMarginCss(values: Record<string, Json>, view: View): string[] {
  const box =
    values.overflowClipBox?.kind === "keyword" ? String(values.overflowClipBox.value) : undefined;
  const margin = values.overflowClipMargin ? cssValue(values.overflowClipMargin, view) : undefined;
  if (box === "inherit" && (margin === undefined || margin === "inherit"))
    return ["overflow-clip-margin: inherit"];
  return [`overflow-clip-margin: ${box ?? "padding-box"} ${margin ?? "0px"}`];
}

function clipRows(): Record<string, CellRow> {
  const clipped = (style: Style) => () =>
    stage([
      target(
        div(
          {
            marginStart: "30px",
            marginTop: "20px",
            width: "60px",
            height: "40px",
            paddingTop: "6px",
            paddingStart: "6px",
            background: "#ddddff",
            overflowX: "clip",
            overflowY: "clip",
            ...style,
          },
          [
            div({
              marginStart: "-40px",
              marginTop: "-40px",
              width: "160px",
              height: "100px",
              background: "#ff8000",
            }),
          ],
        ),
      ),
    ]);
  return {
    overflowClipMargin: row(
      {
        value: "10px",
        contrast: "2px",
        ...SMALL_LENGTHS,
        scene: clipped({}),
        css: (_input, view, values) => clipMarginCss(values, view),
      },
      "overflow-clip-margin",
    ),
    overflowClipBox: row(
      {
        value: "content-box",
        contrast: "border-box",
        scene: clipped({ overflowClipMargin: "4px" }),
        css: (_input, view, values) => clipMarginCss(values, view),
      },
      "overflow-clip-margin",
    ),
  };
}

// At the container edge a cap has no crossing gap. Keep only the middle
// segment, with no other visible segment touching either end (CSS Gaps §3.3).
function interiorCaps(axis: "column" | "row") {
  const column = axis === "column";
  return {
    // The 4px rule loses another 30% of its crossing gap at the contrast value.
    minDifferentPixels: 4 * (column ? 6 : 9),
    scene: () =>
      stage([
        target(
          div(
            {
              display: "grid",
              width: "150px",
              gridTemplateColumns: { kind: "tracks", tracks: [px(30), px(30), px(30)] },
              gridTemplateRows: { kind: "tracks", tracks: [px(20), px(20), px(20)] },
              columnGap: "30px",
              rowGap: "20px",
              columnDividerVisibility: "between",
              rowDividerVisibility: "between",
              columnDividerBreak: "intersection",
              rowDividerBreak: "intersection",
              columnDividerStyle: "solid",
              rowDividerStyle: "solid",
              columnDividerWidth: "4px",
              rowDividerWidth: "4px",
              columnDividerColor: "#0000aa",
              rowDividerColor: "#cc0000",
            },
            [1, 2].map((line) =>
              div({
                gridColumnStart: column ? line : 2,
                gridRowStart: column ? 2 : line,
                background: line === 1 ? "#ddddff" : "#ffdddd",
              }),
            ),
          ),
        ),
      ]),
  };
}

function dividerRows(): Record<string, CellRow> {
  const grid =
    (style: Style, items = 6) =>
    () =>
      stage([
        target(
          div(
            {
              display: "grid",
              gridTemplateColumns: { kind: "tracks", tracks: [px(40), px(40), px(40)] },
              rowGap: "14px",
              columnGap: "14px",
              width: "148px",
              marginTop: "6px",
              marginStart: "6px",
              columnDividerStyle: "solid",
              columnDividerWidth: "4px",
              columnDividerColor: "#0000aa",
              rowDividerStyle: "solid",
              rowDividerWidth: "4px",
              rowDividerColor: "#cc0000",
              ...style,
            },
            Array.from({ length: items }, (_, index) =>
              div({ height: "24px", background: index % 2 ? "#ffdddd" : "#ddddff" }),
            ),
          ),
        ),
      ]);
  const out: Record<string, CellRow> = {};
  for (const axis of ["column", "row"] as const) {
    const name = (part: string) => `${axis}-rule-${part}`;
    const model = (part: string) => `${axis}Divider${part}`;
    out[model("Width")] = simple(name("width"), { value: "8px", contrast: "2px", scene: grid({}) });
    out[model("Style")] = simple(name("style"), {
      value: "dashed",
      contrast: "solid",
      scene: grid({ [model("Width")]: "6px" }),
    });
    out[model("Color")] = simple(name("color"), {
      value: "#00aa00",
      contrast: "#ff8800",
      scene: grid({}),
    });
    // Junction insets show where a divider breaks; Chrome draws `normal` as `none` in a grid.
    out[model("Break")] = simple(name("break"), {
      value: "intersection",
      contrast: "none",
      scene: grid({ [model("InsetJunctionStart")]: "4px", [model("InsetJunctionEnd")]: "4px" }),
    });
    // An empty last cell: `between` leaves out the segments beside it.
    out[model("Visibility")] = simple(name("visibility-items"), {
      value: "between",
      contrast: "all",
      scene: grid({}, 5),
    });
    for (const [part, css] of [
      ["InsetCapStart", "inset-cap-start"],
      ["InsetCapEnd", "inset-cap-end"],
      ["InsetJunctionStart", "inset-junction-start"],
      ["InsetJunctionEnd", "inset-junction-end"],
    ])
      out[model(part)] = simple(name(css), {
        value: "6px",
        contrast: "-4px",
        ...SMALL_LENGTHS,
        scene: grid({ [model("Break")]: "intersection" }),
        ...(part.startsWith("InsetCap") ? { percentScene: interiorCaps(axis) } : {}),
      });
  }
  out.dividerOverlap = simple("rule-overlap", {
    value: "column-over-row",
    contrast: "row-over-column",
    scene: grid({}),
  });
  return out;
}

export function boxRows(): Record<string, CellRow> {
  return {
    ...cornerRows(),
    ...raisedRows(),
    ...imageRows(),
    ...flowRows(),
    ...clipRows(),
    ...dividerRows(),
  };
}
