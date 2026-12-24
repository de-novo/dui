import { readFileSync } from "node:fs";

// Generated cell fixture definitions. Each case builds a schema-v1 model and
// viewport-specific pixel assertions in capture pixels (backing scale 2).

const schema = JSON.parse(readFileSync(new URL("../../../schemas/source-model.v1.schema.json", import.meta.url), "utf8"));
const STYLE_PROPERTIES = schema.$defs.styleProperty.enum;

export const SCALE = 2;
export const VIEWPORTS = [
  { width: 390, height: 844 },
  { width: 1440, height: 920 },
];

export function encodeCell(cell) {
  return cell.replaceAll("=", "__").replaceAll(":", "-").replaceAll("/", "_");
}

function loc() {
  return { file: "src/App.tsx", line: 1, column: 1, start: 0, end: 1 };
}

function decl(property, value, when) {
  return {
    property,
    value,
    ...(when ? { when } : {}),
    from: { syntax: "inline", text: `${property}: fixture`, location: loc() },
  };
}

function element(id, style, children = [], role = "container") {
  return { kind: "element", id, tag: "div", location: loc(), role, style, children };
}

function length(value, unit) {
  return { kind: "length", value, unit };
}

function color(value) {
  return { kind: "color", value };
}

function keyword(value) {
  return { kind: "keyword", value };
}

function clamp(min, preferred, max) {
  const bare = (item) => ({ value: item.value, unit: item.unit });
  return { kind: "clamp", min: bare(min), preferred: bare(preferred), max: bare(max) };
}

export function modelFor(root) {
  return {
    schemaVersion: 1,
    extractor: { name: "dui-render-macos-cell-fixture", version: "0.1.0" },
    files: [{ path: "src/App.tsx", language: "typescript", sha256: "0".repeat(64) }],
    components: [{ id: "component:App", name: "App", location: loc(), root }],
    screens: [
      { id: "screen:app", name: "App", component: "component:App", origin: "syntax", location: loc() },
    ],
    itemSchemas: [],
    tokens: [],
    edges: [],
    diagnostics: [],
    motion: [],
  };
}

function sample(x, y, rgb, tolerance = 2) {
  return { x: Math.round(x * SCALE), y: Math.round(y * SCALE), rgb, tolerance };
}

function assertion(viewport, samples) {
  return {
    width: viewport.width * SCALE,
    height: viewport.height * SCALE,
    samples,
  };
}

function lengthPixels(value, viewport, base) {
  if (value.kind === "clamp") {
    const min = lengthPixels(value.min, viewport, base);
    const preferred = lengthPixels(value.preferred, viewport, base);
    const max = lengthPixels(value.max, viewport, base);
    return Math.min(Math.max(preferred, min), max);
  }
  switch (value.unit) {
    case "px":
    case "dp":
    case "sp":
      return value.value;
    case "rem":
    case "em":
      return value.value * 16;
    case "pt":
      return value.value;
    case "percent":
      return (value.value * base) / 100;
    case "vw":
    case "svw":
    case "lvw":
    case "dvw":
      return (value.value * viewport.width) / 100;
    case "vh":
    case "svh":
    case "lvh":
    case "dvh":
      return (value.value * viewport.height) / 100;
    case "vmin":
      return (value.value * Math.min(viewport.width, viewport.height)) / 100;
    case "vmax":
      return (value.value * Math.max(viewport.width, viewport.height)) / 100;
    default:
      throw new Error(`unknown unit ${value.unit}`);
  }
}

function rootShell(children, extraStyle = []) {
  return element(
    "node:root",
    [
      decl("display", keyword("flex")),
      decl("direction", keyword("column")),
      decl("width", keyword("fill")),
      decl("height", keyword("fill")),
      ...extraStyle,
    ],
    children,
  );
}

function blockShell(children, extraStyle = []) {
  return element(
    "node:root",
    [decl("width", keyword("fill")), decl("height", keyword("fill")), ...extraStyle],
    children,
  );
}

function sizedTarget(property, value, crossSize) {
  const targetStyle = [
    decl(property, value),
    decl(crossSize.property, crossSize.value),
    decl("background", color("#123456")),
    decl("marginStart", length(20, "px")),
    decl("marginTop", length(20, "px")),
  ];
  return rootShell([element("node:target", targetStyle)]);
}

function dimensionCases(property) {
  const unitValues = {
    px: length(64, "px"),
    rem: length(4, "rem"),
    em: length(4, "em"),
    percent: length(40, "percent"),
    pt: length(48, "pt"),
    dp: length(64, "dp"),
    vw: length(40, "vw"),
    vh: length(25, "vh"),
    svw: length(40, "svw"),
    svh: length(25, "svh"),
    lvw: length(40, "lvw"),
    lvh: length(25, "lvh"),
    dvw: length(40, "dvw"),
    dvh: length(25, "dvh"),
    vmin: length(40, "vmin"),
    vmax: length(25, "vmax"),
    sp: length(64, "sp"),
  };
  const cases = [];
  const isWidth = property === "width";
  if (!isWidth) unitValues.percent = length(25, "percent");
  const cross = isWidth
    ? { property: "height", value: length(40, "px") }
    : { property: "width", value: length(40, "px") };
  for (const [unit, value] of Object.entries(unitValues)) {
    cases.push({
      cell: `style.${property}=length:${unit}`,
      mapping: `adapter resolves the ${unit} length against the recorded viewport/font scale and maps ${property} to the macOS native renderer ${isWidth ? "width" : "height"}`,
      model: () => modelFor(sizedTarget(property, value, cross)),
      assertions: Object.fromEntries(
        VIEWPORTS.map((viewport) => {
          const base = isWidth ? viewport.width : viewport.height;
          const measured = lengthPixels(value, viewport, base);
          if (!Number.isInteger(measured)) throw new Error(`${property}/${unit} is not integral at ${viewport.width}x${viewport.height}: ${measured}`);
          const samples = isWidth
            ? [
                sample(22, 22, "#123456"),
                sample(20 + measured - 2, 30, "#123456"),
                sample(20 + measured + 2, 30, "#ffffff"),
              ]
            : [
                sample(22, 22, "#123456"),
                sample(30, 20 + measured - 2, "#123456"),
                sample(30, 20 + measured + 2, "#ffffff"),
              ];
          return [`${viewport.width}x${viewport.height}`, assertion(viewport, samples)];
        }),
      ),
    });
  }
  const clampValue = clamp(length(20, "px"), length(64, "px"), length(100, "px"));
  cases.push({
    cell: `style.${property}=clamp`,
    mapping: `adapter evaluates clamp(min, preferred, max) and maps ${property} to the macOS native renderer ${isWidth ? "width" : "height"}`,
    model: () => modelFor(sizedTarget(property, clampValue, cross)),
    assertions: Object.fromEntries(
      VIEWPORTS.map((viewport) => [
        `${viewport.width}x${viewport.height}`,
        assertion(
          viewport,
          isWidth
            ? [sample(22, 22, "#123456"), sample(20 + 64 - 2, 30, "#123456"), sample(20 + 64 + 2, 30, "#ffffff")]
            : [sample(22, 22, "#123456"), sample(30, 20 + 64 - 2, "#123456"), sample(30, 20 + 64 + 2, "#ffffff")],
        ),
      ]),
    ),
  });
  return cases;
}


function constraintTarget(property, value, isWidth) {
  const minimum = property.startsWith("min");
  const constrainedProperty = isWidth ? "width" : "height";
  const crossProperty = isWidth ? "height" : "width";
  const base = minimum ? 10 : 1000;
  const targetStyle = [
    decl(constrainedProperty, length(base, "px")),
    decl(crossProperty, length(40, "px")),
    decl(property, value),
    decl("background", color("#123456")),
    decl("marginStart", length(20, "px")),
    decl("marginTop", length(20, "px")),
  ];
  return rootShell([element("node:target", targetStyle)]);
}

function constraintCases(property) {
  const unitValues = {
    px: length(64, "px"),
    rem: length(4, "rem"),
    em: length(4, "em"),
    percent: length(40, "percent"),
    pt: length(48, "pt"),
    dp: length(64, "dp"),
    vw: length(40, "vw"),
    vh: length(25, "vh"),
    svw: length(40, "svw"),
    svh: length(25, "svh"),
    lvw: length(40, "lvw"),
    lvh: length(25, "lvh"),
    dvw: length(40, "dvw"),
    dvh: length(25, "dvh"),
    vmin: length(40, "vmin"),
    vmax: length(25, "vmax"),
    sp: length(64, "sp"),
  };
  const isWidth = property === "minWidth" || property === "maxWidth";
  if (!isWidth) unitValues.percent = length(25, "percent");
  const cases = [];
  for (const [unit, value] of Object.entries(unitValues)) {
    cases.push({
      cell: `style.${property}=length:${unit}`,
      mapping: `adapter resolves the ${unit} length and maps it to the the macOS native renderer ${property} layout constraint`,
      model: () => modelFor(constraintTarget(property, value, isWidth)),
      assertions: Object.fromEntries(
        VIEWPORTS.map((viewport) => {
          const base = isWidth ? viewport.width : viewport.height;
          const measured = lengthPixels(value, viewport, base);
          if (!Number.isInteger(measured)) throw new Error(`${property}/${unit} is not integral: ${measured}`);
          const samples = isWidth
            ? [sample(22, 22, "#123456"), sample(20 + measured - 2, 30, "#123456"), sample(20 + measured + 2, 30, "#ffffff")]
            : [sample(22, 22, "#123456"), sample(30, 20 + measured - 2, "#123456"), sample(30, 20 + measured + 2, "#ffffff")];
          return [`${viewport.width}x${viewport.height}`, assertion(viewport, samples)];
        }),
      ),
    });
  }
  const clampValue = clamp(length(20, "px"), length(64, "px"), length(100, "px"));
  cases.push({
    cell: `style.${property}=clamp`,
    mapping: `adapter evaluates clamp(min, preferred, max) and maps it to the the macOS native renderer ${property} layout constraint`,
    model: () => modelFor(constraintTarget(property, clampValue, isWidth)),
    assertions: Object.fromEntries(
      VIEWPORTS.map((viewport) => [
        `${viewport.width}x${viewport.height}`,
        assertion(
          viewport,
          isWidth
            ? [sample(22, 22, "#123456"), sample(20 + 64 - 2, 30, "#123456"), sample(20 + 64 + 2, 30, "#ffffff")]
            : [sample(22, 22, "#123456"), sample(30, 20 + 64 - 2, "#123456"), sample(30, 20 + 64 + 2, "#ffffff")],
        ),
      ]),
    ),
  });
  return cases;
}


function spacingUnitValues() {
  return {
    px: length(48, "px"),
    rem: length(3, "rem"),
    em: length(3, "em"),
    percent: length(40, "percent"),
    pt: length(36, "pt"),
    dp: length(48, "dp"),
    vw: length(40, "vw"),
    vh: length(25, "vh"),
    svw: length(40, "svw"),
    svh: length(25, "svh"),
    lvw: length(40, "lvw"),
    lvh: length(25, "lvh"),
    dvw: length(40, "dvw"),
    dvh: length(25, "dvh"),
    vmin: length(40, "vmin"),
    vmax: length(25, "vmax"),
    sp: length(48, "sp"),
  };
}

function spacingEntries() {
  return [...Object.entries(spacingUnitValues()).map(([unit, value]) => [`length:${unit}`, value]), ["clamp", clamp(length(16, "px"), length(48, "px"), length(80, "px"))]];
}

function spacingAssertion(viewport, value, horizontal, samplesFor) {
  const measured = lengthPixels(value, viewport, viewport.width);
  if (!Number.isInteger(measured) || measured < 4) throw new Error(`bad spacing measurement ${measured}`);
  return assertion(viewport, samplesFor(measured));
}

function paddingCases(property) {
  const horizontal = property === "paddingStart" || property === "paddingEnd";
  const after = property === "paddingEnd" || property === "paddingBottom";
  return spacingEntries().map(([kind, value]) => ({
    cell: `style.${property}=${kind}`,
    mapping: `adapter resolves the padding length and maps ${property} to the corresponding the macOS native renderer inset`,
    model: () =>
      modelFor(
        rootShell([
          element(
            "node:target",
            [
              decl(property, value),
              decl("background", color("#2563eb")),
              decl("marginStart", length(20, "px")),
              decl("marginTop", length(20, "px")),
            ],
            [element("node:child", [decl("width", length(20, "px")), decl("height", length(20, "px")), decl("background", color("#123456"))])],
          ),
        ],
        [decl("alignItems", keyword("start"))],
        ),
      ),
    assertions: Object.fromEntries(
      VIEWPORTS.map((viewport) => [
        `${viewport.width}x${viewport.height}`,
        spacingAssertion(viewport, value, horizontal, (p) => {
          if (!after && horizontal) return [sample(22, 22, "#2563eb"), sample(20 + p + 2, 22, "#123456")];
          if (!after) return [sample(22, 22, "#2563eb"), sample(22, 20 + p + 2, "#123456")];
          if (horizontal) return [sample(22, 22, "#123456"), sample(20 + 20 + p - 2, 22, "#2563eb"), sample(20 + 20 + p + 2, 22, "#ffffff")];
          return [sample(22, 22, "#123456"), sample(22, 20 + 20 + p - 2, "#2563eb"), sample(22, 20 + 20 + p + 2, "#ffffff")];
        }),
      ]),
    ),
  }));
}

function marginCases(property) {
  const horizontal = property === "marginStart" || property === "marginEnd";
  const after = property === "marginEnd" || property === "marginBottom";
  const pad = [decl("paddingStart", length(20, "px")), decl("paddingTop", length(20, "px"))];
  return spacingEntries().map(([kind, value]) => ({
    cell: `style.${property}=${kind}`,
    mapping: `adapter resolves the margin length and maps ${property} to the corresponding the macOS native renderer margin`,
    model: () => {
      const target = element("node:target", [
        decl(property, value),
        decl("width", length(40, "px")),
        decl("height", length(30, "px")),
        decl("background", color("#123456")),
      ]);
      const sibling = element("node:sibling", [decl("width", length(20, "px")), decl("height", length(20, "px")), decl("background", color("#2563eb"))]);
      const extra = [...pad, ...(after && horizontal ? [decl("direction", keyword("row"))] : [])];
      return modelFor(rootShell(after ? [target, sibling] : [target], extra));
    },
    assertions: Object.fromEntries(
      VIEWPORTS.map((viewport) => [
        `${viewport.width}x${viewport.height}`,
        spacingAssertion(viewport, value, horizontal, (m) => {
          if (!after && horizontal) return [sample(20 + m + 2, 22, "#123456"), sample(20 + m - 2, 22, "#ffffff")];
          if (!after) return [sample(22, 20 + m + 2, "#123456"), sample(22, 20 + m - 2, "#ffffff")];
          if (horizontal) return [sample(20 + 40 + m + 2, 22, "#2563eb"), sample(20 + 40 + m - 2, 22, "#ffffff")];
          return [sample(22, 20 + 30 + m + 2, "#2563eb"), sample(22, 20 + 30 + m - 2, "#ffffff")];
        }),
      ]),
    ),
  }));
}

function gapCases(property) {
  const horizontal = property !== "rowGap";
  const pad = [
    decl("paddingStart", length(20, "px")),
    decl("paddingTop", length(20, "px")),
    ...(horizontal ? [decl("direction", keyword("row"))] : []),
  ];
  return spacingEntries().map(([kind, value]) => ({
    cell: `style.${property}=${kind}`,
    mapping: `adapter resolves the gap length and maps ${property} to the macOS native renderer flex child spacing`,
    model: () =>
      modelFor(
        rootShell(
          [
            element("node:first", [decl("width", length(40, "px")), decl("height", length(30, "px")), decl("background", color("#123456"))]),
            element("node:second", [decl("width", length(20, "px")), decl("height", length(20, "px")), decl("background", color("#2563eb"))]),
          ],
          [...pad, decl(property, value)],
        ),
      ),
    assertions: Object.fromEntries(
      VIEWPORTS.map((viewport) => [
        `${viewport.width}x${viewport.height}`,
        spacingAssertion(viewport, value, horizontal, (gap) =>
          horizontal
            ? [sample(20 + 40 + gap + 2, 22, "#2563eb"), sample(20 + 40 + gap - 2, 22, "#ffffff")]
            : [sample(22, 20 + 30 + gap + 2, "#2563eb"), sample(22, 20 + 30 + gap - 2, "#ffffff")],
        ),
      ]),
    ),
  }));
}


function positionUnitValues(horizontal) {
  const small = length(24, "px");
  return {
    px: small,
    rem: length(1.5, "rem"),
    em: length(1.5, "em"),
    percent: length(horizontal ? 10 : 25, "percent"),
    pt: length(18, "pt"),
    dp: length(24, "dp"),
    vw: length(10, "vw"),
    vh: length(25, "vh"),
    svw: length(10, "svw"),
    svh: length(25, "svh"),
    lvw: length(10, "lvw"),
    lvh: length(25, "lvh"),
    dvw: length(10, "dvw"),
    dvh: length(25, "dvh"),
    vmin: length(10, "vmin"),
    vmax: length(25, "vmax"),
    sp: length(24, "sp"),
  };
}

function positionEntries(horizontal) {
  return [
    ...Object.entries(positionUnitValues(horizontal)).map(([unit, value]) => [`length:${unit}`, value]),
    ["clamp", clamp(length(10, "px"), length(24, "px"), length(40, "px"))],
  ];
}

function positionCases(property) {
  const horizontal = property === "left" || property === "right";
  const positive = property === "left" || property === "top";
  const start = positive ? 20 : 300;
  const marginProperty = horizontal ? "marginStart" : "marginTop";
  return positionEntries(horizontal).map(([kind, value]) => ({
    cell: `style.${property}=${kind}`,
    mapping: `adapter resolves the offset length and applies ${property} as a relative-position paint-layout offset`,
    model: () =>
      modelFor(
        blockShell([
          element("node:target", [
            decl("position", keyword("relative")),
            decl(property, value),
            decl("width", length(40, "px")),
            decl("height", length(30, "px")),
            decl("background", color("#123456")),
            decl(marginProperty, length(start, "px")),
          ]),
        ]),
      ),
    assertions: Object.fromEntries(
      VIEWPORTS.map((viewport) => {
        const measured = lengthPixels(value, viewport, horizontal ? viewport.width : viewport.height);
        const edge = positive ? start + measured : start - measured;
        const inside = edge + 2;
        const outside = edge - 2;
        const samples = horizontal
          ? [sample(inside, 22, "#123456"), sample(outside, 22, "#ffffff")]
          : [sample(22, inside, "#123456"), sample(22, outside, "#ffffff")];
        return [`${viewport.width}x${viewport.height}`, assertion(viewport, samples)];
      }),
    ),
  }));
}

function borderLengthValues() {
  return {
    px: length(16, "px"),
    rem: length(1, "rem"),
    em: length(1, "em"),
    percent: length(2.5, "percent"),
    pt: length(12, "pt"),
    dp: length(16, "dp"),
    vw: length(2.5, "vw"),
    vh: length(2.5, "vh"),
    svw: length(2.5, "svw"),
    svh: length(2.5, "svh"),
    lvw: length(2.5, "lvw"),
    lvh: length(2.5, "lvh"),
    dvw: length(2.5, "dvw"),
    dvh: length(2.5, "dvh"),
    vmin: length(2.5, "vmin"),
    vmax: length(2.5, "vmax"),
    sp: length(16, "sp"),
  };
}

function borderEntries() {
  return [
    ...Object.entries(borderLengthValues()).map(([unit, value]) => [`length:${unit}`, value]),
    ["clamp", clamp(length(6, "px"), length(16, "px"), length(28, "px"))],
  ];
}

function borderWidthCases(property) {
  const side = property === "borderWidth" ? "all" : property.replace("border", "").replace("Width", "").toLowerCase();
  return borderEntries().map(([kind, value]) => ({
    cell: `style.${property}=${kind}`,
    mapping: `adapter resolves the border width and paints the ${side} border edge inward at that width`,
    model: () =>
      modelFor(
        rootShell([
          element("node:target", [
            decl("width", length(120, "px")),
            decl("height", length(100, "px")),
            decl("background", color("#dddddd")),
            decl("borderStyle", keyword("solid")),
            decl("borderColor", color("#111111")),
            decl(property, value),
            decl("marginStart", length(20, "px")),
            decl("marginTop", length(20, "px")),
          ]),
        ]),
      ),
    assertions: Object.fromEntries(
      VIEWPORTS.map((viewport) => {
        const horizontalBase = side === "top" || side === "bottom" ? viewport.height : viewport.width;
        const w = lengthPixels(value, viewport, horizontalBase);
        const x0 = 20;
        const y0 = 20;
        const width = 120;
        const height = 100;
        let samples;
        if (side === "left" || side === "all") {
          samples = [sample(x0 + w - 2, y0 + 50, "#111111"), sample(x0 + w + 2, y0 + 50, "#dddddd")];
        } else if (side === "right") {
          samples = [sample(x0 + width - w + 2, y0 + 50, "#111111"), sample(x0 + width - w - 2, y0 + 50, "#dddddd")];
        } else if (side === "bottom") {
          samples = [sample(x0 + 60, y0 + height - w + 2, "#111111"), sample(x0 + 60, y0 + height - w - 2, "#dddddd")];
        } else {
          samples = [sample(x0 + 60, y0 + w - 2, "#111111"), sample(x0 + 60, y0 + w + 2, "#dddddd")];
        }
        return [`${viewport.width}x${viewport.height}`, assertion(viewport, samples)];
      }),
    ),
  }));
}

function radiusBoundary(radius, inset) {
  if (radius <= inset) return 0;
  return radius - Math.sqrt(Math.max(0, radius * radius - (radius - inset) * (radius - inset)));
}

function borderRadiusCases(property) {
  const corner = property === "borderRadius" ? "all" : property.replace("border", "").replace("Radius", "").toLowerCase();
  return borderEntries().map(([kind, value]) => ({
    cell: `style.${property}=${kind}`,
    mapping: `adapter resolves the radius and clips the ${corner} corner to the corresponding rounded rectangle geometry`,
    model: () =>
      modelFor(
        rootShell([
          element("node:target", [
            decl("width", length(120, "px")),
            decl("height", length(100, "px")),
            decl("background", color("#123456")),
            decl(property, value),
            decl("marginStart", length(20, "px")),
            decl("marginTop", length(20, "px")),
          ]),
        ]),
      ),
    assertions: Object.fromEntries(
      VIEWPORTS.map((viewport) => {
        const r = lengthPixels(value, viewport, viewport.width);
        const boundary = radiusBoundary(r, 2);
        const x0 = 20;
        const y0 = 20;
        const width = 120;
        const height = 100;
        let inside;
        let outside;
        if (corner === "topleft" || corner === "all") {
          outside = [x0 + boundary - 2, y0 + 2];
          inside = [x0 + boundary + 2, y0 + 2];
        } else if (corner === "topright") {
          outside = [x0 + width - boundary + 2, y0 + 2];
          inside = [x0 + width - boundary - 2, y0 + 2];
        } else if (corner === "bottomright") {
          outside = [x0 + width - boundary + 2, y0 + height - 2];
          inside = [x0 + width - boundary - 2, y0 + height - 2];
        } else {
          outside = [x0 + boundary - 2, y0 + height - 2];
          inside = [x0 + boundary + 2, y0 + height - 2];
        }
        return [
          `${viewport.width}x${viewport.height}`,
          assertion(viewport, [sample(outside[0], outside[1], "#ffffff"), sample(inside[0], inside[1], "#123456")]),
        ];
      }),
    ),
  }));
}


function unresolvedValue(property) {
  return {
    kind: "unresolved",
    text: `${property}: unresolved fixture`,
    reason: "cell fixture",
  };
}

function unresolvedCases() {
  return STYLE_PROPERTIES.map((property) => ({
    cell: `style.${property}=unresolved`,
    mapping: "adapter leaves the property unresolved and draws the required labelled placeholder instead of inventing a value",
    model: () =>
      modelFor(
        blockShell([
          element(
            "node:target",
            [
              decl(property, unresolvedValue(property)),
              decl("marginStart", length(20, "px")),
              decl("marginTop", length(20, "px")),
            ],
            [element("node:child", [decl("width", length(80, "px")), decl("height", length(30, "px")), decl("background", color("#ff0000"))])],
          ),
        ]),
      ),
    assertions: Object.fromEntries(
      VIEWPORTS.map((viewport) => [
        `${viewport.width}x${viewport.height}`,
        assertion(viewport, [sample(23, 23, "#f4f4f4"), sample(10, 10, "#ffffff")]),
      ]),
    ),
  }));
}

function simpleColorCases() {
  return [
    {
      cell: "style.background=color",
      mapping: "adapter parses the sRGB color and maps it to the the macOS native renderer element background fill",
      model: () =>
        modelFor(
          rootShell([
            element("node:target", [
              decl("width", length(80, "px")),
              decl("height", length(60, "px")),
              decl("background", color("#123456")),
              decl("marginStart", length(20, "px")),
              decl("marginTop", length(20, "px")),
            ]),
          ]),
        ),
      assertions: Object.fromEntries(
        VIEWPORTS.map((viewport) => [
          `${viewport.width}x${viewport.height}`,
          assertion(viewport, [sample(30, 30, "#123456"), sample(110, 30, "#ffffff")]),
        ]),
      ),
    },
  ];
}

function tracks(values) {
  return { kind: "tracks", tracks: values.map((value) => ({ value, unit: "px" })) };
}

function secondaryAlignmentCases() {
  const cases = [];
  const ox = 20;
  const oy = 20;
  const addCase = (cell, mapping, caseNode, samples) => {
    cases.push({
      cell,
      mapping,
      model: () =>
        modelFor(
          rootShell(
            [caseNode],
            [
              decl("alignItems", keyword("start")),
              decl("paddingStart", length(ox, "px")),
              decl("paddingTop", length(oy, "px")),
              decl("background", color("#ffffff")),
            ],
          ),
        ),
      assertions: Object.fromEntries(
        VIEWPORTS.map((viewport) => [`${viewport.width}x${viewport.height}`, assertion(viewport, samples)]),
      ),
    });
  };

  const gridBox = (justifyItems, childStyle) =>
    element(
      "node:case",
      [
        decl("display", keyword("grid")),
        decl("width", length(200, "px")),
        decl("height", length(100, "px")),
        decl("gridTemplateColumns", tracks([200])),
        decl("gridTemplateRows", tracks([100])),
        decl("alignItems", keyword("start")),
        decl("justifyItems", keyword(justifyItems)),
        decl("background", color("#e5e7eb")),
      ],
      [element("node:target", childStyle)],
    );

  const justifySamples = {
    start: [sample(ox + 30, oy + 20, "#ff0000"), sample(ox + 100, oy + 20, "#e5e7eb"), sample(ox + 170, oy + 20, "#e5e7eb")],
    center: [sample(ox + 30, oy + 20, "#e5e7eb"), sample(ox + 100, oy + 20, "#ff0000"), sample(ox + 170, oy + 20, "#e5e7eb")],
    end: [sample(ox + 30, oy + 20, "#e5e7eb"), sample(ox + 100, oy + 20, "#e5e7eb"), sample(ox + 170, oy + 20, "#ff0000")],
    stretch: [sample(ox + 10, oy + 20, "#ff0000"), sample(ox + 100, oy + 20, "#ff0000"), sample(ox + 190, oy + 20, "#ff0000"), sample(ox + 100, oy + 70, "#e5e7eb")],
  };

  for (const value of ["start", "center", "end", "stretch"]) {
    const childStyle = [
      ...(value === "stretch" ? [] : [decl("width", length(60, "px"))]),
      decl("height", length(40, "px")),
      decl("background", color("#ff0000")),
    ];
    addCase(
      `style.justifyItems=${value}`,
      `native grid-cell inline alignment maps justifyItems:${value} (and shared dui-layout paints precomputed boxes directly)`,
      gridBox(value, childStyle),
      justifySamples[value],
    );
  }

  for (const [value, containerJustify, expected] of [
    ["auto", "center", "center"],
    ["start", "end", "start"],
    ["center", "start", "center"],
    ["end", "start", "end"],
    ["stretch", "start", "stretch"],
  ]) {
    const childStyle = [
      decl("justifySelf", keyword(value)),
      ...(value === "stretch" ? [] : [decl("width", length(60, "px"))]),
      decl("height", length(40, "px")),
      decl("background", color("#ff0000")),
    ];
    addCase(
      `style.justifySelf=${value}`,
      `native grid-cell per-child inline alignment maps justifySelf:${value} (and shared dui-layout paints precomputed boxes directly)`,
      gridBox(containerJustify, childStyle),
      justifySamples[expected],
    );
  }

  const alignSelfSamples = {
    start: [sample(ox + 30, oy + 20, "#ff0000"), sample(ox + 30, oy + 60, "#e5e7eb"), sample(ox + 30, oy + 100, "#e5e7eb")],
    center: [sample(ox + 30, oy + 20, "#e5e7eb"), sample(ox + 30, oy + 60, "#ff0000"), sample(ox + 30, oy + 100, "#e5e7eb")],
    end: [sample(ox + 30, oy + 20, "#e5e7eb"), sample(ox + 30, oy + 60, "#e5e7eb"), sample(ox + 30, oy + 100, "#ff0000")],
    stretch: [sample(ox + 30, oy + 10, "#ff0000"), sample(ox + 30, oy + 60, "#ff0000"), sample(ox + 30, oy + 110, "#ff0000"), sample(ox + 130, oy + 60, "#e5e7eb")],
  };

  for (const [value, containerAlign, expected] of [
    ["auto", "center", "center"],
    ["start", "end", "start"],
    ["center", "start", "center"],
    ["end", "start", "end"],
    ["stretch", "start", "stretch"],
  ]) {
    const childStyle = [
      decl("alignSelf", keyword(value)),
      decl("width", length(60, "px")),
      ...(value === "stretch" ? [] : [decl("height", length(40, "px"))]),
      decl("background", color("#ff0000")),
    ];
    addCase(
      `style.alignSelf=${value}`,
      `native flex/grid cross-axis per-child alignment maps alignSelf:${value} (and shared dui-layout paints precomputed boxes directly)`,
      element(
        "node:case",
        [
          decl("display", keyword("flex")),
          decl("direction", keyword("row")),
          decl("width", length(200, "px")),
          decl("height", length(120, "px")),
          decl("alignItems", keyword(containerAlign)),
          decl("background", color("#e5e7eb")),
        ],
        [element("node:target", childStyle)],
      ),
      alignSelfSamples[expected],
    );
  }

  const alignContentSpecs = [
    ["start", false, [sample(ox + 50, oy + 15, "#ff0000"), sample(ox + 50, oy + 45, "#0000ff"), sample(ox + 50, oy + 160, "#e5e7eb")]],
    ["center", false, [sample(ox + 50, oy + 20, "#e5e7eb"), sample(ox + 50, oy + 75, "#ff0000"), sample(ox + 50, oy + 105, "#0000ff"), sample(ox + 50, oy + 160, "#e5e7eb")]],
    ["end", false, [sample(ox + 50, oy + 20, "#e5e7eb"), sample(ox + 50, oy + 135, "#ff0000"), sample(ox + 50, oy + 165, "#0000ff")]],
    ["stretch", true, [sample(ox + 50, oy + 15, "#ff0000"), sample(ox + 50, oy + 75, "#ff0000"), sample(ox + 50, oy + 105, "#0000ff"), sample(ox + 50, oy + 165, "#0000ff")]],
    ["spaceBetween", false, [sample(ox + 50, oy + 15, "#ff0000"), sample(ox + 50, oy + 90, "#e5e7eb"), sample(ox + 50, oy + 165, "#0000ff")]],
    ["spaceAround", false, [sample(ox + 50, oy + 15, "#e5e7eb"), sample(ox + 50, oy + 45, "#ff0000"), sample(ox + 50, oy + 90, "#e5e7eb"), sample(ox + 50, oy + 135, "#0000ff"), sample(ox + 50, oy + 165, "#e5e7eb")]],
    ["spaceEvenly", false, [sample(ox + 50, oy + 15, "#e5e7eb"), sample(ox + 50, oy + 55, "#ff0000"), sample(ox + 50, oy + 90, "#e5e7eb"), sample(ox + 50, oy + 125, "#0000ff"), sample(ox + 50, oy + 165, "#e5e7eb")]],
  ];

  for (const [value, stretchItems, samples] of alignContentSpecs) {
    const lineSize = stretchItems ? decl("minHeight", length(30, "px")) : decl("height", length(30, "px"));
    addCase(
      `style.alignContent=${value}`,
      `native wrapped-flex line distribution maps alignContent:${value} (and shared dui-layout paints precomputed boxes directly)`,
      element(
        "node:case",
        [
          decl("display", keyword("flex")),
          decl("direction", keyword("row")),
          decl("wrap", keyword("wrap")),
          decl("width", length(120, "px")),
          decl("height", length(180, "px")),
          decl("alignItems", keyword(stretchItems ? "stretch" : "start")),
          decl("alignContent", keyword(value)),
          decl("background", color("#e5e7eb")),
        ],
        [
          element("node:line1", [decl("width", length(100, "px")), lineSize, decl("background", color("#ff0000"))]),
          element("node:line2", [decl("width", length(100, "px")), lineSize, decl("background", color("#0000ff"))]),
        ],
      ),
      samples,
    );
  }

  return cases;
}

export function cellCases() {
  return [
    ...dimensionCases("width"),
    ...dimensionCases("height"),
    ...constraintCases("minWidth"),
    ...constraintCases("maxWidth"),
    ...constraintCases("minHeight"),
    ...constraintCases("maxHeight"),
    ...["paddingTop", "paddingBottom", "paddingStart", "paddingEnd"].flatMap((property) => paddingCases(property)),
    ...["marginTop", "marginBottom", "marginStart", "marginEnd"].flatMap((property) => marginCases(property)),
    ...["gap", "rowGap", "columnGap"].flatMap((property) => gapCases(property)),
    ...["top", "right", "bottom", "left"].flatMap((property) => positionCases(property)),
    ...["borderWidth", "borderTopWidth", "borderRightWidth", "borderBottomWidth", "borderLeftWidth"].flatMap((property) => borderWidthCases(property)),
    ...["borderRadius", "borderTopLeftRadius", "borderTopRightRadius", "borderBottomRightRadius", "borderBottomLeftRadius"].flatMap((property) => borderRadiusCases(property)),
    ...secondaryAlignmentCases(),
    ...unresolvedCases(),
    ...simpleColorCases(),
  ];
}
