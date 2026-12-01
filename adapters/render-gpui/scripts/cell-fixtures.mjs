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

function text(id, value) {
  return { kind: "text", id, location: loc(), parts: [{ kind: "literal", value }] };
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

function number(value) {
  return { kind: "number", value };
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


function sameAtBothViewports(samples) {
  return Object.fromEntries(VIEWPORTS.map((viewport) => [`${viewport.width}x${viewport.height}`, assertion(viewport, samples)]));
}

function pruneCoveredOutsideSamples(samples, rects) {
  return samples.filter((item) => {
    if (item.rgb !== "#ffffff") return true;
    return !rects.some((rect) => {
      const left = rect.x * SCALE;
      const right = (rect.x + rect.width) * SCALE;
      const top = rect.y * SCALE;
      const bottom = (rect.y + rect.height) * SCALE;
      return item.x >= left && item.x < right && item.y >= top && item.y < bottom;
    });
  });
}

function dedupeSamples(samples) {
  const byPoint = new Map();
  for (const item of samples) {
    const key = `${item.x},${item.y}`;
    const existing = byPoint.get(key);
    if (!existing) {
      byPoint.set(key, item);
    } else if (existing.rgb === item.rgb) {
      continue;
    } else if (existing.rgb === "#ffffff") {
      byPoint.set(key, item);
    } else if (item.rgb !== "#ffffff") {
      throw new Error(`contradictory color expectations at ${key}: ${existing.rgb} and ${item.rgb}`);
    }
  }
  return [...byPoint.values()];
}

function rect(id, x, y, width, height, rgb, extra = []) {
  return element(id, [
    decl("width", length(width, "px")),
    decl("height", length(height, "px")),
    decl("background", color(rgb)),
    ...extra,
  ]);
}

function layoutProbeRoot(children, extra = []) {
  return rootShell(children, [decl("paddingStart", length(20, "px")), decl("paddingTop", length(20, "px")), decl("alignItems", keyword("start")), ...extra]);
}

function layoutCase(cell, mapping, targetStyle, childRects, expectedRects, rootExtra = []) {
  return {
    cell,
    mapping,
    model: () => modelFor(layoutProbeRoot([element("node:target", targetStyle, childRects)], rootExtra)),
    assertions: sameAtBothViewports(dedupeSamples(pruneCoveredOutsideSamples(expectedRects.flatMap((item) => exactRectSamples(item.x, item.y, item.width, item.height, item.rgb)), expectedRects))),
  };
}

function displayFlexCases() {
  const rowChildren = [
    rect("node:first", 0, 0, 40, 20, "#123456"),
    rect("node:second", 0, 0, 40, 30, "#2563eb"),
  ];
  const targetBase = [decl("width", length(200, "px")), decl("height", length(100, "px")), decl("background", color("#ffffff"))];
  return [
    layoutCase(
      "style.display=flex",
      "adapter maps display:flex to the GPUI flex container layout",
      [decl("display", keyword("flex")), ...targetBase],
      rowChildren,
      [
        { x: 20, y: 20, width: 40, height: 20, rgb: "#123456" },
        { x: 60, y: 20, width: 40, height: 30, rgb: "#2563eb" },
      ],
    ),
    layoutCase(
      "style.display=block",
      "adapter maps display:block to the GPUI block container layout",
      [decl("display", keyword("block")), ...targetBase],
      rowChildren,
      [
        { x: 20, y: 20, width: 40, height: 20, rgb: "#123456" },
        { x: 20, y: 40, width: 40, height: 30, rgb: "#2563eb" },
      ],
    ),
    layoutCase(
      "style.direction=row",
      "adapter maps direction:row to GPUI flex row layout",
      [decl("direction", keyword("row")), ...targetBase],
      rowChildren,
      [
        { x: 20, y: 20, width: 40, height: 20, rgb: "#123456" },
        { x: 60, y: 20, width: 40, height: 30, rgb: "#2563eb" },
      ],
    ),
    layoutCase(
      "style.direction=column",
      "adapter maps direction:column to GPUI flex column layout",
      [decl("direction", keyword("column")), ...targetBase],
      rowChildren,
      [
        { x: 20, y: 20, width: 40, height: 20, rgb: "#123456" },
        { x: 20, y: 40, width: 40, height: 30, rgb: "#2563eb" },
      ],
    ),
    {
      cell: "style.display=none",
      mapping: "adapter maps display:none to GPUI hidden layout so the element is absent",
      model: () =>
        modelFor(
          layoutProbeRoot([
            element("node:hidden", [decl("display", keyword("none")), decl("width", length(100, "px")), decl("height", length(100, "px")), decl("background", color("#123456"))]),
            rect("node:sibling", 0, 0, 40, 30, "#2563eb"),
          ]),
        ),
      assertions: sameAtBothViewports([
        ...exactRectSamples(20, 20, 40, 30, "#2563eb"),
        sample(60, 60, "#ffffff"),
      ]),
    },
  ];
}

function alignItemsCases() {
  const child = [rect("node:child", 0, 0, 40, 20, "#123456")];
  const base = [decl("direction", keyword("row")), decl("width", length(240, "px")), decl("height", length(100, "px")), decl("background", color("#ffffff"))];
  const cases = [
    ["start", 20],
    ["center", 60],
    ["end", 100],
  ].map(([name, y]) =>
    layoutCase(
      `style.alignItems=${name}`,
      `adapter maps alignItems:${name} to the corresponding GPUI cross-axis item alignment`,
      [...base, decl("alignItems", keyword(name))],
      child,
      [{ x: 20, y, width: 40, height: 20, rgb: "#123456" }],
    ),
  );
  cases.push({
    cell: "style.alignItems=stretch",
    mapping: "adapter maps alignItems:stretch to GPUI cross-axis stretching",
    model: () =>
      modelFor(
        layoutProbeRoot([
          element(
            "node:target",
            [...base, decl("alignItems", keyword("stretch"))],
            [element("node:child", [decl("width", length(40, "px")), decl("background", color("#123456"))])],
          ),
        ]),
      ),
    assertions: sameAtBothViewports(exactRectSamples(20, 20, 40, 100, "#123456")),
  });
  return cases;
}

function justifyContentCases() {
  const children = [
    rect("node:first", 0, 0, 40, 20, "#123456"),
    rect("node:second", 0, 0, 40, 20, "#2563eb"),
  ];
  const specs = [
    ["start", 240, 20, 60],
    ["center", 240, 100, 140],
    ["end", 240, 180, 220],
    ["spaceBetween", 240, 20, 220],
    ["spaceAround", 240, 60, 180],
    ["spaceEvenly", 260, 80, 180],
  ];
  return specs.map(([name, containerWidth, firstX, secondX]) =>
    layoutCase(
      `style.justifyContent=${name}`,
      `adapter maps justifyContent:${name} to the corresponding GPUI main-axis distribution`,
      [decl("direction", keyword("row")), decl("width", length(containerWidth, "px")), decl("height", length(60, "px")), decl("background", color("#ffffff")), decl("justifyContent", keyword(name))],
      children,
      [
        { x: firstX, y: 20, width: 40, height: 20, rgb: "#123456" },
        { x: secondX, y: 20, width: 40, height: 20, rgb: "#2563eb" },
      ],
    ),
  );
}

function wrapGrowShrinkCases() {
  const children = [
    rect("node:first", 0, 0, 60, 30, "#123456"),
    rect("node:second", 0, 0, 60, 30, "#2563eb"),
  ];
  const wrapBase = [decl("direction", keyword("row")), decl("width", length(100, "px")), decl("background", color("#ffffff"))];
  return [
    layoutCase(
      "style.wrap=wrap",
      "adapter maps wrap:wrap to GPUI flex wrapping",
      [...wrapBase, decl("wrap", keyword("wrap"))],
      children,
      [
        { x: 20, y: 20, width: 60, height: 30, rgb: "#123456" },
        { x: 20, y: 50, width: 60, height: 30, rgb: "#2563eb" },
      ],
    ),
    layoutCase(
      "style.wrap=nowrap",
      "adapter maps wrap:nowrap to GPUI non-wrapping flex layout",
      [...wrapBase, decl("wrap", keyword("nowrap"))],
      children.map((child) => ({ ...child, style: [...child.style, decl("shrink", number(0))] })),
      [
        { x: 20, y: 20, width: 60, height: 30, rgb: "#123456" },
        { x: 80, y: 20, width: 60, height: 30, rgb: "#2563eb" },
      ],
    ),
    layoutCase(
      "style.grow=number",
      "adapter maps grow to the GPUI flex_grow layout factor",
      [decl("direction", keyword("row")), decl("width", length(200, "px")), decl("height", length(40, "px")), decl("background", color("#ffffff"))],
      [
        rect("node:grow", 0, 0, 40, 20, "#123456", [decl("grow", number(1))]),
        rect("node:fixed", 0, 0, 40, 20, "#2563eb"),
      ],
      [
        { x: 20, y: 20, width: 160, height: 20, rgb: "#123456" },
        { x: 180, y: 20, width: 40, height: 20, rgb: "#2563eb" },
      ],
    ),
    layoutCase(
      "style.shrink=number",
      "adapter maps shrink to the GPUI flex_shrink layout factor",
      [decl("direction", keyword("row")), decl("width", length(100, "px")), decl("height", length(40, "px")), decl("background", color("#ffffff"))],
      [rect("node:unshrunk", 0, 0, 120, 20, "#123456", [decl("shrink", number(0))])],
      [{ x: 20, y: 20, width: 120, height: 20, rgb: "#123456" }],
    ),
  ];
}


function borderRingSamples(x, y, width, height, border, borderRgb, fillRgb) {
  const cx = x + width / 2;
  const cy = y + height / 2;
  return [
    sample(x - 0.5, cy, "#ffffff"),
    sample(x, cy, borderRgb),
    sample(x + border - 0.5, cy, borderRgb),
    sample(x + border, cy, fillRgb),
    sample(x + width - border - 0.5, cy, fillRgb),
    sample(x + width - border, cy, borderRgb),
    sample(x + width - 0.5, cy, borderRgb),
    sample(x + width, cy, "#ffffff"),
    sample(cx, y - 0.5, "#ffffff"),
    sample(cx, y, borderRgb),
    sample(cx, y + border - 0.5, borderRgb),
    sample(cx, y + border, fillRgb),
    sample(cx, y + height - border - 0.5, fillRgb),
    sample(cx, y + height - border, borderRgb),
    sample(cx, y + height - 0.5, borderRgb),
    sample(cx, y + height, "#ffffff"),
  ];
}

function borderWidthValue(unit) {
  if (unit === "px" || unit === "dp" || unit === "sp") return length(8, unit);
  if (unit === "rem" || unit === "em") return length(0.5, unit);
  if (unit === "pt") return length(6, unit);
  if (unit === "percent" || unit === "vw" || unit === "svw" || unit === "lvw" || unit === "dvw" || unit === "vmin") return length(5, unit);
  if (unit === "vh" || unit === "svh" || unit === "lvh" || unit === "dvh") return length(12.5, unit);
  throw new Error(`unsupported border proof unit: ${unit}`);
}

function resolvedBorderWidth(unit, viewport) {
  if (unit === "px" || unit === "dp" || unit === "sp") return 8;
  if (unit === "rem" || unit === "em") return 8;
  if (unit === "pt") return 8;
  if (unit === "percent" || unit === "vw" || unit === "svw" || unit === "lvw" || unit === "dvw") return viewport.width * 0.05;
  if (unit === "vh" || unit === "svh" || unit === "lvh" || unit === "dvh") return viewport.height * 0.125;
  if (unit === "vmin") return Math.min(viewport.width, viewport.height) * 0.05;
  throw new Error(`unsupported border proof unit: ${unit}`);
}

function borderWidthCase(cell, value, borderForViewport, mapping) {
  return {
    cell,
    mapping,
    model: () =>
      modelFor(
        layoutProbeRoot([
          element("node:target", [
            decl("width", length(300, "px")),
            decl("height", length(320, "px")),
            decl("background", color("#2563eb")),
            decl("borderColor", color("#123456")),
            decl("borderWidth", value),
          ]),
        ]),
      ),
    assertions: Object.fromEntries(
      VIEWPORTS.map((viewport) => {
        const key = `${viewport.width}x${viewport.height}`;
        return [key, assertion(viewport, borderRingSamples(20, 20, 300, 320, borderForViewport(viewport), "#123456", "#2563eb"))];
      }),
    ),
  };
}

function borderAndOpacityCases() {
  const units = ["px", "rem", "em", "percent", "pt", "dp", "vw", "vh", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "vmin", "sp"];
  return [
    ...units.map((unit) =>
      borderWidthCase(
        `style.borderWidth=length:${unit}`,
        borderWidthValue(unit),
        (viewport) => resolvedBorderWidth(unit, viewport),
        `adapter maps borderWidth length:${unit} to a GPUI uniform border`,
      ),
    ),
    borderWidthCase(
      "style.borderWidth=clamp",
      { kind: "clamp", min: { value: 8, unit: "px" }, preferred: { value: 12, unit: "px" }, max: { value: 24, unit: "px" } },
      () => 12,
      "adapter maps borderWidth clamp to a GPUI uniform border",
    ),
    borderWidthCase(
      "style.borderColor=color",
      length(8, "px"),
      () => 8,
      "adapter maps borderColor to the GPUI border paint color",
    ),
    {
      cell: "style.opacity=number",
      mapping: "adapter maps opacity to GPUI element opacity compositing",
      model: () =>
        modelFor(
          layoutProbeRoot([
            element("node:target", [
              decl("width", length(100, "px")),
              decl("height", length(80, "px")),
              decl("background", color("#115533")),
              decl("opacity", number(0.5)),
            ]),
          ]),
        ),
      assertions: sameAtBothViewports(exactRectSamples(20, 20, 100, 80, "#88aa99")),
    },
  ];
}


function radiusSamples(x, y, width, height, radius, fillRgb) {
  const outsideX = x + radius * 0.1;
  const outsideY = y + radius * 0.1;
  const insideX = x + radius * 0.4;
  const insideY = y + radius * 0.4;
  const rightOutsideX = x + width - radius * 0.1;
  const rightInsideX = x + width - radius * 0.4;
  const bottomOutsideY = y + height - radius * 0.1;
  const bottomInsideY = y + height - radius * 0.4;
  return [
    ...exactRectSamples(x, y, width, height, fillRgb),
    sample(outsideX, outsideY, "#ffffff"),
    sample(insideX, insideY, fillRgb),
    sample(rightOutsideX, outsideY, "#ffffff"),
    sample(rightInsideX, insideY, fillRgb),
    sample(outsideX, bottomOutsideY, "#ffffff"),
    sample(insideX, bottomInsideY, fillRgb),
    sample(rightOutsideX, bottomOutsideY, "#ffffff"),
    sample(rightInsideX, bottomInsideY, fillRgb),
  ];
}

function borderRadiusCase(cell, value, radiusForViewport) {
  return {
    cell,
    mapping: "adapter maps borderRadius to GPUI rounded rectangle geometry",
    model: () =>
      modelFor(
        layoutProbeRoot([
          element("node:target", [
            decl("width", length(300, "px")),
            decl("height", length(320, "px")),
            decl("background", color("#123456")),
            decl("borderRadius", value),
          ]),
        ]),
      ),
    assertions: Object.fromEntries(
      VIEWPORTS.map((viewport) => {
        const key = `${viewport.width}x${viewport.height}`;
        return [key, assertion(viewport, radiusSamples(20, 20, 300, 320, radiusForViewport(viewport), "#123456"))];
      }),
    ),
  };
}

function borderRadiusCases() {
  const units = ["px", "rem", "em", "percent", "pt", "dp", "vw", "vh", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "vmin", "sp"];
  return [
    ...units.map((unit) =>
      borderRadiusCase(`style.borderRadius=length:${unit}`, borderWidthValue(unit), (viewport) => resolvedBorderWidth(unit, viewport)),
    ),
    borderRadiusCase(
      "style.borderRadius=clamp",
      { kind: "clamp", min: { value: 8, unit: "px" }, preferred: { value: 12, unit: "px" }, max: { value: 24, unit: "px" } },
      () => 12,
    ),
  ];
}


function textLengthValue(unit) {
  if (unit === "px" || unit === "dp" || unit === "sp") return length(32, unit);
  if (unit === "rem" || unit === "em") return length(2, unit);
  if (unit === "pt") return length(24, unit);
  throw new Error(`unsupported text proof unit: ${unit}`);
}

function textLayoutCase(cell, property, value, textHeight, mapping) {
  return {
    cell,
    mapping,
    model: () =>
      modelFor(
        layoutProbeRoot([
          element("node:text-container", [decl(property, value)], [text("node:text", "M")]),
          rect("node:probe", 0, 0, 40, 20, "#123456"),
        ]),
      ),
    assertions: sameAtBothViewports(exactRectSamples(20, 20 + textHeight, 40, 20, "#123456")),
  };
}

function textCases() {
  const units = ["px", "rem", "em", "pt", "dp", "sp"];
  const cases = [
    ...units.map((unit) =>
      textLayoutCase(
        `style.fontSize=length:${unit}`,
        "fontSize",
        textLengthValue(unit),
        52,
        `adapter maps inherited fontSize length:${unit} to GPUI text layout`,
      ),
    ),
    textLayoutCase(
      "style.fontSize=clamp",
      "fontSize",
      { kind: "clamp", min: { value: 16, unit: "px" }, preferred: { value: 32, unit: "px" }, max: { value: 64, unit: "px" } },
      52,
      "adapter maps inherited fontSize clamp to GPUI text layout",
    ),
    ...units.map((unit) =>
      textLayoutCase(
        `style.lineHeight=length:${unit}`,
        "lineHeight",
        textLengthValue(unit),
        32,
        `adapter maps inherited lineHeight length:${unit} to GPUI text layout`,
      ),
    ),
    textLayoutCase(
      "style.lineHeight=clamp",
      "lineHeight",
      { kind: "clamp", min: { value: 16, unit: "px" }, preferred: { value: 32, unit: "px" }, max: { value: 64, unit: "px" } },
      32,
      "adapter maps inherited lineHeight clamp to GPUI text layout",
    ),
    {
      cell: "style.color=color",
      mapping: "adapter maps inherited color to the GPUI text paint color",
      model: () =>
        modelFor(
          layoutProbeRoot([
            element("node:text-container", [decl("fontSize", length(32, "px")), decl("color", color("#123456"))], [text("node:text", "M")]),
          ]),
        ),
      assertions: sameAtBothViewports([
        sample(22.5, 40, "#123456"),
        sample(22.5, 50, "#123456"),
        sample(25, 40, "#123456"),
        sample(44, 40, "#123456"),
        sample(44, 50, "#123456"),
      ]),
    },
  ];
  return cases;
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
    ...displayFlexCases(),
    ...alignItemsCases(),
    ...justifyContentCases(),
    ...wrapGrowShrinkCases(),
    ...borderAndOpacityCases(),
    ...borderRadiusCases(),
    ...textCases(),
    ...simpleColorCases(),
  ];
}
