// Generated cell fixture definitions. Each case builds a schema-v1 model and
// viewport-specific pixel assertions in capture pixels (backing scale 2).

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
    extractor: { name: "dui-render-gpui-cell-fixture", version: "0.1.0" },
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

// Rectangle edge assertions are exact at backing scale 2: the pixel before an
// edge must be outside and the first/last edge-adjacent pixels must match the
// rectangle. Half logical pixels are one backing pixel at the recorded scale.
function exactRectSamples(x, y, width, height, inside, outside = "#ffffff") {
  const cx = x + width / 2;
  const cy = y + height / 2;
  return [
    sample(x - 0.5, cy, outside),
    sample(x, cy, inside),
    sample(x + width - 0.5, cy, inside),
    sample(x + width, cy, outside),
    sample(cx, y - 0.5, outside),
    sample(cx, y, inside),
    sample(cx, y + height - 0.5, inside),
    sample(cx, y + height, outside),
  ];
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
      return (value.value * 4) / 3;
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
      mapping: `adapter resolves the ${unit} length against the recorded viewport/font scale and maps ${property} to GPUI ${isWidth ? "width" : "height"}`,
      model: () => modelFor(sizedTarget(property, value, cross)),
      assertions: Object.fromEntries(
        VIEWPORTS.map((viewport) => {
          const base = isWidth ? viewport.width : viewport.height;
          const measured = lengthPixels(value, viewport, base);
          if (!Number.isInteger(measured)) throw new Error(`${property}/${unit} is not integral at ${viewport.width}x${viewport.height}: ${measured}`);
          const samples = isWidth
            ? exactRectSamples(20, 20, measured, 40, "#123456")
            : exactRectSamples(20, 20, 40, measured, "#123456");
          return [`${viewport.width}x${viewport.height}`, assertion(viewport, samples)];
        }),
      ),
    });
  }
  const clampValue = clamp(length(20, "px"), length(64, "px"), length(100, "px"));
  cases.push({
    cell: `style.${property}=clamp`,
    mapping: `adapter evaluates clamp(min, preferred, max) and maps ${property} to GPUI ${isWidth ? "width" : "height"}`,
    model: () => modelFor(sizedTarget(property, clampValue, cross)),
    assertions: Object.fromEntries(
      VIEWPORTS.map((viewport) => [
        `${viewport.width}x${viewport.height}`,
        assertion(
          viewport,
          isWidth
            ? exactRectSamples(20, 20, 64, 40, "#123456")
            : exactRectSamples(20, 20, 40, 64, "#123456"),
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
      mapping: `adapter resolves the ${unit} length and maps it to the GPUI ${property} layout constraint`,
      model: () => modelFor(constraintTarget(property, value, isWidth)),
      assertions: Object.fromEntries(
        VIEWPORTS.map((viewport) => {
          const base = isWidth ? viewport.width : viewport.height;
          const measured = lengthPixels(value, viewport, base);
          if (!Number.isInteger(measured)) throw new Error(`${property}/${unit} is not integral: ${measured}`);
          const samples = isWidth
            ? exactRectSamples(20, 20, measured, 40, "#123456")
            : exactRectSamples(20, 20, 40, measured, "#123456");
          return [`${viewport.width}x${viewport.height}`, assertion(viewport, samples)];
        }),
      ),
    });
  }
  const clampValue = clamp(length(20, "px"), length(64, "px"), length(100, "px"));
  cases.push({
    cell: `style.${property}=clamp`,
    mapping: `adapter evaluates clamp(min, preferred, max) and maps it to the GPUI ${property} layout constraint`,
    model: () => modelFor(constraintTarget(property, clampValue, isWidth)),
    assertions: Object.fromEntries(
      VIEWPORTS.map((viewport) => [
        `${viewport.width}x${viewport.height}`,
        assertion(
          viewport,
          isWidth
            ? exactRectSamples(20, 20, 64, 40, "#123456")
            : exactRectSamples(20, 20, 40, 64, "#123456"),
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
    mapping: `adapter resolves the padding length and maps ${property} to the corresponding GPUI inset`,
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
          if (!after && horizontal) {
            const boundary = 20 + p;
            return [
              sample(19.5, 22, "#ffffff"),
              sample(20, 22, "#2563eb"),
              sample(boundary - 0.5, 22, "#2563eb"),
              sample(boundary, 22, "#123456"),
            ];
          }
          if (!after) {
            const boundary = 20 + p;
            return [
              sample(22, 19.5, "#ffffff"),
              sample(22, 20, "#2563eb"),
              sample(22, boundary - 0.5, "#2563eb"),
              sample(22, boundary, "#123456"),
            ];
          }
          if (horizontal) {
            const end = 20 + 20 + p;
            return [
              sample(39.5, 22, "#123456"),
              sample(40, 22, "#2563eb"),
              sample(end - 0.5, 22, "#2563eb"),
              sample(end, 22, "#ffffff"),
            ];
          }
          const end = 20 + 20 + p;
          return [
            sample(22, 39.5, "#123456"),
            sample(22, 40, "#2563eb"),
            sample(22, end - 0.5, "#2563eb"),
            sample(22, end, "#ffffff"),
          ];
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
    mapping: `adapter resolves the margin length and maps ${property} to the corresponding GPUI margin`,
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
          if (!after && horizontal) {
            const start = 20 + m;
            return [sample(start - 0.5, 22, "#ffffff"), sample(start, 22, "#123456")];
          }
          if (!after) {
            const start = 20 + m;
            return [sample(22, start - 0.5, "#ffffff"), sample(22, start, "#123456")];
          }
          if (horizontal) {
            const start = 20 + 40 + m;
            return [
              sample(59.5, 22, "#123456"),
              sample(60, 22, "#ffffff"),
              sample(start - 0.5, 22, "#ffffff"),
              sample(start, 22, "#2563eb"),
            ];
          }
          const start = 20 + 30 + m;
          return [
            sample(22, 49.5, "#123456"),
            sample(22, 50, "#ffffff"),
            sample(22, start - 0.5, "#ffffff"),
            sample(22, start, "#2563eb"),
          ];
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
    mapping: `adapter resolves the gap length and maps ${property} to GPUI flex child spacing`,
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
            ? [
                sample(59.5, 22, "#123456"),
                sample(60, 22, "#ffffff"),
                sample(20 + 40 + gap - 0.5, 22, "#ffffff"),
                sample(20 + 40 + gap, 22, "#2563eb"),
              ]
            : [
                sample(22, 49.5, "#123456"),
                sample(22, 50, "#ffffff"),
                sample(22, 20 + 30 + gap - 0.5, "#ffffff"),
                sample(22, 20 + 30 + gap, "#2563eb"),
              ],
        ),
      ]),
    ),
  }));
}

function simpleColorCases() {
  return [
    {
      cell: "style.background=color",
      mapping: "adapter parses the sRGB color and maps it to the GPUI element background fill",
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
          assertion(viewport, exactRectSamples(20, 20, 80, 60, "#123456")),
        ]),
      ),
    },
  ];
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
    ...simpleColorCases(),
  ];
}
