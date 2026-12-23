import { createHash } from "node:crypto";
import { type Json } from "../cells.js";
import { Style, files, el, div, run, picture, pictures, png, checkerPaint } from "./kit.js";

export function imagePictures(): void {
  {
    // A 20x10 image of four coloured quarters, so a crop shows which part it keeps.
    const quarters = png(20, 10, (x, y) =>
      x < 10 ? (y < 5 ? [220, 0, 0] : [0, 160, 0]) : y < 5 ? [0, 0, 220] : [240, 180, 0],
    );
    const quartersHash = createHash("sha256").update(quarters).digest("hex");
    const QUARTERS = `asset-${quartersHash}.png`;
    files.set(QUARTERS, quarters);
    const length = (value: number, unit = "px") => ({ value, unit });
    const zero = length(0);
    const shape = (shape: Json): Json => ({
      kind: "clipShape",
      clips: [{ shape }],
    });
    const cropped = (style: Style) => [
      el("img", { display: "block", ...style }, [], {
        src: QUARTERS,
        assetSrc: QUARTERS,
        alt: "",
        intrinsicWidth: 20,
        intrinsicHeight: 10,
      }),
    ];
    for (const [name, crop, size] of [
      ["none", "none", { width: "160px" }],
      [
        "inset",
        shape({
          inset: {
            top: zero,
            right: length(50, "percent"),
            bottom: zero,
            left: zero,
          },
        }),
        { width: "80px" },
      ],
      [
        "xywh",
        shape({
          xywh: {
            x: length(5),
            y: length(2),
            width: length(10),
            height: length(6),
          },
        }),
        { width: "100px" },
      ],
      [
        "rect",
        shape({
          rect: {
            top: length(5),
            right: length(20),
            bottom: length(10),
            left: length(10),
          },
        }),
        { width: "100px" },
      ],
      [
        "inset-contain",
        shape({
          inset: {
            top: zero,
            right: zero,
            bottom: zero,
            left: length(50, "percent"),
          },
        }),
        {
          display: "inline-block",
          verticalAlign: "top",
          width: "160px",
          height: "80px",
          replacedContentFit: "contain",
          background: "#dddddd",
        },
      ],
    ] as const)
      picture("imageCrop", name, cropped({ imageCrop: crop, ...size }));
    for (const [name, resolution] of [
      ["1", 1],
      ["2", 2],
      ["0.5", 0.5],
    ] as const)
      picture("imageResolution", name, cropped({ imageResolution: resolution }));
    // Paint over a box's content: the text, an inner positioned box and the border all lie
    // under it; a later positioned sibling lies over it.
    const veil = (...layers: Json[]): Json => ({ kind: "fillLayers", layers });
    const half = { kind: "solid", color: "#0000ff80" };
    const covered = (style: Style, later = false) => [
      div(
        {
          width: "120px",
          height: "50px",
          paddingTop: "8px",
          paddingEnd: "8px",
          paddingBottom: "8px",
          paddingStart: "8px",
          borderWidth: "4px",
          borderStyle: "solid",
          borderColor: "#333333",
          borderRadius: "10px",
          background: "#ffe0a0",
          fontFamily: "monospace",
          fontSize: "10px",
          lineHeight: "12px",
          letterSpacing: "-0.822px",
          ...style,
        },
        [
          run("Ag Ag"),
          div({
            position: "relative",
            left: "30px",
            width: "40px",
            height: "20px",
            background: "#00a000",
          }),
        ],
      ),
      ...(later
        ? [
            div({
              position: "relative",
              top: "-40px",
              left: "60px",
              width: "40px",
              height: "20px",
              background: "#d00000",
            }),
          ]
        : []),
    ];
    for (const [name, style, later] of [
      ["none", { foregroundLayers: "none" }, false],
      ["solid", { foregroundLayers: veil({ paint: half }) }, false],
      [
        "content-box",
        {
          foregroundLayers: veil({
            paint: {
              kind: "linearGradient",
              angle: 90,
              stops: [{ color: "#ff000080" }, { color: "#0000ff80" }],
            },
            origin: "contentBox",
            clip: "paddingBox",
          }),
        },
        false,
      ],
      [
        "image",
        {
          foregroundLayers: veil({
            paint: checkerPaint,
            size: { kind: "contain" },
          }),
        },
        false,
      ],
      ["later", { foregroundLayers: veil({ paint: half }) }, true],
    ] as const)
      picture("foregroundLayers", name, covered(style, later));
    // Free outlines that the border, background and shadow follow (CSS Borders 4
    // border-shape). The box keeps its layout; its text is not clipped.
    const pc = (value: number) => length(value, "percent");
    const corners = (radius: number) => {
      const corner = { x: length(radius), y: length(radius) };
      return {
        topLeft: corner,
        topRight: corner,
        bottomRight: corner,
        bottomLeft: corner,
      };
    };
    const outline = (...clips: Json[]): Json => ({ kind: "clipShape", clips });
    const shaped = (style: Style) => [
      div(
        {
          marginTop: "24px",
          marginStart: "24px",
          width: "80px",
          height: "40px",
          background: "#ffe0a0",
          borderWidth: "6px",
          borderStyle: "solid",
          borderColor: "#0000c0",
          ...style,
        },
        [],
      ),
    ];
    for (const [name, style] of [
      ["none", { boxShape: "none" }],
      ["circle", { boxShape: outline({ shape: { circle: { radius: pc(50) } } }) }],
      [
        "two-insets",
        {
          boxShape: outline(
            {
              shape: {
                inset: {
                  top: zero,
                  right: zero,
                  bottom: zero,
                  left: zero,
                  round: corners(20),
                },
              },
            },
            {
              shape: {
                inset: {
                  top: length(10),
                  right: length(10),
                  bottom: length(10),
                  left: length(10),
                  round: corners(10),
                },
              },
            },
          ),
        },
      ],
      [
        "polygon",
        {
          boxShape: outline({
            shape: {
              polygon: {
                points: [
                  { x: zero, y: zero },
                  { x: pc(100), y: pc(50) },
                  { x: zero, y: pc(100) },
                ],
              },
            },
          }),
        },
      ],
      [
        "content-box",
        {
          boxShape: outline(
            {
              shape: {
                inset: {
                  top: length(-4),
                  right: length(-4),
                  bottom: length(-4),
                  left: length(-4),
                },
              },
              referenceBox: "contentBox",
            },
            {
              shape: {
                inset: { top: zero, right: zero, bottom: zero, left: zero },
              },
              referenceBox: "contentBox",
            },
          ),
          paddingTop: "5px",
          paddingBottom: "5px",
          paddingStart: "5px",
          paddingEnd: "5px",
        },
      ],
      [
        "shadow",
        {
          boxShape: outline({
            shape: { ellipse: { radiusX: pc(50), radiusY: pc(50) } },
          }),
          boxShadow: "3px 3px 0px 2px #ff0000",
        },
      ],
    ] as const)
      picture("boxShape", name, shaped(style));
    // A 12x12 image cut 3 pixels in: red corners, green-then-blue edges and a yellow-then-
    // magenta middle, so stretching and tiling show which part goes where.
    const nine = png(12, 12, (x, y) => {
      const edgeX = x < 3 || x > 8;
      const edgeY = y < 3 || y > 8;
      if (edgeX && edgeY) return [220, 0, 0];
      if (edgeY) return x < 6 ? [0, 160, 0] : [0, 0, 220];
      if (edgeX) return y < 6 ? [0, 160, 0] : [0, 0, 220];
      return x < 6 ? [240, 180, 0] : [200, 0, 200];
    });
    const NINE = `asset-${createHash("sha256").update(nine).digest("hex")}.png`;
    files.set(NINE, nine);
    const cut = (slice: Json | number, x: string, y = x) => ({
      kind: "imageSlice",
      slice: { top: slice, right: slice, bottom: slice, left: slice },
      repeat: { x, y },
    });
    for (const [name, slice, style] of [
      ["none", "none", {}],
      ["stretch", cut(3, "stretch"), {}],
      ["repeat", cut(3, "repeat"), {}],
      ["round", cut(3, "round"), {}],
      ["space", cut(3, "space"), {}],
      ["percent", cut(length(25, "percent"), "repeat", "stretch"), {}],
      ["small", cut(3, "stretch"), { width: "4px", height: "40px" }],
    ] as const)
      picture("imageSlice", name, [
        el(
          "img",
          {
            display: "block",
            width: "62px",
            height: "41px",
            imageSlice: slice,
            ...style,
          },
          [],
          {
            src: NINE,
            assetSrc: NINE,
            alt: "",
            intrinsicWidth: 12,
            intrinsicHeight: 12,
          },
        ),
      ]);
  }

  {
    // A frame of an embedded document keeps the default object size with every frame-sizing
    // value: Chrome 161 never resizes a frame by it (CSS Sizing 4 §frame-sizing).
    const frame = (style: Style) => [
      el("iframe", {
        display: "block",
        width: "200px",
        borderWidth: "4px",
        borderStyle: "solid",
        borderColor: "#0000aa",
        ...style,
      }),
    ];
    pictures(
      "embeddedContentSizing",
      ["auto", "content-width", "content-height", "content-inline-size", "content-block-size"],
      frame,
    );
  }

  // ---- Icons -----------------------------------------------------------------------------
}
