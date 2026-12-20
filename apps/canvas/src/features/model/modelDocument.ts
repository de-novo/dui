// Draw the versioned model in an inert document. Source tags and CSS never pass through.
// Attributes are written only from supported model props. Reserved viewer attributes stay put.
import { replayCanvasFrame } from "../../../../../adapters/render-web/src/canvas-frame.ts";
import { Ajv2020 } from "ajv/dist/2020.js";
import {
  readElementScroll,
  type ElementScroll,
} from "../../../../../adapters/render-web/src/element-scroll.ts";
import schema from "../../../../../schemas/source-model.v1.schema.json" with { type: "json" };
import {
  SVG_NAMESPACE,
  type SvgPropWrite,
  foldSvgAttributes,
  isOmittedSvgResourceTag,
  isSvgGeometryTag,
} from "./svgGeometry.ts";
import { directCss } from "./directCss.ts";

type Json = string | number | boolean | null | Json[] | { [key: string]: Json };
export type Expr =
  | { kind: "viewportMatches"; minWidth?: ModelLength; maxWidth?: ModelLength }
  | { kind: "context"; context: string; path?: string[] }
  | { kind: "record"; fields: Record<string, Expr>; base?: Expr }
  | { kind: "literal"; value: Json }
  | { kind: "slot"; slot: string; path?: string[] }
  | { kind: "item"; list: string; path?: string[] }
  | { kind: "binding"; name: string; path?: string[] }
  | { kind: "project"; source: Expr; parameter: string; body: Expr }
  | { kind: "selectRows"; source: Expr; field: string; equals: Expr; first: boolean }
  | { kind: "mapPairs"; source: Expr }
  | { kind: "entries"; source: Expr }
  | { kind: "array"; items: Expr[] }
  | { kind: "template"; node: Node }
  | { kind: "nodeValue"; node: Node }
  | { kind: "object"; properties: Record<string, Expr> }
  | { kind: "index"; object: Expr; key: Expr }
  | { kind: "optionalIndex"; object: Expr; key: Expr }
  | { kind: "unary"; operator: string; value: Expr }
  | { kind: "conditional"; condition: Expr; consequent: Expr; alternate: Expr }
  | { kind: "binary"; operator: string; left: Expr; right: Expr }
  | { kind: "undefined" }
  | { kind: "opaque"; text: string; reads?: Expr[] };
type TypeRef =
  | { kind: "boolean" | "string" | "number" | "node" | "function" }
  | { kind: "enum"; values: Json[] }
  | { kind: "array"; item: TypeRef }
  | { kind: "object"; schema: string }
  | { kind: "unknown"; text?: string };
type LengthUnit =
  | "px"
  | "rem"
  | "em"
  | "ch"
  | "ex"
  | "cap"
  | "ic"
  | "lh"
  | "rlh"
  | "percent"
  | "pt"
  | "dp"
  | "vw"
  | "vh"
  | "svw"
  | "svh"
  | "lvw"
  | "lvh"
  | "dvw"
  | "dvh"
  | "vmin"
  | "vmax"
  | "cqw"
  | "cqh"
  | "cqi"
  | "cqb"
  | "cqmin"
  | "cqmax"
  | "sp";
type ModelLength = { value: number; unit: LengthUnit };
type GridTrack =
  | ModelLength
  | "auto"
  | "min-content"
  | "max-content"
  | { fr: number }
  | { min: GridTrack; max: GridTrack };
type TransformOperation =
  | { translate: { x: ModelLength; y: ModelLength } }
  | { scale: { x: number; y: number } }
  | { rotate: { degrees: number } };
type FillAxisPosition = { alignment: number; offset?: ModelLength };
type FillPosition = { x: FillAxisPosition; y: FillAxisPosition };
type FillColorStop = { color: string; start?: ModelLength; end?: ModelLength };
type FillPaint = {
  kind: "solid" | "linearGradient" | "radialGradient" | "conicGradient" | "image";
  color?: string;
  angle?: number;
  stops?: FillColorStop[];
  repeating?: boolean;
  shape?: string;
  extent?: string;
  center?: FillPosition;
  fromAngle?: number;
  reference?: { kind?: string; url?: string };
};
type FillSize =
  | { kind: "auto" | "cover" | "contain" }
  | { kind: "explicit"; width?: ModelLength; height?: ModelLength };
type FillRepeat = { x: string; y: string };
type FillLayer = {
  paint: FillPaint;
  size?: FillSize;
  position?: FillPosition;
  repeat?: FillRepeat;
  clip?: string;
  origin?: string;
};
type ClipShapeRadius = string | ModelLength;
type ClipShapeCenterAxis = { alignment: number; offset?: ModelLength };
type ClipShapeCenter = { x: ClipShapeCenterAxis; y: ClipShapeCenterAxis };
type ClipShapeCorner = { x: ModelLength; y: ModelLength };
type ClipShapeCorners = {
  topLeft: ClipShapeCorner;
  topRight: ClipShapeCorner;
  bottomRight: ClipShapeCorner;
  bottomLeft: ClipShapeCorner;
};
type ClipShapeShape = {
  inset?: {
    top: ModelLength;
    right: ModelLength;
    bottom: ModelLength;
    left: ModelLength;
    round?: ClipShapeCorners;
  };
  xywh?: {
    x: ModelLength;
    y: ModelLength;
    width: ModelLength;
    height: ModelLength;
    round?: ClipShapeCorners;
  };
  rect?: {
    top: ModelLength | "auto";
    right: ModelLength | "auto";
    bottom: ModelLength | "auto";
    left: ModelLength | "auto";
    round?: ClipShapeCorners;
  };
  circle?: { radius?: ClipShapeRadius; center?: ClipShapeCenter };
  ellipse?: {
    radiusX?: ClipShapeRadius;
    radiusY?: ClipShapeRadius;
    center?: ClipShapeCenter;
  };
  polygon?: {
    fillRule?: string;
    round?: ModelLength;
    points: { x: ModelLength; y: ModelLength }[];
  };
  box?: string;
};
type ClipShapeClip = { shape: ClipShapeShape; referenceBox?: string };
type Value =
  | { kind: "length"; value: number; unit: LengthUnit }
  | {
      kind: "clamp";
      min: ModelLength;
      preferred: ModelLength;
      max: ModelLength;
    }
  | { kind: "number"; value: number }
  | { kind: "color"; value: string; css?: string }
  | { kind: "keyword"; value: string }
  | { kind: "tracks"; tracks: GridTrack[] }
  | { kind: "fillLayers"; layers: FillLayer[] }
  | { kind: "transforms"; operations: TransformOperation[] }
  | { kind: "clipShape"; clips: ClipShapeClip[] }
  | { kind: "fontFeatures"; settings: { tag: string; value: number }[] }
  | {
      kind: "fontVariationAxes";
      axes: { tag: string; value: number; origin?: string }[];
    }
  | { kind: "dashPattern"; dashes: ModelLength[] }
  | {
      kind: "image";
      paint: FillPaint;
      intrinsicWidth?: number;
      intrinsicHeight?: number;
      intrinsicRatio?: number;
    }
  | { kind: "token"; token: string; resolved?: Value }
  | { kind: "unresolved"; text: string; reason: string; refinement?: Value };
type Condition = {
  minWidth?: { value: number; unit: string };
  maxWidth?: { value: number; unit: string };
  interaction?: "hover" | "focus" | "pressed" | "disabled";
  colorScheme?: "light" | "dark";
  expr?: Expr;
  equals?: Json;
};
type Declaration = {
  property: string;
  value: Value;
  when?: Condition;
  from: { text: string; syntax?: string };
};
type Arm = {
  when: "otherwise" | { equals: Json } | { truthy: boolean };
  children?: Node[];
};
type ListMarkerPosition =
  | { kind: "inside" }
  | { kind: "outside" }
  | { kind: "unresolved"; reason: string };
type ListMarkerContent =
  | { kind: "none" }
  | { kind: "text"; text: string; counterStyle?: string }
  | { kind: "image"; image: Value }
  | { kind: "unresolved"; reason: string };
type ListMarkerFont =
  | {
      kind: "resolved";
      family: Value;
      size: Value;
      weight: Value;
      style: Value;
      letterSpacing: Value;
      lineHeight: Value;
      whiteSpace: Value;
      textTransform: Value;
      variantNumeric: Value;
    }
  | { kind: "unresolved"; reason: string };
type ListMarker = {
  position: ListMarkerPosition;
  content: ListMarkerContent;
  font: ListMarkerFont;
  color?: Value;
};

type ShadowRootEvidence = {
  version: number;
  mode: "open" | "closed";
  slotAssignment: "named" | "manual";
  projection: "represented" | "default-slot" | "empty-live-region" | "omitted";
  omittedCause?: "closed" | "truncated" | "unsupported";
  reason?: string;
  children?: ModelNode[];
  slots?: unknown[];
  styleSheets?: unknown[];
};

export type ModelNode = {
  id: string;
  kind:
    | "fragment"
    | "element"
    | "instance"
    | "text"
    | "branch"
    | "list"
    | "outlet"
    | "renderFunction"
    | "invoke"
    | "createElement"
    | "placeholder";
  tag?: string;
  module?: string;
  provides?: { context: string; value: Expr };
  component?: string;
  slot?: string;
  reason?: string;
  subject?: string;
  props?: Record<string, Expr>;
  propSources?: Expr[];
  children?: Node[];
  parts?: Expr[];
  on?: Expr;
  arms?: Arm[];
  source?: Expr;
  item?: string;
  itemType?: TypeRef;
  key?: Expr;
  parameters?: (
    | { kind: "identifier"; name: string }
    | { kind: "object"; properties: Record<string, string> }
  )[];
  callee?: Expr;
  arguments?: Expr[];
  style?: Declaration[];
  unresolvedStyle?: { cssProperty?: string; text: string; reason?: string }[];
  generatedText?: { before?: { text: string }; after?: { text: string } };
  marker?: ListMarker;
  shadowRoot?: ShadowRootEvidence;
};
type Node = ModelNode;
type Slot = {
  id: string;
  name: string;
  kind: string;
  type: TypeRef;
  optional?: boolean;
  initial?: Expr;
};
type Component = {
  location?: { file: string; start: number; end: number };
  id: string;
  name: string;
  root: Node;
  slots?: Slot[];
};
type DocumentElementStyle = { style?: Declaration[] };
export type Model = {
  executedDocument?: { url: string; servedRoot: string };
  schemaVersion: number;
  documentStyle?: {
    displayClasses?: Record<string, { className: string; declaration: Declaration }[]>;
    root?: DocumentElementStyle;
    body?: DocumentElementStyle;
    colorScheme?: "light" | "dark";
    externalStylesheets?: string[];
    styleEvidence?: {
      screen: string;
      observed?: string[];
      unreadableStylesheets?: { href: string; reason: string }[];
    }[];
    stylesheetContainers?: {
      stylesheet: string;
      stylesheetSha256: string;
      artifact: string;
      artifactSha256: string;
    }[];
    fontFaces?: {
      id: string;
      family: string;
      style?: string;
      weight?: string;
      stretch?: string;
      display?: string;
      unicodeRange?: string;
      stylesheet?: string;
      stylesheetSha256?: string;
      sources: (
        | {
            kind: "asset";
            path: string;
            asset: string;
            sha256: string;
            bytes: number;
            format?: string;
            license?: string;
          }
        | {
            kind: "external";
            url: string;
            format?: string;
            asset?: string;
            sha256?: string;
            bytes?: number;
            retrievedUrl?: string;
            license?: string;
          }
      )[];
    }[];
  };
  files?: Record<string, unknown>[];
  itemSchemas?: Record<string, unknown>[];
  tokens?: Record<string, unknown>[];
  edges?: Record<string, unknown>[];
  diagnostics?: unknown[];
  screens?: { id: string; name: string; route?: string; component: string }[];
  components?: Component[];
};

const validate = new Ajv2020({ strictRequired: false }).compile<Model>(schema);
export function decodeModel(model: unknown): Model {
  if (!validate(model) || !model.components?.length) throw Error("Invalid source model");
  return model;
}

export function decodeTrustedModel(model: unknown): Model {
  const candidate = model as Model | undefined;
  if (
    !candidate ||
    candidate.schemaVersion !== 1 ||
    !Array.isArray(candidate.files) ||
    !Array.isArray(candidate.components) ||
    candidate.components.length === 0
  ) {
    throw Error("Invalid source model");
  }
  return candidate;
}
export function readModel(text: string): Model {
  return decodeModel(JSON.parse(text));
}

export type ModelRenderContext = {
  /** Logical viewport width used to evaluate width conditions and viewport units in isolated cards. */
  width?: number;
  /** Logical viewport height for height-based viewport units in isolated cards. */
  height?: number;
  /** Initial user-agent font size for media thresholds and root font percentages. */
  initialFontSize?: number;
  colorScheme?: "light" | "dark";
  slotValues?: Record<string, Json>;
  expressionValues?: Record<string, Json>;
  /** Resolve a content-addressed archive asset for same-run font bytes. */
  assetUrl?: (asset: string) => string;
};
export type ModelRenderResult = CardRenderResult & {
  /** Full inert document, for the sandboxed model workbench iframe. */
  html: string;
};
export type CardRenderResult = {
  /** Style and body markup, for mounting in a shadow root inside a map card. */
  markup: string;
  /** Card-only evidence, indexed by the renderer's reserved markup attributes. */
  scrollPositions?: ElementScroll[];
  /** Logical viewport used for the isolated card document. */
  viewport: { width: number; height?: number };
  fontCss: string;
  /** Model facts that could not be drawn, with their source text where the model records it. */
  unresolved: string[];
};

/** The replaceable renderer boundary: a frozen versioned model in, inert drawing out. */
export interface SourceModelRenderer {
  renderCard?(model: Model, componentId: string, context?: ModelRenderContext): CardRenderResult;
  render(model: Model, componentId: string, context?: ModelRenderContext): ModelRenderResult;
}

// Preserve native text semantics (including bidi isolation and ruby) without
// promoting arbitrary source tags to elements. Props stay separately filtered.
const tags = new Set([
  ..."main section article header footer nav aside div blockquote details summary h1 h2 h3 h4 h5 h6 p pre".split(
    " ",
  ),
  ..."a abbr b bdi bdo br cite code data del dfn em i ins kbd mark q rp rt ruby s samp small span strong sub sup time u var wbr".split(
    " ",
  ),
  ..."button label input textarea select option progress meter ul ol li dl dt dd form output dialog".split(
    " ",
  ),
  ..."table caption thead tbody tfoot tr th td hr figure figcaption img".split(" "),
]);

/** Map a modeled HTML tag to a safe body-descendant container, or `undefined` if unsupported. */
export function safeModelElementTag(tag: string | undefined): string | undefined {
  if (!tag) return undefined;
  if (tag === "body") return "div";
  return tags.has(tag) ? tag : undefined;
}
const visualAttributes = new Set([
  "aria-label",
  "aria-sort",
  "aria-expanded",
  "aria-selected",
  "aria-checked",
  "aria-pressed",
  "aria-haspopup",
  "aria-busy",
  "role",
  "type",
  "checked",
  "disabled",
  "placeholder",
  "value",
  "selected",
  "multiple",
  "rows",
  "cols",
  "min",
  "max",
  "step",
  "alt",
  "title",
  "colspan",
  "rowspan",
  "for",
  "href",
  "width",
  "height",
  "open",
]);
const reservedViewerAttribute = /^(?:data-model-|data-dui-)/;
const sourceStateDataAttribute = /^data-[a-z0-9]+(?:-[a-z0-9]+)*$/;

/**
 * Value to write for one model prop on an inert card.
 * `null` leaves the attribute absent: unsupported names, reserved viewer names,
 * boolean false on non-ARIA attributes, and unknown values.
 */
export function mountedAttributeValue(name: string, raw: unknown): string | null {
  if (name === "lang") return typeof raw === "string" ? raw : null;
  if (name === "dir")
    return typeof raw === "string" && /^(ltr|rtl|auto)$/i.test(raw) ? raw.toLowerCase() : null;
  if (reservedViewerAttribute.test(name.toLowerCase())) return null;
  if (sourceStateDataAttribute.test(name)) {
    if (typeof raw === "boolean") return raw ? "true" : null;
    if (typeof raw === "string") return raw;
    if (typeof raw === "number" && Number.isFinite(raw)) return String(raw);
    return null;
  }
  if (!visualAttributes.has(name)) return null;
  if (typeof raw === "boolean") {
    if (name.startsWith("aria-")) return String(raw);
    return raw ? "" : null;
  }
  if (typeof raw === "string") return raw;
  if (typeof raw === "number" && Number.isFinite(raw)) return String(raw);
  return null;
}

const compositeProperties = new Set([
  "dotRadius",
  "dotColor",
  "tileWidth",
  "tileHeight",
  "shadowX",
  "shadowY",
  "shadowBlur",
  "shadowSpread",
  "shadowColor",
]);

const baseCss = `
[data-model-node]{list-style-type:none}
[data-dui-before]::before{content:attr(data-dui-before)}
[data-dui-after]::after{content:attr(data-dui-after)}
[data-dui-marker-content]::marker{content:attr(data-dui-marker-content)}
[data-dui-marker-font]::marker{font-family:var(--dui-marker-font-family);font-size:var(--dui-marker-font-size);font-weight:var(--dui-marker-font-weight);font-style:var(--dui-marker-font-style);letter-spacing:var(--dui-marker-letter-spacing);line-height:var(--dui-marker-line-height);white-space:var(--dui-marker-white-space);text-transform:var(--dui-marker-text-transform);font-variant-numeric:var(--dui-marker-variant-numeric);color:var(--dui-marker-color,currentColor)}
:host{display:block}.dui-placeholder{display:inline-block;max-width:100%;padding:1px 4px;border:1px dashed var(--dui-placeholder-border,#737373);border-radius:3px;background-color:var(--dui-placeholder-fill,#f5f5f5);background-image:repeating-linear-gradient(135deg,transparent 0,transparent 5px,var(--dui-placeholder-hatch,rgba(0,0,0,.045)) 5px,var(--dui-placeholder-hatch,rgba(0,0,0,.045)) 6px);font:11px/1.4 ui-monospace,monospace;overflow:hidden;vertical-align:baseline;position:relative}.dui-placeholder-reason{visibility:hidden}.dui-placeholder-content{position:absolute;inset:1px 4px;display:flex;align-items:center;justify-content:center;gap:3px;min-width:0;overflow:hidden;color:var(--dui-placeholder-ink,#404040);white-space:nowrap;pointer-events:none}.dui-placeholder-glyph{display:inline-flex;flex:0 0 auto;align-items:center;justify-content:center;width:12px;height:12px;border:1px dashed currentColor;border-radius:999px;font-size:9px;line-height:1;opacity:.82}.dui-placeholder-subject{display:block;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.dui-overlay{display:grid}.dui-overlay>*{grid-area:1/1}[data-model-module]{outline:1px dashed color-mix(in srgb,currentColor 24%,transparent);outline-offset:-1px}
`;

type LengthEnvironment = {
  width: number;
  height?: number;
  initialFontSize: number;
  rootFontSize: number;
  isolated: boolean;
};

const horizontalViewportUnits = new Set(["vw", "svw", "lvw", "dvw"]);
const verticalViewportUnits = new Set(["vh", "svh", "lvh", "dvh"]);

function viewportPx(length: ModelLength, width: number, height?: number): number | undefined {
  if (horizontalViewportUnits.has(length.unit)) return (length.value * width) / 100;
  if (verticalViewportUnits.has(length.unit))
    return height === undefined ? undefined : (length.value * height) / 100;
  if (length.unit === "vmin" || length.unit === "vmax") {
    if (height === undefined) return undefined;
    const base = length.unit === "vmin" ? Math.min(width, height) : Math.max(width, height);
    return (length.value * base) / 100;
  }
  return undefined;
}

function cssLength(length: ModelLength, env: LengthEnvironment): string | undefined {
  if (length.unit === "sp") return String(length.value) + "px";
  if (!env.isolated) {
    const units: Record<Exclude<LengthUnit, "sp">, string> = {
      px: "px",
      rem: "rem",
      em: "em",
      ch: "ch",
      ex: "ex",
      cap: "cap",
      ic: "ic",
      lh: "lh",
      rlh: "rlh",
      percent: "%",
      pt: "px",
      dp: "px",
      vw: "vw",
      vh: "vh",
      svw: "svw",
      svh: "svh",
      lvw: "lvw",
      lvh: "lvh",
      dvw: "dvw",
      dvh: "dvh",
      vmin: "vmin",
      vmax: "vmax",
      cqw: "cqw",
      cqh: "cqh",
      cqi: "cqi",
      cqb: "cqb",
      cqmin: "cqmin",
      cqmax: "cqmax",
    };
    return String(length.value) + units[length.unit];
  }
  if (
    length.unit === "cqw" ||
    length.unit === "cqh" ||
    length.unit === "cqi" ||
    length.unit === "cqb" ||
    length.unit === "cqmin" ||
    length.unit === "cqmax"
  )
    return String(length.value) + length.unit;
  if (length.unit === "percent") return String(length.value) + "%";
  if (length.unit === "em") return String(length.value) + "em";
  if (length.unit === "rem") return String(length.value * env.rootFontSize) + "px";
  if (length.unit === "px" || length.unit === "pt" || length.unit === "dp")
    return String(length.value) + "px";
  const resolved = viewportPx(length, env.width, env.height);
  return resolved === undefined ? undefined : String(resolved) + "px";
}

function gridTrackCss(track: GridTrack, env: LengthEnvironment): string | undefined {
  if (typeof track === "string") return track;
  if ("fr" in track) return `${track.fr}fr`;
  if ("min" in track) {
    const min = gridTrackCss(track.min, env);
    const max = gridTrackCss(track.max, env);
    return min && max ? `minmax(${min}, ${max})` : undefined;
  }
  return cssLength(track, env);
}

function cssValue(v: Value, env: LengthEnvironment): string | undefined {
  if (v.kind === "token") return v.resolved && cssValue(v.resolved, env);
  if (v.kind === "unresolved") return v.refinement && cssValue(v.refinement, env);
  if (v.kind === "length") return cssLength({ value: v.value, unit: v.unit }, env);
  if (v.kind === "clamp") {
    const parts = [v.min, v.preferred, v.max].map((part) => cssLength(part, env));
    return parts.every((part) => part !== undefined) ? `clamp(${parts.join(", ")})` : undefined;
  }
  if (v.kind === "number") return String(v.value);
  if (v.kind === "fontFeatures")
    return v.settings.length
      ? v.settings.map((setting) => `"${setting.tag}" ${setting.value}`).join(", ")
      : "normal";
  if (v.kind === "fontVariationAxes")
    return v.axes.length
      ? v.axes.map((axis) => `"${axis.tag}" ${axis.value}`).join(", ")
      : "normal";
  if (v.kind === "color") return String(v.css ?? v.value);
  if (v.kind === "keyword") {
    const keywords: Record<string, string> = {
      spaceBetween: "space-between",
      spaceAround: "space-around",
      spaceEvenly: "space-evenly",
      fill: "100%",
      fit: "fit-content",
    };
    return keywords[v.value] ?? v.value;
  }
}

// SVG 2 section 13 vector paint serializes back to the CSS properties it means. The
// scalar properties go through the directCss mapping with CSS.supports validation; the
// dash pattern is a composite the generic value path cannot express. The source
// attributes the winners came from are cascade inputs and never reach the reconstructed
// element through svgGeometry when the model carries family evidence for the element.
function dashPatternValueCss(v: Value, env: LengthEnvironment): string | undefined {
  const value = v.kind === "token" ? v.resolved : v.kind === "unresolved" ? v.refinement : v;
  if (!value || value.kind !== "dashPattern") {
    if (v.kind === "keyword" && v.value.toLowerCase() === "none") return "none";
    return undefined;
  }
  if (!value.dashes.length) return undefined;
  const parts = value.dashes.map((dash) => cssLength(dash, env));
  if (parts.some((part) => part === undefined)) return undefined;
  return parts.join(" ");
}

const vectorPaintAttributes = new Set([
  "fill",
  "fill-opacity",
  "stroke",
  "stroke-width",
  "stroke-linecap",
  "stroke-linejoin",
  "stroke-miterlimit",
  "stroke-dasharray",
  "stroke-dashoffset",
  "stroke-opacity",
]);

const vectorPaintModelProperties = new Map([
  ["fill", "fillPaint"],
  ["fill-opacity", "fillOpacity"],
  ["stroke", "strokePaint"],
  ["stroke-width", "strokeWidth"],
  ["stroke-linecap", "strokeLineCap"],
  ["stroke-linejoin", "strokeLineJoin"],
  ["stroke-miterlimit", "strokeMiterlimit"],
  ["stroke-dasharray", "strokeDashArray"],
  ["stroke-dashoffset", "strokeDashOffset"],
  ["stroke-opacity", "strokeOpacity"],
]);

function transformCss(
  value: Extract<Value, { kind: "transforms" }>,
  env: LengthEnvironment,
): string | undefined {
  const parts: string[] = [];
  for (const operation of [...value.operations].reverse()) {
    if ("translate" in operation) {
      const x = cssLength(operation.translate.x, env);
      const y = cssLength(operation.translate.y, env);
      if (x === undefined || y === undefined) return undefined;
      parts.push(`translate(${x}, ${y})`);
    } else if ("scale" in operation) {
      parts.push(`scale(${operation.scale.x}, ${operation.scale.y})`);
    } else if ("rotate" in operation) {
      parts.push(`rotate(${operation.rotate.degrees}deg)`);
    }
  }
  return parts.length ? parts.join(" ") : undefined;
}

function fillAxisCss(axis: FillAxisPosition | undefined, env: LengthEnvironment): string {
  if (!axis) return "0%";
  const alignment = `${axis.alignment * 100}%`;
  const offset = axis.offset && cssLength(axis.offset, env);
  return offset ? `calc(${alignment} + ${offset})` : alignment;
}

function fillPositionCss(position: FillPosition | undefined, env: LengthEnvironment): string {
  return `${fillAxisCss(position?.x, env)} ${fillAxisCss(position?.y, env)}`;
}

function fillStopCss(stop: FillColorStop, env: LengthEnvironment): string {
  const positions = [stop.start, stop.end]
    .filter((position): position is ModelLength => position !== undefined)
    .map((position) => cssLength(position, env))
    .filter((position): position is string => position !== undefined);
  return [stop.color, ...positions].join(" ");
}

function fillPaintCss(paint: FillPaint, env: LengthEnvironment): string | undefined {
  const stops = (paint.stops ?? []).map((stop) => fillStopCss(stop, env)).join(", ");
  switch (paint.kind) {
    case "solid":
      return paint.color ? `linear-gradient(${paint.color}, ${paint.color})` : undefined;
    case "linearGradient":
      return stops
        ? `${paint.repeating ? "repeating-linear-gradient" : "linear-gradient"}(${paint.angle ?? 180}deg, ${stops})`
        : undefined;
    case "radialGradient": {
      if (!stops) return undefined;
      const center = fillPositionCss(paint.center, env);
      const shape = paint.shape ?? "ellipse";
      const extent = (paint.extent ?? "farthestCorner").replace(
        /[A-Z]/g,
        (letter) => `-${letter.toLowerCase()}`,
      );
      return `${paint.repeating ? "repeating-radial-gradient" : "radial-gradient"}(${shape} ${extent} at ${center}, ${stops})`;
    }
    case "conicGradient": {
      if (!stops) return undefined;
      const center = fillPositionCss(paint.center, env);
      return `${paint.repeating ? "repeating-conic-gradient" : "conic-gradient"}(from ${paint.fromAngle ?? 0}deg at ${center}, ${stops})`;
    }
    case "image":
      return paint.reference?.kind === "external" && paint.reference.url
        ? `url(${JSON.stringify(paint.reference.url)})`
        : undefined;
  }
}

function fillSizeCss(size: FillSize | undefined, env: LengthEnvironment): string {
  if (!size) return "auto";
  if (size.kind === "cover" || size.kind === "contain") return size.kind;
  if (size.kind === "explicit") {
    const width = (size.width && cssLength(size.width, env)) ?? "auto";
    const height = (size.height && cssLength(size.height, env)) ?? "auto";
    return `${width} ${height}`;
  }
  return "auto";
}

function fillRepeatCss(repeat: FillRepeat | undefined): string {
  if (!repeat) return "repeat";
  const mode = (value: string | undefined) =>
    (value ?? "repeat").replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
  return `${mode(repeat.x)} ${mode(repeat.y)}`;
}

function fillBoxCss(box: string | undefined, fallback: string): string {
  return (box ?? fallback).replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
}

function clipBoxCss(box: string): string {
  return box.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
}

function clipCornersCss(corners: ClipShapeCorners, env: LengthEnvironment): string | undefined {
  const names = ["topLeft", "topRight", "bottomRight", "bottomLeft"] as const;
  const horizontal: string[] = [];
  const vertical: string[] = [];
  for (const name of names) {
    const x = cssLength(corners[name].x, env);
    const y = cssLength(corners[name].y, env);
    if (x === undefined || y === undefined) return undefined;
    horizontal.push(x);
    vertical.push(y);
  }
  return horizontal.join(" ") === vertical.join(" ")
    ? horizontal.join(" ")
    : `${horizontal.join(" ")} / ${vertical.join(" ")}`;
}

function clipRoundCss(
  round: ClipShapeCorners | undefined,
  env: LengthEnvironment,
): string | undefined {
  if (!round) return "";
  const corners = clipCornersCss(round, env);
  return corners === undefined ? undefined : ` round ${corners}`;
}

function clipRadiusCss(radius: ClipShapeRadius, env: LengthEnvironment): string | undefined {
  if (typeof radius === "string")
    return radius.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
  return cssLength(radius, env);
}

function clipCenterCss(center: ClipShapeCenter, env: LengthEnvironment): string {
  return `at ${fillAxisCss(center.x, env)} ${fillAxisCss(center.y, env)}`;
}

// Serialize one neutral clip shape back to the CSS basic-shape grammar it means
// (CSS Masking 1 §5.1). Percentages stay symbolic: the browser resolves them against
// the same reference box the model names. Returns undefined when a length cannot be
// represented, so the caller notes the clip instead of painting the element unclipped.
function clipShapeShapeCss(shape: ClipShapeShape, env: LengthEnvironment): string | undefined {
  if (shape.inset) {
    const edges = [shape.inset.top, shape.inset.right, shape.inset.bottom, shape.inset.left].map(
      (edge) => cssLength(edge, env),
    );
    if (edges.some((edge) => edge === undefined)) return undefined;
    const round = clipRoundCss(shape.inset.round, env);
    if (round === undefined) return undefined;
    return `inset(${edges.join(" ")}${round})`;
  }
  if (shape.xywh) {
    const parts = [shape.xywh.x, shape.xywh.y, shape.xywh.width, shape.xywh.height].map((part) =>
      cssLength(part, env),
    );
    if (parts.some((part) => part === undefined)) return undefined;
    const round = clipRoundCss(shape.xywh.round, env);
    if (round === undefined) return undefined;
    return `xywh(${parts.join(" ")}${round})`;
  }
  if (shape.rect) {
    const parts = [shape.rect.top, shape.rect.right, shape.rect.bottom, shape.rect.left].map(
      (edge) => (typeof edge === "string" ? edge : cssLength(edge, env)),
    );
    if (parts.some((part) => part === undefined)) return undefined;
    const round = clipRoundCss(shape.rect.round, env);
    if (round === undefined) return undefined;
    return `rect(${parts.join(" ")}${round})`;
  }
  if (shape.circle) {
    const radius =
      shape.circle.radius !== undefined ? clipRadiusCss(shape.circle.radius, env) : undefined;
    if (shape.circle.radius !== undefined && radius === undefined) return undefined;
    const center = shape.circle.center ? ` ${clipCenterCss(shape.circle.center, env)}` : "";
    return `circle(${`${radius ?? ""}${center}`.trim()})`;
  }
  if (shape.ellipse) {
    const radiusX =
      shape.ellipse.radiusX !== undefined ? clipRadiusCss(shape.ellipse.radiusX, env) : undefined;
    const radiusY =
      shape.ellipse.radiusY !== undefined ? clipRadiusCss(shape.ellipse.radiusY, env) : undefined;
    if (shape.ellipse.radiusX !== undefined && radiusX === undefined) return undefined;
    if (shape.ellipse.radiusY !== undefined && radiusY === undefined) return undefined;
    let radii: string | undefined;
    if (radiusX !== undefined && radiusY !== undefined) radii = `${radiusX} ${radiusY}`;
    // One radial-size keyword sizes both axes in the source grammar; the CSS ellipse()
    // function accepts keywords only as a pair, so the single keyword serializes twice.
    else if (radiusX !== undefined && radiusX.includes("-side")) radii = `${radiusX} ${radiusX}`;
    else if (radiusY !== undefined && radiusY.includes("-side")) radii = `${radiusY} ${radiusY}`;
    else if (radiusX !== undefined || radiusY !== undefined) return undefined;
    const center = shape.ellipse.center ? ` ${clipCenterCss(shape.ellipse.center, env)}` : "";
    return `ellipse(${`${radii ?? ""}${center}`.trim()})`;
  }
  if (shape.polygon) {
    const points: string[] = [];
    for (const point of shape.polygon.points ?? []) {
      const x = cssLength(point.x, env);
      const y = cssLength(point.y, env);
      if (x === undefined || y === undefined) return undefined;
      points.push(`${x} ${y}`);
    }
    if (!points.length) return undefined;
    const round =
      shape.polygon.round !== undefined ? cssLength(shape.polygon.round, env) : undefined;
    if (shape.polygon.round !== undefined && round === undefined) return undefined;
    const prefix = [shape.polygon.fillRule, round !== undefined ? `round ${round}` : undefined]
      .filter(Boolean)
      .join(" ");
    return `polygon(${prefix ? `${prefix}, ` : ""}${points.join(", ")})`;
  }
  if (typeof shape.box === "string") return clipBoxCss(shape.box);
  return undefined;
}

// The model's clip list is an intersection; one CSS clip-path value is a single shape.
// Several entries have no CSS equivalent, so the clip is noted instead of painted wrong.
function clipShapeCss(
  value: Extract<Value, { kind: "clipShape" }>,
  env: LengthEnvironment,
): string | undefined {
  const clips = value.clips ?? [];
  if (clips.length !== 1) return undefined;
  const clip = clips[0];
  const css = clipShapeShapeCss(clip.shape ?? {}, env);
  if (css === undefined) return undefined;
  if (typeof clip.shape?.box === "string") return css;
  const box = clip.referenceBox ? clipBoxCss(clip.referenceBox) : undefined;
  return [css, box].filter(Boolean).join(" ");
}

function applyFillLayers(
  el: HTMLElement,
  value: Extract<Value, { kind: "fillLayers" }>,
  env: LengthEnvironment,
) {
  const images: string[] = [];
  const sizes: string[] = [];
  const positions: string[] = [];
  const repeats: string[] = [];
  const origins: string[] = [];
  const clips: string[] = [];
  for (const layer of [...value.layers].reverse()) {
    const image = fillPaintCss(layer.paint, env);
    if (!image) continue;
    images.push(image);
    sizes.push(fillSizeCss(layer.size, env));
    positions.push(fillPositionCss(layer.position, env));
    repeats.push(fillRepeatCss(layer.repeat));
    origins.push(fillBoxCss(layer.origin, "padding-box"));
    clips.push(fillBoxCss(layer.clip, "border-box"));
  }
  el.style.backgroundImage = images.length ? images.join(", ") : "none";
  el.style.backgroundSize = sizes.join(", ") || "auto";
  el.style.backgroundPosition = positions.join(", ") || "0% 0%";
  el.style.backgroundRepeat = repeats.join(", ") || "repeat";
  el.style.backgroundOrigin = origins.join(", ") || "padding-box";
  el.style.backgroundClip = clips.join(", ") || "border-box";
}

export type ResolvedExpression = { known: boolean; value?: unknown };
type Resolved = ResolvedExpression;
type Viewport = { width: number; initialFontSize: number };
type Scope = {
  viewport?: Viewport;
  contexts?: ReadonlyMap<string, Resolved>;
  slots: Map<string, unknown>;
  items: Map<string, unknown>;
  bindings: Map<string, unknown>;
  expressions: Map<string, unknown>;
  stack: string[];
};
type NodeContent = {
  nodeContent: true;
  nodes: Node[];
  scope: Scope;
  declarationStack: string[];
};
type FunctionContent = {
  functionContent: true;
  parameters: NonNullable<Node["parameters"]>;
  nodes: Node[];
  scope: Scope;
};
const isNodeContent = (value: unknown): value is NodeContent =>
  typeof value === "object" && value !== null && (value as NodeContent).nodeContent === true;
const isFunctionContent = (value: unknown): value is FunctionContent =>
  typeof value === "object" &&
  value !== null &&
  (value as FunctionContent).functionContent === true;

function asFunctionContent(value: unknown, scope: Scope): FunctionContent | undefined {
  if (isFunctionContent(value)) return value;
  if (typeof value !== "object" || value === null) return undefined;
  const candidate = value as {
    kind?: unknown;
    parameters?: unknown;
    children?: unknown;
  };
  if (candidate.kind !== "renderFunction" || !Array.isArray(candidate.children)) return undefined;
  const nodes = candidate.children.filter(
    (node): node is Node =>
      typeof node === "object" && node !== null && typeof (node as Node).kind === "string",
  );
  if (nodes.length !== candidate.children.length) return undefined;
  return {
    functionContent: true,
    parameters: Array.isArray(candidate.parameters)
      ? (candidate.parameters as FunctionContent["parameters"])
      : [],
    nodes,
    scope: copyScope(scope),
  };
}

type TableColumn = {
  id?: string;
  accessorKey?: string;
  enableSorting?: boolean;
  header?: string;
  cellNode?: unknown;
  headerNode?: unknown;
};

function tableRuntime(value: unknown) {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return undefined;
  const source = value as Record<string, unknown>;
  if (source.$duiTable !== 1 || !Array.isArray(source.data) || !Array.isArray(source.columns))
    return undefined;
  const columns = source.columns.filter(
    (column): column is TableColumn =>
      typeof column === "object" &&
      column !== null &&
      typeof (column as TableColumn).id === "string",
  );
  const state =
    typeof source.state === "object" && source.state !== null
      ? (source.state as Record<string, unknown>)
      : {};
  const visibility =
    typeof state.columnVisibility === "object" && state.columnVisibility !== null
      ? (state.columnVisibility as Record<string, unknown>)
      : {};
  const visibleColumns = columns.filter((column) => visibility[column.id!] !== false);
  const accessor = (row: unknown, column: TableColumn) => {
    const key = column.accessorKey ?? column.id;
    if (!key || typeof row !== "object" || row === null) return undefined;
    return (row as Record<string, unknown>)[key];
  };
  const rows =
    Array.isArray(state.sorting) && state.sorting.length ? [...source.data] : source.data;
  if (Array.isArray(state.sorting)) {
    for (const sort of [...state.sorting].reverse()) {
      if (typeof sort !== "object" || sort === null) continue;
      const id = (sort as Record<string, unknown>).id;
      if (typeof id !== "string") continue;
      const column = columns.find((candidate) => candidate.id === id);
      if (!column) continue;
      const direction = (sort as Record<string, unknown>).desc === true ? -1 : 1;
      rows.sort((a, b) => {
        const av = accessor(a, column);
        const bv = accessor(b, column);
        let order = 0;
        if (typeof av === "number" && typeof bv === "number") order = av - bv;
        else if (typeof av === "string" && typeof bv === "string") {
          const ad = Date.parse(av);
          const bd = Date.parse(bv);
          order = Number.isFinite(ad) && Number.isFinite(bd) ? ad - bd : av.localeCompare(bv);
        }
        return order * direction;
      });
    }
  }
  const pagination =
    typeof state.pagination === "object" && state.pagination !== null
      ? (state.pagination as Record<string, unknown>)
      : {};
  const pageSize =
    typeof pagination.pageSize === "number" && pagination.pageSize > 0
      ? Math.floor(pagination.pageSize)
      : rows.length || 1;
  const pageCount = Math.max(1, Math.ceil(rows.length / pageSize));
  const pageIndexRaw =
    typeof pagination.pageIndex === "number" ? Math.floor(pagination.pageIndex) : 0;
  const pageIndex = Math.max(0, Math.min(pageIndexRaw, pageCount - 1));
  const start = pageIndex * pageSize;
  const count = Math.max(0, Math.min(pageSize, rows.length - start));
  const rowIdPath = Array.isArray(source.rowIdPath) ? (source.rowIdPath as string[]) : [];
  const columnContext = (column: TableColumn) => ({
    id: column.id,
    columnDef: column,
    canSort: column.enableSorting !== false && !!column.accessorKey,
  });
  const rowAt = (index: number) => {
    const original = rows[start + index];
    const keyed = rowIdPath.reduce<unknown>(
      (current, key) =>
        typeof current === "object" && current !== null
          ? (current as Record<string, unknown>)[key]
          : undefined,
      original,
    );
    const id = String(keyed ?? index);
    const values = Object.fromEntries(
      columns
        .filter((column) => column.accessorKey)
        .map((column) => [column.id, accessor(original, column)]),
    );

    return {
      id,
      index,
      original,
      visibleCells: visibleColumns.map((column) => ({
        id: `${id}_${column.id}`,
        column: columnContext(column),
        columnId: column.id,
        row: { id, index, original, values },
        rowId: id,
        cellNode: column.cellNode,
      })),
    };
  };
  return {
    count,
    rowAt,
    metadata: {
      headerGroups: [
        {
          id: "0",
          headers: visibleColumns.map((column) => ({
            id: column.id,
            column: columnContext(column),
            columnId: column.id,
            isPlaceholder: false,
            headerNode: column.headerNode,
          })),
        },
      ],
      pageCount,
      canPreviousPage: pageIndex > 0,
      canNextPage: pageIndex + 1 < pageCount,
      columns,
      visibleColumns: visibleColumns.map(columnContext),
      state,
    },
  };
}

const tableCache = new WeakMap<object, NonNullable<ReturnType<typeof tableRuntime>>>();

function tableLookup(
  value: unknown,
  path: string[] | undefined,
  limit?: number,
): Resolved | undefined {
  if (!path?.length) return undefined;
  if (!value || typeof value !== "object") return undefined;
  let runtime = tableCache.get(value);
  if (!runtime) {
    runtime = tableRuntime(value);
    if (runtime) tableCache.set(value, runtime);
  }
  if (!runtime) return undefined;
  if (path[0] === "rowModel" && path[1] === "rows") {
    if (path.length === 2)
      return {
        known: true,
        value: Array.from({ length: Math.min(limit ?? runtime.count, runtime.count) }, (_, i) =>
          runtime.rowAt(i),
        ),
      };
    if (path[2] === "length") return lookupPath(runtime.count, path.slice(3));
    const index = Number(path[2]);
    if (
      Number.isSafeInteger(index) &&
      String(index) === path[2] &&
      index >= 0 &&
      index < runtime.count
    )
      return lookupPath(runtime.rowAt(index), path.slice(3));
    return { known: false };
  }
  if (path[0] === "rowModel" && path.length === 1)
    return {
      known: true,
      value: {
        rows: Array.from({ length: runtime.count }, (_, i) => runtime.rowAt(i)),
      },
    };
  if (!Object.hasOwn(runtime.metadata, path[0])) return undefined;
  return lookupPath(runtime.metadata, path);
}

function lookupPath(value: unknown, path: string[] | undefined): Resolved {
  let current = value;
  for (const [index, key] of (path ?? []).entries()) {
    if ((typeof current !== "object" && typeof current !== "function") || current === null)
      return { known: false };
    if (!Object.hasOwn(current, key)) {
      return closedRecords.has(current) && index === (path?.length ?? 0) - 1
        ? { known: true, value: undefined }
        : { known: false };
    }
    current = (current as Record<string, unknown>)[key];
  }
  return current === unknownProperty ? { known: false } : { known: true, value: current };
}
const closedRecords = new WeakSet<object>();
const unknownProperty = Symbol("unresolved model property");

function resolveExpr(
  e: Expr,
  scope: Scope,
  listLimit?: number,
  budget = { remaining: 16_384 },
): Resolved {
  if (--budget.remaining < 0) return { known: false };
  const read = (operand: Expr, lexical = scope) => resolveExpr(operand, lexical, undefined, budget);
  if (e.kind === "viewportMatches") {
    if (!scope.viewport) return { known: false };
    return { known: true, value: documentConditionStatus(e, scope.viewport, "light") === "yes" };
  }
  if (e.kind === "literal") return { known: true, value: e.value };
  if (e.kind === "selectRows") {
    const rows = read(e.source);
    if (!rows.known || !Array.isArray(rows.value) || rows.value.length > 2048)
      return { known: false };
    const matches: unknown[] = [];
    if (rows.value.length) {
      const expected = read(e.equals);
      if (!expected.known || (expected.value !== null && typeof expected.value === "object"))
        return { known: false };
      for (const row of rows.value) {
        const actual = lookupPath(row, [e.field]);
        if (!actual.known || (actual.value !== null && typeof actual.value === "object"))
          return { known: false };
        if (actual.value !== expected.value) continue;
        if (e.first) return { known: true, value: row };
        matches.push(row);
      }
    }
    return { known: true, value: e.first ? undefined : matches };
  }
  if (e.kind === "project" || e.kind === "entries" || e.kind === "mapPairs") {
    const source = read(e.source);
    if (!source.known || !Array.isArray(source.value) || source.value.length > 2048)
      return { known: false };
    if (e.kind === "entries" || e.kind === "mapPairs") {
      if (
        !source.value.every(
          (entry: unknown) =>
            Array.isArray(entry) && entry.length === 2 && typeof entry[0] === "string",
        )
      )
        return { known: false };
      if (e.kind === "mapPairs")
        return { known: true, value: Array.from(new Map(source.value as [string, unknown][])) };
      return { known: true, value: Object.fromEntries(source.value) };
    }
    const items = [];
    const inner = copyScope(scope);
    for (const value of source.value) {
      inner.bindings.set(e.parameter, value);
      const result = read(e.body, inner);
      if (!result.known) return result;
      items.push(result.value);
    }
    return { known: true, value: items };
  }
  if (e.kind === "template") {
    const callback = asFunctionContent(e.node, scope);
    return callback ? { known: true, value: callback } : { known: false };
  }
  if (e.kind === "nodeValue") {
    return {
      known: true,
      value: {
        nodeContent: true,
        nodes: [e.node],
        scope: copyScope(scope),
        declarationStack: scope.stack,
      } satisfies NodeContent,
    };
  }
  if (e.kind === "array") {
    const items = [];
    for (const item of e.items) {
      const resolved = read(item);
      if (!resolved.known) return resolved;
      items.push(resolved.value);
    }
    return { known: true, value: items };
  }
  if (e.kind === "context") {
    const value = scope.contexts?.get(e.context);
    return value?.known ? lookupPath(value.value, e.path) : { known: false };
  }
  if (e.kind === "record") {
    const base = e.base && resolveExpr(e.base, scope);
    const value: Record<string, unknown> = Object.create(null);
    if (base?.known && base.value && typeof base.value === "object")
      Object.assign(value, base.value);
    for (const [key, field] of Object.entries(e.fields)) {
      const result = resolveExpr(field, scope);
      if (result.known) value[key] = result.value;
      else delete value[key];
    }
    return { known: true, value };
  }
  if (e.kind === "slot") {
    if (!scope.slots.has(e.slot)) return { known: false };
    const value = scope.slots.get(e.slot);
    return tableLookup(value, e.path, listLimit) ?? lookupPath(value, e.path);
  }
  if (e.kind === "item") {
    if (!scope.items.has(e.list)) return { known: false };
    return lookupPath(scope.items.get(e.list), e.path);
  }
  if (e.kind === "binding") {
    if (!scope.bindings.has(e.name)) return { known: false };
    return lookupPath(scope.bindings.get(e.name), e.path);
  }
  if (e.kind === "undefined") return { known: true, value: undefined };
  if (e.kind === "opaque" && scope.expressions.has(e.text)) {
    return { known: true, value: scope.expressions.get(e.text) };
  }
  if (e.kind === "index" || e.kind === "optionalIndex") {
    const object = read(e.object);
    if (!object.known) return { known: false };
    if (e.kind === "optionalIndex" && object.value == null)
      return { known: true, value: undefined };
    const keyValue = read(e.key);
    if (!keyValue.known) return { known: false };
    const key =
      typeof keyValue.value === "string"
        ? keyValue.value
        : typeof keyValue.value === "number" && Number.isFinite(keyValue.value)
          ? String(keyValue.value)
          : undefined;
    if (
      key === undefined ||
      (typeof object.value !== "object" && typeof object.value !== "function") ||
      object.value === null ||
      !Object.hasOwn(object.value, key)
    )
      return { known: false };
    return lookupPath(object.value, [key]);
  }
  if (e.kind === "object") {
    const value: Record<string, unknown> = Object.create(null);
    for (const [key, property] of Object.entries(e.properties)) {
      const resolved = read(property);
      value[key] = resolved.known ? resolved.value : unknownProperty;
    }
    closedRecords.add(value);
    return { known: true, value };
  }
  if (e.kind === "unary") {
    if (e.operator !== "!") return { known: false };
    const value = read(e.value);
    return value.known ? { known: true, value: !truthy(value.value) } : value;
  }
  if (e.kind === "conditional") {
    const condition = read(e.condition);
    return condition.known ? read(truthy(condition.value) ? e.consequent : e.alternate) : condition;
  }
  if (e.kind === "binary") {
    const left = read(e.left);
    if (e.operator === "&&") {
      if (left.known && !truthy(left.value)) return left;
      const right = read(e.right);
      if (!left.known && right.known && !truthy(right.value)) return { known: true, value: false };
      return left.known ? right : { known: false };
    }
    if (e.operator === "||") {
      if (left.known && truthy(left.value)) return left;
      const right = read(e.right);
      if (!left.known && right.known && truthy(right.value)) return { known: true, value: true };
      return left.known ? right : { known: false };
    }
    if (!left.known) return { known: false };
    const right = read(e.right);
    if (!right.known) return { known: false };
    if (e.operator === "??") return left.value === null || left.value === undefined ? right : left;
    if (e.operator === "in") {
      if (typeof left.value !== "string" && typeof left.value !== "number") return { known: false };
      const record = right.value;
      if (typeof record !== "object" || record === null) return { known: false };
      const key = String(left.value);
      if (Object.hasOwn(record, key)) return { known: true, value: true };
      // A missing own key is false only for a complete source record with no
      // prototype. Object.hasOwn is false for inherited names such as toString,
      // and a partial reviewer object can omit keys that exist at runtime.
      if (
        !Array.isArray(record) &&
        Object.getPrototypeOf(record) === null &&
        closedRecords.has(record)
      )
        return { known: true, value: false };
      return { known: false };
    }
    if (e.operator === "+" && (typeof left.value === "string" || typeof right.value === "string")) {
      const primitive = (value: unknown) =>
        value === null || ["undefined", "string", "number", "boolean"].includes(typeof value);
      if (primitive(left.value) && primitive(right.value))
        return { known: true, value: String(left.value) + String(right.value) };
      return { known: false };
    }
    if (e.operator === "+" && typeof left.value === "number" && typeof right.value === "number")
      return { known: true, value: left.value + right.value };
    if (e.operator === "===") return { known: true, value: sameJson(left.value, right.value) };
    if (e.operator === "!==") return { known: true, value: !sameJson(left.value, right.value) };
    if (e.operator === ">" || e.operator === ">=" || e.operator === "<" || e.operator === "<=") {
      const a = typeof left.value === "number" ? left.value : undefined;
      const b = typeof right.value === "number" ? right.value : undefined;
      if (a === undefined || b === undefined) return { known: false };
      const value =
        e.operator === ">"
          ? a > b
          : e.operator === ">="
            ? a >= b
            : e.operator === "<"
              ? a < b
              : a <= b;
      return { known: true, value };
    }
  }
  return { known: false };
}

export function resolveModelExpression(
  e: Expr,
  values: {
    viewport?: Viewport;
    slots?: Record<string, unknown>;
    items?: Record<string, unknown>;
    bindings?: Record<string, unknown>;
    expressions?: Record<string, unknown>;
  } = {},
): ResolvedExpression {
  return resolveExpr(e, {
    viewport: values.viewport,
    slots: new Map(Object.entries(values.slots ?? {})),
    items: new Map(Object.entries(values.items ?? {})),
    bindings: new Map(Object.entries(values.bindings ?? {})),
    expressions: new Map(Object.entries(values.expressions ?? {})),
    stack: [],
  });
}

function isSpreadRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Keys contributed by a conditional object spread whose condition did not resolve.
 *  `null` means an arm is not a closed object and may override every earlier prop.
 *  A key missing from one arm, or present with different values, is unresolved.
 *  The same proven value on every arm stays that value. */
export function unresolvedSpreadFields(
  expr: Expr,
  resolve: (expr: Expr) => { known: boolean; value?: unknown },
): Record<string, { known: boolean; value?: unknown }> | null {
  if (expr.kind === "object") {
    const fields: Record<string, { known: boolean; value?: unknown }> = {};
    for (const [key, property] of Object.entries(expr.properties)) fields[key] = resolve(property);
    return fields;
  }
  if (expr.kind === "literal" && isSpreadRecord(expr.value)) {
    const fields: Record<string, { known: boolean; value?: unknown }> = {};
    for (const [key, value] of Object.entries(expr.value)) fields[key] = { known: true, value };
    return fields;
  }
  if (expr.kind === "conditional") {
    const condition = resolve(expr.condition);
    if (condition.known)
      return unresolvedSpreadFields(
        truthy(condition.value) ? expr.consequent : expr.alternate,
        resolve,
      );
    const consequent = unresolvedSpreadFields(expr.consequent, resolve);
    const alternate = unresolvedSpreadFields(expr.alternate, resolve);
    if (!consequent || !alternate) return null;
    const merged: Record<string, { known: boolean; value?: unknown }> = {};
    for (const key of new Set([...Object.keys(consequent), ...Object.keys(alternate)])) {
      const left = consequent[key];
      const right = alternate[key];
      merged[key] =
        left?.known && right?.known && sameJson(left.value, right.value) ? left : { known: false };
    }
    return merged;
  }
  return null;
}
function exprLabel(e: Expr): string {
  if (e.kind === "literal") return JSON.stringify(e.value);
  if (e.kind === "viewportMatches") return "viewport width";
  if (e.kind === "template") return "render function";
  if (e.kind === "nodeValue") return "element";
  if (e.kind === "undefined") return "undefined";
  if (e.kind === "entries" || e.kind === "mapPairs") return exprLabel(e.source);
  if (e.kind === "selectRows") return exprLabel(e.source) + (e.first ? ".find" : ".filter");
  if (e.kind === "project") return exprLabel(e.source) + ".map";
  if (e.kind === "array") return "[" + e.items.map(exprLabel).join(", ") + "]";
  if (e.kind === "context") return [e.context, ...(e.path ?? [])].join(".");
  if (e.kind === "record") return "record";
  if (e.kind === "opaque") return e.text.length > 42 ? e.text.slice(0, 41) + "…" : e.text;
  if (e.kind === "unary") return e.operator + exprLabel(e.value);
  if (e.kind === "conditional")
    return `${exprLabel(e.condition)} ? ${exprLabel(e.consequent)} : ${exprLabel(e.alternate)}`;
  if (e.kind === "binary") return `${exprLabel(e.left)}${e.operator}${exprLabel(e.right)}`;
  if (e.kind === "index" || e.kind === "optionalIndex")
    return `${exprLabel(e.object)}[${exprLabel(e.key)}]`;
  if (e.kind === "object")
    return `{${Object.entries(e.properties)
      .map(([key, value]) => `${key}:${exprLabel(value)}`)
      .join(",")}}`;
  const base = e.kind === "slot" ? e.slot : e.kind === "binding" ? e.name : `${e.list} item`;
  const name = base.split("#").at(-1)?.split(".").at(-1) ?? base;
  return name + (e.path?.length ? "." + e.path.join(".") : "");
}
function sameJson(a: unknown, b: unknown): boolean {
  if (Object.is(a, b)) return true;
  try {
    return JSON.stringify(a) === JSON.stringify(b);
  } catch {
    return false;
  }
}
function truthy(value: unknown): boolean {
  return Boolean(value);
}
function copyScope(scope: Scope): Scope {
  return {
    contexts: scope.contexts,
    viewport: scope.viewport,
    slots: new Map(scope.slots),
    items: new Map(scope.items),
    bindings: new Map(scope.bindings),
    expressions: scope.expressions,
    stack: scope.stack,
  };
}
function lengthPx(
  length: { value: number; unit: string } | undefined,
  initialFontSize: number,
): number | undefined {
  if (!length) return undefined;
  if (length.unit === "px" || length.unit === "pt" || length.unit === "dp") return length.value;
  if (length.unit === "rem" || length.unit === "em") return length.value * initialFontSize;
  return undefined;
}

function typedValue(value: Value): Value {
  if (value.kind === "token" && value.resolved) return typedValue(value.resolved);
  if (value.kind === "unresolved" && value.refinement) return typedValue(value.refinement);
  return value;
}

function concreteValue(value: Value, depth = 0): Value | undefined {
  if (depth > 8) return undefined;
  if (value.kind === "token")
    return value.resolved ? concreteValue(value.resolved, depth + 1) : undefined;
  if (value.kind === "unresolved") return undefined;
  return value;
}

const markerFontProperties = [
  ["family", "--dui-marker-font-family", "font-family"],
  ["size", "--dui-marker-font-size", "font-size"],
  ["weight", "--dui-marker-font-weight", "font-weight"],
  ["style", "--dui-marker-font-style", "font-style"],
  ["letterSpacing", "--dui-marker-letter-spacing", "letter-spacing"],
  ["lineHeight", "--dui-marker-line-height", "line-height"],
  ["whiteSpace", "--dui-marker-white-space", "white-space"],
  ["textTransform", "--dui-marker-text-transform", "text-transform"],
  ["variantNumeric", "--dui-marker-variant-numeric", "font-variant-numeric"],
] as const;

function markerValueCss(
  value: Value,
  env: LengthEnvironment,
  property: string,
): string | undefined {
  const concrete = concreteValue(value);
  if (!concrete) return undefined;
  const css = cssValue(concrete, env);
  return css && CSS.supports(property, css) ? css : undefined;
}

const listMarkerInputProperties = new Set(["listStyleType", "listStylePosition", "listStyleImage"]);

function numericLengthPx(
  value: Value,
  fontBase: number,
  width: number,
  height?: number,
): number | undefined {
  const v = typedValue(value);
  if (v.kind === "length") {
    if (v.unit === "px" || v.unit === "pt" || v.unit === "dp") return v.value;
    if (v.unit === "percent") return (v.value / 100) * fontBase;
    if (v.unit === "em" || v.unit === "rem") return v.value * fontBase;
    return viewportPx({ value: v.value, unit: v.unit }, width, height);
  }
  if (v.kind === "clamp") {
    const length = (part: ModelLength) =>
      numericLengthPx(
        { kind: "length", value: part.value, unit: part.unit },
        fontBase,
        width,
        height,
      );
    const min = length(v.min);
    const preferred = length(v.preferred);
    const max = length(v.max);
    if (min === undefined || preferred === undefined || max === undefined) return undefined;
    return Math.max(min, Math.min(preferred, max));
  }
  return undefined;
}

function modeledRootFontSize(
  model: Model,
  width: number,
  height: number | undefined,
  initialFontSize: number,
  note: (text: string) => void,
): number {
  const declaration = model.documentStyle?.root?.style?.findLast((d) => d.property === "fontSize");
  if (!declaration) return initialFontSize;
  const value = numericLengthPx(declaration.value, initialFontSize, width, height);
  if (value !== undefined && Number.isFinite(value) && value >= 0) return value;
  note(declaration.from.text);
  return initialFontSize;
}

function documentConditionStatus(
  when: Condition | undefined,
  env: Pick<LengthEnvironment, "width" | "initialFontSize">,
  colorScheme: "light" | "dark",
): "yes" | "no" | "unknown" {
  if (!when) return "yes";
  const min = lengthPx(when.minWidth, env.initialFontSize);
  const max = lengthPx(when.maxWidth, env.initialFontSize);
  if ((when.minWidth && min === undefined) || (when.maxWidth && max === undefined))
    return "unknown";
  if (min !== undefined && env.width < min) return "no";
  if (max !== undefined && env.width > max) return "no";
  if (when.interaction) return "no";
  if (when.colorScheme && when.colorScheme !== colorScheme) return "no";
  if (when.expr) return "unknown";
  return "yes";
}

function documentTypographyCss(
  declarations: Declaration[] | undefined,
  env: LengthEnvironment,
  note: (text: string) => void,
  colorScheme: "light" | "dark",
  skipFontSize = false,
): string {
  const typography = new Set([
    "fontFamily",
    "fontSize",
    "fontWeight",
    "fontStyle",
    "lineHeight",
    "letterSpacing",
    "captionSide",
    "writingDirection",
    "color",
    "background",
    "zoom",
    "width",
    "minWidth",
    "maxWidth",
    "height",
    "minHeight",
    "maxHeight",
  ]);
  const output: string[] = [];
  for (const declaration of declarations ?? []) {
    if (
      !typography.has(declaration.property) ||
      (skipFontSize && declaration.property === "fontSize")
    )
      continue;
    const applies = documentConditionStatus(declaration.when, env, colorScheme);
    if (applies === "no") continue;
    if (applies === "unknown") {
      note(declaration.from.text);
      continue;
    }
    const key = directCss[declaration.property];
    const value = cssValue(declaration.value, env);
    // This block is serialized into a style element. CSS string values can
    // be valid CSS and still contain an HTML end tag.
    if (key && value && !value.includes("<") && CSS.supports(key, value))
      output.push(`${key}:${value}`);
    else note(declaration.from.text);
  }
  return output.join(";");
}

function escapeCssString(value: string): string {
  return value.replaceAll("\\", "\\\\").replaceAll('"', '\\"').replaceAll("\n", " ");
}

function fontDescriptor(
  value: string | undefined,
  fallback: string | undefined,
): string | undefined {
  if (!value) return fallback;
  return /^[a-zA-Z0-9][a-zA-Z0-9 .%_-]{0,63}$/.test(value) ? value : undefined;
}

function fontUnicodeRange(value: string | undefined): string | undefined {
  return value && value.length <= 256 && /^[Uu+0-9A-Fa-f?,\-\s]+$/.test(value) ? value : undefined;
}

function fontFacesCss(model: Model, context: ModelRenderContext): string {
  const resolve = context.assetUrl ?? ((asset: string) => asset);
  const rules: string[] = [];
  for (const face of model.documentStyle?.fontFaces ?? []) {
    const sources = face.sources.flatMap((source) => {
      const asset =
        source.kind === "asset" || (source.kind === "external" && source.asset && source.sha256)
          ? source.asset
          : undefined;
      if (!asset) return [];
      const format = fontDescriptor(source.format, "");
      return [
        `url("${escapeCssString(resolve(asset))}")${format ? ` format("${escapeCssString(format)}")` : ""}`,
      ];
    });
    if (!sources.length || !face.family) continue;
    const weight = fontDescriptor(face.weight, "normal");
    const style = fontDescriptor(face.style, "normal");
    const stretch = fontDescriptor(face.stretch, "normal");
    const display = fontDescriptor(face.display, undefined);
    const unicodeRange = fontUnicodeRange(face.unicodeRange);
    if (!weight || !style || !stretch) continue;
    rules.push(
      `@font-face{font-family:"${escapeCssString(face.family)}";src:${sources.join(",")};font-style:${style};font-weight:${weight};font-stretch:${stretch}${display ? `;font-display:${display}` : ""}${unicodeRange ? `;unicode-range:${unicodeRange}` : ""}}`,
    );
  }
  return rules.join("");
}

export type ModelColorSchemeEnvironment = {
  width?: number;
  height?: number;
  initialFontSize?: number;
};

type DocumentViewport = { width: number; height?: number };

function documentProofLengthPx(
  length: { value: number; unit: string },
  viewport: DocumentViewport,
  initialFontSize: number,
): number | undefined {
  if (length.unit === "px" || length.unit === "pt" || length.unit === "dp") return length.value;
  if (length.unit === "rem") return length.value * initialFontSize;
  if (length.unit === "em" || length.unit === "sp") return length.value * initialFontSize;
  if (length.unit === "percent") return (length.value * initialFontSize) / 100;
  if (horizontalViewportUnits.has(length.unit)) return (length.value * viewport.width) / 100;
  if (verticalViewportUnits.has(length.unit))
    return viewport.height === undefined ? undefined : (length.value * viewport.height) / 100;
  if (length.unit === "vmin" || length.unit === "vmax") {
    const height = viewport.height ?? viewport.width;
    const base =
      length.unit === "vmin" ? Math.min(viewport.width, height) : Math.max(viewport.width, height);
    return (length.value * base) / 100;
  }
  return undefined;
}

function documentProofConditionMatches(
  when: Condition | undefined,
  viewport: DocumentViewport | undefined,
  initialFontSize: number,
): boolean {
  if (!when) return true;
  if (when.interaction || when.colorScheme || when.expr || when.equals !== undefined) return false;
  if (!viewport) return when.minWidth === undefined && when.maxWidth === undefined;
  const min = when.minWidth
    ? documentProofLengthPx(when.minWidth, viewport, initialFontSize)
    : undefined;
  const max = when.maxWidth
    ? documentProofLengthPx(when.maxWidth, viewport, initialFontSize)
    : undefined;
  if ((when.minWidth && min === undefined) || (when.maxWidth && max === undefined)) return false;
  if (min !== undefined && viewport.width < min) return false;
  if (max !== undefined && viewport.width > max) return false;
  return true;
}

function documentColorSchemeValue(value: Value, depth = 0): "light" | "dark" | undefined {
  if (depth > 8) return undefined;
  if (value.kind === "keyword" && (value.value === "light" || value.value === "dark"))
    return value.value;
  if (value.kind === "token" && value.resolved)
    return documentColorSchemeValue(value.resolved, depth + 1);
  return undefined;
}

function provenDocumentColorScheme(
  model: Model,
  viewport: DocumentViewport | undefined,
  initialFontSize: number,
): "light" | "dark" | undefined {
  let selected: "light" | "dark" | undefined;
  for (const declaration of model.documentStyle?.root?.style ?? []) {
    if (declaration.property !== "colorScheme") continue;
    if (!documentProofConditionMatches(declaration.when, viewport, initialFontSize)) continue;
    selected = documentColorSchemeValue(declaration.value);
  }
  return selected;
}

export function resolveModelColorScheme(
  model: Model,
  explicit?: "light" | "dark",
  environment: ModelColorSchemeEnvironment = {},
): { colorScheme: "light" | "dark"; unproven: boolean } {
  if (explicit) return { colorScheme: explicit, unproven: false };
  const expanded = model.documentStyle?.colorScheme;
  if (expanded === "light" || expanded === "dark")
    return { colorScheme: expanded, unproven: false };
  const initialFontSize =
    environment.initialFontSize && environment.initialFontSize > 0
      ? environment.initialFontSize
      : 16;
  const viewport =
    environment.width && environment.width > 0
      ? { width: environment.width, height: environment.height }
      : undefined;
  const proven = provenDocumentColorScheme(model, viewport, initialFontSize);
  if (proven) return { colorScheme: proven, unproven: false };
  return { colorScheme: "light", unproven: true };
}

function indexModel(model: Model) {
  const components = new Map(model.components?.map((c) => [c.id, c]));
  const screens = new Map<string, Set<string>>();
  if (model.documentStyle?.styleEvidence?.length) {
    for (const screen of model.screens ?? []) {
      const ids = screens.get(screen.component) ?? new Set<string>();
      ids.add(screen.id);
      screens.set(screen.component, ids);
    }
  }
  const translationProblems = new Map<string, { start: number; message: string }[]>();
  for (const diagnostic of model.diagnostics ?? []) {
    const d = diagnostic as {
      code?: string;
      message?: string;
      location?: { file: string; start: number };
    } | null;
    if (d?.code !== "unresolved-translation" || !d.location || !d.message) continue;
    const entries = translationProblems.get(d.location.file) ?? [];
    entries.push({ start: d.location.start, message: d.message });
    translationProblems.set(d.location.file, entries);
  }
  return { components, screens, translationProblems };
}

function prepareDrawing(
  model: Model,
  componentId: string,
  context: ModelRenderContext,
  index: ReturnType<typeof indexModel>,
) {
  const { components, screens, translationProblems } = index;
  const width = context.width && context.width > 0 ? context.width : 390;
  const height = context.height && context.height > 0 ? context.height : undefined;
  const viewerInitialFont = Number.parseFloat(getComputedStyle(document.documentElement).fontSize);
  const initialFontSize =
    context.initialFontSize && context.initialFontSize > 0
      ? context.initialFontSize
      : Number.isFinite(viewerInitialFont) && viewerInitialFont > 0
        ? viewerInitialFont
        : 16;
  const scheme = resolveModelColorScheme(model, context.colorScheme, {
    width,
    height,
    initialFontSize,
  });
  const colorScheme = scheme.colorScheme;

  const fontCss = fontFacesCss(model, context);
  return (isolated: boolean) => {
    const doc = document.implementation.createHTMLDocument("");
    const unresolved = new Set<string>();
    const canvasBudget = { remaining: 8 };
    const scrollPositions: ElementScroll[] = [];
    const targetScreens = screens.get(componentId);
    for (const evidence of model.documentStyle?.styleEvidence ?? []) {
      if (!targetScreens?.has(evidence.screen)) continue;
      for (const sheet of evidence.unreadableStylesheets ?? []) {
        unresolved.add(`Style evidence incomplete: ${sheet.href} — ${sheet.reason}`);
      }
    }
    let budget = 10000;
    const note = (node: Node | undefined, text: string) => {
      unresolved.add((node ? node.id + " · " : "") + text);
    };
    const placeholder = (reason: string, subject = "placeholder") => {
      unresolved.add(reason);
      const mark = doc.createElement("small");
      mark.className = "dui-placeholder";
      mark.title = reason;
      mark.setAttribute("role", "note");
      mark.setAttribute("aria-label", `Unknown placeholder: ${subject}`);
      mark.setAttribute("aria-description", reason);
      const hidden = doc.createElement("span");
      hidden.className = "dui-placeholder-reason";
      hidden.setAttribute("aria-hidden", "true");
      hidden.textContent = "[" + reason + "]";
      const content = doc.createElement("span");
      content.className = "dui-placeholder-content";
      content.setAttribute("aria-hidden", "true");
      const glyph = doc.createElement("span");
      glyph.className = "dui-placeholder-glyph";
      glyph.textContent = "?";
      const label = doc.createElement("span");
      label.className = "dui-placeholder-subject";
      label.textContent = subject;
      content.append(glyph, label);
      mark.append(hidden, content);
      return mark;
    };

    const documentNote = (text: string) => note(undefined, text);
    if (scheme.unproven) {
      documentNote("document color scheme is unproven; using the visible light fallback");
    }
    const rootFontSize = modeledRootFontSize(model, width, height, initialFontSize, documentNote);
    const env: LengthEnvironment = {
      width,
      height,
      initialFontSize,
      rootFontSize,
      isolated,
    };
    const rootCss = documentTypographyCss(
      model.documentStyle?.root?.style,
      env,
      documentNote,
      colorScheme,
      true,
    );
    const bodyCss = documentTypographyCss(
      model.documentStyle?.body?.style,
      env,
      documentNote,
      colorScheme,
    );
    const placeholderPalette =
      colorScheme === "dark"
        ? "--dui-placeholder-ink:#d4d4d4;--dui-placeholder-border:#707070;--dui-placeholder-fill:#242424;--dui-placeholder-hatch:rgba(255,255,255,.055)"
        : "--dui-placeholder-ink:#525252;--dui-placeholder-border:#737373;--dui-placeholder-fill:#f5f5f5;--dui-placeholder-hatch:rgba(0,0,0,.045)";
    const rootBase = `font-family:system-ui,sans-serif;font-size:${rootFontSize}px;${placeholderPalette}`;
    const fallbackCss = scheme.unproven ? "outline:1px dashed #d97706;outline-offset:-1px" : "";
    const documentCss = isolated
      ? `:host{${[rootBase, rootCss, fallbackCss].filter(Boolean).join(";")}}.dui-document-body{${bodyCss}}`
      : `html{${[rootBase, rootCss, fallbackCss].filter(Boolean).join(";")}}body{${["margin:0", bodyCss].filter(Boolean).join(";")}}`;
    const policy = doc.createElement("meta");
    policy.httpEquiv = "Content-Security-Policy";
    policy.content = fontCss
      ? "default-src 'none'; style-src 'unsafe-inline'; font-src data: http:; img-src data: http:; base-uri 'none'; form-action 'none'"
      : "default-src 'none'; style-src 'unsafe-inline'; img-src data: http:; base-uri 'none'; form-action 'none'";
    doc.head.append(policy);
    if (!isolated) {
      const style = doc.createElement("style");
      style.textContent = baseCss + fontCss + documentCss;
      doc.head.append(style);
    }

    function conditionStatus(when: Condition | undefined, scope: Scope): "yes" | "no" | "unknown" {
      if (!when) return "yes";
      let unknown = false;
      const min = lengthPx(when.minWidth, env.initialFontSize);
      const max = lengthPx(when.maxWidth, env.initialFontSize);
      if (when.minWidth && min === undefined) unknown = true;
      if (when.maxWidth && max === undefined) unknown = true;
      if (min !== undefined && width < min) return "no";
      if (max !== undefined && width > max) return "no";
      if (when.interaction) return "no";
      if (when.colorScheme && when.colorScheme !== colorScheme) return "no";
      if (when.expr) {
        const value = resolveExpr(when.expr, scope);
        if (!value.known) unknown = true;
        else if (
          when.equals !== undefined ? !sameJson(value.value, when.equals) : !truthy(value.value)
        )
          return "no";
      }
      return unknown ? "unknown" : "yes";
    }

    function listMarkerCapableWithoutEvidence(n: Node, scope: Scope): boolean {
      if (n.tag === "li") {
        const displays = (n.style ?? []).filter(
          (d) => d.property === "display" && conditionStatus(d.when, scope) === "yes",
        );
        const display = displays.at(-1)?.value;
        if (!display) return true;
        const concrete = concreteValue(display);
        if (!concrete) return true;
        if (concrete.kind === "keyword") return concrete.value.split(/\s+/).includes("list-item");
      }
      for (const declaration of [...(n.style ?? [])].reverse()) {
        if (
          declaration.property !== "display" ||
          conditionStatus(declaration.when, scope) !== "yes"
        )
          continue;
        const display = concreteValue(declaration.value);
        if (!display) return true;
        return display.kind === "keyword" && display.value.split(/\s+/).includes("list-item");
      }
      return false;
    }

    function applyListMarker(el: HTMLElement, n: Node) {
      const marker = n.marker;
      if (!marker) return;
      // The model owns marker generation. Suppress the browser's inherited UA marker
      // even when this renderer cannot draw the modeled replacement.
      el.style.setProperty("list-style-type", "none");
      const content = marker.content;
      if (content.kind === "none") return;
      if (content.kind === "unresolved") {
        note(n, `list marker content: ${content.reason}`);
        return;
      }
      if (content.kind === "image") {
        note(n, "list marker images are unsupported by this renderer");
        return;
      }
      if (!content.text) return;
      if (marker.position.kind !== "inside" && marker.position.kind !== "outside") {
        note(n, `list marker position: ${marker.position.reason}`);
        return;
      }
      if (marker.font.kind !== "resolved") {
        note(n, `list marker font: ${marker.font.reason}`);
        return;
      }
      const variables: [string, string][] = [];
      for (const [field, variable, property] of markerFontProperties) {
        const css = markerValueCss(marker.font[field], env, property);
        if (!css) {
          note(n, `list marker ${property} is unsupported by this renderer`);
          return;
        }
        variables.push([variable, css]);
      }
      const color = marker.color ? markerValueCss(marker.color, env, "color") : undefined;
      if (marker.color && !color) {
        note(n, "list marker color is unsupported by this renderer");
        return;
      }

      el.style.setProperty("list-style-position", marker.position.kind);
      el.setAttribute("data-dui-marker-font", "resolved");
      for (const [variable, css] of variables) el.style.setProperty(variable, css);
      if (color) el.style.setProperty("--dui-marker-color", color);

      const symbolicTexts: Record<string, string> = {
        disc: "\u2022 ",
        circle: "\u25e6 ",
        square: "\u25aa ",
      };
      if (content.counterStyle && symbolicTexts[content.counterStyle] === content.text) {
        // Symbolic predefined styles have UA-chosen glyph geometry. Use the modeled
        // identity, not the source declaration, to select that platform realization.
        el.style.setProperty("list-style-type", content.counterStyle);
      } else {
        el.setAttribute("data-dui-marker-content", content.text);
      }
    }

    function applyStyles(el: HTMLElement, n: Node, scope: Scope) {
      const declarations = n.style ?? [];
      const positioningUnknown = new Map<string, string>();
      const declared = new Set(declarations.map((d) => d.property));
      const composite = new Map<string, string>();
      let fillLayers: Extract<Value, { kind: "fillLayers" }> | undefined;
      let hasFillLayers = false;
      let columnSpan: number | undefined;
      let rowSpan: number | undefined;
      let transformText: string | undefined;
      let transformSource: string | undefined;
      let transformOriginX: string | null | undefined;
      let transformOriginY: string | null | undefined;
      for (const d of declarations) {
        if (listMarkerInputProperties.has(d.property)) continue;
        const applies = conditionStatus(d.when, scope);
        if (applies === "no") continue;
        if (applies === "unknown") {
          if (d.property === "transformOriginX") transformOriginX = null;
          if (d.property === "transformOriginY") transformOriginY = null;
          note(n, d.from.text);
          continue;
        }
        if (d.property === "transform") {
          const value = typedValue(d.value);
          transformText = value.kind === "transforms" ? transformCss(value, env) : undefined;
          transformSource = d.from.text;
          continue;
        }
        if (d.property === "transformOriginX" || d.property === "transformOriginY") {
          const value = cssValue(d.value, env);
          if (d.property === "transformOriginX") transformOriginX = value ?? null;
          else transformOriginY = value ?? null;
          if (value === undefined) note(n, d.from.text);
          continue;
        }
        if (d.property === "fillLayers") {
          hasFillLayers = true;
          const value = typedValue(d.value);
          if (value.kind === "fillLayers") fillLayers = value;
          else note(n, d.from.text);
          continue;
        }
        if (d.property === "clipShape") {
          const value = typedValue(d.value);
          const css = value.kind === "clipShape" ? clipShapeCss(value, env) : undefined;
          if (css) el.style.clipPath = css;
          else note(n, d.from.text);
          continue;
        }
        if (d.property === "strokeDashArray") {
          const css = dashPatternValueCss(d.value, env);
          if (css) el.style.setProperty("stroke-dasharray", css);
          else note(n, d.from.text);
          continue;
        }
        if (compositeProperties.has(d.property)) {
          const val = cssValue(d.value, env);
          if (val) composite.set(d.property, val);
          else note(n, d.from.text);
          continue;
        }
        if (d.property === "gridColumnSpan" || d.property === "gridRowSpan") {
          const span = d.value.kind === "number" ? d.value.value : undefined;
          if (d.property === "gridColumnSpan") columnSpan = span;
          else rowSpan = span;
          if (span === undefined) note(n, d.from.text);
          continue;
        }
        if (d.property === "gridAutoFlow") {
          const value = d.value;
          if (value.kind === "keyword" && (value.value === "row" || value.value === "column"))
            el.style.gridAutoFlow = value.value;
          else note(n, d.from.text);
          continue;
        }
        if (
          d.property === "gridTemplateColumns" ||
          d.property === "gridTemplateRows" ||
          d.property === "gridAutoColumns" ||
          d.property === "gridAutoRows"
        ) {
          // A missing track would shift the rest of the pattern. Only emit a complete list.
          const tracks =
            d.value.kind === "tracks" ? d.value.tracks.map((t) => gridTrackCss(t, env)) : [];
          if (tracks.length && tracks.every((track) => track !== undefined))
            el.style[d.property] = tracks.join(" ");
          else note(n, d.from.text);
          continue;
        }
        if (d.property === "gridColumnMinimum") {
          if (d.value.kind === "keyword" && d.value.value === "single") {
            el.style.gridTemplateColumns = "minmax(0,1fr)";
            continue;
          }
          const min = cssValue(d.value, env);
          if (min && ["length", "clamp"].includes(typedValue(d.value).kind)) {
            el.style.gridTemplateColumns = `repeat(auto-fit,minmax(${min},1fr))`;
            continue;
          }
          note(n, d.from.text);
          continue;
        }
        if (d.property === "backdropBlur") {
          const amount = cssValue(d.value, env);
          if (amount && ["length", "clamp"].includes(typedValue(d.value).kind))
            el.style.backdropFilter = `blur(${amount})`;
          else note(n, d.from.text);
          continue;
        }
        if (d.property === "fontVariationAxes") {
          const val = cssValue(d.value, env);
          if (val && CSS.supports("font-variation-settings", val)) {
            el.style.fontVariationSettings = val;
            const axes = typedValue(d.value);
            const list = axes.kind === "fontVariationAxes" ? axes.axes : [];
            if (!list.some((axis) => axis.tag === "opsz")) {
              // Without an opsz entry the model proves optical sizing off; the browser
              // default would otherwise instantiate opsz at the font size on its own.
              el.style.fontOpticalSizing = "none";
            }
          } else note(n, d.from.text);
          continue;
        }
        const key = directCss[d.property];
        const val = cssValue(d.value, env);
        if (
          d.property === "position" ||
          d.property === "top" ||
          d.property === "right" ||
          d.property === "bottom" ||
          d.property === "left"
        ) {
          if (key && val && CSS.supports(key, val)) positioningUnknown.delete(d.property);
          else {
            positioningUnknown.set(
              d.property,
              d.value.kind === "unresolved" ? d.value.reason : d.from.text,
            );
          }
        }
        if (!key || !val || !CSS.supports(key, val)) {
          note(n, d.from.text);
          continue;
        }
        let value = val;
        if (
          (d.property === "alignItems" || d.property === "justifyContent") &&
          (val === "start" || val === "end")
        )
          value = val === "start" ? "flex-start" : "flex-end";
        if (
          d.property === "direction" ||
          d.property === "alignItems" ||
          d.property === "justifyContent" ||
          d.property === "wrap"
        ) {
          if (d.property === "direction" && value === "overlay") {
            el.classList.add("dui-overlay");
            continue;
          }
          if (!el.style.display) el.style.display = "flex";
        }
        if (
          (d.property === "alignItems" || d.property === "justifyContent") &&
          (val === "flex-start" || val === "flex-end") &&
          !el.style.display
        )
          el.style.display = "flex";
        el.style.setProperty(key, value);
      }
      if (
        !n.marker &&
        declarations.some((d) => listMarkerInputProperties.has(d.property)) &&
        listMarkerCapableWithoutEvidence(n, scope)
      )
        note(n, "list marker evidence is missing from the model");
      applyListMarker(el, n);
      // A span fills only an unspecified side. An explicit line, including
      // auto, wins regardless of declaration order. Ignore inactive rules.
      if (columnSpan !== undefined || rowSpan !== undefined) {
        const hasLine = (key: string) =>
          declarations.some((d) => d.property === key && conditionStatus(d.when, scope) !== "no");
        if (columnSpan !== undefined) {
          if (!hasLine("gridColumnEnd")) el.style.gridColumnEnd = `span ${columnSpan}`;
          else if (!hasLine("gridColumnStart") && Number(el.style.gridColumnEnd))
            el.style.gridColumnStart = `span ${columnSpan}`;
        }
        if (rowSpan !== undefined) {
          if (!hasLine("gridRowEnd")) el.style.gridRowEnd = `span ${rowSpan}`;
          else if (!hasLine("gridRowStart") && Number(el.style.gridRowEnd))
            el.style.gridRowStart = `span ${rowSpan}`;
        }
      }
      const insetNames = ["top", "right", "bottom", "left"] as const;
      const positionIssue = positioningUnknown.get("position");
      const insetIssues = insetNames
        .map((property) => [property, positioningUnknown.get(property)] as const)
        .filter(
          (entry): entry is readonly [(typeof insetNames)[number], string] =>
            entry[1] !== undefined,
        );
      let positioningReason: string | undefined;
      let positioningApproximation = "normal-flow";
      if (positionIssue) {
        const insetDetail = insetIssues.length
          ? `; inset input${insetIssues.length === 1 ? "" : "s"} ${insetIssues
              .map(([property, reason]) => `${property} (${reason})`)
              .join(", ")} also unresolved`
          : "";
        positioningReason = `box position is unknown because position is unresolved (${positionIssue})${insetDetail}; normal-flow layout is only an unverified approximation`;
      } else if (insetIssues.length) {
        const scheme = el.style.position || "static";
        const inputs = insetIssues.map(([property]) => property).join(", ");
        const detail = insetIssues
          .map(([property, reason]) => `${property} (${reason})`)
          .join(", ");
        if (
          scheme === "relative" ||
          scheme === "absolute" ||
          scheme === "fixed" ||
          scheme === "sticky"
        ) {
          positioningReason = `box position is unknown because position ${scheme} depends on unresolved inset input${insetIssues.length === 1 ? "" : "s"} ${detail}; the proven scheme is preserved and unresolved inset inputs are left unset; the painted position is only an unverified approximation`;
          positioningApproximation = "proven-scheme";
        } else if (scheme !== "static") {
          positioningReason = `box position is unknown because positioning scheme ${scheme} is not a recognized positioned scheme while inset input${insetIssues.length === 1 ? "" : "s"} ${inputs} is unresolved (${detail}); normal-flow layout is only an unverified approximation`;
        }
      }
      if (positioningReason) {
        if (positioningApproximation === "normal-flow") {
          for (const cssProperty of [
            "position",
            "top",
            "right",
            "bottom",
            "left",
            "inset",
            "inset-block",
            "inset-block-start",
            "inset-block-end",
            "inset-inline",
            "inset-inline-start",
            "inset-inline-end",
          ])
            el.style.removeProperty(cssProperty);
        } else {
          for (const [property] of insetIssues) el.style.removeProperty(property);
          for (const cssProperty of [
            "inset",
            "inset-block",
            "inset-block-start",
            "inset-block-end",
            "inset-inline",
            "inset-inline-start",
            "inset-inline-end",
          ])
            el.style.removeProperty(cssProperty);
        }
        const inputs = [
          ...(positionIssue ? ["position"] : []),
          ...insetIssues.map(([property]) => property),
        ];
        el.dataset.duiPositioning = "unverified";
        el.dataset.duiPositioningReason = positioningReason;
        el.dataset.duiPositioningApproximation = positioningApproximation;
        el.dataset.duiPositioningProperties = inputs.join(" ");
        note(n, positioningReason);
      }
      if (transformSource) {
        if (transformText && transformOriginX !== null && transformOriginY !== null) {
          el.style.transformOrigin = `${transformOriginX ?? "center"} ${transformOriginY ?? "center"}`;
          el.style.transform = transformText;
        } else {
          note(n, transformSource);
        }
      }
      if (declared.has("borderWidth") && ![...declared].some((p) => p.endsWith("Style")))
        el.style.borderStyle = "solid";
      for (const [widthProperty, styleProperty, cssProperty] of [
        ["borderTopWidth", "borderTopStyle", "border-top-style"],
        ["borderRightWidth", "borderRightStyle", "border-right-style"],
        ["borderBottomWidth", "borderBottomStyle", "border-bottom-style"],
        ["borderLeftWidth", "borderLeftStyle", "border-left-style"],
      ] as const)
        if (declared.has(widthProperty) && !declared.has(styleProperty))
          el.style.setProperty(cssProperty, "solid");

      if (fillLayers) applyFillLayers(el, fillLayers, env);
      const get = (k: string) => composite.get(k);
      if (!hasFillLayers && get("dotColor") && get("dotRadius"))
        el.style.backgroundImage = `radial-gradient(${get("dotColor")} ${get("dotRadius")},transparent ${get("dotRadius")})`;
      if (!hasFillLayers && get("tileWidth") && get("tileHeight"))
        el.style.backgroundSize = `${get("tileWidth")} ${get("tileHeight")}`;
      const shadow = ["shadowX", "shadowY", "shadowBlur", "shadowSpread", "shadowColor"].map(get);
      if (shadow.every(Boolean)) el.style.boxShadow = shadow.join(" ");
      for (const u of n.unresolvedStyle ?? []) note(n, u.text);
    }

    function resolvedPropEntries(n: Node, scope: Scope): [string, unknown][] {
      const entries: [string, unknown][] = [];
      for (const [name, expr] of Object.entries(n.props ?? {})) {
        const value = resolveExpr(expr, scope);
        if (!value.known || value.value === undefined || value.value === null) continue;
        if (
          name.startsWith("...") &&
          typeof value.value === "object" &&
          !Array.isArray(value.value)
        ) {
          for (const [key, spread] of Object.entries(value.value)) entries.push([key, spread]);
        } else entries.push([name, value.value]);
      }
      return entries;
    }

    function applyProps(el: HTMLElement, n: Node, scope: Scope) {
      for (const [name, raw] of resolvedPropEntries(n, scope)) {
        if (
          name === "className" &&
          !n.style?.some((d) => d.property === "display" && d.from?.syntax === "inline")
        ) {
          const classes = new Set(
            (Array.isArray(raw) ? raw : [raw])
              .filter((item): item is string => typeof item === "string")
              .flatMap((item) => item.split(/\s+/)),
          );
          for (const { className, declaration } of model.documentStyle?.displayClasses?.[
            componentId
          ] ??
            model.documentStyle?.displayClasses?.["*"] ??
            []) {
            if (
              classes.has(className) &&
              declaration.value.kind === "keyword" &&
              conditionStatus(declaration.when, scope) === "yes"
            ) {
              el.style.display = declaration.value.value;
            }
          }
          continue;
        }
        const value = mountedAttributeValue(name, raw);
        if (value !== null) el.setAttribute(name, value);
      }
      const assetSrc = resolvedPropEntries(n, scope).find(([name]) => name === "assetSrc")?.[1];
      if (
        el instanceof HTMLImageElement &&
        typeof assetSrc === "string" &&
        /^asset-[0-9a-f]{64}\.(png|jpe?g|gif|webp|avif|svg)$/.test(assetSrc)
      ) {
        el.src = (context.assetUrl ?? ((asset: string) => asset))(assetSrc);
      }
      if (el instanceof HTMLInputElement || el instanceof HTMLButtonElement) el.tabIndex = -1;
    }

    function pushSvgRecord(writes: SvgPropWrite[], value: Record<string, unknown>) {
      for (const [key, field] of Object.entries(value))
        writes.push({
          name: key,
          raw: field,
          known: field !== undefined && field !== null && field !== unknownProperty,
        });
    }

    // propSources are applied in source order before named props. resolvedPropEntries
    // only walks props, so geometry uses this list and lets a later write win.
    function svgPropWrites(node: Node, scope: Scope): SvgPropWrite[] {
      const writes: SvgPropWrite[] = [];
      for (const source of node.propSources ?? []) {
        const record = resolveExpr(source, scope);
        if (record.known && isSpreadRecord(record.value)) {
          pushSvgRecord(writes, record.value);
          continue;
        }
        const fields = unresolvedSpreadFields(source, (expr) => resolveExpr(expr, scope));
        if (!fields) {
          // An unresolved record can shadow any preceding attribute.
          note(node, exprLabel(source));
          writes.length = 0;
          continue;
        }
        for (const [key, field] of Object.entries(fields))
          writes.push({
            name: key,
            raw: field.value,
            known: field.known && field.value !== undefined && field.value !== null,
          });
      }
      for (const [name, expr] of Object.entries(node.props ?? {})) {
        const resolved = resolveExpr(expr, scope);
        if (name.startsWith("...")) {
          if (!resolved.known || !isSpreadRecord(resolved.value)) {
            note(node, exprLabel(expr));
            continue;
          }
          pushSvgRecord(writes, resolved.value);
          continue;
        }
        writes.push({
          name,
          raw: resolved.value,
          known: resolved.known && resolved.value !== undefined && resolved.value !== null,
        });
      }
      return writes;
    }

    function applySvgGeometry(el: SVGElement, node: Node, writes: readonly SvgPropWrite[]) {
      // A paint attribute is a specificity-zero cascade input, not a paint fact. When the
      // model carries evidence for the attribute's own property — a typed winner or an
      // unresolved winner — the attribute must not be copied raw: it could paint a
      // cascade loser or a value the cascade deliberately left unresolved. Without
      // evidence for that property the model is silent about it, the card is
      // source-backed, and the validated literal copy is the honest approximation
      // svgGeometry exists for.
      const evidence = (cssProperty: string) => {
        const property = vectorPaintModelProperties.get(cssProperty);
        if (!property) return false;
        return (
          (node.style ?? []).some((d) => d.property === property) ||
          (node.unresolvedStyle ?? []).some(
            (entry) => String(entry.cssProperty ?? "").toLowerCase() === cssProperty,
          )
        );
      };
      const filtered = writes.filter((write) => {
        const canonical = write.name
          .replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)
          .toLowerCase();
        return !vectorPaintAttributes.has(canonical) || !evidence(canonical);
      });
      const folded = foldSvgAttributes(filtered.filter((write) => write.name !== "children"));
      for (const name of folded.unknown) note(node, name);
      for (const attr of folded.apply) el.setAttribute(attr.name, attr.value);
      for (const attr of folded.reuse) {
        const reused = mountedAttributeValue(attr.name, attr.raw);
        if (reused !== null) el.setAttribute(attr.name, reused);
      }
    }

    function drawChildren(
      children: Node[] | undefined,
      scope: Scope,
      stack: string[],
      target: ParentNode,
    ) {
      for (const child of children ?? []) {
        if (
          child.kind === "element" &&
          !child.module &&
          (child.tag === "title" || child.tag === "desc") &&
          "namespaceURI" in target &&
          target.namespaceURI === SVG_NAMESPACE
        ) {
          // SVG descriptions are text-only here. Never turn a placeholder or
          // arbitrary descendants into visible HTML at an integration point.
          if (--budget < 0) throw Error("Model exceeds preview capacity");
          const description = doc.createElementNS(SVG_NAMESPACE, child.tag);
          description.dataset.modelNode = child.id;
          for (const part of child.children ?? []) {
            if (--budget < 0) throw Error("Model exceeds preview capacity");
            if (part.kind !== "text") {
              note(part, "Unsupported SVG description content");
              continue;
            }
            for (const expression of part.parts ?? []) {
              const value = resolveExpr(expression, scope);
              if (
                value.known &&
                (typeof value.value === "string" || typeof value.value === "number")
              )
                description.append(String(value.value));
              else note(part, "Unresolved SVG description text");
            }
          }
          target.append(description);
        } else target.append(draw(child, scope, stack));
      }
    }

    // The modeled document does not own the viewer's HTML element. Keep its
    // inheritance boundary inside the shadow tree, or on the detached document.
    function documentChildren(n: Node, scope: Scope, stack: string[]) {
      if (n === components.get(componentId)?.root) {
        for (const name of ["lang", "dir"]) {
          const expr = n.props?.[name];
          if (!expr || Object.keys(n.props ?? {}).some((key) => key.startsWith("..."))) continue;
          const result = resolveExpr(expr, scope);
          if (!result.known) continue;
          const value = mountedAttributeValue(name, result.value);
          if (value !== null) documentRoot.setAttribute(name, value);
        }
      }
      const group = doc.createDocumentFragment();
      drawChildren(n.children, scope, stack, group);
      return group;
    }

    function component(
      id: string,
      props: Map<string, unknown>,
      stack: string[],
      contexts?: Scope["contexts"],
      openProps = false,
    ): globalThis.Node {
      const c = components.get(id);
      if (!c || stack.includes(id) || stack.length >= 64)
        return placeholder("Unresolved component");
      if (c.location) {
        for (const diagnostic of translationProblems.get(c.location.file) ?? []) {
          if (diagnostic.start >= c.location.start && diagnostic.start < c.location.end)
            note(c.root, diagnostic.message);
        }
      }
      const slots = new Map<string, unknown>();
      const scope: Scope = {
        viewport: context.width ? { width, initialFontSize } : undefined,
        contexts,
        slots,
        items: new Map(),
        bindings: new Map(),
        expressions: new Map(Object.entries(context.expressionValues ?? {})),
        stack,
      };
      const ordinary = new Set(
        (c.slots ?? []).filter((s) => !s.name.startsWith("...")).map((s) => s.name),
      );
      const rest = new Map<string, unknown>();
      for (const [key, value] of props) if (!ordinary.has(key)) rest.set(key, value);
      const restProps = Object.fromEntries(rest);
      const closed = !openProps && ![...rest.keys()].some((key) => key.startsWith("..."));
      if (closed) closedRecords.add(restProps);
      for (const s of c.slots ?? []) {
        const explicit = Object.hasOwn(context.slotValues ?? {}, s.id);
        const initial = s.name.startsWith("...")
          ? { known: true, value: restProps }
          : props.has(s.name)
            ? { known: true, value: props.get(s.name) }
            : explicit
              ? { known: true, value: context.slotValues?.[s.id] }
              : s.initial
                ? resolveExpr(s.initial, scope)
                : {
                    known: stack.length > 0 && closed && s.kind === "prop" && s.optional === true,
                    value: undefined,
                  };
        if (initial.known) slots.set(s.id, initial.value);
      }
      return draw(c.root, scope, [...stack, id]);
    }

    function draw(n: Node, scope: Scope, stack: string[]): globalThis.Node {
      if (--budget < 0) throw Error("Model exceeds preview capacity");
      if (n.kind === "fragment") {
        if (n.provides) {
          const contexts = new Map(scope.contexts);
          contexts.set(n.provides.context, resolveExpr(n.provides.value, scope));
          scope = { ...scope, contexts };
        }
        const group = doc.createDocumentFragment();
        drawChildren(n.children, scope, stack, group);
        return group;
      }
      if (n.kind === "instance") {
        const target = components.get(n.component!);
        const props = new Map<string, unknown>();
        let openProps = false;
        for (const source of n.propSources ?? []) {
          const record = resolveExpr(source, scope);
          const value = record.known ? record.value : undefined;
          if (value !== null && typeof value === "object" && !Array.isArray(value)) {
            for (const [key, field] of Object.entries(value)) props.set(key, field);
          } else {
            const fields = unresolvedSpreadFields(source, (expr) => resolveExpr(expr, scope));
            if (fields) {
              // Absent keys do not replace earlier props. Conflicting or one-sided keys stay unknown.
              for (const [key, field] of Object.entries(fields))
                props.set(key, field.known ? field.value : unknownProperty);
            } else {
              // An unresolved record can shadow any preceding prop or supply an optional prop.
              openProps = true;
              for (const key of props.keys()) props.set(key, unknownProperty);
              for (const slot of target?.slots ?? []) {
                if (slot.kind === "prop" && !slot.name.startsWith("..."))
                  props.set(slot.name, unknownProperty);
              }
            }
          }
        }
        for (const [key, expr] of Object.entries(n.props ?? {})) {
          const value = resolveExpr(expr, scope);
          props.set(key, value.known ? value.value : unknownProperty);
        }
        if (target && n.children?.length) {
          const functionChild =
            n.children.length === 1 && n.children[0].kind === "renderFunction"
              ? n.children[0]
              : undefined;
          const content: NodeContent | FunctionContent = functionChild
            ? {
                functionContent: true,
                parameters: functionChild.parameters ?? [],
                nodes: functionChild.children ?? [],
                scope: copyScope(scope),
              }
            : {
                nodeContent: true,
                declarationStack: stack,
                nodes: n.children,
                scope: copyScope(scope),
              };
          const acceptsChildren = (target.slots ?? []).some(
            (slot) => slot.name === "children" || slot.name.startsWith("..."),
          );
          if (acceptsChildren) props.set("children", content);
        }
        return component(n.component!, props, stack, scope.contexts, openProps);
      }
      if (n.kind === "text") {
        const text = doc.createDocumentFragment();
        for (const expr of n.parts ?? []) {
          const value = resolveExpr(expr, scope);
          if (value.known && (typeof value.value === "string" || typeof value.value === "number"))
            text.append(String(value.value));
          else if (value.known && isNodeContent(value.value))
            drawChildren(
              value.value.nodes,
              { ...value.value.scope, contexts: scope.contexts },
              value.value.declarationStack,
              text,
            );
          else if (
            !value.known ||
            (typeof value.value === "object" && value.value !== null && value.value !== undefined)
          )
            text.append(placeholder(exprLabel(expr), exprLabel(expr)));
        }
        return text;
      }
      if (n.kind === "branch") {
        const value = n.on ? resolveExpr(n.on, scope) : { known: false };
        if (!value.known) {
          const subject = exprLabel(n.on ?? { kind: "opaque", text: "branch" });
          return placeholder(subject, subject);
        }
        const arm = (n.arms ?? []).find((arm) => {
          if (arm.when === "otherwise") return true;
          if ("equals" in arm.when) return sameJson(value.value, arm.when.equals);
          return truthy(value.value) === arm.when.truthy;
        });
        const group = doc.createDocumentFragment();
        drawChildren(arm?.children, scope, stack, group);
        return group;
      }
      if (n.kind === "list") {
        const value = n.source ? resolveExpr(n.source, scope, 200) : { known: false };
        if (!value.known || !Array.isArray(value.value)) {
          const subject = exprLabel(n.source ?? { kind: "opaque", text: "list" });
          return placeholder(subject, subject);
        }
        const group = doc.createDocumentFragment();
        for (const item of value.value.slice(0, 200)) {
          const nested = copyScope(scope);
          nested.items.set(n.id, item);
          drawChildren(n.children, nested, stack, group);
        }
        return group;
      }
      if (n.kind === "outlet") {
        const value = scope.slots.get(n.slot!);
        if (!isNodeContent(value)) return doc.createDocumentFragment();
        const group = doc.createDocumentFragment();
        drawChildren(
          value.nodes,
          { ...value.scope, contexts: scope.contexts },
          value.declarationStack,
          group,
        );
        return group;
      }
      if (n.kind === "renderFunction") return placeholder("render function value", "render");
      if (n.kind === "invoke") {
        const value = n.callee ? resolveExpr(n.callee, scope) : { known: false };
        const callable = value.known ? asFunctionContent(value.value, scope) : undefined;
        if (!callable) {
          const subject = exprLabel(n.callee!);
          return placeholder(subject, subject);
        }
        const args = (n.arguments ?? []).map((argument) => resolveExpr(argument, scope));
        const nested = {
          ...copyScope(callable.scope),
          contexts: scope.contexts,
        };
        (callable.parameters ?? []).forEach((parameter, index) => {
          const argument = args[index];
          if (parameter.kind === "identifier") {
            nested.bindings.delete(parameter.name);
            if (argument?.known) nested.bindings.set(parameter.name, argument.value);
            return;
          }
          for (const [key, name] of Object.entries(parameter.properties)) {
            nested.bindings.delete(name);
            if (!argument?.known) continue;
            const property = lookupPath(argument.value, [key]);
            if (property.known) nested.bindings.set(name, property.value);
          }
        });
        const group = doc.createDocumentFragment();
        drawChildren(callable.nodes, nested, stack, group);
        return group;
      }
      if (n.kind === "createElement") {
        const tagExpr = n.tag as unknown as Expr | undefined;
        const resolved = tagExpr ? resolveExpr(tagExpr, scope) : { known: false };
        const rawTag =
          resolved.known && typeof resolved.value === "string" ? resolved.value : undefined;
        if (rawTag === "head") return doc.createDocumentFragment();
        if (rawTag === "html") return documentChildren(n, scope, stack);
        const tag = safeModelElementTag(rawTag);
        if (!tag) {
          const subject = tagExpr ? exprLabel(tagExpr) : "createElement";
          return placeholder(subject, subject);
        }
        const el = doc.createElement(tag);
        el.dataset.modelNode = n.id;
        applyProps(el, n, scope);
        drawChildren(n.children, scope, stack, el);
        return el;
      }
      if (n.kind !== "element") return placeholder(n.reason ?? n.kind, n.subject ?? "placeholder");
      if (n.tag === "script" || n.tag === "head") return doc.createDocumentFragment();
      if (n.tag === "html") return documentChildren(n, scope, stack);
      if (n.module) {
        const el = doc.createElement("span");
        el.dataset.modelNode = n.id;
        el.dataset.modelModule = `${n.module} ${n.tag ?? ""}`.trim();
        applyStyles(el, n, scope);
        if (n.children?.length) drawChildren(n.children, scope, stack, el);
        else {
          note(n, `${n.module} ${n.tag ?? "component"}`);
          el.append(placeholder(n.tag ?? n.module, n.tag ?? n.module));
        }
        return el;
      }
      if (n.tag && isOmittedSvgResourceTag(n.tag)) {
        note(n, n.tag);
        return doc.createDocumentFragment();
      }
      if (n.tag && isSvgGeometryTag(n.tag)) {
        const el = doc.createElementNS(SVG_NAMESPACE, n.tag) as SVGElement;
        el.dataset.modelNode = n.id;
        applyStyles(el as unknown as HTMLElement, n, scope);
        const propWrites = svgPropWrites(n, scope);
        applySvgGeometry(el, n, propWrites);
        const childrenProp = [...propWrites]
          .reverse()
          .find((write) => write.name === "children" && write.known)?.raw;
        if (isNodeContent(childrenProp)) {
          drawChildren(
            childrenProp.nodes,
            { ...childrenProp.scope, contexts: scope.contexts },
            childrenProp.declarationStack,
            el,
          );
        } else if (typeof childrenProp === "string" || typeof childrenProp === "number") {
          el.append(String(childrenProp));
        } else {
          drawChildren(n.children, scope, stack, el);
        }
        return el;
      }
      const canvasStatus = n.props?.["data-dui-canvas-status"];
      if (
        n.tag === "canvas" &&
        canvasStatus?.kind === "literal" &&
        canvasStatus.value === "recorded"
      ) {
        // Detached HTML documents have no font environment for Canvas text.
        const frame = replayCanvasFrame(document, n.props, canvasBudget);
        if (frame) {
          // Both inert documents are serialized. Only locally generated PNG bytes survive.
          const image = doc.createElement("img");
          image.dataset.modelNode = n.id;
          applyStyles(image, n, scope);
          applyProps(image, n, scope);
          image.width = frame.width;
          image.height = frame.height;
          image.alt = image.getAttribute("aria-label") ?? "Canvas 2D";
          image.src = frame.toDataURL("image/png");
          return image;
        }
        return placeholder("canvas drawing not rasterized", "canvas");
      }
      // An executed custom host can contain ordinary light DOM. Keep the box
      // and its proven children without registering or mounting the source tag.
      const xpath = n.props?.["data-dui-execution-xpath"];
      const customHost =
        model.executedDocument &&
        xpath?.kind === "literal" &&
        typeof xpath.value === "string" &&
        xpath.value.startsWith("/") &&
        n.tag &&
        /^[a-z][a-z0-9._]*-[a-z0-9._-]+$/.test(n.tag) &&
        n.children?.length;
      const tag = customHost ? "span" : safeModelElementTag(n.tag);
      if (customHost) note(n, "Custom element host is approximate");
      if (!tag)
        return placeholder(n.reason ?? n.tag ?? n.kind, n.subject ?? n.tag ?? "placeholder");
      const el = doc.createElement(tag);
      el.dataset.modelNode = n.id;
      applyStyles(el, n, scope);
      applyProps(el, n, scope);
      // attr() keeps generated strings out of CSS syntax and the DOM child list.
      for (const side of ["before", "after"] as const) {
        const text = n.generatedText?.[side]?.text;
        if (typeof text === "string" && text) el.setAttribute("data-dui-" + side, text);
      }
      const offset = readElementScroll(model.executedDocument, n.props);
      if (offset && n.tag !== "body" && n.tag !== "html") {
        note(n, "Element scroll position is unverified");
        if (isolated) el.dataset.duiScrollIndex = String(scrollPositions.push(offset) - 1);
      }
      const shadow = shadowVisualState(n);
      if (shadow.reason) {
        note(n, shadow.reason);
        el.append(placeholder(shadow.reason, "shadow root"));
      } else if (shadow.useLightChildren) {
        const childrenProp = resolvedPropEntries(n, scope)
          .reverse()
          .find(([name]) => name === "children")?.[1];
        if (isNodeContent(childrenProp)) {
          drawChildren(
            childrenProp.nodes,
            { ...childrenProp.scope, contexts: scope.contexts },
            childrenProp.declarationStack,
            el,
          );
        } else if (typeof childrenProp === "string" || typeof childrenProp === "number") {
          el.append(String(childrenProp));
        } else {
          drawChildren(n.children, scope, stack, el);
        }
      }
      return el;
    }

    const documentRoot = isolated ? doc.createElement("div") : doc.documentElement;
    const root = component(componentId, new Map(), []);
    if (isolated) {
      documentRoot.className = "dui-document-body";
      documentRoot.append(root);
      doc.body.append(documentRoot);
    } else {
      doc.body.append(root);
    }
    return {
      doc,
      css: baseCss + fontCss + documentCss,
      viewport: { width, ...(height === undefined ? {} : { height }) },
      fontCss,
      unresolved: [...unresolved],
      ...(scrollPositions.length ? { scrollPositions } : {}),
    };
  };
}

function shadowVisualState(node: ModelNode): {
  useLightChildren: boolean;
  reason?: string;
} {
  const root = node.shadowRoot;
  if (!root) return { useLightChildren: true };
  if (root.projection === "default-slot") return { useLightChildren: true };
  const shadowChildren = Array.isArray(root.children) ? root.children.length : 0;
  const scopedSheets = Array.isArray(root.styleSheets) ? root.styleSheets.length : undefined;
  if (
    root.projection === "empty-live-region" ||
    (root.projection === "represented" && shadowChildren === 0 && scopedSheets === 0)
  ) {
    return { useLightChildren: false };
  }
  if (root.projection === "omitted") {
    return { useLightChildren: false, reason: "shadow root content is unknown" };
  }
  if (root.projection === "represented" && shadowChildren === 0) {
    return {
      useLightChildren: false,
      reason:
        scopedSheets === undefined
          ? "shadow root scoped style evidence is incomplete"
          : "shadow root scoped styles are unsupported",
    };
  }
  return { useLightChildren: false, reason: "shadow root rendering is unsupported" };
}

function cardResult({
  doc,
  css,
  ...result
}: ReturnType<ReturnType<typeof prepareDrawing>>): CardRenderResult {
  return { ...result, markup: `<style>${css}</style>` + doc.body.innerHTML };
}

/** The v0.3.0 approximate renderer: TypeScript/DOM, model-only, and replaceable. */
export function createDomModelRenderer() {
  // Hot reload replaces the frozen model. No DOM, markup, viewport-specific
  // result or user input is retained by this index.
  const indexes = new WeakMap<Model, ReturnType<typeof indexModel>>();
  return {
    renderCard(model, componentId, context = {}) {
      let index = indexes.get(model);
      if (!index) {
        index = indexModel(model);
        indexes.set(model, index);
      }
      return cardResult(prepareDrawing(model, componentId, context, index)(true));
    },
    render(model, componentId, context = {}) {
      const draw = prepareDrawing(model, componentId, context, indexModel(model));
      const iframe = draw(false);
      const card = cardResult(draw(true));
      return {
        ...card,
        html: "<!doctype html>" + iframe.doc.documentElement.outerHTML,
        unresolved: [...new Set([...iframe.unresolved, ...card.unresolved])],
      };
    },
  } satisfies SourceModelRenderer;
}

const defaultRenderer = createDomModelRenderer();
export function drawModel(model: Model, componentId: string, context?: ModelRenderContext) {
  return defaultRenderer.render(model, componentId, context);
}
