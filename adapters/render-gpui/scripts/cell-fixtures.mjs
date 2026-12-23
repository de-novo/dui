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

// Inline SVG styles that the serializer composes from several declarations or measures
// on the parsed drawing.
function vectorCompositionCases() {
  const WHITE = "#ffffff";
  const BLUE = "#0000ff";
  const named = (property, variant, mapping, children, points) => {
    const base = vectorCase(property, keyword(variant), mapping, children, points);
    return { ...base, cell: `style.${property}=${variant}` };
  };
  const half = number(0.5);
  return [
    named("transform", "svg-origin", "a vector transform turns around its origin in the drawing's user space",
      [vector("g", {}, { transform: { kind: "transforms", operations: [{ rotate: { degrees: 180 } }] },
        transformOriginX: length(50, "percent"), transformOriginY: length(50, "percent") },
      [vector("rect", { width: "120", height: "160", fill: BLUE })])],
      [[60, 80, WHITE], [180, 80, BLUE]]),
    named("pathMarkerEnd", "reference", "the referenced marker is drawn at the last vertex",
      [
        vector("marker", { id: "m", markerWidth: "16", markerHeight: "16", refX: "8", refY: "8", markerUnits: "userSpaceOnUse" }, {},
          [vector("rect", { width: "16", height: "16", fill: "#008800" })]),
        vector("path", { d: "M40 80H200", stroke: "#ff0000", strokeWidth: "4" }, { pathMarkerEnd: keyword("#m") }),
      ],
      [[205, 75, "#008800"], [120, 75, WHITE], [120, 80, "#ff0000"]]),
    named("pathTrimEnd", "dash", "the trimmed part of an unfilled outline is drawn as one dash",
      [vector("path", { d: "M20 80H220", fill: "none", stroke: BLUE, strokeWidth: "20" },
        { pathTrimStart: number(0.25), pathTrimEnd: number(0.75) })],
      [[40, 80, WHITE], [120, 80, BLUE], [200, 80, WHITE]]),
    // Chrome sizes a nested svg by its attributes only and ignores CSS width and height.
    named("width", "svg-nested", "a typed width and height leave a nested viewport at its attribute size",
      [vector("svg", { width: "10", height: "10", viewBox: "0 0 3 2" },
        { width: length(240, "px"), height: length(160, "px") },
        [vector("rect", { width: "3", height: "2", fill: BLUE })])],
      [[230, 150, WHITE], [5, 5, BLUE]]),
    named("opacity", "svg-unknown-sibling", "an element the rasterizer lacks is left out while its siblings draw",
      [
        vector("foreignObject", { width: "240", height: "160" }),
        vector("rect", { width: "240", height: "160", fill: BLUE }, { opacity: half }),
      ],
      [[120, 80, "#8080ff"]]),
  ];
}

// Layout and painting details. The box or label starts 20px from the left and 24px
// from the top. Every sample differs from what the model shows without the style.
const variantOf = (value) =>
  value.kind === "length" ? `length:${value.unit}` : value.kind === "keyword" ? value.value : value.kind;

const styles = (values) => Object.entries(values).map(([property, value]) => decl(property, value));

function detailCase(property, value, mapping, children, points, extra = {}) {
  return {
    cell: `style.${property}=${variantOf(value)}`,
    mapping,
    model: () => modelFor(rootShell(children, [decl("paddingTop", length(24, "px"))])),
    assertions: Object.fromEntries(VIEWPORTS.map((viewport) => [
      `${viewport.width}x${viewport.height}`,
      {
        ...assertion(viewport, points.map(([x, y, rgb]) => ({ x: x * SCALE, y: y * SCALE, rgb }))),
        ...extra,
      },
    ])),
  };
}

// Four 160×80 boxes, each with one fill of hard colour bands, so a sample inside a band is
// exact and every geometry input moves a band across a sample.
function fillLayersCase() {
  const [RED, BLUE, GREEN, WHITE] = ["#ff0000", "#0000ff", "#008800", "#ffffff"];
  const bare = (value, unit = "px") => ({ value, unit });
  const at = (x, y) => ({ x: { alignment: 0, offset: bare(x) }, y: { alignment: 0, offset: bare(y) } });
  const bands = (stops) => stops.map(([color, start, end]) => ({ color, start: bare(start), end: bare(end) }));
  const once = { x: "noRepeat", y: "noRepeat" };
  const fills = [
    // Bands measured in pixels across a repeating line, over a solid layer.
    [
      { paint: { kind: "solid", color: BLUE } },
      { paint: { kind: "linearGradient", angle: 90, repeating: true, stops: bands([[RED, 0, 20], ["#00000000", 20, 40]]) } },
    ],
    // A circle with an explicit radius around an offset centre.
    [{ paint: { kind: "radialGradient", shape: "circle", extent: "farthestCorner", radius: { x: bare(30), y: bare(30) },
      center: at(40, 40), stops: [{ color: RED, start: bare(0), end: bare(100, "percent") }, { color: BLUE, start: bare(100, "percent") }] } }],
    // Quarter turns from 45 degrees.
    [{ paint: { kind: "conicGradient", fromAngle: 45, center: { x: { alignment: 0.5 }, y: { alignment: 0.5 } },
      stops: [[RED, 0, 25], [GREEN, 25, 50], [BLUE, 50, 75], [WHITE, 75, 100]]
        .map(([color, start, end]) => ({ color, start: bare(start, "percent"), end: bare(end, "percent") })) } }],
    // One tile placed from the far corner, and a row of tiles spread out to both edges.
    [
      { paint: { kind: "solid", color: GREEN }, size: { kind: "explicit", width: bare(50), height: bare(20) },
        position: { x: { alignment: 0 }, y: { alignment: 0 } }, repeat: { x: "space", y: "noRepeat" } },
      { paint: { kind: "linearGradient", angle: 135, corner: "bottomRight", interpolation: { space: "oklab" },
        stops: [{ color: RED, end: bare(50, "percent"), start: bare(0) }, { color: BLUE, start: bare(50, "percent") }] },
        size: { kind: "explicit", width: bare(60), height: bare(30) },
        position: { x: { alignment: 1, offset: bare(-10) }, y: { alignment: 1, offset: bare(-10) } }, repeat: once },
    ],
  ];
  const box = (layers, index) =>
    element(`node:fill-${index}`, styles({
      width: length(160, "px"), height: length(80, "px"), marginStart: length(20, "px"), shrink: number(0),
      fillLayers: { kind: "fillLayers", layers },
    }));
  return detailCase("fillLayers", { kind: "fillLayers" },
    "each layer paints its gradient at its own tile size, position and repetition", fills.map(box), [
      [30, 64, RED], [50, 64, BLUE], [70, 64, RED],
      [60, 144, RED], [85, 144, RED], [95, 144, BLUE],
      [150, 224, RED], [100, 254, GREEN], [50, 224, BLUE], [100, 194, WHITE],
      [30, 274, GREEN], [72, 274, WHITE], [100, 274, GREEN], [127, 274, WHITE], [170, 274, GREEN],
      [115, 318, RED], [165, 330, BLUE], [105, 330, WHITE], [174, 330, WHITE],
    ]);
}

// Four 160×80 boxes whose only paint is their background, so masks and every filter
// function are drawn whole on the CPU. Box i spans 20..180 by 24 + 80i .. 104 + 80i.
function effectCases() {
  const [RED, BLUE, WHITE] = ["#ff0000", "#0000ff", "#ffffff"];
  const bare = (value, unit = "px") => ({ value, unit });
  const once = { x: "noRepeat", y: "noRepeat" };
  const sized = (width, height) => ({ kind: "explicit", width: bare(width), height: bare(height) });
  const right = { x: { alignment: 1 }, y: { alignment: 0 } };
  const ink = (extra = {}) => ({ paint: { kind: "solid", color: "#000000ff" }, ...extra });
  const box = (index, fill, extra) =>
    element(`node:effect-${index}`, styles({
      width: length(160, "px"), height: length(80, "px"), marginStart: length(20, "px"), shrink: number(0),
      background: color(fill), ...extra,
    }));
  const masks = [
    // A gradient mask with a hard stop shows the left half.
    [{ paint: { kind: "linearGradient", angle: 90, stops: [
      { color: "#000000ff", start: bare(0), end: bare(80) }, { color: "#00000000", start: bare(80) },
    ] } }],
    // The whole box minus a 40px tile in its corner.
    [ink({ size: sized(40, 40), repeat: once }), ink({ composite: "subtract" })],
    // White luminance over the right half.
    [{ paint: { kind: "solid", color: "#ffffffff" }, mode: "luminance", size: sized(80, 80), position: right, repeat: once }],
    // Where a left and a right 120px tile overlap.
    [ink({ size: sized(120, 80), repeat: once }), ink({ size: sized(120, 80), position: right, repeat: once, composite: "intersect" })],
  ];
  const filters = (...operations) => ({ kind: "filters", operations });
  return [
    detailCase("maskLayers", { kind: "fillLayers" },
      "mask layers composite by mode and operator and multiply the box's paint",
      masks.map((layers, index) => box(index, BLUE, { maskLayers: { kind: "fillLayers", layers } })), [
        [60, 64, BLUE], [140, 64, WHITE],
        [40, 124, WHITE], [140, 164, BLUE],
        [60, 224, WHITE], [140, 224, BLUE],
        [40, 304, WHITE], [100, 304, BLUE], [160, 304, WHITE],
      ]),
    detailCase("filter", { kind: "filters" },
      "filter functions apply in list order in sRGB, per painted colour or on the box's raster", [
        box(0, RED, { filter: filters({ kind: "grayscale", amount: 1 }) }),
        box(1, BLUE, { filter: filters({ kind: "invert", amount: 1 }) }),
        box(2, RED, { filter: filters({ kind: "hueRotate", degrees: 180 }) }),
        box(3, BLUE, { filter: filters({ kind: "dropShadow", x: bare(10), y: bare(10), blur: bare(0), color: RED }) }),
      ], [
        [100, 64, "#363636"],
        [100, 144, "#ffff00"],
        [100, 224, "#006d6d"],
        [100, 304, BLUE], [185, 300, RED], [100, 350, RED], [25, 350, WHITE],
      ]),
    ...groupCases(),
  ];
}

// Effects drawn on the CPU group raster: the box and the paint around it are one group.
function groupCases() {
  const [RED, BLUE, WHITE, BLACK] = ["#ff0000", "#0000ff", "#ffffff", "#000000"];
  const bare = (value, unit = "px") => ({ value, unit });
  const edges = (amount) => ({ top: amount, right: amount, bottom: amount, left: amount });
  const box = (index, fill, extra) =>
    element(`node:group-${index}`, styles({
      width: length(160, "px"), height: length(80, "px"), marginStart: length(20, "px"), shrink: number(0),
      background: color(fill), ...extra,
    }));
  // A mask with hard bands: opaque over the left half, transparent over the right half.
  const halfMask = (extra = {}) => ({
    kind: "nineSlice",
    source: { kind: "linearGradient", angle: 90, stops: [
      { color: "#000000ff", start: bare(50, "percent"), end: bare(50, "percent") },
      { color: "#00000000", start: bare(50, "percent") },
    ] },
    slice: edges(0), fill: true, width: edges("auto"), outset: edges(0),
    repeat: { x: "stretch", y: "stretch" }, ...extra,
  });
  return [
    detailCase("maskBorder", { kind: "nineSlice" },
      "the mask border image masks the box as a nine-slice over its border box",
      [box(0, BLUE, { maskBorder: halfMask() })],
      [[60, 64, BLUE], [140, 64, WHITE]]),
    // The reflection lies 8px below the box: a white gap, then the mirrored box.
    detailCase("reflection", { kind: "reflection" },
      "the box is mirrored across its bottom edge, offset, and masked after the flip",
      [box(0, RED, { reflection: { kind: "reflection", direction: "below", offset: bare(8), mask: halfMask() } })],
      [[100, 64, RED], [100, 108, WHITE], [60, 150, RED], [140, 150, WHITE]]),
    // The second box overlaps the bottom half of the first and multiplies with the page.
    detailCase("blendMode", keyword("multiply"),
      "the box mixes with the page group behind it",
      [box(0, BLUE), box(1, RED, { marginTop: length(-40, "px"), blendMode: keyword("multiply") })],
      [[100, 44, BLUE], [100, 84, BLACK], [100, 124, RED]]),
    // A clear box over the first box's top half: only the backdrop inside it is blurred,
    // so its middle keeps the colour of the uniform backdrop.
    detailCase("backdropBlur", length(6, "px"),
      "the backdrop inside the border box is blurred under the box",
      [box(0, BLUE), element("node:group-1", styles({
        width: length(80, "px"), height: length(40, "px"), marginStart: length(60, "px"), marginTop: length(-80, "px"),
        shrink: number(0), backdropBlur: length(6, "px"),
      }))],
      [[100, 44, BLUE], [100, 84, BLUE]]),
  ];
}

function detailCases() {
  const px = (value) => length(value, "px");
  const [WHITE, BLUE, RED, NAVY] = ["#ffffff", "#0000ff", "#ff0000", "#123456"];
  const box = (id, width, height, fill, extra = {}, children = []) =>
    element(`node:${id}`, styles({
      ...(width === undefined ? {} : { width: px(width) }),
      ...(height === undefined ? {} : { height: px(height) }),
      ...(fill ? { background: color(fill) } : {}),
      shrink: number(0),
      ...extra,
    }), children);
  const start = { marginStart: px(20), alignSelf: keyword("start") };

  // The words are 48px tall in a 96px line. A 16px thick decoration leaves a wide band.
  const label = (id, words, extra) =>
    element(`node:${id}`, styles({
      ...start,
      lineHeight: px(96),
      fontSize: px(48),
      color: color("#000000"),
      whiteSpace: keyword("nowrap"),
      ...extra,
    }), [text(`node:${id}-text`, words)]);
  // Hidden glyphs leave only the decoration. Its explicit offset counts from the baseline,
  // so the band covers about 145..161px, and only its edges depend on the font.
  const under = {
    textFillColor: color("#00000000"), textDecorationLine: keyword("underline"), textDecorationColor: color(BLUE),
    textDecorationThickness: px(16), textUnderlineOffset: px(60),
  };
  // A strike of the same thickness covers about 65..81px.
  const through = { ...under, textDecorationLine: keyword("line-through") };
  const decorated = (base, property, value, points, mapping) =>
    detailCase(property, value, mapping, [label("line", "MMMM", { ...base, [property]: value })], points);

  // Compare glyphs in one 96px row to glyphs that a finished property places in another.
  const line = (id, words, extra) => label(id, words, { width: px(300), ...extra });
  const same = (x, width, dy, dx = 0, rgb = "#000000") => ({
    x: x * SCALE, y: 28 * SCALE, width: width * SCALE, height: 88 * SCALE,
    copies: [{ dx: dx * SCALE, dy: dy * SCALE, rgb }],
  });
  const last = (value, side) =>
    detailCase("textAlignLast", keyword(value), `the last line is aligned to ${value} as textAlign ${side} aligns every line`,
      [
        line("control", "M", { textAlign: keyword(side) }),
        line("last", "M", { textAlign: keyword(side === "left" ? "right" : "left"), textAlignLast: keyword(value) }),
      ], [], { glyphTranslations: [side === "left" ? same(16, 80, 96) : side === "right" ? same(240, 84, 96) : same(110, 120, 96)] });
  const spread = (property, value, mapping, extra) =>
    detailCase(property, value, mapping,
      [
        line("left", "M", { textAlign: keyword("left") }),
        line("right", "M", { textAlign: keyword("right") }),
        line("spread", "M M", { textAlignLast: keyword("justify"), ...extra, [property]: value }),
      ], [], { glyphTranslations: [
        same(16, 80, 192),
        { ...same(240, 84, 96), y: (28 + 96) * SCALE },
      ] });

  const lines = (property, value, height, mapping, extra) =>
    detailCase(property, value, mapping,
      [label("lines", "M", {
        width: px(100), fontSize: px(16), color: color(NAVY), background: color(NAVY), ...extra, [property]: value,
      })],
      [[70, 25, NAVY], [70, 24 + height - 1, NAVY], [70, 24 + height + 1, WHITE]]);

  // A 160x100 child in an 80x60 box with an 8px border and 12px padding.
  const clipped = (extra) => [box("clip", 80, 60, WHITE, {
    ...start,
    boxSizing: keyword("content-box"),
    borderWidth: px(8), borderColor: color(NAVY), borderStyle: keyword("solid"),
    paddingTop: px(12), paddingBottom: px(12), paddingStart: px(12), paddingEnd: px(12),
    ...extra,
  }, [box("content", 200, 160, BLUE)])];
  const clip = { overflowX: keyword("clip"), overflowY: keyword("clip") };
  // The border box spans 20..140 by 24..124.
  const inPadding = [130, 80];
  const round = Object.fromEntries(["TopLeft", "TopRight", "BottomRight", "BottomLeft"].map((corner) => [`border${corner}Radius`, px(40)]));
  const onBorder = [136, 80];
  const outside = [146, 80];
  const contained = (value, mapping, children, points) => detailCase("containment", keyword(value), mapping, children, points);

  const items = [BLUE, RED, NAVY, "#008800"].map((fill, index) => box(`item-${index}`, 80, 30, fill));
  // Four 80px items fit three to a 260px line.
  const wrapped = (extra) => [box("lines", 260, undefined, undefined, {
    ...start, display: keyword("flex"), direction: keyword("row"), alignItems: keyword("start"), ...extra,
  }, items)];
  const wrap = (value, points, mapping) => detailCase("wrap", keyword(value), mapping, wrapped({ wrap: keyword(value) }), points);

  const intrinsic = (property, value, extra, points) =>
    detailCase(property, value, "a box with contained size uses this length instead of its contents",
      [box("contained", undefined, undefined, NAVY, {
        ...start, containment: keyword("size"), ...extra, [property]: value,
      }, [box("content", 200, 160, undefined)])], points);

  return [
    detailCase("textFillColor", color(BLUE), "glyphs use the fill color while the decoration keeps the text color",
      [label("control", "M", {}), label("filled", "M", { textFillColor: color(BLUE) })], [],
      { glyphTranslations: [same(16, 80, 96, 0, BLUE)] }),
    detailCase("textFillColor", keyword("currentcolor"), "currentcolor fills the glyphs with the text color",
      [label("control", "M", {}), label("filled", "M", { textFillColor: keyword("currentcolor") })], [],
      { glyphTranslations: [same(16, 80, 96)] }),
    // The background shows only through the glyphs of transparent text.
    detailCase("backgroundClip", keyword("text"), "the background is painted through the glyph coverage",
      [label("control", "M", {}), label("clipped", "M", {
        background: color(BLUE), backgroundClip: keyword("text"), textFillColor: color("#00000000"),
      })], [],
      { glyphTranslations: [same(16, 80, 96, 0, BLUE)] }),

    decorated(under, "textDecorationLine", keyword("underline"), [[40, 153, BLUE], [40, 73, WHITE], [40, 40, WHITE]], "a line is drawn below the text"),
    decorated(under, "textDecorationLine", keyword("overline"), [[40, 153, WHITE], [40, 40, BLUE]], "a line is drawn at the top of the text"),
    decorated(under, "textDecorationLine", keyword("line-through"), [[40, 153, WHITE], [40, 73, BLUE]], "a line is drawn through the text"),
    decorated(under, "textDecorationColor", color(RED), [[40, 153, RED]], "the line uses the decoration color"),
    decorated(under, "textDecorationThickness", px(16), [[40, 148, BLUE], [40, 158, BLUE], [40, 168, WHITE]], "the line has this thickness"),
    decorated(under, "textDecorationThickness", length(0.5, "em"), [[40, 148, BLUE], [40, 165, BLUE], [40, 176, WHITE]], "the thickness is resolved against the font size"),
    decorated(under, "textUnderlineOffset", px(60), [[40, 153, BLUE], [40, 100, WHITE]], "the underline moves down from the baseline"),
    decorated(under, "textUnderlineOffset", length(2, "em"), [[40, 189, BLUE], [40, 153, WHITE]], "the offset is resolved against the font size"),
    decorated({ ...under, textUnderlineOffset: px(40) }, "textUnderlinePosition", keyword("under"), [[40, 130, WHITE], [40, 147, BLUE]], "the offset counts from below the text"),
    decorated(under, "textDecorationStyle", keyword("solid"), [[28, 153, BLUE], [42, 153, BLUE], [57, 153, BLUE], [40, 170, WHITE]], "the line is unbroken"),
    decorated(under, "textDecorationStyle", keyword("double"), [[40, 153, BLUE], [40, 170, BLUE]], "a second line is drawn below the first"),
    decorated(under, "textDecorationStyle", keyword("dotted"), [[28, 153, BLUE], [42, 153, WHITE], [57, 153, BLUE]], "the line is a row of dots"),
    decorated(under, "textDecorationStyle", keyword("dashed"), [[36, 153, BLUE], [57, 153, WHITE], [78, 153, BLUE]], "the line is a row of dashes"),
    decorated(under, "textDecorationStyle", keyword("wavy"), [[36, 176, BLUE], [36, 158, WHITE], [69, 147, BLUE], [69, 165, WHITE]], "the line is a wave"),
    decorated(through, "lineThroughColor", color(RED), [[40, 73, RED]], "the strike has its own color"),
    decorated(through, "lineThroughColor", keyword("currentcolor"), [[40, 73, "#000000"]], "the strike uses the text color"),
    decorated(through, "lineThroughColor", keyword("auto"), [[40, 73, BLUE]], "the strike uses the decoration color"),
    decorated({ ...through, textDecorationStyle: keyword("dashed") }, "lineThroughStyle", keyword("solid"), [[36, 73, BLUE], [57, 73, BLUE]], "the strike is unbroken"),
    decorated({ ...through, textDecorationStyle: keyword("dashed") }, "lineThroughStyle", keyword("auto"), [[36, 73, BLUE], [57, 73, WHITE]], "the strike uses the decoration style"),
    decorated(through, "lineThroughStyle", keyword("double"), [[40, 73, BLUE], [40, 90, BLUE]], "a second strike is drawn below the first"),
    decorated(through, "lineThroughStyle", keyword("dotted"), [[28, 73, BLUE], [42, 73, WHITE], [57, 73, BLUE]], "the strike is a row of dots"),
    decorated(through, "lineThroughStyle", keyword("dashed"), [[36, 73, BLUE], [57, 73, WHITE], [78, 73, BLUE]], "the strike is a row of dashes"),
    decorated(through, "lineThroughStyle", keyword("wavy"), [[36, 80, BLUE], [36, 63, WHITE], [69, 51, BLUE], [69, 68, WHITE]], "the strike is a wave"),

    last("left", "left"),
    last("start", "left"),
    last("center", "center"),
    last("right", "right"),
    last("end", "right"),
    spread("textAlignLast", keyword("justify"), "the words of the last line spread to both edges", {}),
    spread("textJustify", keyword("inter-word"), "justification widens the spaces between words", {}),
    spread("textJustify", keyword("auto"), "automatic justification widens the spaces between words", {}),
    detailCase("textJustify", keyword("none"), "none turns justification off",
      [
        line("control", "M M", { textAlign: keyword("left") }),
        line("none", "M M", { textAlignLast: keyword("justify"), textJustify: keyword("none") }),
      ], [], { glyphTranslations: [same(16, 180, 96)] }),

    lines("minLines", number(3), 90, "a label keeps the height of three lines", { lineHeight: px(30) }),
    lines("minLineBoxHeight", px(70), 70, "a line is never lower than this length", { lineHeight: px(30) }),
    lines("maxLineBoxHeight", px(40), 40, "a line is never taller than this length", { lineHeight: px(90) }),

    contained("size", "the contents do not size the box",
      [box("contained", 100, undefined, NAVY, { ...start, containment: keyword("size"), paddingTop: px(40) }, [box("content", 60, 60, BLUE)]),
        box("next", 100, 20, RED, start)],
      [[110, 30, NAVY], [110, 63, NAVY], [110, 66, RED], [50, 100, BLUE]]),
    contained("paint", "contents are clipped at the padding edge",
      clipped({ containment: keyword("paint") }), [[...inPadding, BLUE], [...onBorder, NAVY], [...outside, WHITE]]),
    contained("layout", "the box places its absolutely positioned descendants",
      [box("holder", 100, 80, NAVY, { ...start, marginStart: px(60), containment: keyword("layout") }, [
        box("badge", 20, 20, RED, { position: keyword("absolute"), left: px(10), top: px(30) }),
      ])],
      [[71, 55, RED], [69, 55, NAVY], [89, 73, RED], [91, 73, NAVY]]),
    detailCase("contentVisibility", keyword("hidden"), "the box is painted without its contents and does not take their size",
      [box("hidden", 100, undefined, NAVY, { ...start, contentVisibility: keyword("hidden"), paddingTop: px(40) }, [box("content", 60, 60, BLUE)]),
        box("next", 100, 20, RED, start)],
      [[50, 40, NAVY], [50, 66, RED], [50, 86, WHITE]]),
    intrinsic("containedIntrinsicWidth", px(120), { height: px(40) }, [[139, 40, NAVY], [141, 40, WHITE]]),
    intrinsic("containedIntrinsicHeight", px(90), { width: px(60) }, [[50, 113, NAVY], [50, 115, WHITE]]),

    detailCase("overflowClipBox", keyword("border-box"), "contents are visible up to the border edge",
      clipped({ ...clip, overflowClipBox: keyword("border-box") }), [[...inPadding, BLUE], [...onBorder, BLUE], [...outside, WHITE]]),
    detailCase("overflowClipBox", keyword("content-box"), "contents are clipped at the content edge",
      clipped({ ...clip, overflowClipBox: keyword("content-box") }), [[110, 80, BLUE], [...inPadding, WHITE], [...onBorder, NAVY]]),
    detailCase("overflowClipBox", keyword("padding-box"), "contents are clipped at the padding edge",
      clipped({ ...clip, overflowClipBox: keyword("padding-box") }), [[...inPadding, BLUE], [...onBorder, NAVY], [...outside, WHITE]]),
    detailCase("overflowClipMargin", px(20), "the margin moves the clip edge outward",
      clipped({ ...clip, overflowClipMargin: px(20) }), [[...onBorder, BLUE], [...outside, BLUE], [153, 80, WHITE]]),
    detailCase("overflowClipRadius", px(0), "a round box cuts its contents at a rectangle",
      clipped({ ...clip, ...round, overflowClipRadius: px(0) }), [[130, 114, BLUE], [30, 34, BLUE], [...onBorder, NAVY]]),

    wrap("wrap-reverse", [[60, 64, BLUE], [220, 64, NAVY], [60, 34, "#008800"], [140, 34, WHITE]], "the first line is at the bottom"),
    wrap("balance", [[60, 34, BLUE], [140, 34, RED], [220, 34, WHITE], [60, 64, NAVY], [140, 64, "#008800"]],
      "items are shared evenly between the lines"),
    wrap("balance-reverse", [[60, 64, BLUE], [140, 64, RED], [220, 64, WHITE], [60, 34, NAVY], [140, 34, "#008800"]],
      "evenly filled lines stack from the bottom"),
    detailCase("balancedLineCount", number(4), "items are shared between at least this many lines",
      wrapped({ wrap: keyword("balance"), balancedLineCount: number(4) }),
      [[60, 34, BLUE], [140, 34, WHITE], [60, 64, RED], [60, 94, NAVY], [60, 124, "#008800"]]),
  ];
}

// A 100×100 navy box at (20, 24)..(120, 124), centre (70, 74), transformed in paint only.
// Samples sit well inside or outside the transformed shape, so they are exact.
function transformCases() {
  const [WHITE, NAVY, RED] = ["#ffffff", "#123456", "#ff0000"];
  const px = (value) => ({ value, unit: "px" });
  const ops = (...operations) => ({ kind: "transforms", operations });
  const square = (extra, children = []) =>
    element("node:transformed", styles({
      width: length(100, "px"), height: length(100, "px"), marginStart: length(20, "px"),
      alignSelf: keyword("start"), shrink: number(0), background: color(NAVY), ...extra,
    }), children);
  const cell = (name, mapping, extra, points, children) => ({
    cell: name,
    mapping,
    model: () => modelFor(rootShell([square(extra, children)], [decl("paddingTop", length(24, "px"))])),
    assertions: Object.fromEntries(VIEWPORTS.map((viewport) => [
      `${viewport.width}x${viewport.height}`,
      assertion(viewport, points.map(([x, y, rgb]) => ({ x: x * SCALE, y: y * SCALE, rgb }))),
    ])),
  });
  return [
    cell("style.transform=transforms:translate", "the box paints moved by the translation; layout is unchanged",
      { transform: ops({ translate: { x: px(60), y: px(20) } }) },
      [[150, 134, NAVY], [100, 60, NAVY], [30, 34, WHITE], [190, 80, WHITE]]),
    cell("style.transform=transforms:scale", "the box paints scaled around its centre",
      { transform: ops({ scale: { x: 0.5, y: 0.5 } }) },
      [[70, 74, NAVY], [50, 55, NAVY], [30, 34, WHITE], [110, 114, WHITE]]),
    cell("style.transform=transforms:rotate", "the box paints turned around its centre",
      { transform: ops({ rotate: { degrees: 45 } }) },
      [[70, 14, NAVY], [135, 74, NAVY], [70, 74, NAVY], [26, 30, WHITE], [114, 118, WHITE]]),
    cell("style.transform=transforms", "a skew shears the box around its centre",
      { transform: ops({ skew: { x: 45, y: 0 } }) },
      [[150, 120, NAVY], [25, 120, WHITE], [10, 28, NAVY], [110, 28, WHITE]]),
    cell("style.transformOriginX=length:px", "the transform turns around the given horizontal origin",
      { transform: ops({ rotate: { degrees: 180 } }), transformOriginX: length(0, "px") },
      [[10, 74, NAVY], [30, 74, WHITE], [70, 74, WHITE]]),
    cell("style.transformOriginY=length:px", "the transform scales from the given vertical origin",
      { transform: ops({ scale: { x: 1, y: 0.5 } }), transformOriginY: length(0, "px") },
      [[70, 30, NAVY], [70, 70, NAVY], [70, 80, WHITE], [70, 120, WHITE]]),
    cell("style.backFaceVisibility=hidden", "a box turned to show its back face is not painted",
      { transform: ops({ rotate3d: { x: 0, y: 1, z: 0, degrees: 180 } }), backFaceVisibility: keyword("hidden") },
      [[70, 74, WHITE], [30, 34, WHITE]]),
    cell("style.perspectiveDistance=length:px", "children turned about the vertical axis are foreshortened by the perspective",
      { background: color(WHITE), perspectiveDistance: length(200, "px") },
      // The child turns 60° about its vertical centre line. Seen from 200px, its near (left)
      // edge spans about x 38 and y 10..138, its far (right) edge x 90 and y 33..115.
      [[70, 74, RED], [45, 20, RED], [88, 74, RED], [30, 74, WHITE], [88, 26, WHITE], [100, 74, WHITE]],
      [element("node:turned", styles({
        width: length(100, "px"), height: length(100, "px"), shrink: number(0), background: color(RED),
        transform: ops({ rotate3d: { x: 0, y: 1, z: 0, degrees: 60 } }),
      }))]),
    ...motionPathCells(cell, square, px, ops, [WHITE, NAVY, RED]),
  ];
}

// CSS Motion Path 1 and the depth order of a preserve-3d context (Transforms 2 §6).
// Path coordinates are in the border box of the containing block, the root at (0, 0).
function motionPathCells(cell, square, px, ops, [WHITE, NAVY, RED]) {
  const path = (...segments) => ({ kind: "clipShape", clips: [{ shape: { path: { segments } } }] });
  const at = (x, y) => ({ kind: "move", x, y });
  const to = (x, y) => ({ kind: "line", x, y });
  const across = path(at(200, 100), to(400, 100));
  const down = path(at(200, 100), to(200, 300));
  const len = (value) => length(value, "px");
  const bar = { width: len(100), height: len(40) };
  return [
    // The box centre (offset-anchor auto) sits on the start of the path: x 150..250, y 50..150.
    cell("style.offsetPath=clipShape:path", "the box centre is placed on the start of the path",
      { offsetPath: across },
      [[200, 100, NAVY], [160, 60, NAVY], [70, 74, WHITE], [140, 100, WHITE], [260, 100, WHITE]]),
    cell("style.offsetDistance=length:px", "the box moves the given distance along the path",
      { offsetPath: across, offsetDistance: len(100) },
      [[300, 100, NAVY], [260, 60, NAVY], [240, 100, WHITE], [360, 100, WHITE]]),
    // A 100x40 bar on a path heading down turns 90°: x 180..220, y 50..150.
    cell("style.offsetRotateMode=auto", "the box turns with the direction of the path",
      { ...bar, offsetPath: down },
      [[200, 60, NAVY], [200, 140, NAVY], [235, 100, WHITE], [165, 100, WHITE]]),
    cell("style.offsetRotateMode=fixed", "a fixed rotation ignores the direction of the path",
      { ...bar, offsetPath: down, offsetRotateMode: keyword("fixed") },
      [[160, 100, NAVY], [240, 100, NAVY], [200, 60, WHITE], [200, 140, WHITE]]),
    // The anchor at the top-left corner: x 200..300, y 100..200.
    cell("style.offsetAnchorX=length:px", "the given anchor point is placed on the path",
      { offsetPath: across, offsetAnchorX: len(0), offsetAnchorY: len(0) },
      [[210, 110, NAVY], [290, 190, NAVY], [190, 110, WHITE], [210, 90, WHITE]]),
    // A ray bearing 90° (to the right), 100px along, from the offset position (200, 100)
    // in the containing block's content box, which starts below the 24px padding: the box
    // spans x 250..350, y 74..174.
    cell("style.offsetPath=clipShape:ray", "the box is placed along a ray from its offset position",
      {
        offsetPath: { kind: "clipShape", clips: [{ shape: { ray: { angle: 90, contain: false } } }] },
        offsetPositionX: len(200), offsetPositionY: len(100), offsetDistance: len(100),
      },
      [[300, 124, NAVY], [260, 84, NAVY], [240, 124, WHITE], [300, 64, WHITE], [70, 100, WHITE]]),
    // The first child is 20px in front of the scene, the second, moved over it, 20px
    // behind: tree order would paint the second on top, depth order paints the first.
    cell("style.transformDepthMode=shared", "planes of a 3D rendering context paint back to front",
      { background: color(WHITE), transformDepthMode: keyword("shared") },
      [[70, 74, RED], [70, 174, WHITE]],
      [
        element("node:near", styles({
          width: len(100), height: len(100), shrink: number(0), background: color(RED),
          transform: ops({ translate: { x: px(0), y: px(0), z: px(20) } }),
        })),
        element("node:far", styles({
          width: len(100), height: len(100), shrink: number(0), background: color(NAVY),
          transform: ops({ translate: { x: px(0), y: px(-100), z: px(-20) } }),
        })),
      ]),
  ];
}

// Text rules the shared layout applies, and the marks and cuts the painter adds to text.
function textRuleCases() {
  const px = (value) => length(value, "px");
  const [WHITE, BLUE, RED, NAVY, BLACK] = ["#ffffff", "#0000ff", "#ff0000", "#123456", "#000000"];
  const start = { marginStart: px(20), alignSelf: keyword("start"), shrink: number(0) };
  // The words are 48px tall in a 96px line, as in the decoration cells.
  const words = (id, value, extra) =>
    element(`node:${id}`, styles({
      ...start, lineHeight: px(96), fontSize: px(48), color: color(BLACK), whiteSpace: keyword("nowrap"), ...extra,
    }), [text(`node:${id}-text`, value)]);
  const one = (property, value, mapping, content, base, points) =>
    detailCase(property, value, mapping, [words("line", content, { ...base, [property]: value })], points);
  // Hidden glyphs, and a 2px underline at 65..67px through the capitals. The first M's stem
  // is near x 24..28, and its ink ends 3.5px before the next M starts near x 63.
  const through = {
    textFillColor: color("#00000000"), textDecorationLine: keyword("underline"), textDecorationColor: color(BLUE),
    textDecorationThickness: px(2), textUnderlineOffset: px(-20),
  };
  // A band below the hidden glyphs that no ink crosses.
  const below = { ...through, textDecorationThickness: px(16), textUnderlineOffset: px(60) };
  // A filled box that grows with its lines, and a red box that follows it.
  const block = (id, width, value, extra) =>
    element(`node:${id}`, styles({
      ...start, width: px(width), lineHeight: px(96), fontSize: px(48), color: color(NAVY), background: color(NAVY), ...extra,
    }), [text(`node:${id}-text`, value)]);
  const next = element("node:next", styles({ ...start, width: px(100), height: px(20), background: color(RED) }));
  const stacked = (property, value, mapping, width, content, extra, points) =>
    detailCase(property, value, mapping, [block("block", width, content, { ...extra, [property]: value }), next], points);
  const over = [[40, 36, RED], [60, 36, WHITE], [40, 60, WHITE]];
  return [
    one("textDecorationSkipInk", keyword("none"), "the underline is drawn across the glyphs", "MMMM", through,
      [[25.5, 66, BLUE], [60, 66, BLUE]]),
    one("textDecorationSkipInk", keyword("auto"), "the underline stops where it would cross a glyph", "MMMM", through,
      [[25.5, 66, WHITE], [60, 66, BLUE]]),
    one("textDecorationSkipInk", keyword("all"), "the underline stops where it would cross any glyph", "MMMM", through,
      [[25.5, 66, WHITE], [60, 66, BLUE]]),
    one("textDecorationInsetStart", px(30), "the line starts this far after the start of the text", "MMMM", below,
      [[35, 153, WHITE], [60, 153, BLUE]]),
    one("textDecorationInsetEnd", px(30), "the line ends this far before the end of the text", "MMMM", below,
      [[135, 153, BLUE], [165, 153, WHITE]]),
    // Half-size marks centred on each letter, about 36px above or 108px below the top.
    one("textEmphasisMark", keyword("filled circle"), "a mark is drawn over each letter", "MMMM",
      { textFillColor: color("#00000000"), textEmphasisColor: color(RED) }, over),
    one("textEmphasisColor", color(BLUE), "the marks use the emphasis color", "MMMM",
      { textFillColor: color("#00000000"), textEmphasisMark: keyword("filled circle") }, over.map(([x, y, rgb]) => [x, y, rgb === RED ? BLUE : rgb])),
    one("textEmphasisPosition", keyword("under right"), "the marks are drawn under the letters", "MMMM",
      { textFillColor: color("#00000000"), textEmphasisMark: keyword("filled circle"), textEmphasisColor: color(RED) }, [[40, 108, RED], [60, 108, WHITE], [40, 36, WHITE]]),
    one("textMask", keyword("square"), "each character is shown as a square", "MMMM", {}, [[40, 62, BLACK], [40, 40, WHITE]]),
    stacked("textBoxTrim", keyword("both"), "the box ends at the text edges of the first and last line", 300, "MMMM", {},
      [[310, 60, NAVY], [60, 82, RED]]),
    stacked("textBoxEdge", keyword("cap alphabetic"), "the trimmed box ends at the cap height and the baseline", 300, "MMMM",
      { textBoxTrim: keyword("both") }, [[310, 45, NAVY], [60, 68, RED]]),
    stacked("lineSpacing", px(40), "the lines are this far apart", 100, "MM MM", {},
      [[115, 250, NAVY], [60, 262, RED]]),
    stacked("lineBreakStrictness", keyword("anywhere"), "a word breaks between any two letters", 100, "MMMMMM", {},
      [[115, 280, NAVY], [60, 322, RED]]),
    stacked("hyphenation", keyword("manual"), "a word breaks at its soft hyphen", 150, "MMM\u00adMMM", {},
      [[165, 180, NAVY], [60, 226, RED]]),
    stacked("hyphenation", keyword("none"), "a soft hyphen is no break", 150, "MMM\u00adMMM", {},
      [[165, 100, NAVY], [60, 130, RED]]),
  ];
}

// Box decoration. One 160×80 border box at 20,24 with a blue background and 12px lines, so
// a sample a quarter or three quarters into a line lies inside one band of it.
const BOX = { left: 20, top: 24, width: 160, height: 80, line: 12 };
const [DECO_RED, DECO_DARK, DECO_BLUE, DECO_WHITE] = ["#ff0000", "#aa0000", "#0000ff", "#ffffff"];

function decoratedBox(extra, children = []) {
  return element("node:box", styles({
    boxSizing: keyword("border-box"), width: length(BOX.width, "px"), height: length(BOX.height, "px"),
    marginStart: length(BOX.left, "px"), alignSelf: keyword("start"), shrink: number(0),
    background: color(DECO_BLUE), ...extra,
  }), children);
}

// Points `depth` px into a side's line, measured from the outer edge, at the side's middle.
function sidePoint(side, depth) {
  const midX = BOX.left + BOX.width / 2;
  const midY = BOX.top + BOX.height / 2;
  return {
    top: [midX, BOX.top + depth],
    right: [BOX.left + BOX.width - depth, midY],
    bottom: [midX, BOX.top + BOX.height - depth],
    left: [BOX.left + depth, midY],
  }[side];
}

// The expected color a quarter and three quarters into a side line.
function lineBands(style, side) {
  const away = side === "top" || side === "left";
  const [near, far] = away ? [DECO_DARK, DECO_RED] : [DECO_RED, DECO_DARK];
  return {
    solid: [DECO_RED, DECO_RED],
    double: [DECO_RED, DECO_RED],
    groove: [near, far],
    ridge: [far, near],
    inset: [near, near],
    outset: [far, far],
    none: [DECO_BLUE, DECO_BLUE],
    hidden: [DECO_BLUE, DECO_BLUE],
  }[style];
}

// `ring`: every side has a line, so the pattern runs between the middles of the corners;
// otherwise the one drawn side runs from edge to edge of the box.
function linePoints(style, side, depthOf = (depth) => depth, ring = true) {
  const line = BOX.line;
  if (style === "double") {
    // Two thirds of the width are lines; the middle third shows the background.
    return [
      [...sidePoint(side, depthOf(line / 6)), DECO_RED],
      [...sidePoint(side, depthOf(line / 2)), DECO_BLUE],
      [...sidePoint(side, depthOf(line * 5 / 6)), DECO_RED],
    ];
  }
  if (style === "dashed" || style === "dotted") {
    // Along the top line each side is fitted from corner to corner: 24px dashes with gaps
    // near 12px, or 12px dots about 24px apart with one on the start corner.
    const y = BOX.top + depthOf(line / 2);
    const start = BOX.left + line / 2;
    if (style === "dotted") return [[start, y, DECO_RED], [start + 25, y, DECO_RED], [start + 12, y, DECO_BLUE]];
    // In a ring the gaps are 17.3px from x = start + 24; alone they are 10px from x = 44.
    return ring
      ? [[start + 12, y, DECO_RED], [start + 32, y, DECO_BLUE]]
      : [[start + 12, y, DECO_RED], [start + 23, y, DECO_BLUE]];
  }
  const [outer, inner] = lineBands(style, side);
  return [
    [...sidePoint(side, depthOf(line / 4)), outer],
    [...sidePoint(side, depthOf(line * 3 / 4)), inner],
  ];
}

function patternStart(side) {
  const half = BOX.line / 2;
  const [right, bottom] = [BOX.left + BOX.width - half, BOX.top + BOX.height - half];
  return { right: [right, BOX.top + half + 1], bottom: [right - 1, bottom], left: [BOX.left + half, bottom - 1] }[side];
}

function borderStyleCases() {
  const styles4 = ["solid", "dashed", "dotted", "double", "groove", "ridge", "inset", "outset", "none", "hidden"];
  const sides = ["top", "right", "bottom", "left"];
  const cases = [];
  for (const value of styles4) {
    // All four sides: check every side for the three-dimensional shades.
    const checked = value === "dashed" || value === "dotted" ? ["top"] : sides;
    cases.push(detailCase("borderStyle", keyword(value),
      value === "none" || value === "hidden"
        ? "the line is not drawn"
        : `each side draws the ${value} line in bands of its width, shaded by side`,
      [decoratedBox({ borderWidth: length(BOX.line, "px"), borderColor: color(DECO_RED), borderStyle: keyword(value) })],
      [...checked.flatMap((side) => linePoints(value, side)), [100, 64, DECO_BLUE]]));
    for (const side of sides) {
      const property = `border${side[0].toUpperCase()}${side.slice(1)}Style`;
      const own = value === "dashed" || value === "dotted" ? side === "top" : true;
      cases.push(detailCase(property, keyword(value), `the ${side} side draws the ${value} line; the others draw none`,
        [decoratedBox({ borderWidth: length(BOX.line, "px"), borderColor: color(DECO_RED), borderStyle: keyword("none"),
          [property]: keyword(value) })],
        [
          // A pattern on another side starts at that side's clockwise start corner.
          ...(own ? linePoints(value, side, (depth) => depth, false) : [[...patternStart(side), DECO_RED]]),
          // The opposite side draws nothing.
          [...sidePoint(sides[(sides.indexOf(side) + 2) % 4], BOX.line / 2), DECO_BLUE],
        ]));
    }
  }
  return cases;
}

function outlineStyleCases() {
  // The outline ring lies outside the border box, from 12px out to the border edge.
  const outward = (depth) => depth - BOX.line;
  return ["solid", "dashed", "dotted", "double", "groove", "ridge", "inset", "outset", "none"].map((value) => {
    const points = value === "dashed" || value === "dotted"
      ? linePoints(value, "top", outward).map(([x, y, rgb]) => [x - BOX.line, y, rgb === DECO_BLUE ? DECO_WHITE : rgb])
      : linePoints(value, "top", outward).concat(linePoints(value, "bottom", outward))
        .map(([x, y, rgb]) => [x, y, rgb === DECO_BLUE ? DECO_WHITE : rgb]);
    return detailCase("outlineStyle", keyword(value),
      value === "none" ? "no outline is drawn" : `the outline draws the ${value} line outside the border box`,
      [element("node:frame", styles({ paddingTop: length(BOX.line, "px"), paddingStart: length(BOX.line, "px") }), [
        decoratedBox({ marginStart: length(BOX.left - BOX.line, "px"), outlineWidth: length(BOX.line, "px"),
          outlineColor: color(DECO_RED), outlineStyle: keyword(value) }),
      ])],
      // The frame's padding moves the box 12px down and right; undo that in the samples.
      [...points.map(([x, y, rgb]) => [x, y + BOX.line, rgb]), [100, 64 + BOX.line, DECO_BLUE]]);
  });
}

function boxShadowCases() {
  // A transparent box: an outer shadow shows only outside it, an inset one only inside.
  const shadowBox = (shadow, extra = {}) => decoratedBox({ background: color("#00000000"), borderRadius: length(20, "px"),
    boxShadow: keyword(shadow), ...extra });
  const right = BOX.left + BOX.width;
  const bottom = BOX.top + BOX.height;
  const cell = (variant, mapping, children, points) => ({ ...detailCase("boxShadow", keyword(variant), mapping, children, points),
    cell: `style.boxShadow=${variant}` });
  return [
    cell("text", "layers paint back to front: outer shadows outside the border box with spread radii, inset shadows inside the padding box",
      [shadowBox("inset 0px 0px 0px 10px #0000ff, 20px 20px #ff0000, 30px 30px 0px 5px #008800")],
      [
        // Inset spread: a 10px band inside the padding box; the middle stays clear.
        [BOX.left + 80, BOX.top + 5, DECO_BLUE], [BOX.left + 80, BOX.top + 40, DECO_WHITE],
        // The red shadow is on top of the green one beyond the box's bottom right.
        [right + 10, bottom + 10, DECO_RED],
        // The green one reaches 5px further than its offset.
        [right + 33, 90, "#008800"], [right + 37, 90, DECO_WHITE],
        // Nothing is painted under the transparent box outside the inset band.
        [right - 25, bottom - 25, DECO_WHITE],
        // The red shape keeps the box's round corners.
        [right + 18, bottom + 18, "#008800"], [right + 18.5, BOX.top + 21, DECO_WHITE],
      ]),
    // The parent has no height, so its own shadow is empty.
    cell("inherit", "inherit copies the parent's shadow list", [element("node:parent", styles({ height: length(0, "px"),
      boxShadow: keyword("20px 20px #ff0000") }), [
      decoratedBox({ background: color("#00000000"), boxShadow: keyword("inherit") }),
    ])], [[right + 10, bottom + 10, DECO_RED]]),
  ];
}

function cornerShapeCases() {
  // A 40px radius. At 8px from both outer edges the round curve leaves the corner empty,
  // a square fills it and a notch empties the whole radius box.
  const corner = (property, value, mapping, points) => detailCase(property, value, mapping,
    [decoratedBox({ borderRadius: length(40, "px"), [property]: value })], points);
  const near = [BOX.left + 8, BOX.top + 8];
  const inside = [BOX.left + 30, BOX.top + 30];
  const diagonal = (t) => [BOX.left + t, BOX.top + t];
  return [
    corner("cornerTopLeftShape", keyword("square"), "the corner fills its radius box", [[...near, DECO_BLUE]]),
    corner("cornerTopLeftShape", keyword("notch"), "the corner removes its radius box",
      [[...inside, DECO_WHITE], [BOX.left + 42, BOX.top + 30, DECO_BLUE], [BOX.left + 30, BOX.top + 42, DECO_BLUE]]),
    // A 12px red border along a notch: the inner notch is the outer one moved 12px in, so
    // both notch edges keep the whole line width.
    { ...detailCase("cornerTopLeftShape", keyword("notch"), "a notch keeps the border's width along its edges",
      [decoratedBox({ borderRadius: length(40, "px"), cornerTopLeftShape: keyword("notch"),
        borderWidth: length(BOX.line, "px"), borderStyle: keyword("solid"), borderColor: color(DECO_RED) })],
      [[BOX.left + 46, BOX.top + 26, DECO_RED], [BOX.left + 30, BOX.top + 46, DECO_RED],
        [BOX.left + 20, BOX.top + 20, DECO_WHITE], [BOX.left + 70, BOX.top + 60, DECO_BLUE]]),
    cell: "style.cornerTopLeftShape=notch:bordered" },
    // bevel: the straight line x + y = 40 from the corner box's outer corner.
    corner("cornerTopLeftShape", number(0), "the superellipse exponent shapes the curve; 0 is a straight bevel",
      [[...diagonal(17), DECO_WHITE], [...diagonal(23), DECO_BLUE], [...near, DECO_WHITE]]),
  ];
}

function gapDecorationCases() {
  // A grid of two 70px columns with a 20px gap in the 160×80 box: a 6px column divider is
  // centred in the gap, 77–83px into the box, and runs the whole row.
  const tracks = { kind: "tracks", tracks: [{ value: 70, unit: "px" }, { value: 70, unit: "px" }] };
  const cell = (id) => element(`node:${id}`, styles({ height: length(BOX.height, "px") }));
  const midY = BOX.top + BOX.height / 2;
  return [
    detailCase("columnDividerStyle", keyword("solid"),
      "a grid column divider is centred in each gap and runs the whole gap",
      [decoratedBox({ display: keyword("grid"), gridTemplateColumns: tracks, columnGap: length(20, "px"),
        columnDividerStyle: keyword("solid"), columnDividerWidth: length(6, "px"),
        columnDividerColor: color(DECO_RED), columnDividerBreak: keyword("none"),
        columnDividerVisibility: keyword("all") }, [cell("left"), cell("right")])],
      [[BOX.left + 80, midY, DECO_RED], [BOX.left + 80, BOX.top + 2, DECO_RED],
        [BOX.left + 74, midY, DECO_BLUE], [BOX.left + 86, midY, DECO_BLUE]]),
  ];
}

function borderImageCases() {
  // A 160×80 border box with 20px solid magenta borders and no background. The source is
  // a gradient in hard bands: red, green and black thirds across 0–25%, 25–75%, 75–100%.
  // A gradient has no size of its own, so it is as large as the border image area, and a
  // 25% slice cuts the red band into the left column and the black band into the right.
  const GREEN = "#00ff00";
  const MAGENTA = "#ff00ff";
  const pct = (value) => ({ value, unit: "percent" });
  const edges = (amount) => ({ top: amount, right: amount, bottom: amount, left: amount });
  const source = {
    kind: "linearGradient", angle: 90, stops: [
      { color: DECO_RED, start: pct(0), end: pct(25) },
      { color: GREEN, start: pct(25), end: pct(75) },
      { color: "#000000", start: pct(75), end: pct(100) },
    ],
  };
  const nineSlice = (extra = {}) => ({
    kind: "nineSlice", source, slice: edges(pct(25)), width: edges({ value: 20, unit: "px" }),
    outset: edges(0), repeat: { x: "stretch", y: "stretch" }, ...extra,
  });
  const box = (value) => decoratedBox({ background: color("#00000000"), borderWidth: length(20, "px"),
    borderStyle: keyword("solid"), borderColor: color(MAGENTA), borderImage: value });
  const right = BOX.left + BOX.width;
  const midY = BOX.top + BOX.height / 2;
  const midX = BOX.left + BOX.width / 2;
  const cell = (variant, value, mapping, points) => ({
    ...detailCase("borderImage", value, mapping, [box(value)], points),
    cell: `style.borderImage=${variant}`,
  });
  return [
    cell("nineSlice", nineSlice(), "the slices replace the border lines; the middle is not drawn without fill",
      [[BOX.left + 10, midY, DECO_RED], [midX, BOX.top + 10, GREEN], [right - 10, midY, "#000000"],
        [midX, midY, DECO_WHITE]]),
    cell("nineSlice:fill", nineSlice({ fill: true }), "fill draws the middle slice inside the borders",
      [[midX, midY, GREEN], [BOX.left + 10, midY, DECO_RED]]),
    cell("nineSlice:outset", nineSlice({ outset: edges({ value: 10, unit: "px" }) }),
      "outset grows the border image area beyond the border box",
      [[BOX.left - 5, midY, DECO_RED], [right + 5, midY, "#000000"], [BOX.left + 25, midY, DECO_WHITE]]),
    // The top slice is 80×20 and the top edge is 120px long, so one whole tile fits with
    // 20px of space on each side.
    cell("nineSlice:space", nineSlice({ repeat: { x: "space", y: "stretch" } }),
      "space tiles whole slices and shares the remaining length between them",
      [[BOX.left + 30, BOX.top + 10, DECO_WHITE], [midX, BOX.top + 10, GREEN], [right - 30, BOX.top + 10, DECO_WHITE]]),
    cell("none", keyword("none"), "none keeps the border lines",
      [[BOX.left + 10, midY, MAGENTA], [midX, BOX.top + 10, MAGENTA]]),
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
    ...vectorCompositionCases(),
    ...detailCases(),
    fillLayersCase(),
    ...transformCases(),
    ...textRuleCases(),
    ...effectCases(),
    ...borderStyleCases(),
    ...outlineStyleCases(),
    ...boxShadowCases(),
    ...cornerShapeCases(),
    ...borderImageCases(),
    ...gapDecorationCases(),
  ];
}
