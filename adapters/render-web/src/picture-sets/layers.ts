import { type Json } from "../cells.js";
import { type SceneNode } from "../fixturelib.js";
import {
  Style,
  px,
  turn,
  div,
  span,
  run,
  picture,
  selectionStyle,
  selecting,
  pictures,
  checkerPaint,
} from "./kit.js";

export function layerPictures(): void {
  {
    type Layer = Json;
    const layers = (...list: Layer[]): Json => ({
      kind: "fillLayers",
      layers: list,
    });
    const stop = (color: string, start?: Json, end?: Json): Json => ({
      color,
      ...(start ? { start } : {}),
      ...(end ? { end } : {}),
    });
    const percent = (amount: number): Json => ({
      value: amount,
      unit: "percent",
    });
    const at = (x: number, y: number): Json => ({
      x: { alignment: x },
      y: { alignment: y },
    });
    const linear = (angle: number, stops: Json[], more: Json = {}): Json => ({
      kind: "linearGradient",
      angle,
      stops,
      ...more,
    });
    const radial = (more: Json, stops = [stop("#ffcc00"), stop("#0040ff")]): Json => ({
      kind: "radialGradient",
      shape: "ellipse",
      extent: "farthestCorner",
      center: at(0.5, 0.5),
      stops,
      ...more,
    });
    const conic = (more: Json, stops = [stop("#ffcc00"), stop("#0040ff")]): Json => ({
      kind: "conicGradient",
      fromAngle: 0,
      center: at(0.5, 0.5),
      stops,
      ...more,
    });
    const redBlue = [stop("#ff0000"), stop("#0000ff")];
    const once = { x: "noRepeat", y: "noRepeat" };
    const tile = { kind: "explicit", width: px(50), height: px(30) };
    const dots = {
      paint: checkerPaint,
      size: { kind: "explicit", width: px(25), height: px(20) },
    };
    const paints: Record<string, Json> = {
      "linear-0": layers({ paint: linear(0, redBlue) }),
      "linear-45": layers({ paint: linear(45, redBlue) }),
      "linear-to-corner": layers({
        paint: linear(135, redBlue, { corner: "bottomRight" }),
      }),
      "linear-stops": layers({
        paint: linear(90, [
          stop("#ff0000", percent(20)),
          stop("#ffff00", px(80), px(110)),
          stop("#0000ff80"),
        ]),
      }),
      "linear-hint": layers({
        paint: linear(90, [{ color: "#ff0000", hint: percent(20) }, stop("#0000ff")]),
      }),
      "linear-hard-stops": layers({
        paint: linear(90, [
          stop("#ff0000", percent(0), percent(50)),
          stop("#0000ff", percent(50), percent(100)),
        ]),
      }),
      "linear-to-transparent": layers({
        paint: linear(90, [stop("#ff0000"), stop("#00000000")]),
      }),
      "linear-repeating": layers({
        paint: linear(45, [stop("#ff0000", px(0), px(8)), stop("#ffff00", px(8), px(16))], {
          repeating: true,
        }),
      }),
      "linear-in-oklch": layers({
        paint: linear(90, redBlue, { interpolation: { space: "oklch" } }),
      }),
      "linear-in-oklab": layers({
        paint: linear(90, redBlue, { interpolation: { space: "oklab" } }),
      }),
      "linear-in-hsl-longer": layers({
        paint: linear(90, redBlue, {
          interpolation: { space: "hsl", hue: "longer" },
        }),
      }),
      "radial-ellipse": layers({ paint: radial({}) }),
      "radial-circle": layers({ paint: radial({ shape: "circle" }) }),
      "radial-closest-side": layers({
        paint: radial({
          shape: "circle",
          extent: "closestSide",
          center: at(0.3, 0.5),
        }),
      }),
      "radial-closest-corner": layers({
        paint: radial({ extent: "closestCorner", center: at(0.3, 0.4) }),
      }),
      "radial-farthest-side": layers({
        paint: radial({ extent: "farthestSide", center: at(0.3, 0.4) }),
      }),
      "radial-radius": layers({
        paint: radial({ radius: { x: px(40), y: percent(25) } }),
      }),
      "radial-repeating": layers({
        paint: radial({ shape: "circle", repeating: true }, [
          stop("#ffcc00", px(0)),
          stop("#0040ff", px(20)),
        ]),
      }),
      conic: layers({ paint: conic({}) }),
      "conic-from-45": layers({
        paint: conic({ fromAngle: 45, center: at(0.25, 0.5) }),
      }),
      "conic-hard-stops": layers({
        paint: conic({}, [
          stop("#ffcc00", percent(0), percent(30)),
          stop("#0040ff", percent(30), percent(100)),
        ]),
      }),
      "conic-repeating": layers({
        paint: conic({ repeating: true }, [
          stop("#ffcc00", percent(0), percent(10)),
          stop("#0040ff", percent(10), percent(20)),
        ]),
      }),
      image: layers({ paint: checkerPaint }),
      "image-cover": layers({ paint: checkerPaint, size: { kind: "cover" } }),
      "image-contain": layers({
        paint: checkerPaint,
        size: { kind: "contain" },
        repeat: once,
      }),
      "image-tiles": layers(dots),
      "image-one-axis": layers({
        paint: checkerPaint,
        size: { kind: "explicit", width: px(40) },
      }),
      "repeat-no": layers({
        paint: linear(45, redBlue),
        size: tile,
        repeat: once,
      }),
      "repeat-x": layers({
        paint: linear(45, redBlue),
        size: tile,
        repeat: { x: "repeat", y: "noRepeat" },
      }),
      "repeat-y": layers({
        paint: linear(45, redBlue),
        size: tile,
        repeat: { x: "noRepeat", y: "repeat" },
      }),
      "repeat-space": layers({
        paint: linear(45, redBlue),
        size: tile,
        repeat: { x: "space", y: "space" },
      }),
      "repeat-round": layers({
        paint: linear(45, redBlue),
        size: tile,
        repeat: { x: "round", y: "round" },
      }),
      "position-center": layers({
        paint: linear(45, redBlue),
        size: tile,
        repeat: once,
        position: at(0.5, 0.5),
      }),
      "position-end": layers({
        paint: linear(45, redBlue),
        size: tile,
        repeat: once,
        position: at(1, 1),
      }),
      "position-offset": layers({
        paint: linear(45, redBlue),
        size: tile,
        repeat: once,
        position: {
          x: { alignment: 1, offset: px(-10) },
          y: { alignment: 0, offset: px(14) },
        },
      }),
      "position-of-tiles": layers({
        paint: linear(45, redBlue),
        size: tile,
        position: at(0.5, 0.5),
      }),
      "clip-padding-box": layers({
        paint: linear(45, redBlue),
        clip: "paddingBox",
      }),
      "clip-content-box": layers({
        paint: linear(45, redBlue),
        clip: "contentBox",
      }),
      "origin-border-box": layers({
        paint: linear(45, redBlue),
        size: tile,
        repeat: once,
        origin: "borderBox",
      }),
      "origin-content-box": layers({
        paint: linear(45, redBlue),
        size: tile,
        repeat: once,
        origin: "contentBox",
      }),
      "several-layers": layers(
        { paint: { kind: "solid", color: "#eeeecc" } },
        {
          paint: linear(90, redBlue),
          size: { kind: "explicit", width: percent(100), height: px(30) },
          repeat: once,
        },
        {
          paint: radial({}, [stop("#00aa00"), stop("#00aa0000", percent(60))]),
          size: tile,
          position: at(1, 1),
          repeat: once,
        },
      ),
      ...Object.fromEntries(
        ["multiply", "screen", "overlay", "difference", "luminosity"].map((blendMode) => [
          `blend-${blendMode}`,
          layers(
            { paint: linear(90, redBlue) },
            { paint: linear(0, [stop("#ffcc00"), stop("#008040")]), blendMode },
          ),
        ]),
      ),
    };
    for (const [name, fillLayers] of Object.entries(paints))
      picture("fillLayers", name, [
        div({
          width: "180px",
          height: "110px",
          paddingTop: "10px",
          paddingStart: "10px",
          borderWidth: "10px",
          borderStyle: "dashed",
          borderColor: "#33333380",
          boxSizing: "border-box",
          fillLayers,
        }),
      ]);

    // Masking 1: the coverage comes from the alpha or the luminance of the mask layers.
    const fade = linear(90, [stop("#000000"), stop("#00000000")]);
    const grey = linear(90, [stop("#ffffff"), stop("#000000")]);
    const half = { kind: "explicit", width: percent(60), height: percent(100) };
    const left = {
      paint: linear(90, [stop("#000000"), stop("#000000")]),
      size: half,
      repeat: once,
    };
    const right = { ...left, position: at(1, 0) };
    const masks: Record<string, Json> = {
      none: layers(),
      linear: layers({ paint: fade }),
      radial: layers({
        paint: radial({}, [stop("#000000", percent(50)), stop("#00000000", percent(51))]),
      }),
      luminance: layers({ paint: grey, mode: "luminance" }),
      alpha: layers({ paint: grey, mode: "alpha" }),
      "image-tiles": layers({
        paint: linear(45, [stop("#000000"), stop("#00000000")]),
        size: tile,
      }),
      "content-box": layers({
        paint: linear(90, [stop("#000000"), stop("#000000")]),
        clip: "contentBox",
      }),
      "no-repeat": layers({
        paint: fade,
        size: tile,
        repeat: once,
        position: at(0.5, 0.5),
      }),
      ...Object.fromEntries(
        ["add", "subtract", "intersect", "exclude"].map((composite) => [
          composite,
          layers(right, { ...left, composite }),
        ]),
      ),
    };
    for (const [name, maskLayers] of Object.entries(masks))
      picture("maskLayers", name, [
        div(
          {
            width: "160px",
            height: "80px",
            paddingTop: "12px",
            paddingStart: "12px",
            background: "#4080ff",
            maskLayers,
          },
          "Ag Moon",
        ),
      ]);

    // Backgrounds 3 §6: the four edges of a nine-slice image.
    const edges = (amount: Json | number | string): Json => ({
      top: amount,
      right: amount,
      bottom: amount,
      left: amount,
    });
    const slice = (more: Json): Json => ({
      kind: "nineSlice",
      source: linear(45, redBlue),
      slice: edges(12),
      width: edges(1),
      outset: edges(0),
      repeat: { x: "stretch", y: "stretch" },
      ...more,
    });
    const frames: Record<string, Json | string> = {
      none: "none",
      gradient: slice({}),
      fill: slice({ fill: true }),
      width: slice({ width: edges(px(24)) }),
      outset: slice({ outset: edges(px(8)) }),
      "slice-percent": slice({ slice: edges(percent(30)) }),
      ...Object.fromEntries(
        ["stretch", "repeat", "round", "space"].map((mode) => [
          `image-${mode}`,
          slice({
            source: checkerPaint,
            slice: edges(1),
            repeat: { x: mode, y: mode },
          }),
        ]),
      ),
    };
    for (const [name, borderImage] of Object.entries(frames))
      picture("borderImage", name, [
        div(
          {
            position: "absolute",
            top: "15px",
            left: "15px",
            width: "130px",
            height: "70px",
            borderWidth: "12px",
            borderStyle: "solid",
            borderColor: "#00aa00",
            background: "#eeeeee",
            borderImage,
          },
          "Ag",
        ),
      ]);

    // A mask border and a reflection: Chromium's `-webkit-mask-box-image` and
    // `-webkit-box-reflect`.
    const fadeOut = linear(180, [stop("#000000"), stop("#00000000")]);
    const nineMasks: Record<string, Json> = {
      gradient: slice({ source: fadeOut, slice: edges(percent(30)), fill: true }),
      picture: slice({ source: checkerPaint, slice: edges(1), fill: true }),
    };
    const reflections: Record<string, Json> = {
      below: { kind: "reflection", direction: "below", offset: px(4) },
      right: { kind: "reflection", direction: "right", offset: px(0) },
      "below-mask": {
        kind: "reflection",
        direction: "below",
        offset: px(6),
        mask: slice({
          source: fadeOut,
          slice: edges(0),
          width: edges(0),
          fill: true,
        }),
      },
    };
    const effectBox = (style: Style) => [
      div(
        {
          position: "absolute",
          top: "15px",
          left: "15px",
          width: "100px",
          height: "50px",
          borderWidth: "6px",
          borderStyle: "solid",
          borderColor: "#aa0000",
          background: "#ffcc00",
          ...style,
        },
        "Ag",
      ),
    ];
    for (const [name, maskBorder] of Object.entries(nineMasks))
      picture("maskBorder", name, effectBox({ maskBorder }));
    for (const [name, reflection] of Object.entries(reflections))
      picture("reflection", name, effectBox({ reflection }));

    const filters = (...operations: Json[]): Json => ({
      kind: "filters",
      operations,
    });
    const effects: Record<string, Json> = {
      none: filters(),
      blur: filters({ kind: "blur", radius: px(4) }),
      brightness: filters({ kind: "brightness", amount: 0.5 }),
      "brightness-up": filters({ kind: "brightness", amount: 1.6 }),
      contrast: filters({ kind: "contrast", amount: 0.4 }),
      grayscale: filters({ kind: "grayscale", amount: 1 }),
      "grayscale-half": filters({ kind: "grayscale", amount: 0.5 }),
      invert: filters({ kind: "invert", amount: 1 }),
      opacity: filters({ kind: "opacity", amount: 0.4 }),
      saturate: filters({ kind: "saturate", amount: 3 }),
      sepia: filters({ kind: "sepia", amount: 1 }),
      "hue-rotate": filters({ kind: "hueRotate", degrees: 90 }),
      "drop-shadow": filters({
        kind: "dropShadow",
        x: px(6),
        y: px(6),
        blur: px(3),
        color: "#0000ff80",
      }),
      "drop-shadow-currentcolor": filters({
        kind: "dropShadow",
        x: px(6),
        y: px(6),
        blur: px(0),
      }),
      "in-order": filters({ kind: "invert", amount: 1 }, { kind: "brightness", amount: 0.5 }),
    };
    for (const [name, filter] of Object.entries(effects))
      picture("filter", name, [
        div(
          {
            position: "absolute",
            top: "20px",
            left: "20px",
            display: "flex",
            width: "160px",
            filter,
          },
          [
            ...["#ff8000", "#4080c0"].map((background) =>
              div({ width: "40px", height: "70px", background }),
            ),
            div({ width: "80px", height: "70px" }, "Ag Moon"),
          ],
        ),
      ]);

    for (const [name, boxShadow] of Object.entries({
      blur: "6px 6px 10px #0000ff",
      "blur-spread": "0px 4px 12px 4px #00000080",
      "negative-spread": "0px 14px 6px -8px #000000",
      inset: "inset 6px 6px 0px #0000ff",
      "inset-blur": "inset 0px 0px 12px 2px #ff0000",
      several:
        "0px 1px 3px 0px #0000001a, 0px 1px 2px -1px #0000001a, inset 0px 0px 0px 2px #00aa00",
    }))
      for (const [corner, borderRadius] of [
        ["", "0px"],
        ["-rounded", "16px"],
      ])
        picture("boxShadow", `${name}${corner}`, [
          div({
            position: "absolute",
            top: "25px",
            left: "25px",
            width: "120px",
            height: "70px",
            borderWidth: "2px",
            borderStyle: "solid",
            borderColor: "#888888",
            background: "#ffffee",
            boxShadow,
            borderRadius,
          }),
        ]);

    const moves: Record<string, Json[]> = {
      skew: [{ skew: { x: 20, y: 0 } }],
      "skew-y": [{ skew: { x: 0, y: 10 } }],
      matrix: [{ matrix: { a: 0.9, b: 0.2, c: -0.3, d: 0.8, e: 12, f: 4 } }],
      "translate-percent": [{ translate: { x: percent(25), y: percent(-50) } }],
      flip: [{ scale: { x: -1, y: 1 } }],
      "rotate-90": [{ rotate: { degrees: 90 } }],
      "rotate-then-translate": [
        { rotate: { degrees: 30 } },
        { translate: { x: px(30), y: px(0) } },
      ],
      "translate-then-rotate": [
        { translate: { x: px(30), y: px(0) } },
        { rotate: { degrees: 30 } },
      ],
      "rotate-x": [{ rotate3d: { x: 1, y: 0, z: 0, degrees: 60 } }],
      "perspective-rotate-y": [
        { rotate3d: { x: 0, y: 1, z: 0, degrees: 50 } },
        { perspective: { distance: px(200) } },
      ],
    };
    for (const [name, transform] of Object.entries(moves))
      picture("transform", name, [
        div(
          {
            position: "absolute",
            top: "45px",
            left: "50px",
            width: "100px",
            height: "50px",
            borderWidth: "2px",
            borderStyle: "solid",
            background: "#ddddff",
            transform,
          },
          "Ag Moon",
        ),
      ]);
    // Selected text, as Chrome 161 draws a DOM `Range` over it: the line box high, as wide as
    // the selected advances and a space a wrap collapsed, the default highlight without a
    // `::selection` style.
    const paragraph = (style: Style = {}) =>
      div(
        {
          width: "120px",
          lineHeight: "40px",
          marginTop: "10px",
          marginStart: "10px",
          ...style,
        },
        "Hello world here and",
      );
    picture(
      "textSelection",
      "default",
      [paragraph()],
      {},
      selecting("root.0/text", 3, "root.0/text", 14),
    );
    picture(
      "textSelection",
      "colors",
      [selectionStyle(paragraph(), { background: "#ff0000", color: "#ffffff" })],
      {},
      selecting("root.0/text", 3, "root.0/text", 14),
    );
    // A `::selection` with only a colour leaves the highlight transparent.
    picture(
      "textSelection",
      "color-only",
      [selectionStyle(paragraph(), { color: "#ff0000" })],
      {},
      selecting("root.0/text", 0, "root.0/text", 20),
    );
    // From one text node into the text of a child, which takes the parent's highlight with
    // its own colour over it, and a selection that starts inside a two-byte character.
    picture(
      "textSelection",
      "across-nodes",
      [
        selectionStyle(
          div({ marginTop: "10px", marginStart: "10px", lineHeight: "30px" }, [
            run("Grüße "),
            selectionStyle(span({ color: "#008800" }, "über"), {
              color: "#ffff00",
            }),
            run(" Welt"),
          ]),
          { background: "#2040c0", color: "#ffffff" },
        ),
      ],
      {},
      // From after "Grü" (bytes: "ü" is two) to after " We".
      selecting("root.0.0/text", 4, "root.0.2/text", 3),
    );
    // The decorations and the shadow of selected text (CSS Pseudo 4 §4.2, §4.3): those of the
    // `::selection` style, the text's own decorations in the highlight's colour, and no shadow
    // of the text's own.
    const shadow = (x: number, color: string): Json => ({
      kind: "textShadows",
      layers: [{ x: px(x), y: px(x), blur: px(0), color }],
    });
    const word = (style: Style = {}) =>
      div(
        { marginTop: "10px", marginStart: "10px", lineHeight: "40px", ...style },
        "Hello world here",
      );
    const middle = selecting("root.0/text", 6, "root.0/text", 11);
    for (const [name, own, highlight] of [
      ["decoration", {}, { textDecorationLine: "underline", textDecorationColor: "#ff0000" }],
      ["shadow", {}, { textShadow: shadow(3, "#0000ff") }],
      ["own-shadow", { textShadow: shadow(3, "#00aa00") }, { background: "#ffff00" }],
      ["own-shadow-default", { textShadow: shadow(3, "#00aa00") }, {}],
      [
        "own-decoration",
        { textDecorationLine: "underline", textDecorationColor: "#ff0000" },
        { color: "#ffffff", background: "#000000" },
      ],
    ] as [string, Style, Style][])
      picture("textSelection", name, [selectionStyle(word(own), highlight)], {}, middle);
    // Under group opacity the highlight and the selected glyphs fade with the group.
    picture(
      "textSelection",
      "in-opacity-group",
      [
        div({ opacity: 0.5 }, [
          selectionStyle(word(), { background: "#ff0000", color: "#ffffff" }),
        ]),
      ],
      {},
      selecting("root.0.0/text", 6, "root.0.0/text", 11),
    );
    // A baseline that `scale(2.5)` puts exactly halfway between two device rows.
    picture("transform", "scale-half-row", [
      div(
        {
          width: "28px",
          height: "21px",
          background: "#4080ff",
          color: "#ffffff",
          transformOriginX: "0px",
          transformOriginY: "0px",
          transform: [{ scale: { x: 2.5, y: 2.5 } }],
        },
        [span({}, "Fit")],
      ),
    ]);
    // Chrome moves glyphs to whole device rows and antialiases the edges of a box that a
    // transform moves by part of a pixel, alone and inside a faded group.
    const moved = (style: Style, ...children: SceneNode[]) =>
      div(
        {
          width: "110.4px",
          height: "50.3px",
          background: "#ffcc88",
          borderTopLeftRadius: "12px",
          transform: [{ translate: { x: px(10.5), y: px(5.5) } }],
          ...style,
        },
        children,
      );
    const label = () => span({}, "Rasters agree");
    picture("transform", "moved-by-half-a-pixel", [moved({}, label())]);
    picture("transform", "moved-by-half-a-pixel-clipped", [
      moved({ width: "70.4px", overflowX: "hidden", overflowY: "hidden" }, label()),
    ]);
    picture("opacity", "moved-by-half-a-pixel", [
      moved(
        {
          opacity: 0.5,
          borderWidth: "3px",
          borderStyle: "solid",
          borderColor: "#0044aa",
        },
        label(),
      ),
    ]);
    picture("opacity", "holds-a-scaled-box", [
      div({ opacity: 0.5, width: "200px", height: "110px", background: "#eeeeee" }, [
        moved({ transform: [{ scale: { x: 1.3, y: 1.3 } }] }, label()),
      ]),
    ]);
    picture("position", "between-two-pixels", [
      div(
        {
          position: "absolute",
          left: "10.5px",
          top: "5.5px",
          width: "80px",
          height: "40px",
          background: "#ffcc88",
        },
        [label()],
      ),
    ]);
    // Light glyphs are drawn stronger than their coverage, dark ones a little weaker.
    picture("transform", "scaled-light-and-dark-text", [
      div(
        {
          width: "200px",
          height: "40px",
          background: "#000000",
          color: "#ffffff",
          transform: [{ scale: { x: 0.7, y: 0.7 } }],
        },
        [label()],
      ),
      div(
        {
          width: "200px",
          height: "40px",
          color: "#000000",
          transform: [{ scale: { x: 0.7, y: 0.7 } }],
        },
        [label()],
      ),
    ]);
    pictures(
      "transformOriginZ",
      ["0px", "40px", "-40px"],
      (style) => [
        div(
          {
            position: "absolute",
            top: "40px",
            left: "60px",
            width: "100px",
            height: "50px",
            background: "#8888ff",
            transform: [turn(0, 1, 60)],
            transformOriginX: "50%",
            transformOriginY: "50%",
            ...style,
          },
          "Ag",
        ),
      ],
      false,
    );

    // Motion Path 1.
    const along = (style: Style): SceneNode[] => [
      div(
        {
          position: "absolute",
          top: "20px",
          left: "20px",
          width: "180px",
          height: "100px",
          background: "#eeeeee",
        },
        [
          div({ width: "40px", height: "20px", background: "#ff8000", ...style }, [
            div({ width: "10px", height: "20px", background: "#0000ff" }),
          ]),
        ],
      ),
    ];
    const curve: Json = {
      kind: "clipShape",
      clips: [
        {
          shape: {
            path: {
              segments: [
                { kind: "move", x: 20, y: 80 },
                { kind: "cubic", x1: 40, y1: 0, x2: 120, y2: 0, x: 160, y: 80 },
              ],
            },
          },
        },
      ],
    };
    const ray = (more: Json): Json => ({
      kind: "clipShape",
      clips: [{ shape: { ray: { angle: 60, ...more } } }],
    });
    picture("offsetPath", "none", along({ offsetPath: "none", offsetDistance: "50%" }));
    picture("offsetPath", "path", along({ offsetPath: curve, offsetDistance: "50%" }));
    picture(
      "offsetPath",
      "ray",
      along({
        offsetPath: ray({ size: "closestSide", center: at(0.5, 0.5) }),
        offsetDistance: "80%",
      }),
    );
    picture(
      "offsetPath",
      "circle",
      along({
        offsetPath: {
          kind: "clipShape",
          clips: [{ shape: { circle: { radius: px(40), center: at(0.5, 0.5) } } }],
        },
        offsetDistance: "20%",
      }),
    );
    pictures(
      "offsetDistance",
      ["0px", "40px", "25%", "100%"],
      (style) => along({ offsetPath: curve, ...style }),
      false,
    );
    pictures(
      "offsetRotateMode",
      ["auto", "reverse", "fixed"],
      (style) => along({ offsetPath: curve, offsetDistance: "15%", ...style }),
      false,
    );
    pictures(
      "offsetRotateAngle",
      [0, 30, -45],
      (style) => along({ offsetPath: curve, offsetDistance: "15%", ...style }),
      false,
    );
    pictures(
      "offsetAnchorX",
      ["auto", "0%", "100%", "10px"],
      (style) =>
        along({
          offsetPath: curve,
          offsetDistance: "15%",
          ...(style.offsetAnchorX === "auto" ? {} : { offsetAnchorY: "50%" }),
          ...style,
        }),
      false,
    );
    pictures(
      "offsetPositionX",
      ["normal", "0%", "100%", "30px"],
      (style) =>
        along({
          offsetPath: ray({ size: "closestSide" }),
          offsetDistance: "10px",
          ...(style.offsetPositionX === "normal" ? {} : { offsetPositionY: "50%" }),
          ...style,
        }),
      false,
    );

    const path: Json = {
      kind: "clipShape",
      clips: [
        {
          shape: {
            path: {
              fillRule: "evenodd",
              segments: [
                { kind: "move", x: 10, y: 10 },
                { kind: "line", x: 110, y: 10 },
                { kind: "quadratic", x1: 150, y1: 45, x: 110, y: 80 },
                { kind: "line", x: 10, y: 80 },
                { kind: "close" },
                { kind: "move", x: 40, y: 30 },
                { kind: "line", x: 80, y: 30 },
                { kind: "line", x: 60, y: 60 },
                { kind: "close" },
              ],
            },
          },
        },
      ],
    };
    picture("clipShape", "path", [
      div(
        {
          width: "160px",
          height: "90px",
          background: "#4080ff",
          clipShape: path,
        },
        "Ag Moon",
      ),
    ]);
  }

  // ---- Text paint and size ---------------------------------------------------------------
}
