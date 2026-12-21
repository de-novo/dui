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

function visibilityCases() {
  return [
    {
      cell: "style.visibility=visible",
      mapping: "the renderer paints elements with visibility: visible at shared-layout geometry",
      model: () =>
        modelFor(
          layoutProbeRoot([
            element("node:target", [
              decl("width", length(100, "px")),
              decl("height", length(60, "px")),
              decl("background", color("#123456")),
              decl("visibility", keyword("visible")),
            ]),
          ]),
        ),
      assertions: oracleAssertions([rectEdgesProbe("node:target", "#123456")]),
    },
    ...["hidden", "collapse"].map((mode) => ({
      cell: `style.visibility=${mode}`,
      mapping: `the renderer suppresses paint for visibility: ${mode} while preserving shared-layout geometry and allowing visibility: visible descendants to paint`,
      model: () =>
        modelFor(
          layoutProbeRoot([
            element(
              "node:hidden",
              [
                decl("display", keyword("flex")),
                decl("direction", keyword("column")),
                decl("width", length(120, "px")),
                decl("height", length(60, "px")),
                decl("paddingStart", length(20, "px")),
                decl("paddingTop", length(16, "px")),
                decl("background", color("#123456")),
                decl("visibility", keyword(mode)),
              ],
              [
                element("node:visible-child", [
                  decl("width", length(40, "px")),
                  decl("height", length(24, "px")),
                  decl("background", color("#16a34a")),
                  decl("visibility", keyword("visible")),
                ]),
              ],
            ),
            element("node:after", [
              decl("width", length(80, "px")),
              decl("height", length(30, "px")),
              decl("background", color("#2563eb")),
            ]),
          ]),
        ),
      assertions: oracleAssertions([
        {
          type: "visibilityBox",
          hiddenNode: "node:hidden",
          visibleChild: "node:visible-child",
          afterNode: "node:after",
          visibleRgb: "#16a34a",
          afterRgb: "#2563eb",
        },
      ]),
    })),
  ];
}

function perSideBorderCases() {
  const sideMeta = [
    { key: "top", colorProp: "borderTopColor", widthProp: "borderTopWidth", styleProp: "borderTopStyle" },
    { key: "right", colorProp: "borderRightColor", widthProp: "borderRightWidth", styleProp: "borderRightStyle" },
    { key: "bottom", colorProp: "borderBottomColor", widthProp: "borderBottomWidth", styleProp: "borderBottomStyle" },
    { key: "left", colorProp: "borderLeftColor", widthProp: "borderLeftWidth", styleProp: "borderLeftStyle" },
  ];
  const cases = [];

  for (const side of sideMeta) {
    const sides = { top: "#123456", right: "#123456", bottom: "#123456", left: "#123456" };
    sides[side.key] = "#dc2626";
    cases.push({
      cell: `style.${side.colorProp}=color`,
      mapping: `the renderer resolves ${side.colorProp} independently and paints heterogeneous per-side borders`,
      model: () =>
        modelFor(
          layoutProbeRoot([
            element("node:target", [
              decl("width", length(120, "px")),
              decl("height", length(140, "px")),
              decl("background", color("#2563eb")),
              decl("borderColor", color("#123456")),
              decl("borderStyle", keyword("solid")),
              decl("borderWidth", length(8, "px")),
              decl(side.colorProp, color("#dc2626")),
            ]),
          ]),
        ),
      assertions: oracleAssertions([{ type: "borderSides", node: "node:target", sides, fill: "#2563eb" }]),
    });

    const widthVariants = [
      { suffix: "length:px", value: length(10, "px") },
      { suffix: "length:rem", value: length(0.5, "rem") },
      { suffix: "clamp", value: clamp(length(6, "px"), length(10, "px"), length(16, "px")) },
    ];
    for (const variant of widthVariants) {
      const onlySide = { top: null, right: null, bottom: null, left: null };
      onlySide[side.key] = "#123456";
      cases.push({
        cell: `style.${side.widthProp}=${variant.suffix}`,
        mapping: `the renderer resolves ${side.widthProp} ${variant.suffix} and paints that border side at shared-layout geometry`,
        model: () =>
          modelFor(
            layoutProbeRoot([
              element("node:target", [
                decl("width", length(120, "px")),
                decl("height", length(140, "px")),
                decl("background", color("#2563eb")),
                decl("borderColor", color("#123456")),
                decl("borderStyle", keyword("solid")),
                decl("borderWidth", length(0, "px")),
                decl(side.widthProp, variant.value),
              ]),
            ]),
          ),
        assertions: oracleAssertions([{ type: "borderSides", node: "node:target", sides: onlySide, fill: "#2563eb" }]),
      });
    }

    for (const style of ["solid", "none", "hidden", "dashed", "dotted"]) {
      const isNone = style === "none" || style === "hidden";
      const isPattern = style === "dashed" || style === "dotted";
      const expectedSides = { top: null, right: null, bottom: null, left: null };
      if (style === "solid") expectedSides[side.key] = "#123456";
      cases.push({
        cell: `style.${side.styleProp}=${style}`,
        mapping: `the renderer paints ${side.styleProp}: ${style} on that border edge`,
        model: () =>
          modelFor(
            layoutProbeRoot([
              element("node:target", [
                decl("width", length(160, "px")),
                decl("height", length(160, "px")),
                decl("background", color("#2563eb")),
                decl("borderColor", color("#123456")),
                decl("borderStyle", keyword("none")),
                decl("borderWidth", length(0, "px")),
                decl(side.widthProp, length(6, "px")),
                decl(side.styleProp, keyword(style)),
              ]),
            ]),
          ),
        assertions: oracleAssertions(
          isPattern
            ? [{ type: "strokeBand", node: "node:target", side: side.key, stroke: "#123456", gap: "#2563eb", fill: "#2563eb" }]
            : [{ type: "borderSides", node: "node:target", sides: isNone ? { top: null, right: null, bottom: null, left: null } : expectedSides, fill: "#2563eb" }],
        ),
      });
    }
  }

  for (const style of ["solid", "none", "hidden", "dashed", "dotted"]) {
    const isPattern = style === "dashed" || style === "dotted";
    const expectedSides =
      style === "solid"
        ? { top: "#123456", right: "#123456", bottom: "#123456", left: "#123456" }
        : { top: null, right: null, bottom: null, left: null };
    cases.push({
      cell: `style.borderStyle=${style}`,
      mapping: `the renderer paints uniform borderStyle: ${style} around the shared-layout border box`,
      model: () =>
        modelFor(
          layoutProbeRoot([
            element("node:target", [
              decl("width", length(160, "px")),
              decl("height", length(140, "px")),
              decl("background", color("#2563eb")),
              decl("borderColor", color("#123456")),
              decl("borderWidth", length(6, "px")),
              decl("borderStyle", keyword(style)),
            ]),
          ]),
        ),
      assertions: oracleAssertions(
        isPattern
          ? [{ type: "strokeBand", node: "node:target", side: "top", stroke: "#123456", gap: "#2563eb", fill: "#2563eb" }]
          : [{ type: "borderSides", node: "node:target", sides: expectedSides, fill: "#2563eb" }],
      ),
    });
  }

  return cases;
}

function perCornerRadiusCases() {
  const corners = [
    { prop: "borderTopLeftRadius", key: "topLeft" },
    { prop: "borderTopRightRadius", key: "topRight" },
    { prop: "borderBottomRightRadius", key: "bottomRight" },
    { prop: "borderBottomLeftRadius", key: "bottomLeft" },
  ];
  const variants = [
    { suffix: "length:px", value: length(24, "px") },
    { suffix: "length:percent", value: length(20, "percent") },
    { suffix: "clamp", value: clamp(length(16, "px"), length(24, "px"), length(32, "px")) },
  ];
  const cases = [];
  for (const corner of corners) {
    for (const variant of variants) {
      cases.push({
        cell: `style.${corner.prop}=${variant.suffix}`,
        mapping: `the renderer resolves ${corner.prop} ${variant.suffix} and rounds only that corner of the border box`,
        model: () =>
          modelFor(
            layoutProbeRoot([
              element("node:target", [
                decl("width", length(160, "px")),
                decl("height", length(140, "px")),
                decl("background", color("#123456")),
                decl(corner.prop, variant.value),
              ]),
            ]),
          ),
        assertions: oracleAssertions([
          { type: "cornerRadius", node: "node:target", corner: corner.key, radius: variant.value, fill: "#123456" },
        ]),
      });
    }
  }
  return cases;
}

function outlineCases() {
  const baseBox = (extra) =>
    modelFor(
      layoutProbeRoot([
        element("node:target", [
          decl("width", length(160, "px")),
          decl("height", length(100, "px")),
          decl("marginStart", length(24, "px")),
          decl("marginTop", length(24, "px")),
          decl("background", color("#2563eb")),
          ...extra,
        ]),
      ]),
    );
  return [
    ...["none", "solid", "dashed", "dotted"].map((style) => ({
      cell: `style.outlineStyle=${style}`,
      mapping: `the renderer paints outlineStyle: ${style} outside the border box without affecting shared layout`,
      model: () =>
        baseBox([
          decl("outlineStyle", keyword(style)),
          decl("outlineWidth", length(6, "px")),
          decl("outlineColor", color("#dc2626")),
          decl("outlineOffset", length(4, "px")),
        ]),
      assertions: oracleAssertions([
        {
          type: "outlineRing",
          node: "node:target",
          style,
          width: length(6, "px"),
          offset: length(4, "px"),
          outline: "#dc2626",
          fill: "#2563eb",
        },
      ]),
    })),
    {
      cell: "style.outlineColor=color",
      mapping: "the renderer paints outlineColor outside the border box without affecting shared layout",
      model: () =>
        baseBox([
          decl("outlineStyle", keyword("solid")),
          decl("outlineWidth", length(6, "px")),
          decl("outlineColor", color("#7c3aed")),
          decl("outlineOffset", length(4, "px")),
        ]),
      assertions: oracleAssertions([
        {
          type: "outlineRing",
          node: "node:target",
          style: "solid",
          width: length(6, "px"),
          offset: length(4, "px"),
          outline: "#7c3aed",
          fill: "#2563eb",
        },
      ]),
    },
    ...[
      { suffix: "length:px", value: length(8, "px") },
      { suffix: "length:rem", value: length(0.5, "rem") },
      { suffix: "clamp", value: clamp(length(4, "px"), length(8, "px"), length(12, "px")) },
    ].map((variant) => ({
      cell: `style.outlineWidth=${variant.suffix}`,
      mapping: `the renderer resolves outlineWidth ${variant.suffix} and paints the outline outside the border box`,
      model: () =>
        baseBox([
          decl("outlineStyle", keyword("solid")),
          decl("outlineWidth", variant.value),
          decl("outlineColor", color("#dc2626")),
          decl("outlineOffset", length(4, "px")),
        ]),
      assertions: oracleAssertions([
        {
          type: "outlineRing",
          node: "node:target",
          style: "solid",
          width: variant.value,
          offset: length(4, "px"),
          outline: "#dc2626",
          fill: "#2563eb",
        },
      ]),
    })),
    ...[
      { suffix: "length:px", value: length(6, "px") },
      { suffix: "length:rem", value: length(0.5, "rem") },
      { suffix: "clamp", value: clamp(length(4, "px"), length(6, "px"), length(10, "px")) },
    ].map((variant) => ({
      cell: `style.outlineOffset=${variant.suffix}`,
      mapping: `the renderer resolves outlineOffset ${variant.suffix} and offsets the outline outside the border box`,
      model: () =>
        baseBox([
          decl("outlineStyle", keyword("solid")),
          decl("outlineWidth", length(6, "px")),
          decl("outlineColor", color("#dc2626")),
          decl("outlineOffset", variant.value),
        ]),
      assertions: oracleAssertions([
        {
          type: "outlineRing",
          node: "node:target",
          style: "solid",
          width: length(6, "px"),
          offset: variant.value,
          outline: "#dc2626",
          fill: "#2563eb",
        },
      ]),
    })),
  ];
}

function textVisualCases() {
  const transforms = [
    { keyword: "none", expected: "hello World" },
    { keyword: "uppercase", expected: "HELLO WORLD" },
    { keyword: "lowercase", expected: "hello world" },
    { keyword: "capitalize", expected: "Hello World" },
  ];
  const decorations = ["none", "underline", "line-through", "overline"];
  return [
    ...transforms.map((item) => ({
      cell: `style.textTransform=${item.keyword}`,
      mapping: `shared dui-layout applies textTransform: ${item.keyword} before text measurement and the renderer paints the transformed glyphs`,
      model: () =>
        modelFor(
          layoutProbeRoot([
            element(
              "node:target",
              [
                decl("fontSize", length(28, "px")),
                decl("lineHeight", length(40, "px")),
                decl("color", color("#123456")),
                decl("textTransform", keyword(item.keyword)),
              ],
              [text("node:text", "hello World")],
            ),
          ]),
        ),
      assertions: oracleAssertions([
        { type: "textTransform", node: "node:target", expectedText: item.expected, ink: "#123456" },
      ]),
    })),
    ...decorations.map((line) => ({
      cell: `style.textDecorationLine=${line}`,
      mapping: `the renderer paints textDecorationLine: ${line} across shaped text fragments`,
      model: () =>
        modelFor(
          layoutProbeRoot([
            element(
              "node:target",
              [
                decl("fontSize", length(32, "px")),
                decl("lineHeight", length(48, "px")),
                decl("color", color("#dc2626")),
                decl("textDecorationLine", keyword(line)),
              ],
              [text("node:text", "i\u00a0\u00a0\u00a0\u00a0\u00a0\u00a0i")],
            ),
          ]),
        ),
      assertions: oracleAssertions([
        { type: "textDecoration", node: "node:target", line, ink: "#dc2626", decorationRgb: "#dc2626" },
      ]),
    })),
    {
      cell: "style.textDecorationColor=color",
      mapping: "the renderer paints textDecorationColor independently of glyph color",
      model: () =>
        modelFor(
          layoutProbeRoot([
            element(
              "node:target",
              [
                decl("fontSize", length(32, "px")),
                decl("lineHeight", length(48, "px")),
                decl("color", color("#123456")),
                decl("textDecorationLine", keyword("underline")),
                decl("textDecorationColor", color("#dc2626")),
              ],
              [text("node:text", "i\u00a0\u00a0\u00a0\u00a0\u00a0\u00a0i")],
            ),
          ]),
        ),
      assertions: oracleAssertions([
        { type: "textDecoration", node: "node:target", line: "underline", ink: "#123456", decorationRgb: "#dc2626" },
      ]),
    },
  ];
}

function overflowCases() {
  const cases = [];
  for (const [prop, axis] of [
    ["overflowX", "x"],
    ["overflowY", "y"],
  ]) {
    for (const mode of ["visible", "hidden", "clip"]) {
      const clipped = mode !== "visible";
      cases.push({
        cell: `style.${prop}=${mode}`,
        mapping: clipped
          ? `the renderer clips child content at the padding box along the ${axis} axis for ${prop}: ${mode}`
          : `the renderer leaves child content unclipped along the ${axis} axis for ${prop}: visible`,
        model: () =>
          modelFor(
            layoutProbeRoot([
              element(
                "node:container",
                [
                  decl("display", keyword("flex")),
                  decl("direction", keyword(axis === "x" ? "row" : "column")),
                  decl("width", length(80, "px")),
                  decl("height", length(80, "px")),
                  decl("background", color("#e2e8f0")),
                  decl(prop, keyword(mode)),
                ],
                [
                  element("node:child", [
                    decl("width", length(axis === "x" ? 160 : 60, "px")),
                    decl("height", length(axis === "y" ? 160 : 60, "px")),
                    decl("shrink", number(0)),
                    decl("background", color("#dc2626")),
                  ]),
                ],
              ),
            ]),
          ),
        assertions: oracleAssertions([
          {
            type: "overflowClip",
            container: "node:container",
            child: "node:child",
            axis,
            clipped,
            containerRgb: "#e2e8f0",
            childRgb: "#dc2626",
          },
        ]),
      });
    }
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
    ...displayFlexCases(),
    ...alignItemsCases(),
    ...justifyContentCases(),
    ...justifyItemsCases(),
    ...justifySelfCases(),
    ...wrapGrowShrinkCases(),
    ...borderAndOpacityCases(),
    ...borderRadiusCases(),
    ...visibilityCases(),
    ...perSideBorderCases(),
    ...perCornerRadiusCases(),
    ...outlineCases(),
    ...textVisualCases(),
    ...overflowCases(),
    ...textCases(),
    ...simpleColorCases(),
  ];
}
