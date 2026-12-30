// Vector drawing: SVG geometry, paint servers, filters, masks and markers (SVG 2, CSS
// Masking 1, Filter Effects 1). The scenes follow the vector pictures of `src/pictures.ts`.
import type { Json } from "../cells.js";
import type { SceneNode } from "../fixturelib.js";
import { el, row, simple, stage, target, type CellRow, type Style } from "./kit.js";

const px = (amount: number): Json => ({ value: amount, unit: "px" });
const blue = { fillPaint: "#4040ff" };

/** An SVG canvas of 150x95 user units on the 160x100 page. */
const svg = (children: SceneNode[], props: Record<string, unknown> = {}) =>
  el("svg", { display: "block", width: "150px", height: "95px" }, children, {
    viewBox: "0 0 150 95",
    ...props,
  });
const shape = (tag: string, style: Style, props: Record<string, unknown>) =>
  el(tag, style, [], props);
const page =
  (...children: SceneNode[]) =>
  () =>
    stage([svg(children)]);

const star = "M60 5 L85 90 L15 35 L105 35 L35 90 Z";

type Point = [x: number, y: number];
/** A closed outline of straight segments, as a one-entry clip shape list. */
const outline = (...points: Point[]): Json => ({
  kind: "clipShape",
  clips: [
    {
      shape: {
        path: {
          segments: [
            ...points.map(([x, y], index) => ({ kind: index ? "line" : "move", x, y })),
            { kind: "close" },
          ],
        },
      },
    },
  ],
});

/** SVG 2 §9.2: the `d` property is a `path()` of the path data. */
function pathCss(input: Json): string[] {
  if (input.kind === "keyword") return [`d: ${input.value}`];
  const segments = (input.clips?.[0]?.shape?.path?.segments ?? []) as Json[];
  const data = segments
    .map((segment) =>
      segment.kind === "close"
        ? "Z"
        : `${segment.kind === "move" ? "M" : "L"} ${segment.x} ${segment.y}`,
    )
    .join(" ");
  return [`d: path("${data}")`];
}

/** SVG 2 §8.6: the view box attribute, `min-x min-y width height` in user units. */
function viewBoxAttribute(input: Json): Record<string, string> {
  const box = input.clips?.[0]?.shape?.xywh;
  if (!box) return {};
  return {
    viewBox: [box.x, box.y, box.width, box.height].map((part: Json) => part.value).join(" "),
  };
}

const viewBox = (x: number, y: number, width: number, height: number): Json => ({
  kind: "clipShape",
  clips: [{ shape: { xywh: { x: px(x), y: px(y), width: px(width), height: px(height) } } }],
});

/** One viewport or container unit, where the shared example would reach a limit. */
const smallViewportAmount = (unit: string) => (/^([sld]?v|cq)/.test(unit) ? 1 : undefined);

function geometryRows(): Record<string, CellRow> {
  const circle = page(target(shape("circle", blue, { cx: "60", cy: "45", r: "12" })));
  const rect = page(target(shape("rect", blue, { x: "20", y: "20", width: "70", height: "40" })));
  const wide = page(target(shape("rect", blue, { x: "5", y: "2", width: "140", height: "90" })));
  const length = (css: string, scene: () => SceneNode, amount = "30px", contrast = "10px") =>
    simple(css, { value: amount, contrast, scene });
  return {
    shapeX: length("x", rect),
    shapeY: length("y", rect),
    shapeCenterX: length("cx", circle),
    shapeCenterY: length("cy", circle),
    shapeRadius: length("r", circle, "30px", "8px"),
    // A radius is clamped to half the rectangle (SVG 2 §10.2), so the amounts stay below.
    shapeRadiusX: { ...length("rx", wide, "20px", "4px"), lengthAmount: smallViewportAmount },
    shapeRadiusY: { ...length("ry", wide, "20px", "4px"), lengthAmount: smallViewportAmount },
    pathData: row(
      {
        value: outline([20, 10], [140, 30], [50, 90]),
        contrast: outline([10, 10], [140, 10], [140, 80], [10, 80]),
        scene: page(target(shape("path", blue, {}))),
        css: (input) => pathCss(input),
      },
      "d",
    ),
    vectorViewBox: row({
      value: viewBox(0, 0, 75, 50),
      contrast: viewBox(-20, -10, 200, 130),
      scene: () =>
        stage([
          target(
            el(
              "svg",
              { display: "block", width: "150px", height: "95px" },
              [
                shape("path", blue, { d: "M20 10 L140 30 L50 90 Z" }),
                shape("circle", { fillPaint: "#ff8000" }, { cx: "50", cy: "35", r: "20" }),
              ],
              {},
            ),
          ),
        ]),
      css: () => [],
      attributes: viewBoxAttribute,
      mapping: "reference page writes the model view box as the SVG viewBox attribute of the drawing",
    }),
    transformReferenceBox: simple("transform-box", {
      value: "fillBox",
      contrast: "viewBox",
      // An unstroked SVG shape's content, border and stroke boxes are its fill box.
      keywordContrast: { contentBox: "viewBox", borderBox: "viewBox", strokeBox: "viewBox" },
      words: {
        contentBox: "content-box",
        borderBox: "border-box",
        fillBox: "fill-box",
        strokeBox: "stroke-box",
        viewBox: "view-box",
      },
      scene: page(
        target(
          shape(
            "rect",
            {
              fillPaint: "#8888ff",
              transform: { kind: "transforms", operations: [{ rotate: { degrees: 20 } }] },
              transformOriginX: "0%",
              transformOriginY: "0%",
            },
            { x: "60", y: "20", width: "60", height: "40" },
          ),
        ),
      ),
    }),
  };
}

function paintRows(): Record<string, CellRow> {
  const stroked = { fillPaint: "#ffcc00", strokePaint: "#0000ff", strokeWidth: "12px" };
  return {
    fillRule: simple("fill-rule", {
      value: "evenodd",
      contrast: "nonzero",
      scene: page(target(shape("path", blue, { d: star }))),
    }),
    clipFillRule: simple("clip-rule", {
      value: "evenodd",
      contrast: "nonzero",
      scene: page(
        el("clipPath", {}, [target(shape("path", {}, { d: star }))], { id: "clip" }),
        shape("rect", blue, { width: "120", height: "95", "clip-path": "url(#clip)" }),
      ),
    }),
    paintOrder: simple("paint-order", {
      value: "stroke fill markers",
      contrast: "fill stroke markers",
      // The path has no markers, so these orders paint as stroke then fill does.
      keywordContrast: {
        "stroke markers fill": "fill stroke markers",
        "markers stroke fill": "fill stroke markers",
      },
      scene: page(target(shape("path", stroked, { d: "M20 15 L110 15 L70 75 Z" }))),
    }),
    strokeScaling: simple("vector-effect", {
      value: "fixed",
      contrast: "scaled",
      words: { scaled: "none", fixed: "non-scaling-stroke" },
      scene: () =>
        stage([
          svg(
            [
              target(
                shape("path", { ...stroked, strokeWidth: "4px" }, { d: "M5 5 L45 5 L25 30 Z" }),
              ),
            ],
            {
              viewBox: "0 0 50 35",
            },
          ),
        ]),
    }),
    edgeRendering: simple("shape-rendering", {
      value: "crisp",
      contrast: "precise",
      // Chrome draws the edges of optimizeSpeed as crisp ones.
      keywordContrast: { speed: "precise" },
      words: { speed: "optimizeSpeed", crisp: "crispEdges", precise: "geometricPrecision" },
      // Lines between two rows of pixels: smoothed they are two faint rows, crisp a full one.
      scene: page(
        target(
          shape(
            "path",
            { strokePaint: "#0000ff", strokeWidth: "1px" },
            {
              d: "M10 10H140M10 20H140M10 30H140M10 40H140M10 50H140",
            },
          ),
        ),
      ),
    }),
    textAnchor: simple("text-anchor", {
      value: "middle",
      contrast: "start",
      scene: page(target(el("text", { fontSize: "20px" }, "Ag Moon", { x: "75", y: "40" }))),
    }),
    dominantBaseline: simple("dominant-baseline", {
      value: "hanging",
      contrast: "alphabetic",
      words: { "text-bottom": "text-after-edge", "text-top": "text-before-edge" },
      scene: page(target(el("text", { fontSize: "24px" }, "Ag Moon", { x: "10", y: "40" }))),
    }),
    alignmentBaseline: simple("alignment-baseline", {
      value: "hanging",
      contrast: "baseline",
      words: { "text-bottom": "text-after-edge", "text-top": "text-before-edge" },
      scene: page(
        el(
          "text",
          { fontSize: "24px" },
          [el("tspan", {}, "Ag "), target(el("tspan", { fillPaint: "#cc0000" }, "Moon"))],
          { x: "10", y: "50" },
        ),
      ),
    }),
  };
}

function serverRows(): Record<string, CellRow> {
  const gradient = (stop: Style, own: Style = {}) =>
    page(
      el(
        "linearGradient",
        own,
        [
          shape("stop", { gradientStopColor: "#ff0000" }, { offset: "0" }),
          shape("stop", { gradientStopColor: "#00aa00", ...stop }, { offset: "1" }),
        ],
        { id: "paint" },
      ),
      shape("rect", {}, { width: "150", height: "80", fill: "url(#paint)" }),
    );
  const stops =
    (style: Style = {}) =>
    () => {
      const scene = gradient(style)();
      const stop = scene.children?.[0]?.children?.[0]?.children?.[1];
      if (stop) stop.target = true;
      return scene;
    };
  const filtered = (primitive: SceneNode) =>
    page(
      el("filter", {}, [primitive], { id: "effect", x: "0", y: "0", width: "1", height: "1" }),
      shape(
        "rect",
        { fillPaint: "#808080" },
        { width: "120", height: "70", filter: "url(#effect)" },
      ),
    );
  return {
    gradientStopColor: simple("stop-color", {
      value: "#0000ff",
      contrast: "#ffcc00",
      scene: stops(),
    }),
    gradientStopOpacity: simple("stop-opacity", {
      value: 0.3,
      contrast: 1,
      numbers: [0.3, 1],
      scene: stops(),
    }),
    vectorColorInterpolation: simple("color-interpolation", {
      value: "linear-rgb",
      contrast: "srgb",
      words: { srgb: "sRGB", "linear-rgb": "linearRGB" },
      scene: () => {
        const scene = gradient({ gradientStopColor: "#00ff00" })();
        const paint = scene.children?.[0]?.children?.[0];
        if (paint) paint.target = true;
        return scene;
      },
    }),
    filterFloodColor: simple("flood-color", {
      value: "#ff0000",
      contrast: "#0000ff",
      scene: filtered(target(shape("feFlood", {}, {}))),
    }),
    filterFloodOpacity: simple("flood-opacity", {
      value: 0.4,
      contrast: 1,
      numbers: [0.4, 1],
      scene: filtered(target(shape("feFlood", { filterFloodColor: "#00aa00" }, {}))),
    }),
    filterLightingColor: simple("lighting-color", {
      value: "#ff8000",
      contrast: "#00aaff",
      scene: filtered(
        target(
          el(
            "feDiffuseLighting",
            {},
            [shape("feDistantLight", {}, { azimuth: "0", elevation: "50" })],
            {
              surfaceScale: "1",
            },
          ),
        ),
      ),
    }),
    // `auto` lets the browser choose; Chrome then draws this scene as `srgb`.
    filterColorSpace: simple("color-interpolation-filters", {
      value: "linear-srgb",
      contrast: "srgb",
      words: { srgb: "sRGB", "linear-srgb": "linearRGB" },
      scene: filtered(
        target(
          el("feComponentTransfer", {}, [shape("feFuncR", {}, { type: "linear", slope: "0.4" })]),
        ),
      ),
    }),
    maskChannel: simple("mask-type", {
      value: "alpha",
      contrast: "luminance",
      scene: page(
        target(
          el(
            "mask",
            {},
            [
              shape("rect", { fillPaint: "#ffffff" }, { width: "50", height: "80" }),
              shape("rect", { fillPaint: "#ff0000" }, { x: "50", width: "50", height: "80" }),
              shape("rect", { fillPaint: "#00000080" }, { x: "100", width: "50", height: "80" }),
            ],
            { id: "mask" },
          ),
        ),
        shape("rect", blue, { width: "150", height: "80", mask: "url(#mask)" }),
      ),
    }),
  };
}

/** SVG 2 §11.6: a marker property names a `marker` element of the document. */
function markerRows(): Record<string, CellRow> {
  const marker = (id: string, fill: string, tag: string, props: Record<string, unknown>) =>
    el("marker", {}, [shape(tag, { fillPaint: fill }, props)], {
      id,
      markerWidth: "10",
      markerHeight: "10",
      refX: "5",
      refY: "5",
      markerUnits: "userSpaceOnUse",
      viewBox: "0 0 10 10",
    });
  const scene = page(
    marker("dot", "#00aa00", "circle", { cx: "5", cy: "5", r: "5" }),
    marker("square", "#cc0000", "rect", { width: "10", height: "10" }),
    target(
      shape(
        "path",
        { fillPaint: "none", strokePaint: "#0000ff", strokeWidth: "2px" },
        {
          d: "M20 20 L110 20 L70 75",
        },
      ),
    ),
  );
  const markerCss = (name: string) => (input: Json) =>
    input.kind !== "keyword"
      ? []
      : [`${name}: ${input.value === "none" ? "none" : `url(${String(input.value)})`}`];
  const entry = (name: string) =>
    row({ value: "#dot", contrast: "#square", scene, css: markerCss(name) }, name);
  return {
    pathMarkerStart: entry("marker-start"),
    pathMarkerMid: entry("marker-mid"),
    pathMarkerEnd: entry("marker-end"),
  };
}

export function vectorRows(): Record<string, CellRow> {
  return { ...geometryRows(), ...paintRows(), ...serverRows(), ...markerRows() };
}
