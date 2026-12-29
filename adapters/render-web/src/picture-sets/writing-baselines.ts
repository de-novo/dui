import { cellFont } from "../cell-fonts.js";
import { createHash } from "node:crypto";
import { type SceneNode } from "../fixturelib.js";
import { Style, files, sides, el, div, span, run, picture, pictures, png, CHECKER } from "./kit.js";

export function writingBaselinePictures(): void {
  {
    // Lines run along the inline axis and stack along the block axis, which the writing mode
    // turns (CSS Writing Modes 4 §3.1). The padding and the width of the second block show
    // which physical sides and axis each takes.
    const flow = (style: Style) => [
      div({ height: "120px", background: "#eeeeee", ...style }, [
        div({ background: "#ddddff", paddingTop: "6px", paddingStart: "10px" }, "Ab cd ef gh"),
        div({ background: "#ffdddd", width: "30px" }, "xy"),
      ]),
    ];
    pictures(
      "writingMode",
      ["horizontal-tb", "vertical-rl", "vertical-lr", "sideways-rl", "sideways-lr"],
      flow,
    );
    // Upright ideographs and sideways letters in one vertical line (`text-orientation: mixed`).
    for (const mode of ["vertical-rl", "vertical-lr"])
      picture("writingMode", `${mode}-mixed`, [
        div(
          {
            fontFamily: "Hiragino Sans",
            height: "140px",
            background: "#ddddff",
            writingMode: mode,
          },
          "国a国bc 12あ",
        ),
      ]);
    // A vertical line of several font sizes and families aligns them on the central
    // baseline (CSS Writing Modes 4 §4.2), not on the alphabetic one.
    for (const mode of ["vertical-rl", "vertical-lr"])
      picture("writingMode", `${mode}-font-sizes`, [
        div({ height: "160px", background: "#ddddff", writingMode: mode }, [
          run("Ab"),
          span({ fontSize: "32px", background: "#ffdddd" }, "Cd"),
          run("ef"),
          span({ fontFamily: "Hiragino Sans", fontSize: "24px" }, "国"),
        ]),
      ]);
    // Atomic boxes in a vertical line: their middle is their central baseline (CSS Inline 3
    // §4.2), on the line's central baseline.
    for (const mode of ["vertical-rl", "vertical-lr"])
      picture("writingMode", `${mode}-atomic`, [
        div({ height: "160px", background: "#ddddff", writingMode: mode }, [
          run("Ab"),
          el("img", { width: "20px", height: "12px" }, [], {
            src: CHECKER,
            assetSrc: CHECKER,
            alt: "",
            intrinsicWidth: 5,
            intrinsicHeight: 4,
          }),
          run("cd"),
          span({
            display: "inline-block",
            width: "30px",
            height: "14px",
            background: "#88cc88",
          }),
          run("ef"),
        ]),
      ]);
    // How the glyphs of a vertical line stand (CSS Writing Modes 4 §5.1): an upright cell
    // advances by the font's vertical advance, a sideways run by its horizontal advances.
    pictures("verticalGlyphOrientation", ["mixed", "upright", "sideways"], (style) => [
      div(
        {
          height: "160px",
          background: "#eeeeee",
          writingMode: "vertical-rl",
          ...style,
        },
        [
          div({ background: "#ddddff" }, "Ab 国x"),
          div({ fontFamily: "Hiragino Sans", background: "#ffdddd" }, "国a12あ"),
        ],
      ),
    ]);
    // Line rules of drafts Chrome does not implement: it places and breaks the lines as if
    // they were not set, and so does dui, which reports them.
    const paragraph = (style: Style) => [
      div(
        { width: "150px", background: "#eeeeee", ...style },
        "\u201cQuoted text, on two lines.\u201d",
      ),
    ];
    pictures(
      "hangingPunctuation",
      ["none", "first", "last", "first allow-end last", "force-end"],
      paragraph,
    );
    pictures("lineGridSnap", ["none", "baseline", "contain"], paragraph);
    pictures("avoidLineBreakInside", ["auto", "avoid"], (style) => [
      div({ width: "150px", background: "#eeeeee" }, [
        run("Text before "),
        span({ background: "#ddddff", ...style }, "an inline box"),
        run(" and after."),
      ]),
    ]);
    // Characters squeezed into one upright cell (§8.1).
    pictures("combinedUprightText", ["none", "all"], (style) => [
      div(
        {
          fontFamily: "Hiragino Sans",
          height: "140px",
          background: "#ddddff",
          writingMode: "vertical-rl",
        },
        [run("国"), span(style, "12"), run("国"), span(style, "123"), run("国")],
      ),
    ]);
  }

  {
    // Native text rules. The web renderer writes each as the plain CSS that draws it by the
    // platform's documented definition (src/native-text.ts).
    const lines = (style: Style, extra: Style = {}) => [
      div({ width: "150px", background: "#ddddff", ...extra, ...style }, "Two lines of some text"),
    ];
    pictures("firstBaselineOffset", ["none", "10px", "40px"], (style) => lines(style), false);
    pictures("lastBaselineOffset", ["none", "10px", "40px"], (style) => lines(style), false);
    pictures("minLines", [0, 1, 4], (style) => lines(style), false);
    pictures("minLineBoxHeight", ["none", "10px", "40px"], (style) =>
      lines(style, { lineHeight: "24px" }),
    );
    pictures("maxLineBoxHeight", ["none", "16px", "40px"], (style) =>
      lines(style, { lineHeight: "30px" }),
    );
    pictures("leadingDistribution", [0.5, 0, 1, "proportional"], (style) =>
      lines(style, { lineHeight: "48px" }),
    );
    pictures("paragraphSpacing", ["0px", "12px"], (style) => [
      div(
        {
          width: "200px",
          background: "#ddddff",
          whiteSpace: "pre-line",
          ...style,
        },
        "First\nSecond para\nThird",
      ),
    ]);
    const word = (style: Style) => [div({ background: "#ddddff", ...style }, "Glyph Ag")];
    pictures("glyphScaleX", [1, 1.5, 0.6], word);
    pictures("glyphSkewX", [0, 0.25, -0.25], word);
    const struck = (style: Style) => [
      div(
        {
          fontSize: "30px",
          textDecorationLine: "underline line-through",
          textDecorationColor: "#0000ff",
          ...style,
        },
        "Struck",
      ),
    ];
    pictures("lineThroughColor", ["auto", "#ff0000"], struck, false);
    pictures(
      "lineThroughStyle",
      ["auto", "solid", "double", "dotted", "dashed", "wavy"],
      struck,
      false,
    );
    pictures("textWidthBasis", ["available", "longest-line"], (style) => [
      div({ background: "#ddddff", whiteSpace: "pre-line", ...style }, "Ab\nA longer line"),
    ]);
  }

  {
    // Android `View.hasOverlappingRendering()`: a group fades the element as one image, so
    // the overlap of its children shows the front one only; per draw fades every step, so the
    // back child shows through the front one.
    pictures(
      "opacityCompositing",
      ["group", "per-draw"],
      (style) => [
        div(
          {
            position: "relative",
            width: "160px",
            height: "90px",
            opacity: 0.5,
            ...style,
          },
          [
            div({
              position: "absolute",
              left: "0px",
              top: "0px",
              width: "100px",
              height: "60px",
              background: "#ff0000",
            }),
            div(
              {
                position: "absolute",
                left: "50px",
                top: "30px",
                width: "100px",
                height: "60px",
                background: "#0000ff",
                color: "#ffffff",
              },
              "Ag",
            ),
          ],
        ),
      ],
      false,
    );
    // Flutter `FittedBox`: the one child is scaled into the box by `applyBoxFit`, centred.
    const fitted = (style: Style, width: string, height: string) =>
      div({ width: "70px", height: "70px", background: "#e0e0e0", ...style }, [
        div({ width, height, background: "#4080ff", color: "#ffffff" }, [span({}, "Fit")]),
      ]);
    pictures(
      "subtreeFit",
      ["normal", "fill", "contain", "cover", "fit-width", "fit-height", "none", "scale-down"],
      (style) => [
        div({ display: "flex", columnGap: "10px" }, [
          fitted(style, "112px", "56px"),
          fitted(style, "28px", "21px"),
          fitted(style, "21px", "42px"),
        ]),
      ],
      false,
    );
    // Android `View` fading edges: the content fades toward the edges it can scroll past.
    const stripes = (count: number) =>
      Array.from({ length: count }, (_, index) =>
        div({
          height: "20px",
          background: index % 2 === 0 ? "#ff8000" : "#0060ff",
        }),
      );
    const scroller = (style: Style) =>
      div({ display: "flex", columnGap: "10px", background: "#ffffff" }, [
        div(
          {
            width: "120px",
            height: "100px",
            overflowX: "hidden",
            overflowY: "hidden",
            ...style,
          },
          stripes(8),
        ),
        div(
          {
            width: "80px",
            height: "60px",
            overflowX: "hidden",
            overflowY: "hidden",
            ...style,
          },
          [div({ width: "200px", height: "60px", background: "#00a060" }, "Wide row")],
        ),
      ]);
    pictures("scrollEdgeEffect", ["none", "soft", "hard"], (style) => [scroller(style)], false);
    pictures(
      "scrollEdgeEffectLength",
      ["auto", "30px", "0px"],
      (style) => [scroller({ scrollEdgeEffect: "soft", ...style })],
      false,
    );
    // Android `Drawable.isAutoMirrored()`: image content mirrors in a right-to-left element.
    const quarters = png(20, 10, (x, y) =>
      x < 10 ? (y < 5 ? [220, 0, 0] : [0, 160, 0]) : y < 5 ? [0, 0, 220] : [240, 180, 0],
    );
    const asset = `asset-${createHash("sha256").update(quarters).digest("hex")}.png`;
    files.set(asset, quarters);
    const image = (style: Style) =>
      el("img", { display: "block", width: "80px", height: "40px", ...style }, [], {
        src: asset,
        assetSrc: asset,
        alt: "",
        intrinsicWidth: 20,
        intrinsicHeight: 10,
      });
    pictures(
      "contentMirroring",
      ["none", "rtl"],
      (style) => [div({ writingDirection: "rtl" }, [image(style)]), image(style)],
      false,
    );
    // Material `BottomAppBar` cradle, Flutter `BottomAppBar.notchMargin`: a round notch with
    // tangent fillets in one edge of the box (src/edge-cutout.ts).
    const notched = (style: Style, children: SceneNode[] = []) => [
      div(
        {
          marginTop: "20px",
          marginStart: "20px",
          width: "160px",
          height: "100px",
          background: "#2050d0",
          edgeCutoutEdge: "top",
          edgeCutoutRadius: "20px",
          edgeCutoutMargin: "4px",
          edgeCutoutFilletRadius: "8px",
          ...style,
        },
        children,
      ),
    ];
    pictures("edgeCutoutEdge", ["none", "top", "right", "bottom", "left"], notched, false);
    picture(
      "edgeCutoutEdge",
      "bordered",
      notched({
        borderWidth: "4px",
        borderStyle: "solid",
        borderColor: "#c02000",
      }),
    );
    picture("edgeCutoutEdge", "rounded", notched({ borderRadius: "30px" }));
    picture("edgeCutoutEdge", "wider", notched({ edgeCutoutMargin: "70px" }));
    picture("edgeCutoutEdge", "shadow", notched({ boxShadow: "0px 4px 8px 0px #00000080" }));
    picture(
      "edgeCutoutEdge",
      "clipped",
      notched({ overflowX: "hidden", overflowY: "hidden" }, [
        div({ height: "40px", background: "#f0a000" }),
      ]),
    );
    pictures("edgeCutoutCenter", ["50%", "30%", "40px"], notched, false);
    pictures("edgeCutoutRadius", ["0px", "12px", "30px"], notched, false);
    pictures("edgeCutoutMargin", ["0px", "10px"], notched, false);
    pictures(
      "edgeCutoutFilletRadius",
      ["0px", "8px", "60px"],
      (style) => notched({ edgeCutoutCenter: "50px", ...style }),
      false,
    );
    pictures("edgeCutoutOffset", ["0px", "12px", "-10px", "30px"], notched, false);
  }

  {
    // A family with one face only, so that bold and italic have to be made up.
    const face = {
      fontFamily: "Arial Unicode MS",
      fontSize: "30px",
      lineHeight: "44px",
    };
    pictures("fontSynthesisWeight", ["auto", "none"], (style) => [
      div({ ...face, fontWeight: 700, ...style }, "Ag Moon"),
      div({ ...face, fontWeight: 400, ...style }, "Ag Moon"),
    ]);
    pictures("fontSynthesisStyle", ["auto", "none"], (style) => [
      div({ ...face, fontStyle: "italic", ...style }, "Ag Moon"),
      div({ ...face, fontStyle: "normal", ...style }, "Ag Moon"),
    ]);
  }

  {
    // Small capitals from a font that has them (cell-caps.ttf, `smcp` and `c2sc`) and from one
    // that lacks them (cell-boxes.ttf), as expansion writes `font-variant-caps`: its keyword and
    // its features. Without them the font's capitals are made up at 0.7 of the size.
    const faces = {
      own: { family: "DuiCellCaps", fonts: [cellFont("cell-caps.ttf", "DuiCellCaps")] },
      made: { family: "DuiCellBoxes", fonts: [cellFont("cell-boxes.ttf", "DuiCellBoxes")] },
    };
    const tags: Record<string, string[]> = {
      "small-caps": ["smcp"],
      "all-small-caps": ["c2sc", "smcp"],
      "petite-caps": ["pcap"],
      unicase: ["unic"],
      "titling-caps": ["titl"],
    };
    const features = (list: string[]) => ({
      kind: "fontFeatures",
      settings: list.map((tag) => ({ tag, value: 1 })),
    });
    const text = (family: string, style: Style) =>
      div({ fontFamily: family, fontSize: "30px", lineHeight: "40px", ...style }, "Ab 1e");
    for (const [face, { family, fonts }] of Object.entries(faces)) {
      for (const [caps, list] of Object.entries(tags))
        picture(
          "fontVariantCaps",
          `${caps} ${face}`,
          [text(family, { fontVariantCaps: caps, fontFeatures: features(list) })],
          {},
          {},
          fonts,
        );
      picture(
        "fontSynthesisSmallCaps",
        `none ${face}`,
        [
          text(family, {
            fontVariantCaps: "small-caps",
            fontFeatures: features(["smcp"]),
            fontSynthesisSmallCaps: "none",
          }),
        ],
        {},
        {},
        fonts,
      );
    }
    // The same feature in font-feature-settings only: nothing is made up.
    picture(
      "fontFeatures",
      "smcp without the font",
      [text(faces.made.family, { fontFeatures: features(["smcp"]) })],
      {},
      {},
      faces.made.fonts,
    );
  }

  {
    // A colour font of our own whose three palettes are plain, for a light background and for
    // a dark background (cell-palette.ttf).
    const fonts = [cellFont("cell-palette.ttf", "DuiCellPalette")];
    const face = { fontFamily: "DuiCellPalette", fontSize: "40px", lineHeight: "48px" };
    for (const value of ["normal", "light", "dark"])
      picture("fontPalette", value, [div({ ...face, fontPalette: value }, "AB")], {}, {}, fonts);
    picture(
      "fontPalette",
      "inherit",
      [div({ fontPalette: "dark" }, [div({ ...face, fontPalette: "inherit" }, "AB")])],
      {},
      {},
      fonts,
    );
  }

  for (const [property, fit, limit] of [
    ["textFitMaximumSize", "grow", "150%"],
    ["textFitMinimumSize", "shrink", "80%"],
  ] as const)
    picture(property, limit, [
      div(
        {
          width: "200px",
          background: "#eeeeee",
          textFit: fit,
          [property]: limit,
        },
        "short",
      ),
      div(
        {
          width: "80px",
          background: "#ddddff",
          whiteSpace: "nowrap",
          textFit: fit,
          [property]: limit,
        },
        "a longer line",
      ),
    ]);
  picture("textFit", "mixed content", [
    div({ width: "200px", background: "#eeeeee", textFit: "grow", lineHeight: 1.2 }, [
      run("ab "),
      span(
        {
          background: "#ffcc00",
          ...sides("padding", [3, 3, 3, 3]),
          verticalAlign: "super",
        },
        "cd",
      ),
      span({ textDecorationLine: "underline", fontSize: "12px" }, " ef"),
    ]),
    div(
      {
        width: "160px",
        background: "#ddddff",
        textFit: "shrink per-line-all",
        whiteSpace: "pre",
      },
      "a first line that is long\nshort\nthe second long line",
    ),
  ]);
  pictures("textFit", ["none", "grow", "shrink", "grow per-line"], (style) => [
    div({ width: "200px", background: "#eeeeee", ...style }, "short"),
    div({ width: "100px", background: "#ddddff", whiteSpace: "nowrap", ...style }, "a longer line"),
  ]);

  {
    const ruby = (style: Style) => [
      div({ fontFamily: "Hiragino Sans", fontSize: "28px", lineHeight: "60px" }, [
        run("あ"),
        el("ruby", { background: "#ddddff", ...style }, [
          run("国"),
          el("rt", { fontSize: "14px" }, "ながいよみ"),
        ]),
        run("あ"),
        el("ruby", { background: "#ffdddd", ...style }, [
          run("国語文字"),
          el("rt", { fontSize: "14px" }, "ごぶ"),
        ]),
      ]),
    ];
    pictures("rubyPosition", ["over", "under"], ruby);
    pictures("rubyAlign", ["start", "center", "space-between", "space-around"], ruby);
    pictures("rubyOverhang", ["none", "spaces", "auto"], ruby);
  }
}
