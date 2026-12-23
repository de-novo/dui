import { type Json } from "../cells.js";
import { type SceneNode } from "../fixturelib.js";
import { Style, px, el, div, svg, picture, pictures } from "./kit.js";

export function vectorPictures(): void {
  {
    const star = "M60 10 L90 100 L15 45 L105 45 L30 100 Z";
    const shape = (style: Style, props: Json, tag = "path") => el(tag, style, [], props);
    const blue = { fillPaint: "#4040ff" };
    pictures("fillRule", ["nonzero", "evenodd"], (style) => [
      svg([shape({ ...blue, ...style }, { d: star })]),
    ]);
    pictures("clipFillRule", ["nonzero", "evenodd"], (style) => [
      svg([
        el("clipPath", {}, [shape(style, { d: star })], { id: "clip" }),
        shape(blue, { width: "120", height: "110", clipPath: "url(#clip)" }, "rect"),
      ]),
    ]);

    const lengths = ["30px", "25%", "2em", "1.75rem", "10vw", "0px"];
    const circle = (style: Style) => [
      svg([shape({ ...blue, ...style }, { cx: "70", cy: "60", r: "12" }, "circle")]),
    ];
    pictures("shapeRadius", lengths, circle, false);
    pictures("shapeCenterX", [...lengths, "-5px"], circle, false);
    pictures("shapeCenterY", [...lengths, "-5px"], circle, false);
    const rect = (style: Style) => [
      svg([shape({ ...blue, ...style }, { x: "20", y: "20", width: "110", height: "70" }, "rect")]),
    ];
    pictures("shapeX", [...lengths, "-15px"], rect, false);
    pictures("shapeY", [...lengths, "-15px"], rect, false);
    pictures("shapeRadiusX", ["auto", ...lengths], rect, false);
    pictures("shapeRadiusY", ["auto", ...lengths], rect, false);
    for (const property of ["shapeRadiusX", "shapeRadiusY"])
      picture(property, "of-an-ellipse", [
        svg([
          shape(
            { ...blue, [property]: "40px" },
            { cx: "70", cy: "60", rx: "20", ry: "20" },
            "ellipse",
          ),
        ]),
      ]);

    const stops = (style: Style) => [
      svg([
        el(
          "linearGradient",
          {},
          [
            shape({ gradientStopColor: "#ff0000" }, { offset: "0" }, "stop"),
            shape({ gradientStopColor: "#00aa00", ...style }, { offset: "1" }, "stop"),
          ],
          { id: "paint" },
        ),
        shape({}, { width: "150", height: "80", fill: "url(#paint)" }, "rect"),
      ]),
    ];
    pictures("gradientStopColor", ["#0000ff", "#0000ff40", "currentcolor"], stops, false);
    pictures("gradientStopOpacity", [1, 0.5, 0], stops, false);
    pictures("vectorColorInterpolation", ["auto", "srgb", "linear-rgb"], (style) => [
      svg([
        el(
          "linearGradient",
          style,
          [
            shape({ gradientStopColor: "#ff0000" }, { offset: "0" }, "stop"),
            shape({ gradientStopColor: "#00ff00" }, { offset: "1" }, "stop"),
          ],
          { id: "paint" },
        ),
        shape(style, { width: "150", height: "80", fill: "url(#paint)" }, "rect"),
      ]),
    ]);

    const filtered = (style: Style, primitive: (style: Style) => SceneNode) => [
      svg([
        el("filter", {}, [primitive(style)], {
          id: "effect",
          x: "0",
          y: "0",
          width: "1",
          height: "1",
        }),
        shape(
          { fillPaint: "#808080" },
          { width: "120", height: "70", filter: "url(#effect)" },
          "rect",
        ),
      ]),
    ];
    const flood = (style: Style) =>
      filtered(style, (own) => shape({ filterFloodColor: "#00aa00", ...own }, {}, "feFlood"));
    pictures("filterFloodColor", ["#ff0000", "#0000ff80", "currentcolor"], flood, false);
    pictures("filterFloodOpacity", [1, 0.5, 0], flood, false);
    pictures(
      "filterLightingColor",
      ["#ffffff", "#ff8000", "currentcolor"],
      (style) =>
        filtered(style, (own) =>
          el(
            "feDiffuseLighting",
            own,
            [el("feDistantLight", {}, [], { azimuth: "0", elevation: "50" })],
            { surfaceScale: "1" },
          ),
        ),
      false,
    );
    pictures("filterColorSpace", ["auto", "srgb", "linear-srgb"], (style) =>
      filtered(style, (own) =>
        el("feComponentTransfer", own, [el("feFuncR", {}, [], { type: "linear", slope: "0.4" })]),
      ),
    );

    pictures(
      "maskChannel",
      ["luminance", "alpha"],
      (style) => [
        svg([
          el(
            "mask",
            style,
            [
              shape({ fillPaint: "#ffffff" }, { width: "50", height: "80" }, "rect"),
              shape({ fillPaint: "#ff0000" }, { x: "50", width: "50", height: "80" }, "rect"),
              shape({ fillPaint: "#00000080" }, { x: "100", width: "50", height: "80" }, "rect"),
            ],
            { id: "mask" },
          ),
          shape(blue, { width: "150", height: "80", mask: "url(#mask)" }, "rect"),
        ]),
      ],
      false,
    );

    pictures(
      "paintOrder",
      [
        "fill stroke markers",
        "fill markers stroke",
        "stroke fill markers",
        "stroke markers fill",
        "markers fill stroke",
        "markers stroke fill",
      ],
      (style) => [
        svg([
          el(
            "marker",
            {},
            [shape({ fillPaint: "#00aa00" }, { cx: "4", cy: "4", r: "4" }, "circle")],
            {
              id: "dot",
              markerWidth: "8",
              markerHeight: "8",
              refX: "4",
              refY: "4",
              markerUnits: "userSpaceOnUse",
              viewBox: "0 0 8 8",
              overflow: "visible",
            },
          ),
          shape(
            {
              fillPaint: "#ffcc00",
              strokePaint: "#0000ff",
              strokeWidth: "12px",
              ...style,
            },
            {
              d: "M20 20 L110 20 L70 70 Z",
              markerStart: "url(#dot)",
              markerMid: "url(#dot)",
              markerEnd: "url(#dot)",
            },
          ),
          el(
            "text",
            {
              fillPaint: "#ffcc00",
              strokePaint: "#0000ff",
              strokeWidth: "6px",
              fontSize: "40px",
              ...style,
            },
            "Ag",
            { x: "120", y: "70" },
          ),
        ]),
      ],
    );
    picture("paintOrder", "stroke-fill-markers-of-a-box", [
      div(
        {
          fontSize: "48px",
          lineHeight: "60px",
          color: "#ffcc00",
          textStrokeWidth: "6px",
          textStrokeColor: "#0000ff",
          paintOrder: "stroke fill markers",
        },
        "Ag",
      ),
    ]);

    // The markers of a path, set by the style properties (SVG 2 §13.7): where each one is
    // drawn, how it turns (orient), its units, and its viewBox and reference point.
    {
      const marker = (id: string, props: Json, children: SceneNode[]) =>
        el("marker", {}, children, { id, overflow: "visible", ...props });
      const arrow = (style: Style = { fillPaint: "#d02020" }) =>
        el("path", style, [], { d: "M0 0 L10 5 L0 10 Z" });
      const dot = el("circle", { fillPaint: "#20a040" }, [], {
        cx: "3",
        cy: "3",
        r: "3",
      });
      const path = (style: Style, d: string, extra: Style = {}) =>
        el(
          "path",
          {
            fillPaint: "none",
            strokePaint: "#2050c0",
            strokeWidth: "2px",
            ...extra,
            ...style,
          },
          [],
          { d },
        );
      const sharp = {
        markerWidth: "10",
        markerHeight: "10",
        refX: "5",
        refY: "5",
        markerUnits: "userSpaceOnUse",
      };
      const markers = [
        marker("arrow", { ...sharp, orient: "auto" }, [arrow()]),
        marker("arrow-reverse", { ...sharp, orient: "auto-start-reverse" }, [arrow()]),
        marker("arrow-angle", { ...sharp, orient: "30" }, [arrow()]),
        marker("dot", { markerWidth: "6", markerHeight: "6", refX: "3", refY: "3" }, [dot]),
        marker(
          "scaled",
          {
            viewBox: "0 0 20 20",
            markerWidth: "12",
            markerHeight: "12",
            refX: "20",
            refY: "10",
            markerUnits: "userSpaceOnUse",
            orient: "auto",
          },
          [
            el("path", { fillPaint: "#8020c0" }, [], {
              d: "M0 0 L20 10 L0 20 L5 10 Z",
            }),
          ],
        ),
      ];
      const scene = (style: Style, d = "M30 110 L90 40 L170 90") => [
        svg([...markers, path(style, d, { fillPaint: "#f0e0a0" })]),
      ];
      pictures(
        "pathMarkerStart",
        [
          "none",
          ["orient-auto", "#arrow"],
          ["auto-start-reverse", "#arrow-reverse"],
          ["angle", "#arrow-angle"],
        ],
        (style) => scene(style),
      );
      pictures(
        "pathMarkerMid",
        [
          ["on-lines", "#arrow"],
          ["stroke-width-units", "#dot"],
        ],
        (style) => scene(style, "M20 100 L60 40 L100 100 L140 40 L180 100"),
      );
      picture(
        "pathMarkerMid",
        "on-curves",
        scene(
          { pathMarkerMid: "#arrow" },
          "M20 110 Q50 20 90 70 C120 110 150 20 180 60 S190 120 160 120",
        ),
      );
      picture(
        "pathMarkerMid",
        "on-arcs",
        scene({ pathMarkerMid: "#arrow" }, "M20 100 A40 30 0 0 1 100 70 A30 30 0 1 0 170 60"),
      );
      // Context paint (`context-fill`, `context-stroke`) stays unresolved in the model, so no
      // picture shows it.
      pictures(
        "pathMarkerEnd",
        [
          ["viewbox-and-reference", "#scaled"],
          ["arrow", "#arrow"],
        ],
        (style) => scene(style),
      );
      picture("pathMarkerEnd", "on-a-line", [
        svg([
          ...markers,
          el(
            "line",
            {
              strokePaint: "#2050c0",
              strokeWidth: "3px",
              pathMarkerEnd: "#arrow",
              pathMarkerStart: "#dot",
            },
            [],
            { x1: "30", y1: "30", x2: "170", y2: "110" },
          ),
        ]),
      ]);
    }

    pictures(
      "strokeScaling",
      ["scaled", "fixed"],
      (style) => [
        svg(
          [
            shape(
              {
                fillPaint: "#ffcc00",
                strokePaint: "#0000ff",
                strokeWidth: "4px",
                ...style,
              },
              { d: "M5 5 L45 5 L25 30 Z" },
            ),
          ],
          { viewBox: "0 0 50 35" },
        ),
      ],
      false,
    );
    pictures("edgeRendering", ["auto", "speed", "crisp", "precise"], (style) => [
      svg([
        shape({ ...blue, ...style }, { cx: "50.5", cy: "50.5", r: "30" }, "circle"),
        shape(
          { strokePaint: "#aa0000", strokeWidth: "3px", ...style },
          { x1: "90", y1: "10.5", x2: "150", y2: "90" },
          "line",
        ),
      ]),
    ]);

    const guide = (at: Json) => shape({ strokePaint: "#ff0000", strokeWidth: "1px" }, at, "line");
    pictures("textAnchor", ["start", "middle", "end"], (style) => [
      svg([
        guide({ x1: "90", y1: "0", x2: "90", y2: "120" }),
        el("text", { fontSize: "20px", ...style }, "Ag Moon", {
          x: "90",
          y: "40",
        }),
        el("text", { fontSize: "20px", writingDirection: "rtl", ...style }, "אבג", {
          x: "90",
          y: "80",
        }),
      ]),
    ]);
    // The outline of a path and the view box of a drawing as styles (SVG 2 §9.2, §8.6).
    const segments = (...points: [number, number][]): Json => ({
      kind: "clipShape",
      clips: [
        {
          shape: {
            path: {
              segments: [
                ...points.map(([x, y], index) => ({
                  kind: index ? "line" : "move",
                  x,
                  y,
                })),
                { kind: "close" },
              ],
            },
          },
        },
      ],
    });
    const triangle = segments([20, 20], [180, 40], [60, 120]);
    picture("pathData", "path", [svg([el("path", { fillPaint: "#0080ff", pathData: triangle })])]);
    picture("pathData", "over-the-attribute", [
      svg([
        el("path", { fillPaint: "#0080ff", pathData: triangle }, [], {
          d: "M10 10 H190 V130 H10 Z",
        }),
      ]),
    ]);
    picture("pathData", "none", [
      svg([
        el("path", { fillPaint: "#0080ff", pathData: "none" }, [], {
          d: "M10 10 H190 V130 H10 Z",
        }),
      ]),
    ]);
    const viewBox = (x: number, y: number, width: number, height: number): Json => ({
      kind: "clipShape",
      clips: [
        {
          shape: {
            xywh: { x: px(x), y: px(y), width: px(width), height: px(height) },
          },
        },
      ],
    });
    for (const [name, box] of [
      ["zoom", viewBox(0, 0, 100, 70)],
      ["offset", viewBox(-20, -10, 200, 140)],
      ["letterbox", viewBox(0, 0, 100, 100)],
    ] as const)
      picture("vectorViewBox", name, [
        el(
          "svg",
          { display: "block", vectorViewBox: box },
          [
            el("path", { fillPaint: "#0080ff", pathData: triangle }),
            el("circle", { fillPaint: "#ff8000" }, [], {
              cx: "50",
              cy: "35",
              r: "20",
            }),
          ],
          { width: "200", height: "140" },
        ),
      ]);
    // Strokes on one side of their outline and wavy strokes, against the plain SVG that
    // draws them (`apart-strokes.ts`).
    const ring = {
      fillPaint: "#ffd080",
      strokePaint: "#0040c0",
      strokeWidth: "8px",
    };
    for (const [name, side] of [
      ["inside", -1],
      ["outside", 1],
    ] as const) {
      picture("strokeAlignment", `${name}-of-a-circle`, [
        svg([
          el("circle", { ...ring, strokeAlignment: side }, [], {
            cx: "100",
            cy: "70",
            r: "40",
          }),
        ]),
      ]);
      picture("strokeAlignment", `${name}-of-a-star`, [
        svg([
          el("path", { ...ring, strokeLineJoin: "round", strokeAlignment: side }, [], {
            d: "M100 20 L130 110 L55 55 L145 55 L70 110 Z",
          }),
        ]),
      ]);
    }
    const wavy = {
      fillPaint: "none",
      strokePaint: "#0040c0",
      strokeWidth: "3px",
    };
    picture("strokeWaveAmplitude", "along-a-line", [
      svg([
        el("line", { ...wavy, strokeWaveAmplitude: "6px", strokeWaveLength: "24px" }, [], {
          x1: "20",
          y1: "70",
          x2: "180",
          y2: "70",
        }),
      ]),
    ]);
    picture("strokeWaveLength", "around-a-circle", [
      svg([
        el("circle", { ...wavy, strokeWaveAmplitude: "4px", strokeWaveLength: "20px" }, [], {
          cx: "100",
          cy: "70",
          r: "45",
        }),
      ]),
    ]);
    picture("strokeWaveAmplitude", "with-round-caps", [
      svg([
        el(
          "path",
          {
            ...wavy,
            strokeLineCap: "round",
            strokeWaveAmplitude: "5px",
            strokeWaveLength: "30px",
          },
          [],
          { d: "M20 110 C60 20 140 20 180 110" },
        ),
      ]),
    ]);
    // A drawing takes its text direction from the page around it (SVG 2 §11.10.1).
    for (const anchor of ["start", "end"])
      picture("writingDirection", `page-rtl-into-a-drawing-${anchor}`, [
        div({ writingDirection: "rtl" }, [
          svg([
            guide({ x1: "90", y1: "0", x2: "90", y2: "120" }),
            el("text", { fontSize: "20px", textAnchor: anchor }, "אבג", {
              x: "90",
              y: "60",
            }),
          ]),
        ]),
      ]);
    const baselines = [
      "alphabetic",
      "ideographic",
      "middle",
      "central",
      "mathematical",
      "hanging",
      "text-top",
      "text-bottom",
    ];
    pictures("dominantBaseline", ["auto", ...baselines], (style) => [
      svg([
        guide({ x1: "0", y1: "60", x2: "180", y2: "60" }),
        el("text", { fontSize: "36px", ...style }, "Agx", { x: "10", y: "60" }),
      ]),
    ]);
    pictures(
      "alignmentBaseline",
      ["baseline", ...baselines],
      (style) => [
        svg([
          guide({ x1: "0", y1: "60", x2: "180", y2: "60" }),
          el(
            "text",
            { fontSize: "36px" },
            [el("tspan", {}, "Ag"), el("tspan", { fontSize: "24px", ...style }, "xg")],
            { x: "10", y: "60" },
          ),
        ]),
      ],
      false,
    );
  }

  // ---- More values of layered and shaped styles ------------------------------------------
  // The generated cells hold one simple value of each of these; a page uses many.
}
