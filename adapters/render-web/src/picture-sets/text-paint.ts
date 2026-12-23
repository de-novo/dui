import { type Json } from "../cells.js";
import { type SceneNode } from "../fixturelib.js";
import { drawingPictures } from "../drawing-pictures.js";
import { Style, el, div, run, picture, pictures } from "./kit.js";

export function textPaintPictures(): void {
  {
    const big = (style: Style) => [
      div({ fontSize: "48px", fontWeight: 700, color: "#ff8000", ...style }, "Ag Moon"),
    ];
    pictures("textFillColor", ["currentcolor", "#0000ff", "#0000ff40"], big);
    pictures("textStrokeWidth", ["0px", "1px", "4px", "0.1em"], (style) =>
      big({ textStrokeColor: "#0000aa", ...style }),
    );
    pictures("textStrokeColor", ["currentcolor", "#0000ff", "#0000ff80"], (style) =>
      big({ textStrokeWidth: "3px", textFillColor: "#ffffff", ...style }),
    );
    pictures("glyphSmoothing", ["auto", "none", "grayscale", "subpixel"], (style) => [
      div(style, "Ag Moon small text"),
      div({ background: "#222222", color: "#eeeeee", ...style }, "Ag Moon small text"),
    ]);
    pictures("textMask", ["none", "disc", "circle", "square"], (style) => [
      div({ ...style }, "Ag Moon"),
      el("input", { width: "120px", ...style }, [], {
        type: "text",
        value: "secret",
      }),
    ]);
    for (const metric of ["ex-height", "cap-height", "ch-width", "ic-width", "ic-height"])
      picture("fontSizeAdjustMetric", metric, [
        div(
          {
            fontSizeAdjust: 0.7,
            fontSizeAdjustMetric: metric,
            background: "#eeeeee",
          },
          "Ag Moon",
        ),
      ]);
    pictures("fontSizeAdjust", ["none", "from-font", 0.4, 0.7], (style) => [
      div({ background: "#eeeeee", ...style }, "Ag Moon"),
      div({ fontFamily: "Times New Roman", background: "#ddddff", ...style }, "Ag Moon"),
    ]);
    const underlined = (style: Style) => [
      div(
        {
          marginStart: "20px",
          fontSize: "30px",
          textDecorationLine: "underline",
          textDecorationThickness: "3px",
          ...style,
        },
        [run("Ag Moon")],
      ),
    ];
    for (const side of ["Start", "End"])
      pictures(
        `textDecorationInset${side}`,
        ["0px", "10px", "-10px", "auto"],
        (style) =>
          // The keyword is the value of the whole property, so both ends carry it.
          underlined(
            style[`textDecorationInset${side}`] === "auto"
              ? {
                  textDecorationInsetStart: "auto",
                  textDecorationInsetEnd: "auto",
                }
              : style,
          ),
        false,
      );

    const clipped = (style: Style) => [
      div(
        {
          position: "absolute",
          top: "30px",
          left: "30px",
          width: "90px",
          height: "50px",
          paddingTop: "10px",
          paddingStart: "10px",
          borderWidth: "8px",
          borderStyle: "solid",
          borderColor: "#8888cc80",
          overflowX: "clip",
          overflowY: "clip",
          ...style,
        },
        [
          div({
            width: "200px",
            height: "100px",
            marginTop: "-40px",
            marginStart: "-40px",
            background: "#ff800080",
          }),
        ],
      ),
    ];
    pictures("overflowClipBox", ["padding-box", "content-box", "border-box"], clipped, false);
    // `flow-root` keeps the margin of its first child inside.
    pictures(
      "display",
      ["flow-root", "block"],
      (style) => [
        div({ width: "120px", background: "#40c0ff", ...style }, [
          div({ width: "60px", height: "30px", marginTop: "20px", background: "#ff8000" }),
        ]),
      ],
      false,
    );
    pictures("overflowClipMargin", ["0px", "10px", "1em"], clipped, false);
    picture(
      "overflowClipMargin",
      "from-the-content-box",
      clipped({ overflowClipBox: "content-box", overflowClipMargin: "6px" }),
    );

    // The language chooses the font that stands in for the missing Chinese characters.
    pictures("contentLanguage", ['"ja"', '"zh-Hans"', '"ko"'], (style) => [
      div({ fontSize: "48px", ...style }, "直骨"),
    ]);

    // Drawings: a canvas bitmap of 200 by 120 pixels, in a box of its size and in a smaller one.
    const canvas = (commands: Json[], box = { width: "200px", height: "120px" }): SceneNode => ({
      ...el("canvas", { display: "block", ...box }, undefined, {
        width: "200",
        height: "120",
      }),
      drawing: { source: "canvas-2d", width: 200, height: 120, commands },
    });
    for (const [name, commands] of drawingPictures) picture("drawing", name, [canvas(commands)]);
    const star = drawingPictures.find(([name]) => name === "fill-nonzero")?.[1] ?? [];
    picture("drawing", "scaled-bitmap", [canvas(star, { width: "100px", height: "60px" })]);
  }

  // ---- Fragmentation, float shapes and generated boxes ----------------------------------
}
