// Generate the style support matrix from code and versioned rule data. No support
// status, property list, or count is handwritten here.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { Ajv2020 } from "ajv/dist/2020.js";

export type ExpandSupportFacts = {
  modelProperties: { property: string; cssProperty: string | null }[];
  chromeProperties: {
    cssProperty: string;
    handled: boolean;
    modelProperties: string[];
    affectedModelProperties: string[];
    decomposedCssProperties: string[];
    logicalCompetitors: string[];
    effectiveModelProperties: string[];
  }[];
};

export type LayoutSupportFacts = {
  modelProperties: { property: string; affectsGeometry: boolean; inherited: boolean }[];
};

export type CssEffectEntry = {
  affectsPaint: boolean;
  affectsLayout: boolean;
  category: string;
};

export type RendererCellStatus = "supported" | "unsupported";
export type RendererCell = { cell: string; status: string; reason?: string };
export type RendererMatrix = { cells: RendererCell[] };

export type SupportMatrixInput = {
  expandFacts: ExpandSupportFacts;
  layoutFacts: LayoutSupportFacts;
  cssEffects: Record<string, CssEffectEntry>;
  renderers: Record<string, RendererMatrix>;
  // Null when apps/canvas/src/features/model/directCss.ts is absent. The legacy
  // Canvas column is then omitted; viewerCssProperty stays null so the schema
  // does not need a new field.
  viewerCss: Record<string, string> | null;
  inputConverterEntries: string[];
};

// Platform id written by rules/render/gpui.json. The viewer column reads that
// matrix plus dui-layout geometry consumption. It is not a handwritten status list.
export const GPUI_VIEWER_PLATFORM = "gpui";
export const CANVAS_DIRECT_CSS_PATH = "apps/canvas/src/features/model/directCss.ts";
const CANVAS_DIRECT_CSS_SPECIFIER = "../apps/canvas/src/features/model/directCss.ts";

export type CanvasDirectCssModule = { directCss?: unknown };

export type GpuiViewerSummary = {
  layout: number;
  paint: number;
  unsupported: number;
  unrecorded: number;
};

export type CssEffectFact = {
  cssProperty: string;
  category: string;
  affectsPaint: boolean;
  affectsLayout: boolean;
  classified: boolean;
};

export type RendererCount = { supported: number; total: number };
export type RendererCellSupport = { status: RendererCellStatus; reason?: string };

export type ModelPropertyRow = {
  property: string;
  canonicalCssProperty: string | null;
  directChromeCssInputNames: string[];
  effectiveChromeCssInputNames: string[];
  cssInputNames: string[];
  effectClasses: string[];
  effectDetails: CssEffectFact[];
  affectsGeometry: boolean;
  inherited: boolean;
  renderers: Record<string, RendererCount>;
  viewerCssProperty: string | null;
};

export type NonStyleCellRow = {
  cell: string;
  renderers: Record<string, RendererCellSupport>;
};

export type SupportMatrix = {
  schemaVersion: 1;
  inputConverters: { registryPattern: string; entries: string[] };
  modelProperties: ModelPropertyRow[];
  styleGaps: CssEffectFact[];
  nonStyleCells: NonStyleCellRow[];
  summary: {
    modelProperties: number;
    chromePropertiesMeasured: number;
    unmappedChromeProperties: number;
    modelPropertiesWithoutRendererSupport: number;
    inputConverterRegistryEntries: number;
    renderers: Record<string, RendererCount>;
  };
};

export type RendererSummary = {
  styleCounts: Map<string, RendererCount>;
  nonStyleCells: Map<string, RendererCellSupport>;
};

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

export function parseCanvasDirectCss(value: unknown): Record<string, string> {
  if (!isRecord(value)) {
    throw new Error(`${CANVAS_DIRECT_CSS_PATH} does not export a directCss object`);
  }
  const viewerCss: Record<string, string> = {};
  for (const [property, cssProperty] of Object.entries(value)) {
    if (typeof cssProperty !== "string" || cssProperty.length === 0) {
      throw new Error(`${CANVAS_DIRECT_CSS_PATH} directCss.${property} is not a CSS property name`);
    }
    viewerCss[property] = cssProperty;
  }
  return viewerCss;
}

// Existence check first so deleting apps/canvas does not evaluate the import.
export async function loadCanvasDirectCss(
  rootDir: string,
  importer?: (specifier: string) => Promise<CanvasDirectCssModule>,
): Promise<Record<string, string> | null> {
  if (!existsSync(join(rootDir, CANVAS_DIRECT_CSS_PATH))) return null;
  const loaded = importer
    ? await importer(CANVAS_DIRECT_CSS_SPECIFIER)
    : ((await import("../apps/canvas/src/features/model/directCss.ts")) as CanvasDirectCssModule);
  return parseCanvasDirectCss(loaded.directCss);
}

const sortedUnique = (values: Iterable<string>): string[] => [...new Set(values)].sort();

export function effectForCssProperty(
  cssProperty: string,
  effects: Record<string, CssEffectEntry>,
): CssEffectFact {
  const entry = effects[cssProperty];
  if (!entry) {
    return {
      cssProperty,
      category: "conservative",
      affectsPaint: true,
      affectsLayout: true,
      classified: false,
    };
  }
  return {
    cssProperty,
    category: entry.category,
    affectsPaint: entry.affectsPaint,
    affectsLayout: entry.affectsLayout,
    classified: true,
  };
}

function checkedStatus(cell: RendererCell): RendererCellStatus {
  if (cell.status !== "supported" && cell.status !== "unsupported") {
    throw new Error(`renderer cell ${cell.cell} has unknown status ${cell.status}`);
  }
  return cell.status;
}

export function summarizeRendererCells(cells: RendererCell[]): RendererSummary {
  const styleCounts = new Map<string, RendererCount>();
  const nonStyleCells = new Map<string, RendererCellSupport>();
  const seen = new Set<string>();
  for (const cell of cells) {
    if (seen.has(cell.cell)) throw new Error(`duplicate renderer cell ${cell.cell}`);
    seen.add(cell.cell);
    const status = checkedStatus(cell);
    if (cell.cell.startsWith("style.")) {
      const equals = cell.cell.indexOf("=", "style.".length);
      if (equals <= "style.".length) throw new Error(`malformed style cell ${cell.cell}`);
      const property = cell.cell.slice("style.".length, equals);
      const count = styleCounts.get(property) ?? { supported: 0, total: 0 };
      count.total += 1;
      if (status === "supported") count.supported += 1;
      styleCounts.set(property, count);
    } else {
      const support: RendererCellSupport = { status };
      if (cell.reason !== undefined) support.reason = cell.reason;
      nonStyleCells.set(cell.cell, support);
    }
  }
  return { styleCounts, nonStyleCells };
}

function addCount(target: RendererCount, addition: RendererCount): void {
  target.supported += addition.supported;
  target.total += addition.total;
}

export function buildSupportMatrix(input: SupportMatrixInput): SupportMatrix {
  const modelOrder: string[] = [];
  const modelProperties = new Set<string>();
  for (const row of input.expandFacts.modelProperties) {
    if (modelProperties.has(row.property)) {
      throw new Error(`duplicate model property ${row.property} in expansion facts`);
    }
    modelProperties.add(row.property);
    modelOrder.push(row.property);
  }

  const layoutByProperty = new Map<string, { affectsGeometry: boolean; inherited: boolean }>();
  for (const row of input.layoutFacts.modelProperties) {
    if (layoutByProperty.has(row.property)) {
      throw new Error(`duplicate model property ${row.property} in layout facts`);
    }
    if (!modelProperties.has(row.property)) {
      throw new Error(`layout facts contain unknown model property ${row.property}`);
    }
    layoutByProperty.set(row.property, {
      affectsGeometry: row.affectsGeometry,
      inherited: row.inherited,
    });
  }
  for (const property of modelOrder) {
    if (!layoutByProperty.has(property)) {
      throw new Error(`layout facts are missing model property ${property}`);
    }
  }

  if (input.viewerCss) {
    for (const property of Object.keys(input.viewerCss)) {
      if (!modelProperties.has(property)) {
        throw new Error(`viewer directCss contains unknown model property ${property}`);
      }
    }
  }

  const cssInputNames = new Map<string, Set<string>>();
  for (const row of input.expandFacts.modelProperties) {
    const names = new Set<string>();
    if (row.cssProperty !== null) names.add(row.cssProperty);
    cssInputNames.set(row.property, names);
  }

  const directChromeCssInputNames = new Map<string, Set<string>>();
  const effectiveChromeCssInputNames = new Map<string, Set<string>>();
  const seenChromeProperties = new Set<string>();
  for (const row of input.expandFacts.chromeProperties) {
    if (seenChromeProperties.has(row.cssProperty)) {
      throw new Error(`duplicate Chrome CSS property ${row.cssProperty}`);
    }
    seenChromeProperties.add(row.cssProperty);
    for (const property of [...row.modelProperties, ...row.effectiveModelProperties]) {
      if (!modelProperties.has(property)) {
        throw new Error(
          `Chrome CSS property ${row.cssProperty} maps to unknown model property ${property}`,
        );
      }
    }
    for (const property of row.modelProperties) {
      const inverse = directChromeCssInputNames.get(property) ?? new Set<string>();
      inverse.add(row.cssProperty);
      directChromeCssInputNames.set(property, inverse);
    }
    for (const property of row.effectiveModelProperties) {
      const inverse = effectiveChromeCssInputNames.get(property) ?? new Set<string>();
      inverse.add(row.cssProperty);
      effectiveChromeCssInputNames.set(property, inverse);
      cssInputNames.get(property)?.add(row.cssProperty);
    }
  }

  const rendererNames = Object.keys(input.renderers).sort();
  const rendererSummaries = new Map<string, RendererSummary>();
  for (const name of rendererNames) {
    rendererSummaries.set(name, summarizeRendererCells(input.renderers[name].cells));
  }

  const rows: ModelPropertyRow[] = input.expandFacts.modelProperties.map((fact) => {
    const layout = layoutByProperty.get(fact.property);
    if (!layout) throw new Error(`layout facts are missing model property ${fact.property}`);
    const names = [...(cssInputNames.get(fact.property) ?? new Set<string>())].sort();
    const directInverseNames = [
      ...(directChromeCssInputNames.get(fact.property) ?? new Set<string>()),
    ].sort();
    const effectiveInverseNames = [
      ...(effectiveChromeCssInputNames.get(fact.property) ?? new Set<string>()),
    ].sort();
    const effectDetails = names.map((name) => effectForCssProperty(name, input.cssEffects));
    const effectClasses = sortedUnique(effectDetails.map((effect) => effect.category));
    const renderers: Record<string, RendererCount> = {};
    for (const renderer of rendererNames) {
      const count = rendererSummaries.get(renderer)?.styleCounts.get(fact.property);
      renderers[renderer] = count ? { ...count } : { supported: 0, total: 0 };
    }
    return {
      property: fact.property,
      canonicalCssProperty: fact.cssProperty,
      directChromeCssInputNames: directInverseNames,
      effectiveChromeCssInputNames: effectiveInverseNames,
      cssInputNames: names,
      effectClasses,
      effectDetails,
      affectsGeometry: layout.affectsGeometry,
      inherited: layout.inherited,
      renderers,
      viewerCssProperty: input.viewerCss?.[fact.property] ?? null,
    };
  });

  const rendererTotals: Record<string, RendererCount> = {};
  for (const renderer of rendererNames) rendererTotals[renderer] = { supported: 0, total: 0 };
  for (const row of rows) {
    for (const renderer of rendererNames)
      addCount(rendererTotals[renderer], row.renderers[renderer]);
  }

  const styleGaps = input.expandFacts.chromeProperties
    .filter((row) => row.effectiveModelProperties.length === 0)
    .map((row) => effectForCssProperty(row.cssProperty, input.cssEffects))
    .sort((left, right) => left.cssProperty.localeCompare(right.cssProperty));

  const nonStyleNames = new Set<string>();
  for (const summary of rendererSummaries.values()) {
    for (const cell of summary.nonStyleCells.keys()) nonStyleNames.add(cell);
  }
  const nonStyleCells: NonStyleCellRow[] = [...nonStyleNames].sort().map((cell) => {
    const renderers: Record<string, RendererCellSupport> = {};
    for (const renderer of rendererNames) {
      const support = rendererSummaries.get(renderer)?.nonStyleCells.get(cell);
      if (support) renderers[renderer] = { ...support };
    }
    return { cell, renderers };
  });

  const entries = sortedUnique(input.inputConverterEntries);
  return {
    schemaVersion: 1,
    inputConverters: {
      registryPattern: "rules/input/*.json",
      entries,
    },
    modelProperties: rows,
    styleGaps,
    nonStyleCells,
    summary: {
      modelProperties: rows.length,
      chromePropertiesMeasured: input.expandFacts.chromeProperties.length,
      unmappedChromeProperties: styleGaps.length,
      modelPropertiesWithoutRendererSupport: rows.filter((row) =>
        rendererNames.every((renderer) => row.renderers[renderer].supported === 0),
      ).length,
      inputConverterRegistryEntries: entries.length,
      renderers: rendererTotals,
    },
  };
}

function sortKeys(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(sortKeys);
  if (!isRecord(value)) return value;
  return Object.fromEntries(
    Object.keys(value)
      .sort()
      .map((key) => [key, sortKeys(value[key])]),
  );
}

export function stableStringify(value: unknown): string {
  return `${JSON.stringify(sortKeys(value), null, 2)}\n`;
}

const markdownText = (value: string): string => value.replaceAll("|", "\\|").replaceAll("\n", " ");
const code = (value: string): string => `\`${markdownText(value)}\``;
const yesNo = (value: boolean): string => (value ? "yes" : "no");

// `layout` is the dui-layout consumption mark. The fraction, when present, is the
// gpui matrix style-cell count for that property. Neither value is a handwritten list.
export function formatGpuiViewerCell(
  affectsGeometry: boolean,
  paint: RendererCount | undefined,
): string {
  const count = paint ?? { supported: 0, total: 0 };
  if (affectsGeometry) {
    return count.total > 0 ? `layout ${count.supported}/${count.total}` : "layout";
  }
  if (count.total > 0) return `${count.supported}/${count.total}`;
  return "—";
}

export function summarizeGpuiViewer(matrix: SupportMatrix): GpuiViewerSummary {
  const summary: GpuiViewerSummary = { layout: 0, paint: 0, unsupported: 0, unrecorded: 0 };
  for (const row of matrix.modelProperties) {
    const count = row.renderers[GPUI_VIEWER_PLATFORM] ?? { supported: 0, total: 0 };
    if (row.affectsGeometry) summary.layout += 1;
    else if (count.supported > 0) summary.paint += 1;
    else if (count.total > 0) summary.unsupported += 1;
    else summary.unrecorded += 1;
  }
  return summary;
}

export type SupportMatrixMarkdownOptions = {
  // False omits the deprecated Canvas column. Default: show it when any row has a mapping.
  canvasViewer?: boolean;
};

function tableRow(cells: string[]): string {
  return `| ${cells.map(markdownText).join(" | ")} |`;
}

export function renderSupportMatrixMarkdown(
  matrix: SupportMatrix,
  options: SupportMatrixMarkdownOptions = {},
): string {
  const showCanvas =
    options.canvasViewer ?? matrix.modelProperties.some((row) => row.viewerCssProperty !== null);
  const rendererNames = Object.keys(matrix.summary.renderers).sort();
  const gpuiViewer = summarizeGpuiViewer(matrix);
  const lines: string[] = [
    "English | [简体中文](../zh-CN/support-matrix.md) | [한국어](../ko/support-matrix.md)",
    "",
    "# Style support matrix",
    "",
    "Generated by scripts/support-matrix.mts — do not edit.",
    "",
    "Every status in this page is regenerated from code or versioned rule data. `conservative` is the documented default effect class for a CSS property absent from `crates/dui-css/rules/css-property-effects.v1.json`: it is treated as affecting both paint and layout. When several CSS input names map to one model property, the effect column is the sorted set of their classes.",
    "",
    "## Generation inputs",
    "",
    "- Model property names and order: `$defs.styleProperty.enum` in `schemas/source-model.v1.schema.json`, deserialized through `dui_core::source_model::StyleProperty` by the Rust support-facts examples.",
    "- CSS mappings: `crates/dui-expand/src/cascade.rs` and `crates/dui-css/src/properties.rs`, queried through public functions by `crates/dui-expand/examples/support_facts.rs`. The example recursively follows shorthand decomposition with the CSS-wide value `initial`, consults the cascade's logical/physical competitor registry, and combines those facts with `dui-css` property coverage into an effective property-level concept mapping. Table 2 uses that mapping, not the expansion longhand predicate alone, because the predicate also covers evidence-only inputs such as `writing-mode`.",
    "- Layout facts: `dui_layout::property_affects_geometry` and `dui_layout::inherited`, queried by `crates/dui-layout/examples/support_facts.rs`.",
    "- CSS effect classes: `crates/dui-css/rules/css-property-effects.v1.json`.",
    "- Renderer support: `rules/render/*.json` cells. A Table 1 renderer cell shows `supported/total` for rows whose cell name starts with `style.<property>=`.",
    "- GPUI viewer: `rules/render/gpui.json` (platform `gpui`) plus `dui-layout` geometry consumption (`affectsGeometry`, already queried by `crates/dui-layout/examples/support_facts.rs`). A Table 1 GPUI viewer cell is `layout <supported>/<total>` when the property affects geometry and that matrix has style cells for it, `layout` when it affects geometry and the matrix has no style cells, `<supported>/<total>` when it does not affect geometry and the matrix has style cells, and `—` when neither source records the property. The fraction counts `style.<property>=` cells. No cell in this column is handwritten. The machine-readable inputs are `affectsGeometry` and `renderers.gpui`.",
    showCanvas
      ? "- Canvas viewer (deprecated): `apps/canvas/src/features/model/directCss.ts` is present, so this page still includes the column. The generator loads that module with a dynamic import after an existence check. The column records only whether the direct mapping has an entry; special viewer composition outside the direct map is not counted. Removing `apps/canvas` omits the column and sets every `viewerCssProperty` to null."
      : "- Canvas viewer (deprecated): `apps/canvas/src/features/model/directCss.ts` is absent, so this page omits the column and every `viewerCssProperty` is null. The generator checks for the file and loads it only when it exists.",
    "- Slice boundary: runtime-input answers, silent fallback rows, source-preview primitive coverage, and real-app aggregate counts are outside this generated page.",
  ];

  if (matrix.inputConverters.entries.length === 0) {
    lines.push(
      "- Native input converters: no files match `rules/input/*.json`. No native style converter exists yet: the Swift and Flutter map adapters emit no styles, so this matrix has no native input rows.",
    );
  } else {
    lines.push(
      `- Native input converter registry entries: ${matrix.inputConverters.entries.map(code).join(", ")}. This slice does not interpret converter entries, so it has no native input rows.`,
    );
  }

  lines.push(
    "",
    "## Summary",
    "",
    `- Model properties: ${matrix.summary.modelProperties}`,
    `- Measured Chrome CSS properties: ${matrix.summary.chromePropertiesMeasured}`,
    `- Measured Chrome CSS properties with no model mapping: ${matrix.summary.unmappedChromeProperties}`,
    `- Model properties with zero supported renderer cells anywhere: ${matrix.summary.modelPropertiesWithoutRendererSupport}`,
    `- Native input converter registry entries: ${matrix.summary.inputConverterRegistryEntries}`,
    "",
    "| Renderer | Supported / total style cells in Table 1 |",
    "|---|---:|",
  );
  for (const renderer of rendererNames) {
    const total = matrix.summary.renderers[renderer];
    lines.push(tableRow([code(renderer), `${total.supported}/${total.total}`]));
  }

  lines.push(
    "",
    "GPUI viewer rows use the Table 1 derivation. `layout` rows are properties `dui-layout` consumes. Paint-only rows do not affect geometry and have at least one supported `gpui` style cell. Unsupported rows do not affect geometry and have only unsupported `gpui` style cells. Unrecorded rows have neither geometry consumption nor a `gpui` style cell.",
    "",
    `- Consumed by dui-layout: ${gpuiViewer.layout}`,
    `- Paint only: ${gpuiViewer.paint}`,
    `- Unsupported gpui style cells and no geometry consumption: ${gpuiViewer.unsupported}`,
    `- Recorded by neither source: ${gpuiViewer.unrecorded}`,
  );

  lines.push(
    "",
    "## Table 1: model style properties",
    "",
    "`CSS input names` is the sorted union of the canonical model-to-CSS spelling and the measured Chrome spellings whose queried effective model-property mapping contains the row. This is a property-level concept mapping, not a value-level proof: writing-direction-sensitive spellings can appear beside both competing model concepts, and the renderer cells still record which value kinds draw. The machine-readable output keeps the direct expansion inverse, the effective inverse, and the canonical spelling separately as `directChromeCssInputNames`, `effectiveChromeCssInputNames`, and `canonicalCssProperty`.",
    "",
    tableRow([
      "Model property",
      "CSS input names",
      "Effect class",
      "Affects geometry",
      "Inherited",
      ...rendererNames,
      "GPUI viewer",
      ...(showCanvas ? ["Canvas viewer"] : []),
    ]),
    tableRow([
      "---",
      "---",
      "---",
      "---",
      "---",
      ...rendererNames.map(() => "---:"),
      "---",
      ...(showCanvas ? ["---"] : []),
    ]),
  );

  for (const row of matrix.modelProperties) {
    lines.push(
      tableRow([
        code(row.property),
        row.cssInputNames.length ? row.cssInputNames.map(code).join(", ") : "—",
        row.effectClasses.length ? row.effectClasses.join(", ") : "—",
        yesNo(row.affectsGeometry),
        yesNo(row.inherited),
        ...rendererNames.map((renderer) => {
          const count = row.renderers[renderer];
          return `${count.supported}/${count.total}`;
        }),
        formatGpuiViewerCell(row.affectsGeometry, row.renderers[GPUI_VIEWER_PLATFORM]),
        ...(showCanvas ? [yesNo(row.viewerCssProperty !== null)] : []),
      ]),
    );
  }

  lines.push(
    "",
    "## Table 2: measured Chrome CSS properties without a model mapping",
    "",
    "Rows are measured Chrome CSS property names whose queried effective model-property mapping is empty, sorted by name. This is a model-vocabulary gap query; it is not a claim about whether a shorthand or evidence-only spelling participates in cascade processing. Rows preserve the measured spellings: the generator does not infer vendor-prefix equivalence outside the queried alias and mapping registries.",
    "",
    "| Chrome CSS property | Effect class |",
    "|---|---|",
  );
  for (const gap of matrix.styleGaps) {
    lines.push(tableRow([code(gap.cssProperty), gap.category]));
  }

  lines.push(
    "",
    "## Non-style renderer cells",
    "",
    "These are the non-`style.*` cells present in the renderer matrices. The machine-readable output carries unsupported reasons when the renderer matrix records them.",
    "",
    tableRow(["Cell", ...rendererNames]),
    tableRow(["---", ...rendererNames.map(() => "---")]),
  );
  for (const row of matrix.nonStyleCells) {
    lines.push(
      tableRow([
        code(row.cell),
        ...rendererNames.map((renderer) => row.renderers[renderer]?.status ?? "—"),
      ]),
    );
  }

  return `${lines.join("\n")}\n`;
}

const root = resolve(import.meta.dirname, "..");

function readJson(path: string): unknown {
  return JSON.parse(readFileSync(join(root, path), "utf8"));
}

// Each crate names its example after itself so a workspace build does not emit two
// binaries with the same output filename.
function runCargoExample(crate: string, args: string[]): unknown {
  const example = `${crate.replace(/^dui-/, "")}-support-facts`;
  const output = execFileSync(
    "cargo",
    ["run", "--locked", "-q", "-p", crate, "--example", example, "--", ...args],
    { cwd: root, encoding: "utf8", maxBuffer: 32 * 1024 * 1024 },
  );
  return JSON.parse(output);
}

function inputConverterEntries(): string[] {
  const directory = join(root, "rules/input");
  if (!existsSync(directory)) return [];
  return readdirSync(directory, { withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith(".json"))
    .map((entry) => `rules/input/${entry.name}`)
    .sort();
}

function rendererMatrices(): Record<string, RendererMatrix> {
  const directory = join(root, "rules/render");
  const entries = readdirSync(directory, { withFileTypes: true })
    .filter(
      (entry) => entry.isFile() && entry.name.endsWith(".json") && entry.name !== "schema.json",
    )
    .map((entry) => entry.name)
    .sort();
  const renderers: Record<string, RendererMatrix> = {};
  for (const file of entries) {
    const data = readJson(`rules/render/${file}`);
    if (!isRecord(data) || typeof data.platform !== "string" || !Array.isArray(data.cells)) {
      throw new Error(`rules/render/${file} is not a renderer matrix`);
    }
    if (renderers[data.platform]) {
      throw new Error(`duplicate renderer platform ${data.platform}`);
    }
    renderers[data.platform] = data as unknown as RendererMatrix;
  }
  return renderers;
}

async function generationInput(): Promise<SupportMatrixInput> {
  const effectsFile = readJson("crates/dui-css/rules/css-property-effects.v1.json");
  if (!isRecord(effectsFile) || !isRecord(effectsFile.properties)) {
    throw new Error("css-property-effects.v1.json has no properties object");
  }
  return {
    expandFacts: runCargoExample("dui-expand", [
      "schemas/source-model.v1.schema.json",
      "rules/browser-chromium-support.v1.json",
    ]) as ExpandSupportFacts,
    layoutFacts: runCargoExample("dui-layout", []) as LayoutSupportFacts,
    cssEffects: effectsFile.properties as Record<string, CssEffectEntry>,
    renderers: rendererMatrices(),
    viewerCss: await loadCanvasDirectCss(root),
    inputConverterEntries: inputConverterEntries(),
  };
}

async function generatedOutputs(): Promise<{ path: string; text: string }[]> {
  const input = await generationInput();
  const matrix = buildSupportMatrix(input);
  const schema = readJson("rules/support-matrix.schema.json");
  const ajv = new Ajv2020({ allErrors: true, strict: true, strictRequired: false });
  const validate = ajv.compile(schema as object);
  if (!validate(matrix)) {
    throw new Error(
      `generated support matrix does not match its schema:\n${ajv.errorsText(validate.errors, { separator: "\n" })}`,
    );
  }
  return [
    { path: "rules/support-matrix.v1.json", text: stableStringify(matrix) },
    {
      path: "docs/en/support-matrix.md",
      text: renderSupportMatrixMarkdown(matrix, { canvasViewer: input.viewerCss !== null }),
    },
  ];
}

async function main(): Promise<void> {
  const check = process.argv.includes("--check");
  const outputs = await generatedOutputs();
  const diffs: string[] = [];
  for (const output of outputs) {
    let current: string | null = null;
    try {
      current = readFileSync(join(root, output.path), "utf8");
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
    }
    if (current !== output.text) diffs.push(output.path);
  }
  if (check) {
    if (diffs.length) {
      console.error(`support matrix drift: ${diffs.join(", ")}`);
      process.exitCode = 1;
      return;
    }
    console.log(JSON.stringify({ ok: true, checked: outputs.map((output) => output.path) }));
    return;
  }
  for (const output of outputs) writeFileSync(join(root, output.path), output.text);
  console.log(JSON.stringify({ ok: true, written: outputs.map((output) => output.path) }));
}

const isMain =
  process.argv[1] !== undefined && resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  main().catch((error: unknown) => {
    console.error(error);
    process.exitCode = 1;
  });
}
