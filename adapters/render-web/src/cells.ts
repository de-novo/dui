import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { CLIP_SHAPE_FORMS, clipShapeCellValue } from "./clip-shape-values.js";
import { IMAGE_FORMS, imageCellValue } from "./image-values.js";

export type Json = Record<string, any>;

export type CellValue =
  | { kind: "keyword"; keyword: string }
  | { kind: "length"; unit: string; value?: number }
  | { kind: "clamp" }
  | { kind: "number" }
  | { kind: "color" }
  | { kind: "tracks" }
  | { kind: "track"; trackKind: string }
  | { kind: "gridAreas" }
  | { kind: "gridLine" }
  | { kind: "transforms" }
  | { kind: "transform"; operation: string }
  | { kind: "filters" }
  | { kind: "filter"; operation: string }
  | { kind: "fillLayers" }
  | { kind: "clipShape"; shape: string }
  | { kind: "image"; form: string }
  | { kind: "scrollbarColor" }
  | { kind: "fontFeatures" }
  | { kind: "fontVariationAxes" }
  | { kind: "dashPattern" }
  | { kind: "borderSpacing" }
  | { kind: "position"; form: string }
  | { kind: "text" }
  | { kind: "textShadows" }
  | { kind: "inherit" }
  | { kind: "token" }
  | { kind: "unresolved"; text?: string; reason?: string; refinement?: Json };

export type Cell = {
  id: string;
  group: "style" | "when" | "node" | "role" | "motion.trigger" | "motion.easing" | "input";
  property?: string;
  value?: CellValue;
  name?: string;
};

export type PropertyAcceptance = {
  keywords: string[];
  freeText: boolean;
  /** Text the model writes as a quoted string, such as a family name or a language. */
  quotedText: boolean;
  textShadows: boolean;
  lengthUnits: string[];
  clamp: boolean;
  number: boolean;
  color: boolean;
  tracks: boolean;
  gridAreas: boolean;
  gridLine: boolean;
  transforms: boolean;
  filters: boolean;
  fillLayers: boolean;
  clipShape: boolean;
  /** The clip shape forms of `CLIP_SHAPE_FORMS` the property holds. */
  clipShapeForms: string[];
  /** An image or a gradient, as `IMAGE_FORMS` tests them. */
  image: boolean;
  scrollbarColor: boolean;
  fontFeatures: boolean;
  fontVariationAxes: boolean;
  dashPattern: boolean;
  borderSpacing: boolean;
  position: boolean;
  unresolved: boolean;
  inherit: boolean;
};

/**
 * The functions of a `filters` value that CSS has (Filter Effects 1 §13), one cell each; the
 * model's others have no CSS function and the adapter reports them.
 */
export const CSS_FILTER_FUNCTIONS = [
  "blur",
  "brightness",
  "contrast",
  "dropShadow",
  "grayscale",
  "hueRotate",
  "invert",
  "opacity",
  "saturate",
  "sepia",
];

export const adapterRoot = resolve(import.meta.dirname, "..");
export const repoRoot = resolve(adapterRoot, "..", "..");
export const validatorBinary = resolve(
  adapterRoot,
  "model-validator/target/debug/dui-render-web-model-validator",
);

export function cellFileName(cell: string): string {
  return `${cell.replaceAll("=", "--").replaceAll(":", "@")}.json`;
}

/** Asks the model validator, which links the model itself, and returns its answer. */
function askModel(command: string, input: unknown): Json {
  const stdout = execFileSync(validatorBinary, [command], {
    input: JSON.stringify(input),
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  const parsed = JSON.parse(stdout) as Json;
  if (!parsed.ok) throw new Error(`model validator ${command} failed`);
  return parsed;
}

/** Every word the keyword values of the properties are made of, each once. */
function candidateKeywords(properties: string[]): string[] {
  const words = askModel("keywords", properties).keywords as string[][];
  return [...new Set(words.flat())];
}

function probe(cases: Json[]): boolean[] {
  const parsed = askModel("probe", cases) as { results: { index: number; valid: boolean }[] };
  return cases.map((_, index) => parsed.results[index]?.valid === true);
}

export function deriveAcceptance(): {
  properties: string[];
  lengthUnits: string[];
  roles: string[];
  acceptance: Map<string, PropertyAcceptance>;
} {
  const schema = JSON.parse(
    readFileSync(resolve(repoRoot, "schemas/source-model.v1.schema.json"), "utf8"),
  ) as Json;
  const properties = schema.$defs.styleProperty.enum as string[];
  const lengthUnits = schema.$defs.length.properties.unit.enum as string[];
  const roles = schema.$defs.elementRole.enum as string[];
  // The validator decides below which of the candidates each property takes.
  const keywords = candidateKeywords(properties);

  const cases: Json[] = [];
  const keys: {
    property: string;
    probe: string;
    keyword?: string;
    unit?: string;
    form?: string;
  }[] = [];
  const push = (
    property: string,
    probeName: string,
    value: Json,
    extra: { keyword?: string; unit?: string; form?: string } = {},
  ) => {
    keys.push({ property, probe: probeName, ...extra });
    cases.push({ property, value });
  };
  for (const property of properties) {
    for (const unit of lengthUnits) {
      push(property, "length", { kind: "length", value: 10, unit }, { unit });
    }
    push(property, "clamp", {
      kind: "clamp",
      min: { value: 1, unit: "px" },
      preferred: { value: 2, unit: "px" },
      max: { value: 3, unit: "px" },
    });
    push(property, "number", { kind: "number", value: 2 });
    push(property, "number", { kind: "number", value: 0.5 });
    push(property, "color", { kind: "color", value: "#112233" });
    push(property, "tracks", { kind: "tracks", tracks: [{ fr: 1 }] });
    push(property, "gridAreas", {
      kind: "gridAreas",
      rows: [
        [null, "aside"],
        ["footer", null],
      ],
    });
    push(property, "gridLine", { kind: "gridLine", name: "aside" });
    push(property, "transforms", { kind: "transforms", operations: [{ rotate: { degrees: 10 } }] });
    push(property, "filters", { kind: "filters", operations: [{ kind: "grayscale", amount: 1 }] });
    push(property, "fillLayers", {
      kind: "fillLayers",
      layers: [{ paint: { kind: "solid", color: "#112233" } }],
    });
    push(property, "dashPattern", {
      kind: "dashPattern",
      dashes: [
        { value: 4, unit: "px" },
        { value: 2, unit: "px" },
      ],
    });
    push(property, "clipShape", {
      kind: "clipShape",
      clips: [
        {
          shape: {
            inset: {
              top: { value: 4, unit: "px" },
              right: { value: 4, unit: "px" },
              bottom: { value: 4, unit: "px" },
              left: { value: 4, unit: "px" },
            },
          },
        },
      ],
    });
    for (const form of ["insetRound", ...CLIP_SHAPE_FORMS])
      push(property, "clipShapeForm", clipShapeCellValue(form), { form });
    push(property, "image", imageCellValue("linearGradient"));
    push(property, "scrollbarColor", {
      kind: "scrollbarColor",
      thumb: "#112233",
      track: "#445566",
    });
    push(property, "fontFeatures", {
      kind: "fontFeatures",
      settings: [{ tag: "tnum", value: 1 }],
    });
    push(property, "fontVariationAxes", {
      kind: "fontVariationAxes",
      axes: [{ tag: "wght", value: 500, origin: "font-matching" }],
    });
    push(property, "dashPattern", {
      kind: "dashPattern",
      dashes: [
        { value: 8, unit: "px" },
        { value: 4, unit: "px" },
      ],
    });
    push(property, "borderSpacing", {
      kind: "borderSpacing",
      horizontal: { kind: "dimension", value: 10, unit: "px" },
      vertical: { kind: "dimension", value: 10, unit: "px" },
    });
    push(property, "position", {
      kind: "position",
      x: { alignment: 0.5 },
      y: { alignment: 0.5 },
    });
    push(property, "unresolved", { kind: "unresolved", text: "probe", reason: "probe" });
    push(property, "inherit", { kind: "keyword", value: "inherit" });
    push(property, "freeText", { kind: "keyword", value: "zz-free-text-probe" });
    push(property, "quotedText", { kind: "keyword", value: '"zz quoted probe"' });
    push(property, "textShadows", {
      kind: "textShadows",
      layers: [
        {
          x: { value: 1, unit: "px" },
          y: { value: -2, unit: "px" },
          blur: { value: 3, unit: "px" },
        },
      ],
    });
    for (const keyword of keywords) {
      push(property, "keyword", { kind: "keyword", value: keyword }, { keyword });
    }
  }
  const valid = probe(cases);
  const acceptance = new Map<string, PropertyAcceptance>();
  for (const property of properties) {
    acceptance.set(property, {
      keywords: [],
      freeText: false,
      quotedText: false,
      textShadows: false,
      lengthUnits: [],
      clamp: false,
      number: false,
      color: false,
      tracks: false,
      gridAreas: false,
      gridLine: false,
      transforms: false,
      filters: false,
      fillLayers: false,
      clipShape: false,
      clipShapeForms: [],
      image: false,
      scrollbarColor: false,
      fontFeatures: false,
      fontVariationAxes: false,
      dashPattern: false,
      borderSpacing: false,
      position: false,
      unresolved: false,
      inherit: false,
    });
  }
  keys.forEach((key, index) => {
    if (!valid[index]) return;
    const entry = acceptance.get(key.property);
    if (!entry) return;
    if (key.probe === "length" && key.unit) entry.lengthUnits.push(key.unit);
    else if (key.probe === "clamp") entry.clamp = true;
    else if (key.probe === "number") entry.number = true;
    else if (key.probe === "color") entry.color = true;
    else if (key.probe === "tracks") entry.tracks = true;
    else if (key.probe === "gridAreas") entry.gridAreas = true;
    else if (key.probe === "gridLine") entry.gridLine = true;
    else if (key.probe === "transforms") entry.transforms = true;
    else if (key.probe === "filters") entry.filters = true;
    else if (key.probe === "fillLayers") entry.fillLayers = true;
    else if (key.probe === "clipShape") entry.clipShape = true;
    else if (key.probe === "clipShapeForm" && key.form) entry.clipShapeForms.push(key.form);
    else if (key.probe === "image") entry.image = true;
    else if (key.probe === "scrollbarColor") entry.scrollbarColor = true;
    else if (key.probe === "fontFeatures") entry.fontFeatures = true;
    else if (key.probe === "fontVariationAxes") entry.fontVariationAxes = true;
    else if (key.probe === "dashPattern") entry.dashPattern = true;
    else if (key.probe === "borderSpacing") entry.borderSpacing = true;
    else if (key.probe === "position") entry.position = true;
    else if (key.probe === "unresolved") entry.unresolved = true;
    else if (key.probe === "inherit") entry.inherit = true;
    else if (key.probe === "freeText") entry.freeText = true;
    else if (key.probe === "quotedText") entry.quotedText = true;
    else if (key.probe === "textShadows") entry.textShadows = true;
    else if (key.probe === "keyword" && key.keyword && key.keyword !== "inherit")
      entry.keywords.push(key.keyword);
  });
  return { properties, lengthUnits, roles, acceptance };
}

export function deriveCells(): {
  cells: Cell[];
  roles: string[];
  acceptance: Map<string, PropertyAcceptance>;
} {
  const { properties, lengthUnits, roles, acceptance } = deriveAcceptance();
  const cells: Cell[] = [];
  const style = (property: string, value: CellValue, suffix: string) => {
    cells.push({ id: `style.${property}=${suffix}`, group: "style", property, value });
  };
  for (const property of properties) {
    const accepted = acceptance.get(property);
    if (!accepted) throw new Error(`missing acceptance for ${property}`);
    for (const unit of accepted.lengthUnits) {
      if (!lengthUnits.includes(unit)) throw new Error(`validator accepted unknown unit ${unit}`);
      style(property, { kind: "length", unit }, `length:${unit}`);
    }
    if (accepted.clamp) style(property, { kind: "clamp" }, "clamp");
    if (accepted.number) style(property, { kind: "number" }, "number");
    if (accepted.color) style(property, { kind: "color" }, "color");
    if (accepted.tracks) {
      style(property, { kind: "tracks" }, "tracks");
      for (const trackKind of ["length", "fr", "auto", "min-content", "max-content", "minmax"]) {
        style(property, { kind: "track", trackKind }, `tracks:${trackKind}`);
      }
    }
    if (accepted.gridAreas) style(property, { kind: "gridAreas" }, "gridAreas");
    if (accepted.gridLine) style(property, { kind: "gridLine" }, "gridLine");
    if (accepted.transforms) {
      style(property, { kind: "transforms" }, "transforms");
      for (const operation of ["translate", "scale", "rotate"]) {
        style(property, { kind: "transform", operation }, `transforms:${operation}`);
      }
    }
    if (accepted.filters) {
      style(property, { kind: "filters" }, "filters");
      for (const operation of CSS_FILTER_FUNCTIONS) {
        style(property, { kind: "filter", operation }, `filters:${operation}`);
      }
    }
    if (accepted.fillLayers) style(property, { kind: "fillLayers" }, "fillLayers");
    if (accepted.clipShape) {
      // Only the forms the property holds: an image crop is a view box, a border shape no
      // bare reference box.
      if (accepted.clipShapeForms.includes("insetRound"))
        style(property, { kind: "clipShape", shape: "insetRound" }, "clipShape");
      for (const shape of CLIP_SHAPE_FORMS) {
        if (accepted.clipShapeForms.includes(shape))
          style(property, { kind: "clipShape", shape }, `clipShape:${shape}`);
      }
    }
    if (accepted.image) {
      for (const form of IMAGE_FORMS) style(property, { kind: "image", form }, `image:${form}`);
    }
    if (accepted.scrollbarColor) style(property, { kind: "scrollbarColor" }, "scrollbarColor");
    if (accepted.fontFeatures) style(property, { kind: "fontFeatures" }, "fontFeatures");
    if (accepted.fontVariationAxes)
      style(property, { kind: "fontVariationAxes" }, "fontVariationAxes");
    if (accepted.dashPattern) style(property, { kind: "dashPattern" }, "dashPattern");
    if (accepted.borderSpacing) style(property, { kind: "borderSpacing" }, "borderSpacing");
    if (accepted.position) {
      style(property, { kind: "position", form: "keyword" }, "position");
      for (const form of ["percentage", "length", "edge-offset"]) {
        style(property, { kind: "position", form }, `position:${form}`);
      }
    }
    if (accepted.textShadows) style(property, { kind: "textShadows" }, "textShadows");
    if (accepted.freeText || accepted.quotedText) style(property, { kind: "text" }, "text");
    if (!accepted.freeText) {
      const keywords =
        property === "whiteSpace"
          ? ["normal", "pre", "nowrap", "pre-wrap", "pre-line", "break-spaces"]
          : accepted.keywords;
      for (const keyword of keywords) style(property, { kind: "keyword", keyword }, keyword);
    }
    style(property, { kind: "inherit" }, "inherit");
    style(property, { kind: "token" }, "token");
    if (accepted.unresolved) style(property, { kind: "unresolved" }, "unresolved");
  }
  for (const keyword of ["auto", "from-font"]) {
    cells.push({
      id: `style.textDecorationThickness=${keyword}`,
      group: "style",
      property: "textDecorationThickness",
      value: {
        kind: "unresolved",
        text: keyword,
        reason:
          keyword === "auto"
            ? "text-decoration-thickness auto requires user-agent or font metrics to choose a thickness"
            : "text-decoration-thickness from-font requires first-available-font underline metrics",
        refinement: { kind: "keyword", value: keyword },
      },
    });
  }
  for (const form of ["full", "line-only", "none"]) {
    cells.push({ id: `input.text-decoration=${form}`, group: "input", name: form });
  }
  // CSS Basic User Interface 4 §4.5: outline-offset is a signed length, but the
  // generic length cells are all positive, so cover the negative direction explicitly.
  cells.push({
    id: "style.outlineOffset=length:negative-px",
    group: "style",
    property: "outlineOffset",
    value: { kind: "length", unit: "px", value: -12 },
  });
  for (const condition of ["minWidth", "maxWidth", "interaction", "colorScheme", "expr"]) {
    cells.push({ id: `when.${condition}`, group: "when", name: condition });
  }
  cells.push({ id: "node.layer", group: "node", name: "layer" });
  for (const role of roles) cells.push({ id: `role.${role}`, group: "role", name: role });
  for (const trigger of ["state", "presence", "gesture", "scroll"]) {
    cells.push({ id: `motion.trigger.${trigger}`, group: "motion.trigger", name: trigger });
  }
  for (const easing of ["linear", "ease", "ease-in", "ease-out", "ease-in-out", "cubicBezier"]) {
    cells.push({ id: `motion.easing.${easing}`, group: "motion.easing", name: easing });
  }
  const ids = new Set<string>();
  for (const cell of cells) {
    if (ids.has(cell.id)) throw new Error(`duplicate derived cell ${cell.id}`);
    ids.add(cell.id);
  }
  return { cells, roles, acceptance };
}
