import { readFileSync } from "node:fs";
import { join } from "node:path";
import { type Json } from "../cells.js";
import { type SceneNode } from "../fixturelib.js";
import { CELL_IMAGES_DIR, cellImageReference, imageCellValue } from "../image-values.js";
import {
  files,
  Style,
  el,
  div,
  span,
  run,
  picture,
  pictures,
  CHECKER,
  gradient,
  fill,
  RED_SVG,
} from "./kit.js";

export function columnPictures(): void {
  {
    const block = (index: number, style: Style = {}) =>
      div({
        height: `${20 + 10 * (index % 3)}px`,
        background: ["#d04040", "#40a040", "#4060d0"][index % 3],
        ...style,
      });
    const columns = (style: Style, content: SceneNode[]) => [
      div({ width: "220px", columnCount: 2, columnGap: "20px", ...style }, content),
    ];
    const six = [0, 1, 2, 3, 4, 5].map((index) => block(index));
    picture("columnCount", "2-blocks", columns({}, six));
    picture(
      "columnDividerStyle",
      "solid-blocks",
      columns(
        {
          columnDividerWidth: "4px",
          columnDividerStyle: "solid",
          columnDividerColor: "#ff0000",
        },
        six,
      ),
    );
    picture(
      "breakBefore",
      "column-margin",
      columns({}, [block(0), block(1, { breakBefore: "column", marginTop: "16px" }), block(2)]),
    );
    picture(
      "columnSpan",
      "all-blocks",
      columns({}, [
        block(0),
        div({ height: "10px", background: "#000000", columnSpan: "all" }),
        block(1),
        block(2),
      ]),
    );
    picture(
      "columnCount",
      "2-text",
      columns({ fontSize: "16px" }, [
        el("p", { marginTop: "0px", marginBottom: "0px" }, Array(16).fill("aaa").join(" ")),
      ]),
    );
    // A background runs on from column to column, also seen through the text.
    const lines = (count: number) => Array(count).fill("aaa").join(" ");
    picture(
      "fillLayers",
      "gradient-columns",
      columns({ columnCount: 3, fontSize: "16px" }, [
        el(
          "p",
          {
            marginTop: "0px",
            fillLayers: fill(gradient(180, "#ff0000", "#0000ff")),
          },
          lines(28),
        ),
      ]),
    );
    picture(
      "backgroundClip",
      "text-columns",
      columns({ fontSize: "24px" }, [
        el(
          "p",
          {
            marginTop: "0px",
            fillLayers: fill(gradient(180, "#ff0000", "#0000ff")),
            backgroundClip: "text",
            color: "#00000000",
          },
          lines(10),
        ),
      ]),
    );
    // The text starts at a quarter and at three quarters of a pixel, and stays there.
    picture(
      "backgroundClip",
      "text-parts-of-a-pixel",
      [20.25, 20.75].map((start) =>
        div(
          {
            marginStart: `${start}px`,
            width: "120px",
            fontSize: "14px",
            fillLayers: fill(gradient(90, "#ff0000", "#0000ff")),
            backgroundClip: "text",
            color: "#00000000",
          },
          [span({}, "Illumination")],
        ),
      ),
    );
    picture("boxDecorationBreak", "clone-start-edges", [
      div({ width: "120px", fontSize: "16px" }, [
        span(
          {
            boxDecorationBreak: "clone",
            borderTopWidth: "2px",
            borderTopStyle: "solid",
            borderTopColor: "#000000",
            borderLeftWidth: "2px",
            borderLeftStyle: "solid",
            borderLeftColor: "#000000",
            paddingStart: "6px",
            background: "#ffe080",
          },
          "clone ".repeat(8).trim(),
        ),
      ]),
    ]);

    const circle = (radius: number, referenceBox?: string): Json => ({
      kind: "clipShape",
      clips: [
        {
          shape: { circle: { radius: { value: radius, unit: "percent" } } },
          ...(referenceBox ? { referenceBox } : {}),
        },
      ],
    });
    const ellipse: Json = {
      kind: "clipShape",
      clips: [
        {
          shape: {
            ellipse: {
              radiusX: { value: 30, unit: "px" },
              radiusY: { value: 50, unit: "percent" },
            },
          },
        },
      ],
    };
    const inset: Json = {
      kind: "clipShape",
      clips: [
        {
          shape: {
            inset: {
              top: { value: 10, unit: "px" },
              right: { value: 30, unit: "px" },
              bottom: { value: 10, unit: "px" },
              left: { value: 0, unit: "px" },
            },
          },
        },
      ],
    };
    const floated = (style: Style) => [
      div({ width: "220px", fontSize: "16px" }, [
        div({
          float: "left",
          width: "90px",
          height: "90px",
          background: "#c0d0ff",
          ...style,
        }),
        el("p", { marginTop: "0px" }, Array(40).fill("aa").join(" ")),
      ]),
    ];
    for (const [name, shape] of [
      ["none", "none"],
      ["circle", circle(50)],
      ["circle-content-box", circle(50, "contentBox")],
      ["ellipse", ellipse],
      ["inset", inset],
    ] as const)
      picture("wrapShape", name, floated({ wrapShape: shape }));
    pictures(
      "wrapShapeMargin",
      ["0px", "10px", "10%"],
      (style) => floated({ wrapShape: circle(40), ...style }),
      false,
    );
    // Float areas from the alpha of a picture and of gradients (CSS Shapes 1 §6.1), the
    // picture with a margin, and a ramp cut at two thresholds (§6.2).
    const asset = cellImageReference();
    files.set(String(asset.asset), readFileSync(join(CELL_IMAGES_DIR, "cell-triangle.png")));
    for (const form of ["url", "linearGradient", "radialGradient", "conicGradient"])
      picture("wrapShape", `image-${form}`, floated({ wrapShape: imageCellValue(form) }));
    picture(
      "wrapShapeMargin",
      "image-6px",
      floated({ wrapShape: imageCellValue("url"), wrapShapeMargin: "6px" }),
    );
    const ramp: Json = {
      kind: "image",
      paint: {
        kind: "linearGradient",
        angle: 90,
        stops: [
          { color: "#000000", start: { value: 0, unit: "percent" } },
          { color: "#00000000", start: { value: 100, unit: "percent" } },
        ],
      },
    };
    pictures(
      "wrapShapeImageThreshold",
      [0, 0.3, 0.6],
      (style) => floated({ wrapShape: ramp, ...style }),
      false,
    );

    // A drop cap and a first line from `::first-letter` and `::first-line` rules.
    const text = `Hello ${Array(24).fill("aa").join(" ")}`;
    picture("float", "first-letter", [
      div({ width: "220px", fontSize: "16px" }, [
        {
          ...el("p", { marginTop: "0px" }, text),
          generatedBoxes: {
            firstLetter: el("dui:first-letter", {
              fontSize: "48px",
              float: "left",
              color: "#c02020",
            }),
          },
        },
      ]),
    ]);
    // Drop caps from `::first-letter { initial-letter: <size> <sink> }`.
    const dropCap = (style: Style) => [
      div({ width: "220px", fontSize: "16px" }, [
        {
          ...el("p", { marginTop: "0px" }, text),
          generatedBoxes: {
            firstLetter: el("dui:first-letter", { color: "#c02020", ...style }),
          },
        },
      ]),
    ];
    picture("initialLetterSize", "normal", dropCap({ initialLetterSize: "normal" }));
    picture("initialLetterSize", "3", dropCap({ initialLetterSize: 3 }));
    picture("initialLetterSize", "2.5", dropCap({ initialLetterSize: 2.5 }));
    picture("initialLetterSink", "2", dropCap({ initialLetterSize: 3, initialLetterSink: 2 }));
    picture("color", "first-line", [
      div({ width: "220px", fontSize: "16px" }, [
        {
          ...el("p", { marginTop: "0px" }, text),
          generatedBoxes: {
            firstLine: el("dui:first-line", { color: "#c02020" }),
          },
        },
      ]),
    ]);
    // The first line can be in a nested block, before a block sibling or in a list item.
    const firstLine = (children: SceneNode[], own?: string) => [
      div({ width: "220px", fontSize: "16px" }, [
        {
          ...div({}, own),
          children,
          generatedBoxes: {
            firstLine: el("dui:first-line", { color: "#c02020" }),
          },
        },
      ]),
    ];
    picture("color", "first-line-nested", firstLine([el("p", { marginTop: "0px" }, text)]));
    // Text of its own before a block: the reference page must not give it an element.
    picture(
      "color",
      "first-line-before-block",
      firstLine([el("p", { marginTop: "0px" }, "second")], "Hello aa aa"),
    );
    picture(
      "color",
      "first-line-list-item",
      firstLine([el("ul", { marginTop: "0px", fontFamily: "Arial" }, [el("li", {}, text)])]),
    );
    picture("verticalAlign", "before-image", [
      div({ width: "220px", fontSize: "16px" }, [
        {
          ...div({}, "after"),
          generatedBoxes: {
            before: el("dui:before", {}, [
              el("img", { width: "20px", height: "16px" }, [], {
                src: CHECKER,
                assetSrc: CHECKER,
                alt: "",
                intrinsicWidth: 5,
                intrinsicHeight: 4,
              }),
              run(" x "),
            ]),
          },
        },
      ]),
    ]);
  }

  {
    // The content list of a flex or grid `::before` box is one anonymous item.
    const dot = () =>
      el("img", {}, [], {
        src: RED_SVG,
        assetSrc: RED_SVG,
        alt: "",
        intrinsicWidth: 20,
        intrinsicHeight: 10,
      });
    const generated = (name: string, style: Style, content: () => SceneNode[]) =>
      picture("display", `before-${name}`, [
        {
          ...div({ width: "220px", fontSize: "16px", background: "#ddddff" }),
          generatedBoxes: { before: el("dui:before", style, content()) },
        },
      ]);
    generated("flex-column", { display: "flex", direction: "column" }, () => [dot(), run("x")]);
    generated("flex-between", { display: "flex", justifyContent: "spaceBetween" }, () => [
      run("x"),
      dot(),
    ]);
    generated("flex-tall", { display: "flex", height: "40px" }, () => [dot()]);
    generated("grid-tall", { display: "grid", height: "40px" }, () => [dot()]);
  }
}
