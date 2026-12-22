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

function assertion(viewport, samples = [], probes = []) {
  return {
    width: viewport.width * SCALE,
    height: viewport.height * SCALE,
    ...(samples.length ? { samples } : {}),
    ...(probes.length ? { probes } : {}),
  };
}

function oracleAssertions(probes, samples = []) {
  return Object.fromEntries(
    VIEWPORTS.map((viewport) => [
      `${viewport.width}x${viewport.height}`,
      assertion(viewport, samples, probes),
    ]),
  );
}

function rectEdgesProbe(node, inside, outside = "#ffffff") {
  return { type: "rectEdges", node, inside, outside };
}

function paddingBoundaryProbe(property, target, child, targetRgb, childRgb) {
  const side = property === "paddingStart"
    ? "start"
    : property === "paddingEnd"
      ? "end"
      : property === "paddingTop"
        ? "top"
        : "bottom";
  return { type: "paddingBoundary", target, child, side, targetRgb, childRgb };
}

function borderRingProbe(node, border, fill) {
  return { type: "borderRing", node, border, fill };
}

function radiusProbe(node, radius, fill) {
  return { type: "radius", node, radius, fill };
}

function rootShell(children, extraStyle = []) {
  return element(
    "node:root",
    [
      decl("display", keyword("flex")),
      decl("direction", keyword("column")),
      decl("width", keyword("fill")),
      decl("height", keyword("fill")),
      decl("background", color("#ffffff")),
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
      mapping: `shared dui-layout resolves the ${unit} length against the recorded viewport/font scale; the renderer paints the resulting ${isWidth ? "width" : "height"} geometry`,
      model: () => modelFor(sizedTarget(property, value, cross)),
      assertions: oracleAssertions([rectEdgesProbe("node:target", "#123456")]),
    });
  }
  const clampValue = clamp(length(20, "px"), length(64, "px"), length(100, "px"));
  cases.push({
    cell: `style.${property}=clamp`,
    mapping: `shared dui-layout evaluates clamp(min, preferred, max) for ${property}; the renderer paints the resulting ${isWidth ? "width" : "height"} geometry`,
    model: () => modelFor(sizedTarget(property, clampValue, cross)),
    assertions: oracleAssertions([rectEdgesProbe("node:target", "#123456")]),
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
      mapping: `shared dui-layout resolves the ${unit} length as the ${property} constraint; the renderer paints the resulting box geometry`,
      model: () => modelFor(constraintTarget(property, value, isWidth)),
      assertions: oracleAssertions([rectEdgesProbe("node:target", "#123456")]),
    });
  }
  const clampValue = clamp(length(20, "px"), length(64, "px"), length(100, "px"));
  cases.push({
    cell: `style.${property}=clamp`,
    mapping: `shared dui-layout evaluates clamp(min, preferred, max) for ${property}; the renderer paints the resulting constrained geometry`,
    model: () => modelFor(constraintTarget(property, clampValue, isWidth)),
    assertions: oracleAssertions([rectEdgesProbe("node:target", "#123456")]),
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

function paddingCases(property) {
  return spacingEntries().map(([kind, value]) => ({
    cell: `style.${property}=${kind}`,
    mapping: `shared dui-layout resolves the padding length for ${property}; the renderer paints children at the resulting inset positions`,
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
    assertions: oracleAssertions([
      paddingBoundaryProbe(property, "node:target", "node:child", "#2563eb", "#123456"),
    ]),
  }));
}

function marginCases(property) {
  const horizontal = property === "marginStart" || property === "marginEnd";
  const after = property === "marginEnd" || property === "marginBottom";
  const pad = [decl("paddingStart", length(20, "px")), decl("paddingTop", length(20, "px"))];
  return spacingEntries().map(([kind, value]) => ({
    cell: `style.${property}=${kind}`,
    mapping: `shared dui-layout resolves the margin length for ${property}; the renderer paints children at the resulting offset positions`,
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
    assertions: oracleAssertions(
      after
        ? [rectEdgesProbe("node:target", "#123456"), rectEdgesProbe("node:sibling", "#2563eb")]
        : [rectEdgesProbe("node:target", "#123456")],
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
  const entries = spacingEntries().map(([kind, value]) =>
    kind === "length:percent" && property !== "columnGap" ? [kind, length(25, "percent")] : [kind, value],
  );
  return entries.map(([kind, value]) => ({
    cell: `style.${property}=${kind}`,
    mapping: `shared dui-layout resolves the gap length for ${property}; the renderer paints children with the resulting spacing`,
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
    assertions: oracleAssertions([
      rectEdgesProbe("node:first", "#123456"),
      rectEdgesProbe("node:second", "#2563eb"),
    ]),
  }));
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

function backgroundOf(node) {
  const declaration = node.style.find((item) => item.property === "background" || item.property === "backgroundColor");
  if (declaration?.value?.kind !== "color") throw new Error(`layout probe child ${node.id} has no declared background color`);
  return declaration.value.value;
}

function layoutCase(cell, mapping, targetStyle, childRects, rootExtra = []) {
  return {
    cell,
    mapping,
    model: () => modelFor(layoutProbeRoot([element("node:target", targetStyle, childRects)], rootExtra)),
    assertions: oracleAssertions(childRects.map((child) => rectEdgesProbe(child.id, backgroundOf(child)))),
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
      "shared dui-layout applies display:flex and the renderer paints the resulting flex geometry",
      [decl("display", keyword("flex")), ...targetBase],
      rowChildren,
    ),
    layoutCase(
      "style.display=block",
      "shared dui-layout applies display:block and the renderer paints the resulting block geometry",
      [decl("display", keyword("block")), ...targetBase],
      rowChildren,
    ),
    layoutCase(
      "style.direction=row",
      "shared dui-layout applies direction:row and the renderer paints the resulting row geometry",
      [decl("direction", keyword("row")), ...targetBase],
      rowChildren,
    ),
    layoutCase(
      "style.direction=column",
      "shared dui-layout applies direction:column and the renderer paints the resulting column geometry",
      [decl("direction", keyword("column")), ...targetBase],
      rowChildren,
    ),
    {
      cell: "style.display=none",
      mapping: "shared dui-layout omits the display:none element and the renderer paints only the remaining visible geometry",
      model: () =>
        modelFor(
          layoutProbeRoot([
            element("node:hidden", [decl("display", keyword("none")), decl("width", length(100, "px")), decl("height", length(100, "px")), decl("background", color("#123456"))]),
            rect("node:sibling", 0, 0, 40, 30, "#2563eb"),
          ]),
        ),
      assertions: oracleAssertions([rectEdgesProbe("node:sibling", "#2563eb")]),
    },
  ];
}

function alignItemsCases() {
  const child = [rect("node:child", 0, 0, 40, 20, "#123456")];
  const base = [decl("direction", keyword("row")), decl("width", length(240, "px")), decl("height", length(100, "px")), decl("background", color("#ffffff"))];
  const cases = ["start", "center", "end"].map((name) =>
    layoutCase(
      `style.alignItems=${name}`,
      `shared dui-layout applies alignItems:${name} and the renderer paints the resulting cross-axis positions`,
      [...base, decl("alignItems", keyword(name))],
      child,
    ),
  );
  cases.push({
    cell: "style.alignItems=stretch",
    mapping: "shared dui-layout applies alignItems:stretch and the renderer paints the resulting stretched geometry",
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
    assertions: oracleAssertions([rectEdgesProbe("node:child", "#123456")]),
  });
  return cases;
}

function justifyContentCases() {
  const children = [
    rect("node:first", 0, 0, 40, 20, "#123456"),
    rect("node:second", 0, 0, 40, 20, "#2563eb"),
  ];
  const specs = [
    ["start", 240],
    ["center", 240],
    ["end", 240],
    ["spaceBetween", 240],
    ["spaceAround", 240],
    ["spaceEvenly", 260],
  ];
  return specs.map(([name, containerWidth]) =>
    layoutCase(
      `style.justifyContent=${name}`,
      `shared dui-layout applies justifyContent:${name} and the renderer paints the resulting main-axis distribution`,
      [decl("direction", keyword("row")), decl("width", length(containerWidth, "px")), decl("height", length(60, "px")), decl("background", color("#ffffff")), decl("justifyContent", keyword(name))],
      children,
    ),
  );
}

function justifyItemsCases() {
  const child = [rect("node:child", 0, 0, 40, 20, "#123456")];
  const base = [
    decl("display", keyword("grid")),
    decl("width", length(240, "px")),
    decl("height", length(100, "px")),
    decl("background", color("#ffffff")),
  ];
  const cases = ["start", "center", "end"].map((name) =>
    layoutCase(
      `style.justifyItems=${name}`,
      `shared dui-layout applies justifyItems:${name} and the renderer paints the resulting precomputed inline-axis positions`,
      [...base, decl("justifyItems", keyword(name))],
      child,
    ),
  );
  cases.push({
    cell: "style.justifyItems=stretch",
    mapping:
      "shared dui-layout applies justifyItems:stretch and the renderer paints the resulting stretched inline-axis geometry",
    model: () =>
      modelFor(
        layoutProbeRoot([
          element(
            "node:target",
            [...base, decl("justifyItems", keyword("stretch"))],
            [element("node:child", [decl("height", length(20, "px")), decl("background", color("#123456"))])],
          ),
        ]),
      ),
    assertions: oracleAssertions([rectEdgesProbe("node:child", "#123456")]),
  });
  return cases;
}

function justifySelfCases() {
  const base = [
    decl("display", keyword("grid")),
    decl("width", length(240, "px")),
    decl("height", length(100, "px")),
    decl("background", color("#ffffff")),
  ];
  const specs = [
    ["auto", "end"],
    ["start", "end"],
    ["center", "start"],
    ["end", "start"],
  ];
  const cases = specs.map(([name, containerAlign]) =>
    layoutCase(
      `style.justifySelf=${name}`,
      `shared dui-layout applies justifySelf:${name} and the renderer paints the resulting precomputed inline-axis box`,
      [...base, decl("justifyItems", keyword(containerAlign))],
      [rect("node:child", 0, 0, 40, 20, "#123456", [decl("justifySelf", keyword(name))])],
    ),
  );
  cases.push({
    cell: "style.justifySelf=stretch",
    mapping:
      "shared dui-layout applies justifySelf:stretch and the renderer paints the resulting stretched inline-axis box",
    model: () =>
      modelFor(
        layoutProbeRoot([
          element(
            "node:target",
            [...base, decl("justifyItems", keyword("start"))],
            [
              element("node:child", [
                decl("height", length(20, "px")),
                decl("background", color("#123456")),
                decl("justifySelf", keyword("stretch")),
              ]),
            ],
          ),
        ]),
      ),
    assertions: oracleAssertions([rectEdgesProbe("node:child", "#123456")]),
  });
  return cases;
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
      "shared dui-layout applies wrap:wrap and the renderer paints the resulting wrapped-line geometry",
      [...wrapBase, decl("wrap", keyword("wrap"))],
      children,
    ),
    layoutCase(
      "style.wrap=nowrap",
      "shared dui-layout applies wrap:nowrap and the renderer paints the resulting single-line geometry",
      [...wrapBase, decl("wrap", keyword("nowrap"))],
      children.map((child) => ({ ...child, style: [...child.style, decl("shrink", number(0))] })),
    ),
    layoutCase(
      "style.grow=number",
      "shared dui-layout applies grow and the renderer paints the resulting flex geometry",
      [decl("direction", keyword("row")), decl("width", length(200, "px")), decl("height", length(40, "px")), decl("background", color("#ffffff"))],
      [
        rect("node:grow", 0, 0, 40, 20, "#123456", [decl("grow", number(1))]),
        rect("node:fixed", 0, 0, 40, 20, "#2563eb"),
      ],
    ),
    layoutCase(
      "style.shrink=number",
      "shared dui-layout applies shrink and the renderer paints the resulting flex geometry",
      [decl("direction", keyword("row")), decl("width", length(100, "px")), decl("height", length(40, "px")), decl("background", color("#ffffff"))],
      [rect("node:unshrunk", 0, 0, 120, 20, "#123456", [decl("shrink", number(0))])],
    ),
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

function borderWidthCase(cell, value, mapping) {
  return {
    cell,
    mapping,
    model: () =>
      modelFor(
        layoutProbeRoot([
          element("node:target", [
            decl("width", length(120, "px")),
            decl("height", length(140, "px")),
            decl("background", color("#2563eb")),
            decl("borderColor", color("#123456")),
            decl("borderStyle", keyword("solid")),
            decl("borderWidth", value),
          ]),
        ]),
      ),
    assertions: oracleAssertions([borderRingProbe("node:target", "#123456", "#2563eb")]),
  };
}

function borderAndOpacityCases() {
  const units = ["px", "rem", "em", "pt", "dp", "vw", "vh", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "vmin", "sp"];
  return [
    ...units.map((unit) =>
      borderWidthCase(
        `style.borderWidth=length:${unit}`,
        borderWidthValue(unit),
        `the renderer resolves borderWidth length:${unit} and paints a uniform border inside the shared-layout border box`,
      ),
    ),
    borderWidthCase(
      "style.borderWidth=clamp",
      clamp(length(8, "px"), length(12, "px"), length(24, "px")),
      "the renderer resolves borderWidth clamp and paints a uniform border inside the shared-layout border box",
    ),
    borderWidthCase(
      "style.borderColor=color",
      length(8, "px"),
      "the renderer paints the resolved borderColor inside the shared-layout border box",
    ),
    {
      cell: "style.opacity=number",
      mapping: "the renderer applies opacity while compositing model content at shared-layout geometry",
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
      assertions: oracleAssertions([rectEdgesProbe("node:target", "#88aa99")]),
    },
  ];
}

function borderRadiusCase(cell, value) {
  return {
    cell,
    mapping: "the renderer resolves uniform border radii and paints rounded or elliptical border-box geometry",
    model: () =>
      modelFor(
        layoutProbeRoot(
          [
            element("node:target", [
              decl("width", length(value.unit === "percent" ? 200 : 300, "px")),
              decl("height", length(320, "px")),
              decl("background", color("#123456")),
              decl("borderRadius", value),
            ]),
          ],
          [decl("fontSize", length(16, "px"))],
        ),
      ),
    assertions: oracleAssertions([radiusProbe("node:target", value, "#123456")]),
  };
}

function borderRadiusCases() {
  const units = ["px", "rem", "em", "percent", "pt", "dp", "vw", "vh", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "vmin", "sp"];
  return [
    ...units.map((unit) => borderRadiusCase(`style.borderRadius=length:${unit}`, borderWidthValue(unit))),
    borderRadiusCase(
      "style.borderRadius=clamp",
      clamp(length(8, "px"), length(12, "px"), length(24, "px")),
    ),
  ];
}

function textLengthValue(unit) {
  if (unit === "px" || unit === "dp" || unit === "sp") return length(32, unit);
  if (unit === "rem" || unit === "em") return length(2, unit);
  if (unit === "pt") return length(24, unit);
  throw new Error(`unsupported text proof unit: ${unit}`);
}

function textLayoutCase(cell, property, value, mapping) {
  return {
    cell,
    mapping,
    model: () =>
      modelFor(
        layoutProbeRoot([
          element(
            "node:text-container",
            [decl(property, value), decl("color", color("#000000"))],
            [text("node:text", "M")],
          ),
          rect("node:probe", 0, 0, 40, 20, "#123456"),
        ]),
      ),
    assertions: oracleAssertions([rectEdgesProbe("node:probe", "#123456")]),
  };
}

function shadowCase(inherit) {
  const px = (value) => ({ value, unit: "px" });
  const layer = (x, y, color) => ({ x: px(x), y: px(y), blur: px(0), color });
  const list = decl("textShadow", {
    kind: "textShadows",
    layers: [
      layer(100, 12, "#008800"),
      layer(200, -8, "#0000ff"),
      layer(100, 12, "#ff0000"),
    ],
  });
  return {
    cell: inherit ? "style.textShadow=inherit" : "style.textShadow=textShadows",
    mapping: inherit
      ? "the child inherits its parent's typed glyph shadow layers"
      : "solid glyph shadows paint in model order at signed offsets behind the foreground",
    model: () =>
      modelFor(
        rootShell([
          element(
            "node:parent",
            [
              decl("marginStart", length(20, "px")),
              decl("marginTop", length(24, "px")),
              ...(inherit ? [list] : []),
            ],
            [
              element("node:label", [
                decl("fontSize", length(48, "px")),
                decl("color", color("#000000")),
                inherit ? decl("textShadow", keyword("inherit")) : list,
              ], [text("node:text", "M")]),
            ],
          ),
        ]),
      ),
    // Compare against the glyph drawn in this capture, independent of the font.
    // The front red layer covers the green layer at the same offset.
    assertions: Object.fromEntries(VIEWPORTS.map((viewport) => [
      `${viewport.width}x${viewport.height}`,
      {
        ...assertion(viewport),
        glyphTranslations: [{
          x: 0,
          y: 16 * SCALE,
          width: 90 * SCALE,
          height: 88 * SCALE,
          copies: [
            { dx: 100 * SCALE, dy: 12 * SCALE, rgb: "#ff0000" },
            { dx: 200 * SCALE, dy: -8 * SCALE, rgb: "#0000ff" },
          ],
        }],
      },
    ])),
  };
}

// Compare both glyphs to a control line in the same font. Only the ink
// after the separator should advance by the specified word spacing.
function wordSpacingCase() {
  const label = (id, spacing) =>
    element(
      `node:${id}`,
      [
        decl("height", length(96, "px")),
        decl("marginStart", length(20, "px")),
        decl("fontSize", length(48, "px")),
        decl("color", color("#000000")),
        decl("wordSpacing", length(spacing, "px")),
      ],
      [text(`node:${id}-text`, "M M")],
    );
  const glyph = (x, width, dx) => ({
    x: x * SCALE,
    y: 24 * SCALE,
    width: width * SCALE,
    height: 88 * SCALE,
    copies: [{ dx: dx * SCALE, dy: 96 * SCALE, rgb: "#000000" }],
  });
  return {
    cell: "style.wordSpacing=length:px",
    mapping: "the first glyph stays fixed and the glyph after a space moves by the additional advance",
    model: () =>
      modelFor(rootShell(
        [label("control", 0), label("spaced", 24)],
        [decl("paddingTop", length(24, "px"))],
      )),
    assertions: Object.fromEntries(VIEWPORTS.map((viewport) => [
      `${viewport.width}x${viewport.height}`,
      { ...assertion(viewport), glyphTranslations: [glyph(4, 62, 0), glyph(66, 80, 24)] },
    ])),
  };
}

function textCases() {
  const units = ["px", "rem", "em", "pt", "dp", "sp"];
  return [
    ...units.map((unit) =>
      textLayoutCase(
        `style.lineHeight=length:${unit}`,
        "lineHeight",
        textLengthValue(unit),
        `shared dui-layout resolves inherited lineHeight length:${unit}; the renderer paints text fragments at the shared baselines`,
      ),
    ),
    textLayoutCase(
      "style.lineHeight=clamp",
      "lineHeight",
      clamp(length(16, "px"), length(32, "px"), length(64, "px")),
      "shared dui-layout resolves inherited lineHeight clamp; the renderer paints text fragments at the shared baselines",
    ),
  ];
}

function simpleColorCases() {
  return [
    {
      cell: "style.background=color",
      mapping: "the renderer paints the resolved sRGB background fill inside the shared-layout border box",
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
      assertions: oracleAssertions([rectEdgesProbe("node:target", "#123456")]),
    },
  ];
}

// Vector cases draw a 240x160 image whose user units equal CSS pixels, 20px from the
// top-left corner. Each sample differs from what the drawing shows without the style.
function vector(tag, props, style = {}, children = []) {
  return {
    kind: "element",
    id: `node:${tag}-${JSON.stringify([props, style]).length}-${children.length}`,
    tag,
    location: loc(),
    role: "container",
    props: Object.fromEntries(
      Object.entries(props).map(([name, value]) => [name, { kind: "literal", value }]),
    ),
    style: Object.entries(style).map(([property, value]) => decl(property, value)),
    children,
  };
}

function vectorCase(property, value, mapping, children, points) {
  const variant = value.kind === "length" ? `length:${value.unit}` : value.kind === "keyword" ? value.value : value.kind;
  const samples = points.map(([x, y, rgb]) => ({ x: (20 + x) * SCALE, y: (20 + y) * SCALE, rgb }));
  return {
    cell: `style.${property}=${variant}`,
    mapping,
    model: () => {
      const svg = vector("svg", { viewBox: "0 0 240 160" }, {
        display: keyword("block"),
        width: length(240, "px"),
        height: length(160, "px"),
        marginStart: length(20, "px"),
        marginTop: length(20, "px"),
      }, children);
      let next = 0;
      const number = (node) => ({ ...node, id: `node:v${next++}`, children: node.children.map(number) });
      return modelFor(rootShell([number(svg)]));
    },
    assertions: oracleAssertions([], samples),
  };
}

function vectorCases() {
  const WHITE = "#ffffff";
  const ring = "M20 20H220V140H20Z M80 60H160V100H80Z";
  const winding = (value, center) =>
    vectorCase("fillRule", keyword(value), `an inner contour drawn in the same direction is ${value === "evenodd" ? "a hole" : "filled"}`,
      [vector("path", { d: ring, fill: "#0000ff" }, { fillRule: keyword(value) })],
      [[40, 40, "#0000ff"], [120, 80, center]]);
  const clip = (value, center) =>
    vectorCase("clipFillRule", keyword(value), `the inner contour of a clip outline ${value === "evenodd" ? "removes" : "keeps"} the content`,
      [
        vector("clipPath", { id: "c" }, {}, [vector("path", { d: ring }, { clipFillRule: keyword(value) })]),
        vector("rect", { width: "240", height: "160", fill: "#0000ff", clipPath: "url(#c)" }),
      ],
      [[40, 40, "#0000ff"], [120, 80, center], [8, 8, WHITE]]);
  const stop = (style, points, mapping, [property, value]) =>
    vectorCase(property, value, mapping,
      [
        vector("linearGradient", { id: "g" }, {}, [vector("stop", { offset: "0" }, style)]),
        vector("rect", { width: "240", height: "160", fill: "url(#g)" }),
      ], points);
  const order = (value, inner, corner) =>
    vectorCase("paintOrder", keyword(value), `the layers paint bottom to top as ${value}`,
      [
        vector("marker", { id: "m", markerWidth: "16", markerHeight: "16", refX: "8", refY: "8", markerUnits: "userSpaceOnUse" }, {},
          [vector("rect", { width: "16", height: "16", fill: "#008800" })]),
        vector("path", { d: "M40 40H200V120H40Z", fill: "#0000ff", stroke: "#ff0000", strokeWidth: "24", markerStart: "url(#m)" },
          { paintOrder: keyword(value) }),
      ],
      // The first point is in the inner half of the stroke, away from the marker. The
      // second is in the marker over the fill and the inner half of the stroke.
      [[120, 46, inner], [45, 45, corner], [120, 34, "#ff0000"], [120, 80, "#0000ff"]]);
  const line = (property, value, points, mapping, extra = {}) =>
    vectorCase(property, value, mapping,
      [vector("path", { d: "M60 80H180", stroke: "#0000ff", strokeWidth: "40", ...extra }, { [property]: value })], points);
  const join = (value, points) =>
    vectorCase("strokeLineJoin", keyword(value), `the outer corner of the stroke is ${value}`,
      [vector("path", { d: "M60 140V60H200", fill: "none", stroke: "#0000ff", strokeWidth: "40" }, { strokeLineJoin: keyword(value) })],
      [[60, 100, "#0000ff"], ...points]);
  const shape = (tag, property, value, props, points) =>
    vectorCase(property, value, `the typed value replaces the authored ${tag} geometry`,
      [vector(tag, { fill: "#0000ff", ...props }, { [property]: value })], points);
  const mask = (value, inside) =>
    vectorCase("maskChannel", keyword(value), `an opaque black mask is read by ${value}`,
      [
        vector("mask", { id: "m", maskUnits: "userSpaceOnUse", x: "0", y: "0", width: "240", height: "160" },
          { maskChannel: keyword(value) },
          [
            vector("rect", { width: "120", height: "160", fill: "#000000" }),
            vector("rect", { x: "120", width: "60", height: "160", fill: "#ffffff" }),
          ]),
        vector("rect", { width: "240", height: "160", fill: "#0000ff", mask: "url(#m)" }),
      ],
      [[60, 80, inside], [150, 80, "#0000ff"], [220, 80, WHITE]]);
  const flood = (style, property, value, rgb, mapping) =>
    vectorCase(property, value, mapping,
      [
        vector("filter", { id: "f", x: "0", y: "0", width: "1", height: "1" }, { filterColorSpace: keyword("srgb") },
          [vector("feFlood", {}, style)]),
        vector("rect", { x: "40", y: "40", width: "160", height: "80", filter: "url(#f)" }),
      ],
      [[120, 80, rgb], [20, 20, WHITE]]);
  const px = (value) => length(value, "px");
  const half = number(0.5);
  return [
    winding("nonzero", "#0000ff"),
    winding("evenodd", WHITE),
    clip("nonzero", "#0000ff"),
    clip("evenodd", WHITE),
    stop({ gradientStopColor: color("#0000ff") }, [[120, 80, "#0000ff"]],
      "the typed stop color paints the gradient", ["gradientStopColor", color("#0000ff")]),
    stop({ gradientStopColor: color("#0000ff"), gradientStopOpacity: half }, [[120, 80, "#8080ff"]],
      "the typed stop opacity multiplies the stop color", ["gradientStopOpacity", half]),
    order("fill stroke markers", "#ff0000", "#008800"),
    order("fill markers stroke", "#ff0000", "#ff0000"),
    order("stroke fill markers", "#0000ff", "#008800"),
    order("stroke markers fill", "#0000ff", "#0000ff"),
    order("markers fill stroke", "#ff0000", "#ff0000"),
    order("markers stroke fill", "#0000ff", "#0000ff"),
    line("strokePaint", color("#0000ff"), [[120, 80, "#0000ff"]], "the typed stroke color replaces the authored one", { stroke: "#ff0000" }),
    line("strokeOpacity", half, [[120, 80, "#8080ff"]], "stroke opacity multiplies the stroke color"),
    line("strokeWidth", px(80), [[120, 45, "#0000ff"], [120, 35, WHITE]], "the stroke is centered on the outline"),
    line("strokeLineCap", keyword("butt"), [[70, 80, "#0000ff"], [50, 80, WHITE]], "the stroke stops at its end point", { strokeLinecap: "square" }),
    line("strokeLineCap", keyword("round"), [[45, 80, "#0000ff"], [43, 63, WHITE]], "a half circle extends the stroke"),
    line("strokeLineCap", keyword("square"), [[45, 80, "#0000ff"], [43, 63, "#0000ff"]], "a half square extends the stroke"),
    line("strokeDashArray", { kind: "dashPattern", dashes: [{ value: 30, unit: "px" }, { value: 30, unit: "px" }] },
      [[75, 80, "#0000ff"], [105, 80, WHITE], [135, 80, "#0000ff"]], "dash lengths alternate with gaps along the stroke"),
    line("strokeDashArray", keyword("none"), [[75, 80, "#0000ff"], [105, 80, "#0000ff"]], "none clears an authored dash pattern", { strokeDasharray: "30 30" }),
    line("strokeDashOffset", px(30), [[75, 80, WHITE], [105, 80, "#0000ff"]], "the offset moves the start of the dash pattern", { strokeDasharray: "30 30" }),
    join("miter", [[43, 43, "#0000ff"]]),
    join("bevel", [[43, 43, WHITE], [47, 47, WHITE], [55, 55, "#0000ff"]]),
    join("round", [[43, 43, WHITE], [48, 48, "#0000ff"]]),
    vectorCase("strokeMiterlimit", number(1), "a corner longer than the limit falls back to a bevel",
      [vector("path", { d: "M60 140V60H200", fill: "none", stroke: "#0000ff", strokeWidth: "40" }, { strokeMiterlimit: number(1) })],
      [[60, 100, "#0000ff"], [43, 43, WHITE]]),
    vectorCase("fillPaint", color("#0000ff"), "the typed fill replaces the authored one",
      [vector("rect", { width: "240", height: "160", fill: "#ff0000" }, { fillPaint: color("#0000ff") })], [[120, 80, "#0000ff"]]),
    vectorCase("fillPaint", keyword("none"), "none leaves the interior unpainted",
      [vector("rect", { width: "240", height: "160", fill: "#ff0000" }, { fillPaint: keyword("none") })], [[120, 80, WHITE]]),
    vectorCase("fillOpacity", half, "fill opacity multiplies the fill color",
      [vector("rect", { width: "240", height: "160", fill: "#0000ff" }, { fillOpacity: half })], [[120, 80, "#8080ff"]]),
    // At scale 2 the left edge partly covers one pixel unless it is drawn crisply.
    vectorCase("edgeRendering", keyword("crisp"), "edges are drawn without partly covered pixels",
      [vector("rect", { x: "40.15", y: "40", width: "100", height: "80", fill: "#0000ff" }, { edgeRendering: keyword("crisp") })],
      [[39.5, 80, WHITE], [40, 80, "#0000ff"]]),
    mask("luminance", WHITE),
    mask("alpha", "#0000ff"),
    flood({ filterFloodColor: color("#0000ff") }, "filterFloodColor", color("#0000ff"), "#0000ff", "the typed flood color fills the filter region"),
    flood({ filterFloodColor: color("#0000ff"), filterFloodOpacity: half }, "filterFloodOpacity", half, "#8080ff", "flood opacity multiplies the flood color"),
    shape("rect", "shapeX", px(100), { width: "80", height: "160" }, [[90, 80, WHITE], [140, 80, "#0000ff"]]),
    shape("rect", "shapeY", px(80), { width: "240", height: "60" }, [[120, 70, WHITE], [120, 110, "#0000ff"]]),
    shape("circle", "shapeCenterX", px(160), { cy: "80", r: "40" }, [[20, 80, WHITE], [160, 80, "#0000ff"]]),
    shape("circle", "shapeCenterY", px(110), { cx: "120", r: "40" }, [[120, 20, WHITE], [120, 110, "#0000ff"]]),
    shape("circle", "shapeRadius", px(60), { cx: "120", cy: "80", r: "10" }, [[120, 25, "#0000ff"], [120, 15, WHITE]]),
    shape("ellipse", "shapeRadiusX", px(90), { cx: "120", cy: "80", rx: "10", ry: "20" }, [[35, 80, "#0000ff"], [25, 80, WHITE]]),
    shape("ellipse", "shapeRadiusY", px(60), { cx: "120", cy: "80", rx: "20", ry: "10" }, [[120, 25, "#0000ff"], [120, 15, WHITE]]),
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
    ...justifyItemsCases(),
    ...justifySelfCases(),
    ...wrapGrowShrinkCases(),
    ...borderAndOpacityCases(),
    ...borderRadiusCases(),
    ...textCases(),
    ...simpleColorCases(),
    shadowCase(false),
    shadowCase(true),
    wordSpacingCase(),
    ...vectorCases(),
  ];
}
