import { type SceneNode } from "../fixturelib.js";
import { Style, Content, el, div, span, run, picture, pictures, gradient, fill } from "./kit.js";

export function boxPictures(): void {
  pictures(
    "baselineSource",
    ["auto", "first", "last"],
    (style) => [
      div({ background: "#eeeeee" }, [
        run("A "),
        el(
          "span",
          {
            display: "inline-block",
            width: "50px",
            background: "#ddddff",
            ...style,
          },
          "one two",
        ),
        run(" B "),
        el(
          "span",
          {
            display: "inline-flex",
            width: "50px",
            background: "#ffdddd",
            ...style,
          },
          [div({}, "one two")],
        ),
      ]),
    ],
    false,
  );

  // ---- Boxes -----------------------------------------------------------------------------

  pictures(
    "containment",
    [
      "none",
      "size",
      "inline-size",
      "layout",
      "style",
      "paint",
      "size layout",
      "layout style paint",
      "size layout style paint",
    ],
    (style) => [
      div(
        {
          width: "110px",
          borderWidth: "2px",
          borderStyle: "solid",
          background: "#ddddff",
          ...style,
        },
        [
          div({
            width: "140px",
            height: "30px",
            marginTop: "12px",
            background: "#8888cc",
          }),
          div({
            position: "absolute",
            top: "0px",
            right: "0px",
            width: "14px",
            height: "14px",
            background: "#ff0000",
          }),
        ],
      ),
      div({ width: "40px", height: "10px", background: "#00aa00" }),
      div(
        {
          display: "inline-block",
          borderWidth: "1px",
          borderStyle: "solid",
          ...style,
        },
        "Ag",
      ),
    ],
    false,
  );
  for (const [property, side] of [
    ["containedIntrinsicWidth", "width"],
    ["containedIntrinsicHeight", "height"],
  ])
    pictures(
      property,
      ["none", "40px", "3em", "1.5rem"],
      (style) => [
        div(
          {
            display: "inline-block",
            [`min${side === "width" ? "Height" : "Width"}`]: "50px",
            containment: "size",
            borderWidth: "2px",
            borderStyle: "solid",
            background: "#ddddff",
            ...style,
          },
          "Ag Moon",
        ),
      ],
      false,
    );
  pictures(
    "contentVisibility",
    ["visible", "auto", "hidden"],
    (style) => [
      div(
        {
          width: "120px",
          borderWidth: "2px",
          borderStyle: "solid",
          background: "#ddddff",
          ...style,
        },
        [div({ width: "160px", height: "20px", background: "#8888cc" }), div({}, "Ag Moon")],
      ),
      div({ width: "60px", height: "10px", background: "#00aa00" }),
      div(
        {
          width: "80px",
          containedIntrinsicHeight: "24px",
          background: "#ffdddd",
          ...style,
        },
        "two lines here",
      ),
    ],
    false,
  );

  {
    const box = {
      width: "120px",
      height: "50px",
      borderWidth: "1px",
      borderStyle: "solid",
      background: "#eeeeee",
    };
    pictures(
      "resizeHandle",
      ["none", "both", "horizontal", "vertical"],
      (style) => [div({ ...box, overflowX: "hidden", overflowY: "hidden", ...style }, "Ag")],
      false,
    );
    // CSS Basic User Interface 4 §5.1: only a scroll container can be resized.
    picture("resizeHandle", "both-visible-overflow", [div({ ...box, resizeHandle: "both" }, "Ag")]);
    picture("resizeHandle", "both-auto-overflow", [
      div({ ...box, overflowX: "auto", overflowY: "auto", resizeHandle: "both" }, "Ag"),
    ]);
    picture("resizeHandle", "both-rtl", [
      div(
        {
          ...box,
          overflowX: "hidden",
          overflowY: "hidden",
          writingDirection: "rtl",
          resizeHandle: "both",
        },
        "Ag",
      ),
    ]);
  }

  {
    const words = (style: Style, extra: Style = {}) => [
      div({ width: "120px", lineHeight: "36px", paddingStart: "8px" }, [
        span(
          {
            background: "#ffdd88",
            borderWidth: "3px",
            borderStyle: "solid",
            borderColor: "#aa0000",
            borderRadius: "8px",
            paddingStart: "8px",
            paddingEnd: "8px",
            ...extra,
            ...style,
          },
          "one two three four",
        ),
      ]),
    ];
    pictures("boxDecorationBreak", ["slice", "clone"], (style) => words(style), false);
    for (const name of ["slice", "clone"]) {
      picture(
        "boxDecorationBreak",
        `${name}-gradient`,
        words(
          { boxDecorationBreak: name },
          { fillLayers: fill(gradient(90, "#ff8888", "#8888ff")) },
        ),
      );
      picture(
        "boxDecorationBreak",
        `${name}-shadow`,
        words(
          { boxDecorationBreak: name },
          { shadowX: "4px", shadowY: "4px", shadowColor: "#00000080" },
        ),
      );
    }
  }

  {
    const cell = {
      borderWidth: "2px",
      borderStyle: "solid",
      borderColor: "#0000aa",
      background: "#ddddff",
      width: "50px",
      height: "24px",
    };
    pictures("emptyCells", ["show", "hide"], (style) => [
      el("table", { borderCollapse: "separate", ...style }, [
        el("tbody", {}, [
          el("tr", {}, [el("td", cell, "A"), el("td", cell)]),
          el("tr", {}, [el("td", cell), el("td", cell, "B")]),
        ]),
      ]),
    ]);
  }

  for (const corner of ["TopLeft", "TopRight", "BottomRight", "BottomLeft"])
    pictures(
      `corner${corner}Shape`,
      ["square", "notch", 1, 2, 0, -1, 0.5, 5],
      (style) => [
        div({
          width: "120px",
          height: "80px",
          borderWidth: "4px",
          borderStyle: "solid",
          borderColor: "#aa0000",
          background: "#ddddff",
          borderRadius: "30px",
          ...style,
        }),
      ],
      false,
    );

  {
    // A corner whose vertical radius is not its horizontal one (CSS Backgrounds 3 §4.1).
    const corners = ["TopLeft", "TopRight", "BottomRight", "BottomLeft"];
    const box = (style: Style, children?: Content) => [
      div(
        {
          position: "absolute",
          left: "50px",
          top: "30px",
          width: "120px",
          height: "80px",
          background: "#ddddff",
          ...style,
        },
        children,
      ),
    ];
    const border = {
      borderWidth: "4px",
      borderStyle: "solid",
      borderColor: "#aa0000",
    };
    for (const corner of corners)
      pictures(`border${corner}RadiusY`, ["10px", "50%", "0px", "auto"], (style) =>
        box({ ...border, [`border${corner}Radius`]: "40px", ...style }),
      );
    const all = (horizontal: string, vertical: string): Style =>
      Object.fromEntries(
        corners.flatMap((corner) => [
          [`border${corner}Radius`, horizontal],
          [`border${corner}RadiusY`, vertical],
        ]),
      );
    const flat = all("40px", "15px");
    const scenes: [name: string, style: Style, children?: SceneNode[]][] = [
      ["fill", flat],
      ["overfull", all("90px", "30px")],
      ["uneven-border", { ...flat, ...border, borderLeftWidth: "12px", borderBottomWidth: "0px" }],
      ["dashed-border", { ...flat, ...border, borderStyle: "dashed" }],
      [
        "outline",
        {
          ...flat,
          outlineWidth: "5px",
          outlineStyle: "solid",
          outlineColor: "#0000aa",
        },
      ],
      ["shadow", { ...flat, shadowX: "6px", shadowY: "6px", shadowColor: "#00000080" }],
      ["inset-shadow", { ...flat, boxShadow: "inset 0 0 0 6px #00aa00" }],
      [
        "clip",
        { ...flat, overflowX: "hidden", overflowY: "hidden" },
        [div({ width: "120px", height: "80px", background: "#ff8800" })],
      ],
    ];
    for (const [name, style, children] of scenes)
      picture("borderTopLeftRadiusY", name, box(style, children));
  }

  // The outer edge of an outline around concave corners, and an outline wider than a corner.
  for (const [name, style] of [
    ["-1-outline", { borderRadius: "30px", outlineWidth: "8px" }],
    ["-2-outline-offset", { borderRadius: "36px", outlineWidth: "6px", outlineOffset: "5px" }],
    ["-1-outline-wide", { borderRadius: "8px", outlineWidth: "14px" }],
  ] as const)
    picture("cornerTopLeftShape", name, [
      div({
        position: "absolute",
        left: "40px",
        top: "34px",
        width: "130px",
        height: "80px",
        background: "#ddddff",
        outlineStyle: "solid",
        outlineColor: "#aa0000",
        cornerTopLeftShape: name.startsWith("-2") ? -2 : -1,
        cornerBottomRightShape: -1,
        ...style,
      }),
    ]);

  {
    // A raised card: the published Material levels, one height between them, and colors.
    const card = (style: Style) => [
      div({
        position: "absolute",
        left: "50px",
        top: "40px",
        width: "120px",
        height: "70px",
        background: "#ffffff",
        borderRadius: "12px",
        ...style,
      }),
    ];
    pictures("elevation", ["1px", "3px", "6px", "8px", "12px", "4px"], card, false);
    pictures(
      "elevationSpotColor",
      ["#0000ff"],
      (style) => card({ elevation: "8px", ...style }),
      false,
    );
    pictures(
      "elevationAmbientColor",
      ["#ff0000"],
      (style) => card({ elevation: "12px", boxShadow: "0 0 0 2px #00aa00", ...style }),
      false,
    );
  }

  pictures(
    "marginTrim",
    ["none", "block-start", "block-end", "block-start block-end"],
    (style) => [
      div(
        {
          width: "120px",
          borderWidth: "2px",
          borderStyle: "solid",
          background: "#ddddff",
          ...style,
        },
        [
          div({
            marginTop: "14px",
            marginBottom: "14px",
            height: "20px",
            background: "#8888cc",
          }),
          div({
            marginTop: "10px",
            marginBottom: "18px",
            height: "20px",
            background: "#8888cc",
          }),
        ],
      ),
    ],
    false,
  );

  {
    // Three anchored boxes: one that overflows its containing block, one whose anchor a scroll
    // container clips, and one whose default anchor is missing.
    const anchor = (style: Style) =>
      div({ width: "40px", height: "20px", background: "#8888cc", ...style });
    const target = (background: string, style: Style) =>
      div({
        position: "absolute",
        width: "30px",
        height: "30px",
        background,
        ...style,
      });
    const clipper = {
      overflowX: "hidden",
      overflowY: "hidden",
      width: "50px",
      height: "50px",
    };
    pictures(
      "placementVisibility",
      ["always", "anchor-valid", "anchor-visible", "no-overflow"],
      (style) => [
        div(
          {
            position: "relative",
            width: "200px",
            height: "120px",
            background: "#eeeeee",
          },
          [
            anchor({ anchorName: "--overflowing", marginStart: "150px" }),
            div({ ...clipper, background: "#ddddff" }, [
              anchor({ anchorName: "--clipped", marginTop: "60px" }),
            ]),
            target("#cc4444", {
              placementAnchor: "--overflowing",
              placementArea: "span-all right",
              ...style,
            }),
            target("#44aa44", {
              placementAnchor: "--clipped",
              placementArea: "center right",
              ...style,
            }),
            target("#4444cc", {
              placementAnchor: "--missing",
              top: "80px",
              left: "100px",
              ...style,
            }),
          ],
        ),
      ],
      false,
    );
  }

  {
    // A row of links to the sections of a scroller. Without `:target-current` rules the group
    // only decides which link is current; nothing is drawn differently.
    const link = (target: string) =>
      el(
        "a",
        {
          display: "inline-block",
          width: "40px",
          height: "20px",
          background: "#8888cc",
        },
        [],
        {
          href: `#${target}`,
        },
      );
    const section = (id: string, background: string) =>
      div({ height: "60px", background }, [], { id });
    pictures(
      "scrollMarkers",
      ["none", "auto"],
      (style) => [
        div({ width: "200px", ...style }, [link("one"), link("two")]),
        div({ overflowY: "auto", width: "200px", height: "60px" }, [
          section("one", "#ddddff"),
          section("two", "#ffdddd"),
        ]),
      ],
      false,
    );
  }

  pictures(
    "balancedLineCount",
    [1, 2, 3],
    (style) => [
      div(
        {
          display: "flex",
          wrap: "balance",
          width: "220px",
          background: "#eeeeee",
          ...style,
        },
        [60, 80, 40, 90, 50].map((width, index) =>
          div({
            width: `${width}px`,
            height: "20px",
            background: index % 2 ? "#8888cc" : "#cc8888",
          }),
        ),
      ),
    ],
    false,
  );

  // ---- Columns and dividers --------------------------------------------------------------
}
