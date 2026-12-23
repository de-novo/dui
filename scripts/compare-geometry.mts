#!/usr/bin/env node
// Compare render-web geometry with a Chrome oracle dump for one expanded component.
// Usage:
//   node scripts/compare-geometry.mts --model expanded.json --component COMPONENT \
//     --chrome chrome.json [--out report.json] [--boxes-out boxes.json] \
//     [--width PX] [--height PX] [--alignment identity|order] [--boxes boxes.json] [--color-scheme light|dark]
// The script builds adapters/render-web when needed, renders the expanded model in
// Chrome as an explicit verification step, exports every [data-dui-node] box, pairs
// model and oracle elements with the shared identity aligner, and reports per-axis
// shares within 2px and 4px plus the worst offenders. `--alignment order` keeps the
// old document-order pairing for comparison.
import {
  copyFileSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import {
  alignElements,
  bodySubtreeElements,
  chromeAlignmentElements,
  chromeReferenceColorScheme,
  collectModelElements,
  LAYOUT_READ_UNKNOWN_REASON,
  modelAlignmentElements,
  NEVER_SETTLED_TIME_DEPENDENT_REASON,
  RANDOM_VALUES_UNSEEDED_REASON,
  SCRIPT_ANIMATION_REASON,
  unverifiedExecutionScreen,
  type Json,
} from "./oracle-alignment.mts";
import {
  componentHasElementDeterminismMarkers,
  inspectChromeReferenceDeterminism,
  LEGACY_UNSEEDED_REFERENCE_REASON,
  legacyRowDeterminismExclusion,
} from "./chrome-reference-determinism.mts";
import { analyzeGeometry, type GeometryInput, type Rect } from "./geometry-root-causes.mts";
import {
  comparisonProvenance,
  provenanceSummary,
  provenanceUsage,
  type ProvenanceArgs,
} from "./oracle-provenance.mts";

type Args = ProvenanceArgs & Record<string, string> & { alignment?: "identity" | "order" };

function args(argv: string[]): Args {
  const out: Args = {};
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (!arg.startsWith("--")) continue;
    out[arg.slice(2)] = argv[++i];
  }
  return out;
}

function readJson(path: string): Json {
  return JSON.parse(readFileSync(path, "utf8"));
}

function run(command: string, args: string[], cwd: string, env: NodeJS.ProcessEnv): void {
  const result = spawnSync(command, args, { cwd, env, encoding: "utf8" });
  if (result.status !== 0) {
    throw new Error(
      `${command} ${args.join(" ")} failed (${result.status})\n${result.stdout}\n${result.stderr}`,
    );
  }
}

function numeric(value: unknown): number {
  return typeof value === "number" && Number.isFinite(value) ? value : 0;
}

function rectFrom(value: Json | undefined): Rect {
  return {
    x: numeric(value?.x),
    y: numeric(value?.y),
    width: numeric(value?.width),
    height: numeric(value?.height),
  };
}

function visibleRect(rect: Rect): boolean {
  return rect.width > 0 && rect.height > 0;
}

const UNRESOLVED_POSITION_ROW_REASON = "unresolved position geometry";

function positioningEvidence(box: Json | undefined): Json | undefined {
  const positioning = box?.positioning;
  if (positioning?.status !== "unverified") return undefined;
  return {
    reason: String(positioning.reason ?? "unresolved position"),
    approximation: String(positioning.approximation ?? "normal-flow"),
    properties: Array.isArray(positioning.properties) ? positioning.properties.map(String) : [],
  };
}

function positionUncertaintyFor(element: Json | null, roots: Map<string, Json>): Json | undefined {
  let current = element;
  let inherited = false;
  while (current) {
    const evidence = roots.get(String(current.id));
    if (evidence) {
      return {
        ...evidence,
        sourceNodeId: String(current.id),
        inherited,
      };
    }
    inherited = true;
    current = current.__parent;
  }
  return undefined;
}

function rectDeltas(actual: Rect, expected: Rect): Rect {
  return {
    x: actual.x - expected.x,
    y: actual.y - expected.y,
    width: actual.width - expected.width,
    height: actual.height - expected.height,
  };
}

function maxAbsRectDelta(deltas: Rect): number {
  return Math.max(
    Math.abs(deltas.x),
    Math.abs(deltas.y),
    Math.abs(deltas.width),
    Math.abs(deltas.height),
  );
}

function hasBoxOrigin(box: Json | undefined): boolean {
  return Number.isFinite(box?.x) && Number.isFinite(box?.y);
}

function hasRectOrigin(rect: Json | undefined): boolean {
  return Number.isFinite(rect?.x) && Number.isFinite(rect?.y);
}

function relativeToOrigin(rect: Rect, origin: { x: number; y: number }): Rect {
  return {
    x: rect.x - origin.x,
    y: rect.y - origin.y,
    width: rect.width,
    height: rect.height,
  };
}

function chromePairForPositioningRoot(
  element: Json,
  oracleByModelId: Map<string, Json>,
  chrome: Json,
): Json | undefined {
  const paired = oracleByModelId.get(String(element.id));
  if (paired) return paired;
  const xpath = String(element.__xpath ?? "");
  if (!xpath) return undefined;
  const tag = String(element.tag ?? "").toLowerCase();
  return (chrome.elements ?? []).find(
    (candidate: Json) =>
      String(candidate.xpath ?? "") === xpath && String(candidate.tag ?? "").toLowerCase() === tag,
  );
}

function isModelElement(node: Json): boolean {
  return node.kind === "element" || (typeof node.tag === "string" && Array.isArray(node.style));
}

function insideSvg(element: Json): boolean {
  let current = element.__parent;
  while (current) {
    if (String(current.tag ?? "").toLowerCase() === "svg") return true;
    current = current.__parent;
  }
  return false;
}

function previousModelElement(element: Json): Json | undefined {
  const parent = element.__parent;
  if (!parent) return undefined;
  const siblings = (parent.children ?? []).filter((child: Json) => isModelElement(child));
  const index = siblings.indexOf(element);
  return index > 0 ? siblings[index - 1] : undefined;
}

function xpathParentPath(xpath: unknown): string | undefined {
  const value = String(xpath ?? "");
  const index = value.lastIndexOf("/");
  return index > 0 ? value.slice(0, index) : undefined;
}

function chromeRelations(chrome: Json, oracle: Json): { parent?: Json; previousSibling?: Json } {
  const elements = chrome.elements ?? [];
  const byXpath = new Map<string, Json>(
    elements.map((element: Json) => [String(element.xpath ?? ""), element]),
  );
  const parentPath = xpathParentPath(oracle.xpath);
  const parent = parentPath ? byXpath.get(parentPath) : undefined;
  const positions = new Map<number, number>(
    elements.map((element: Json, index: number) => [Number(element.index), index]),
  );
  let previousSibling: Json | undefined;
  const oraclePosition = positions.get(Number(oracle.index ?? -1)) ?? -1;
  for (let index = oraclePosition - 1; index >= 0; index -= 1) {
    const candidate = elements[index];
    if (!candidate || xpathParentPath(candidate.xpath) !== parentPath) continue;
    const rect = rectFrom(candidate.rect);
    if (candidate.rendered === true && visibleRect(rect)) {
      previousSibling = candidate;
      break;
    }
  }
  return { parent, previousSibling };
}

function textSnippet(value: unknown, length = 120): string {
  return String(value ?? "")
    .replace(/\s+/g, " ")
    .trim()
    .slice(0, length);
}

function splitCssList(text: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let quote: string | undefined;
  let start = 0;
  for (let index = 0; index < text.length; index += 1) {
    const char = text[index];
    if (quote) {
      if (char === quote && text[index - 1] !== "\\") quote = undefined;
      continue;
    }
    if (char === '"' || char === "'") quote = char;
    else if (char === "(") depth += 1;
    else if (char === ")") depth = Math.max(0, depth - 1);
    else if (char === "," && depth === 0) {
      parts.push(text.slice(start, index).trim());
      start = index + 1;
    }
  }
  parts.push(text.slice(start).trim());
  return parts.filter(Boolean);
}

function rgbDistance(a: number[], b: number[]): number {
  return Math.max(
    Math.abs((a[0] - b[0]) * 255),
    Math.abs((a[1] - b[1]) * 255),
    Math.abs((a[2] - b[2]) * 255),
    Math.abs((a[3] ?? 1) - (b[3] ?? 1)) * 255,
  );
}

function rgbColorChannels(text: string): number[] | null {
  const match = /^rgba?\(([^)]*)\)$/i.exec(text.trim());
  if (!match) return null;
  const parts = match[1].split(/[\s,/]+/).filter(Boolean);
  if (parts.length < 3) return null;
  const channel = (part: string) => {
    const value = part.endsWith("%") ? parseFloat(part) * 2.55 : parseFloat(part);
    return Number.isFinite(value) ? value / 255 : null;
  };
  const rgb = parts.slice(0, 3).map(channel);
  if (rgb.some((value) => value === null)) return null;
  return [...(rgb as number[]), parts[3] === undefined ? 1 : parseFloat(parts[3])];
}

function oklchColorChannels(text: string): number[] | null {
  const match = /^oklch\(\s*([\d.]+)\s+([\d.]+)\s+([\d.]+)(?:\s*\/\s*([\d.%]+))?\s*\)$/i.exec(
    text.trim(),
  );
  if (!match) return null;
  const lightness = parseFloat(match[1]);
  const chroma = parseFloat(match[2]);
  const hue = (parseFloat(match[3]) * Math.PI) / 180;
  const alpha =
    match[4] === undefined
      ? 1
      : match[4].endsWith("%")
        ? parseFloat(match[4]) / 100
        : parseFloat(match[4]);
  const a = chroma * Math.cos(hue);
  const b = chroma * Math.sin(hue);
  const l_ = lightness + 0.3963377774 * a + 0.2158037573 * b;
  const m_ = lightness - 0.1055613458 * a - 0.0638541729 * b;
  const s_ = lightness - 0.0894841775 * a - 1.291485548 * b;
  const l = l_ ** 3;
  const m = m_ ** 3;
  const s = s_ ** 3;
  const linear = [
    +4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
  const encode = (value: number) => {
    const sign = value < 0 ? -1 : 1;
    const abs = Math.abs(value);
    const encoded = abs > 0.0031308 ? 1.055 * abs ** (1 / 2.4) - 0.055 : 12.92 * abs;
    return Math.min(1, Math.max(0, sign * encoded));
  };
  return [...linear.map(encode), alpha];
}

function srgbColorChannels(text: string): number[] | null {
  const match = /^color\(srgb\s+([\d.]+)\s+([\d.]+)\s+([\d.]+)(?:\s*\/\s*([\d.%]+))?\)$/i.exec(
    text.trim(),
  );
  if (!match) return null;
  const alpha =
    match[4] === undefined
      ? 1
      : match[4].endsWith("%")
        ? parseFloat(match[4]) / 100
        : parseFloat(match[4]);
  return [parseFloat(match[1]), parseFloat(match[2]), parseFloat(match[3]), alpha];
}

function colorEquivalent(left: string, right: string): boolean {
  const leftColor = rgbColorChannels(left) ?? oklchColorChannels(left) ?? srgbColorChannels(left);
  const rightColor =
    rgbColorChannels(right) ?? oklchColorChannels(right) ?? srgbColorChannels(right);
  return leftColor !== null && rightColor !== null && rgbDistance(leftColor, rightColor) <= 2.5;
}

function normalizeBackgroundPart(property: string, text: string): string {
  let normalized = text.trim().replace(/\s+/g, " ").toLowerCase();
  if (property === "position") {
    normalized = normalized
      .split(" ")
      .map((part) => (part === "0px" ? "0%" : part))
      .join(" ");
  }
  if ((property === "repeat" || property === "size") && /^([^ ]+) \1$/.test(normalized)) {
    normalized = normalized.split(" ")[0];
  }
  return normalized;
}

function repeatedCssParts(text: string, count: number): string[] {
  const parts = splitCssList(text);
  if (!parts.length) return [];
  return Array.from({ length: count }, (_, index) => parts[index % parts.length]);
}

function backgroundComparison(
  actual: Json | undefined,
  expected: Json | undefined,
): Json | undefined {
  if (!actual || !expected) return undefined;
  const layered = [
    ["image", "backgroundImage"],
    ["size", "backgroundSize"],
    ["position", "backgroundPosition"],
    ["repeat", "backgroundRepeat"],
    ["origin", "backgroundOrigin"],
    ["clip", "backgroundClip"],
  ] as const;
  const mismatches: string[] = [];
  const details: Json = {};
  const actualImages = splitCssList(String(actual.image ?? ""));
  const expectedImages = splitCssList(String(expected.backgroundImage ?? ""));
  const layerCount = Math.max(actualImages.length, expectedImages.length, 1);
  for (const [key, chromeProperty] of layered) {
    const actualParts = repeatedCssParts(String(actual[key] ?? ""), layerCount);
    const expectedParts = repeatedCssParts(String(expected[chromeProperty] ?? ""), layerCount);
    const equal =
      actualParts.length === expectedParts.length &&
      actualParts.every(
        (part, index) =>
          normalizeBackgroundPart(key, part) === normalizeBackgroundPart(key, expectedParts[index]),
      );
    details[key] = { actual: actualParts, expected: expectedParts, equal };
    if (!equal) mismatches.push(key);
  }
  const actualColor = String(actual.color ?? "");
  const expectedColor = String(expected.backgroundColor ?? "");
  const colorEqual =
    normalizeBackgroundPart("color", actualColor) ===
      normalizeBackgroundPart("color", expectedColor) ||
    colorEquivalent(actualColor, expectedColor);
  details.color = { actual: actual.color, expected: expected.backgroundColor, equal: colorEqual };
  if (!colorEqual) mismatches.push("color");
  return { equal: mismatches.length === 0, mismatches, details };
}

function main(): void {
  const options = args(process.argv.slice(2));
  if (!options.model || !options.component || !options.chrome) {
    console.error(
      `usage: node scripts/compare-geometry.mts --model expanded.json --component COMPONENT --chrome chrome.json [--out report.json] [--boxes-out boxes.json] [--boxes boxes.json] [--width PX] [--height PX] [--alignment identity|order] [--color-scheme light|dark] ${provenanceUsage}`,
    );
    process.exit(2);
  }
  const repoRoot = resolve(import.meta.dirname, "..");
  const adapterRoot = resolve(repoRoot, "adapters/render-web");
  const renderer = resolve(adapterRoot, "dist/render-model.js");
  const env = {
    ...process.env,
    DUI_CHROME: process.env.DUI_CHROME ?? process.env.DUI_CHROMIUM ?? process.env.CHROME_PATH,
  };
  const precomputedBoxes = options.boxes ? resolve(options.boxes) : undefined;
  if (!precomputedBoxes && !existsSync(renderer)) run("npm", ["run", "build"], adapterRoot, env);

  const model = readJson(options.model);
  const chrome = readJson(options.chrome);
  const referenceColorScheme = chromeReferenceColorScheme(chrome, options["color-scheme"]);
  const component = (model.components ?? []).find((item: Json) => item.id === options.component);
  if (!component) throw new Error(`component not found: ${options.component}`);
  const width = Number(options.width ?? chrome.viewport?.width ?? 390);
  const height = Number(options.height ?? chrome.viewport?.height ?? 844);

  const temp = mkdtempSync(join(tmpdir(), "dui-geometry-"));
  try {
    const renderedPng = join(temp, "render.png");
    const tempBoxes = join(temp, "boxes.json");
    if (!precomputedBoxes) {
      run(
        process.execPath,
        [
          renderer,
          "--model",
          resolve(options.model),
          "--component",
          options.component,
          "--width",
          String(width),
          "--height",
          String(height),
          "--scroll-x",
          String(numeric(chrome.scroll?.x)),
          "--scroll-y",
          String(numeric(chrome.scroll?.y)),
          "--media-color-scheme",
          referenceColorScheme.scheme,
          "--out",
          renderedPng,
          "--boxes-out",
          tempBoxes,
        ],
        repoRoot,
        env,
      );
    }
    const boxesOut =
      precomputedBoxes ??
      resolve(
        options["boxes-out"] ??
          (options.out
            ? options.out.replace(/\.json$/i, "") + ".boxes.json"
            : `${options.model}.render-boxes.json`),
      );
    if (!precomputedBoxes) copyFileSync(tempBoxes, boxesOut);
    const boxes = readJson(precomputedBoxes ?? tempBoxes) as unknown as Json[];
    const boxById = new Map<string, Json>(
      (Array.isArray(boxes) ? boxes : []).map((box: Json) => [String(box.id), box]),
    );

    const modelElements = collectModelElements(component.root);
    const positioningRoots = new Map<string, Json>();
    // Model traversal is parent-first. Link each uncertain box once, including
    // unpaired ancestors, so existing sourceNodeId values also head full chains.
    const positioningSources: Record<string, Json> = Object.create(null);
    for (const element of modelElements) {
      const id = String(element.id);
      const evidence = positioningEvidence(boxById.get(id));
      if (!evidence) continue;
      const parent = positionUncertaintyFor(element.__parent, positioningRoots);
      positioningSources[id] = { ...evidence, parentSourceNodeId: parent?.sourceNodeId ?? null };
      positioningRoots.set(id, evidence);
    }
    const chromeElements = bodySubtreeElements(
      chrome,
      (options.alignment ?? "identity") === "identity",
    ).filter(
      (element: Json) =>
        element.rendered === true || element.namespace === "http://www.w3.org/2000/svg",
    );
    const modelAlignment = modelAlignmentElements(modelElements);
    const alignment = alignElements(
      modelAlignment,
      chromeAlignmentElements(chromeElements),
      options.alignment ?? "identity",
    );
    const rows: Json[] = [];
    const relativeRows: Json[] = [];
    const relativeExclusions: Json[] = [];
    const geometryInputs = new Map<string, GeometryInput>();
    const oracleByModelId = new Map<string, Json>();
    const modelElementById = new Map<string, Json>(
      modelElements.map((element) => [String(element.id), element]),
    );
    for (const pair of alignment.pairs) {
      if (!pair.tagMatch) continue;
      const element = modelElements[pair.modelIndex];
      oracleByModelId.set(String(element.id), chromeElements[pair.chromeIndex]);
    }
    const referenceDeterminism = inspectChromeReferenceDeterminism(chrome);
    const hasElementDeterminismMarkers = componentHasElementDeterminismMarkers(modelElements);
    const unverified = unverifiedExecutionScreen(model, component);
    let rendererMissing = 0;
    for (const pair of alignment.pairs) {
      if (!pair.tagMatch) continue;
      const element = modelElements[pair.modelIndex];
      const oracle = chromeElements[pair.chromeIndex];
      const oracleRect = oracle.rect ?? {};
      const oracleVisible =
        oracle.rendered === true && numeric(oracleRect.width) > 0 && numeric(oracleRect.height) > 0;
      if (!oracleVisible) continue;
      // A screen with execution-level unverified evidence (#922/#1001) is never compared: no box
      // of it is a fact, so none counts as within 4px, missing or drifted.
      if (unverified) {
        rows.push({
          nodeId: element.id,
          tag: element.tag,
          unverified: unverified.rowReason,
          oracle: oracleRect,
          alignmentConfidence: pair.confidence,
        });
        continue;
      }
      const legacyExclusion = legacyRowDeterminismExclusion(
        model,
        element,
        referenceDeterminism,
        hasElementDeterminismMarkers,
      );
      if (legacyExclusion) {
        rows.push({
          nodeId: element.id,
          tag: element.tag,
          unverified: LEGACY_UNSEEDED_REFERENCE_REASON,
          unverifiedDetail: legacyExclusion.detail,
          exclusion: "legacy-unseeded-reference",
          oracle: oracleRect,
          alignmentConfidence: pair.confidence,
        });
        continue;
      }
      const actual = boxById.get(String(element.id));
      const positionUncertainty = positionUncertaintyFor(element, positioningRoots);
      if (positionUncertainty) {
        let relativeExcluded: string | undefined;
        if (positionUncertainty.inherited === true) {
          const rootNodeId = String(positionUncertainty.sourceNodeId);
          const rootElement = modelElementById.get(rootNodeId);
          const rootBox = rootElement ? boxById.get(rootNodeId) : undefined;
          let excluded: string | undefined;
          let rootOracle: Json | undefined;
          let rootOracleRect: Json | undefined;
          if (!rootElement) {
            excluded = "position-uncertain root is not in the model tree";
          } else if (!hasBoxOrigin(rootBox)) {
            excluded = "position-uncertain root has no renderer box origin";
          } else {
            rootOracle = chromePairForPositioningRoot(rootElement, oracleByModelId, chrome);
            if (!rootOracle) {
              excluded = "position-uncertain root has no paired Chrome box";
            } else {
              rootOracleRect = rootOracle.rect ?? {};
              if (!hasRectOrigin(rootOracleRect)) {
                excluded = "position-uncertain root has no Chrome box origin";
              }
            }
          }
          if (!excluded && !actual) excluded = "descendant has no renderer box";
          if (!excluded && actual?.fontEvidence === "unknown") {
            excluded = "descendant text geometry depends on unknown font evidence";
          }
          if (excluded) {
            relativeExclusions.push({
              nodeId: element.id,
              tag: element.tag,
              rootNodeId,
              rootReason: positionUncertainty.reason,
              excluded,
            });
          } else if (rootBox && rootOracleRect && actual) {
            const pageRenderer = rectFrom(actual);
            const pageOracle = rectFrom(oracleRect);
            const renderer = relativeToOrigin(pageRenderer, {
              x: numeric(rootBox.x),
              y: numeric(rootBox.y),
            });
            const oracleRelative = relativeToOrigin(pageOracle, {
              x: numeric(rootOracleRect.x),
              y: numeric(rootOracleRect.y),
            });
            const relativeDelta = rectDeltas(renderer, oracleRelative);
            const relativeMaxAbsDelta = maxAbsRectDelta(relativeDelta);
            relativeRows.push({
              measurement: "relative-to-position-uncertain-root",
              nodeId: element.id,
              tag: element.tag,
              modelIndex: pair.modelIndex,
              chromeIndex: oracle.index,
              parentNodeId: element.__parent?.id,
              rootNodeId,
              rootReason: positionUncertainty.reason,
              rootApproximation: positionUncertainty.approximation,
              rootProperties: positionUncertainty.properties,
              renderer,
              oracle: oracleRelative,
              pageRenderer,
              pageOracle,
              rootRenderer: rectFrom(rootBox),
              rootOracle: rectFrom(rootOracleRect),
              deltas: relativeDelta,
              maxAbsDelta: relativeMaxAbsDelta,
              within2px: relativeMaxAbsDelta <= 2,
              within4px: relativeMaxAbsDelta <= 4,
              alignmentConfidence: pair.confidence,
            });
          }
          relativeExcluded = excluded;
        }
        rows.push({
          nodeId: element.id,
          tag: element.tag,
          unverified: UNRESOLVED_POSITION_ROW_REASON,
          positionUncertainty: {
            status: "approximated",
            ...positionUncertainty,
            ...(relativeExcluded ? { relativeExclusion: relativeExcluded } : {}),
          },
          ...(actual ? { approximateRenderer: rectFrom(actual) } : {}),
          oracle: oracleRect,
          alignmentConfidence: pair.confidence,
        });
        continue;
      }
      if (actual?.fontEvidence === "unknown") {
        rows.push({
          nodeId: element.id,
          tag: element.tag,
          unverified: "text geometry depends on a font face whose screen applicability is unknown",
          fontEvidence: "unknown",
          oracle: oracleRect,
          alignmentConfidence: pair.confidence,
        });
        continue;
      }
      if (!actual) {
        rendererMissing += 1;
        rows.push({
          nodeId: element.id,
          tag: element.tag,
          missingRendererBox: true,
          oracle: oracleRect,
          alignmentConfidence: pair.confidence,
        });
        continue;
      }
      const deltas = Object.fromEntries(
        ["x", "y", "width", "height"].map((axis) => [
          axis,
          numeric(actual[axis]) - numeric(oracleRect[axis]),
        ]),
      );
      const maxAbsDelta = Math.max(
        ...Object.values(deltas).map((value) => Math.abs(value as number)),
      );
      const parent = element.__parent;
      const previousSibling = previousModelElement(element);
      const oracleRelations = chromeRelations(chrome, oracle);
      const parentKey = parent?.id === undefined ? undefined : String(parent.id);
      const previousSiblingKey =
        previousSibling?.id === undefined ? undefined : String(previousSibling.id);
      const actualParent = parentKey ? boxById.get(parentKey) : undefined;
      const actualPreviousSibling = previousSiblingKey
        ? boxById.get(previousSiblingKey)
        : undefined;
      const rendererRect = rectFrom(actual);
      const expectedRect = rectFrom(oracleRect);
      const pairedOracleParent = parentKey ? oracleByModelId.get(parentKey) : undefined;
      const pairedOraclePreviousSibling = previousSiblingKey
        ? oracleByModelId.get(previousSiblingKey)
        : undefined;
      const expectedParentRect = pairedOracleParent?.rect ?? oracleRelations.parent?.rect;
      const expectedPreviousSiblingRect =
        pairedOraclePreviousSibling?.rect ?? oracleRelations.previousSibling?.rect;
      const text = modelAlignment[pair.modelIndex];
      const snippet = textSnippet(text?.ownText || text?.innerText);
      geometryInputs.set(String(element.id), {
        key: String(element.id),
        actual: rendererRect,
        expected: expectedRect,
        parentKey,
        previousSiblingKey,
        actualParent: actualParent ? rectFrom(actualParent) : undefined,
        expectedParent: expectedParentRect ? rectFrom(expectedParentRect) : undefined,
        actualPreviousSibling: actualPreviousSibling ? rectFrom(actualPreviousSibling) : undefined,
        expectedPreviousSibling: expectedPreviousSiblingRect
          ? rectFrom(expectedPreviousSiblingRect)
          : undefined,
        independentParentFrame: insideSvg(element) && parent !== undefined ? true : undefined,
      });
      const renderedBackground =
        actual.rendererPlaceholder === true
          ? {
              comparable: false,
              reason: String(actual.rendererPlaceholderReason ?? "renderer placeholder"),
            }
          : backgroundComparison(actual.background, oracle.computed);
      rows.push({
        nodeId: element.id,
        tag: element.tag,
        modelIndex: pair.modelIndex,
        chromeIndex: oracle.index,
        parentNodeId: parentKey,
        previousSiblingNodeId: previousSiblingKey,
        textSnippet: snippet,
        deltas,
        maxAbsDelta,
        within2px: maxAbsDelta <= 2,
        within4px: maxAbsDelta <= 4,
        renderer: { x: actual.x, y: actual.y, width: actual.width, height: actual.height },
        oracle: oracleRect,
        background: renderedBackground,
        // An infinite app CSS animation has no settled end state (render-web reports it).
        ...(actual.styleAnimation ? { styleAnimation: actual.styleAnimation } : {}),
        alignmentConfidence: pair.confidence,
      });
    }
    const compared = rows.filter((row) => !row.missingRendererBox && !row.unverified);
    const unverifiedLayoutReadUnknownCount = rows.filter(
      (row) => row.unverified === LAYOUT_READ_UNKNOWN_REASON,
    ).length;
    const unverifiedScriptAnimationCount = rows.filter(
      (row) => row.unverified === SCRIPT_ANIMATION_REASON,
    ).length;
    const unverifiedRandomValuesCount = rows.filter(
      (row) => row.unverified === RANDOM_VALUES_UNSEEDED_REASON,
    ).length;
    const unverifiedNeverSettledTimeDependentCount = rows.filter(
      (row) => row.unverified === NEVER_SETTLED_TIME_DEPENDENT_REASON,
    ).length;
    const unverifiedLegacyUnseededReferenceCount = rows.filter(
      (row) => row.unverified === LEGACY_UNSEEDED_REFERENCE_REASON,
    ).length;
    const unverifiedFontEvidence = rows.filter((row) => row.fontEvidence === "unknown").length;
    const unverifiedPositionRows = rows.filter((row) => row.positionUncertainty);
    const unverifiedPositionCount = unverifiedPositionRows.length;
    const unverifiedPositionRootCount = unverifiedPositionRows.filter(
      (row) => row.positionUncertainty.inherited !== true,
    ).length;
    const unverifiedPositionDescendantCount = unverifiedPositionCount - unverifiedPositionRootCount;
    const geometryAnalyses = analyzeGeometry(
      compared
        .map((row) => geometryInputs.get(String(row.nodeId)))
        .filter((input) => input !== undefined),
      4,
    );
    const geometryByKey = new Map(geometryAnalyses.map((analysis) => [analysis.key, analysis]));
    for (const row of compared) {
      const analysis = geometryByKey.get(String(row.nodeId));
      if (!analysis) continue;
      row.geometryClassification = analysis.classification;
      row.localMaxAbsDelta = analysis.localMaxAbsDelta;
      row.relativeToParent = analysis.relativeToParent;
      row.previousSiblingOffset = analysis.previousSiblingOffset;
      row.parentWithinThreshold = analysis.parentWithinThreshold;
      row.previousSiblingWithinThreshold = analysis.previousSiblingWithinThreshold;
      row.independentParentFrame = analysis.independentParentFrame;
    }
    const axisShare = (threshold: number) => {
      const out: Json = {};
      for (const axis of ["x", "y", "width", "height"]) {
        const count = compared.filter((row) => Math.abs(row.deltas[axis]) <= threshold).length;
        out[axis] = { count, share: compared.length ? count / compared.length : 0 };
      }
      const all = compared.filter((row) => row.maxAbsDelta <= threshold).length;
      out.all = { count: all, share: compared.length ? all / compared.length : 0 };
      return out;
    };
    const relativeAxisShare = (threshold: number) => {
      const out: Json = {};
      for (const axis of ["x", "y", "width", "height"]) {
        const count = relativeRows.filter((row) => Math.abs(row.deltas[axis]) <= threshold).length;
        out[axis] = { count, share: relativeRows.length ? count / relativeRows.length : 0 };
      }
      const all = relativeRows.filter((row) => row.maxAbsDelta <= threshold).length;
      out.all = { count: all, share: relativeRows.length ? all / relativeRows.length : 0 };
      return out;
    };
    const relativeRootCount = new Set(relativeRows.map((row) => String(row.rootNodeId))).size;
    const relativeUnpairedRootCount = new Set(
      relativeExclusions
        .filter((row) => row.excluded === "position-uncertain root has no paired Chrome box")
        .map((row) => String(row.rootNodeId)),
    ).size;
    const worst = [...compared]
      .sort((a, b) => b.maxAbsDelta - a.maxAbsDelta)
      .slice(0, 20)
      .map((row) => ({
        nodeId: row.nodeId,
        tag: row.tag,
        maxAbsDelta: row.maxAbsDelta,
        deltas: row.deltas,
        renderer: row.renderer,
        oracle: row.oracle,
      }));
    const backgroundNotComparableRows = compared.filter(
      (row) => row.background?.comparable === false,
    );
    const backgroundRows = compared.filter(
      (row) => row.background !== undefined && row.background?.comparable !== false,
    );
    const backgroundMismatches = backgroundRows.filter((row) => row.background?.equal === false);
    const backgroundPropertyCounts: Json = {};
    for (const row of backgroundMismatches) {
      for (const property of row.background?.mismatches ?? []) {
        backgroundPropertyCounts[property] = (backgroundPropertyCounts[property] ?? 0) + 1;
      }
    }
    const rootCauseRows = compared.filter((row) => row.geometryClassification === "root-cause");
    const inheritedDriftRows = compared.filter(
      (row) => row.geometryClassification === "inherited-drift",
    );
    const unclassifiedRows = compared.filter(
      (row) => row.geometryClassification === "unclassified",
    );
    const topRootCauses = [...rootCauseRows]
      .sort((a, b) => b.localMaxAbsDelta - a.localMaxAbsDelta)
      .slice(0, 20)
      .map((row) => ({
        nodeId: row.nodeId,
        tag: row.tag,
        textSnippet: row.textSnippet,
        deltas: row.deltas,
        maxAbsDelta: row.maxAbsDelta,
        localMaxAbsDelta: row.localMaxAbsDelta,
        relativeToParentDeltas: row.relativeToParent?.deltas,
        previousSiblingOffsetDeltas: row.previousSiblingOffset?.deltas,
        independentParentFrame: row.independentParentFrame,
      }));
    const report = {
      provenance: comparisonProvenance(
        model,
        options.component,
        chrome,
        options,
        // A frozen boxes array records no viewport. Only check independently
        // supplied dimensions in that case, never infer them from the reference.
        precomputedBoxes
          ? {
              width: options.width === undefined ? undefined : width,
              height: options.height === undefined ? undefined : height,
            }
          : { width, height },
      ),
      referenceDeterminism: {
        status: referenceDeterminism.status,
        legacy: referenceDeterminism.legacy,
        unseeded: referenceDeterminism.unseeded,
        ...(referenceDeterminism.determinism ? { recorded: referenceDeterminism.determinism } : {}),
        ...(referenceDeterminism.missing.length ? { missing: referenceDeterminism.missing } : {}),
        excludedRows: unverifiedLegacyUnseededReferenceCount,
      },
      model: options.model,
      chrome: options.chrome,
      component: options.component,
      ...(unverified ? { verification: { status: "unverified", reason: unverified.reason } } : {}),
      viewport: { width, height },
      colorScheme: referenceColorScheme,
      boxes: boxesOut,
      alignment: {
        mode: alignment.mode,
        modelElements: alignment.modelElements,
        chromeElements: alignment.chromeElements,
        paired: alignment.paired,
        unpairedModel: alignment.unpairedModel,
        unpairedChrome: alignment.unpairedChrome,
        tagMismatches: alignment.tagMismatches.length,
        lowConfidence: alignment.lowConfidence.length,
        meanConfidence: alignment.meanConfidence,
      },
      summary: {
        visibleOracleElements: rows.length,
        compared: compared.length,
        rendererMissing,
        unverifiedLayoutReadUnknown: unverifiedLayoutReadUnknownCount,
        unverifiedScriptAnimation: unverifiedScriptAnimationCount,
        unverifiedRandomValues: unverifiedRandomValuesCount,
        unverifiedNeverSettledTimeDependent: unverifiedNeverSettledTimeDependentCount,
        unverifiedLegacyUnseededReference: unverifiedLegacyUnseededReferenceCount,
        unverifiedFontEvidence,
        unverifiedPosition: unverifiedPositionCount,
        unverifiedPositionRoots: unverifiedPositionRootCount,
        unverifiedPositionDescendants: unverifiedPositionDescendantCount,
        relative: {
          compared: relativeRows.length,
          within2px: relativeAxisShare(2),
          within4px: relativeAxisShare(4),
          roots: relativeRootCount,
          exclusions: relativeExclusions.length,
          unpairedRoots: relativeUnpairedRootCount,
        },
        within2px: axisShare(2),
        within4px: axisShare(4),
        rootCauseCount: rootCauseRows.length,
        inheritedDriftCount: inheritedDriftRows.length,
        unclassifiedCount: unclassifiedRows.length,
        background: {
          compared: backgroundRows.length,
          matching: backgroundRows.length - backgroundMismatches.length,
          mismatched: backgroundMismatches.length,
          notComparable: backgroundNotComparableRows.length,
          properties: backgroundPropertyCounts,
        },
      },
      positioningSources,
      positioningExclusions: unverifiedPositionRows.map((row) => ({
        nodeId: row.nodeId,
        tag: row.tag,
        reason: row.positionUncertainty.reason,
        approximation: row.positionUncertainty.approximation,
        properties: row.positionUncertainty.properties,
        sourceNodeId: row.positionUncertainty.sourceNodeId,
        inherited: row.positionUncertainty.inherited === true,
        ...(row.positionUncertainty.relativeExclusion
          ? { relativeExclusion: row.positionUncertainty.relativeExclusion }
          : {}),
      })),
      relativeRows,
      relativeExclusions,
      topRootCauses,
      worst,
      rows,
    };
    console.log(provenanceSummary(report.provenance));
    const output = JSON.stringify(report, null, 2);
    if (options.out) writeFileSync(options.out, `${output}\n`);
    const pct = (share: number) => `${(share * 100).toFixed(1)}%`;
    console.log(
      `geometry compared ${compared.length}/${rows.length}; unverified (layout read unknown) ${unverifiedLayoutReadUnknownCount}; unverified (never-settled time-dependent) ${unverifiedNeverSettledTimeDependentCount}; unverified (script animation) ${unverifiedScriptAnimationCount}; unverified (random values) ${unverifiedRandomValuesCount}; unverified (legacy unseeded reference) ${unverifiedLegacyUnseededReferenceCount}; unverified (unresolved position) ${unverifiedPositionCount}; within 2px all ${pct(report.summary.within2px.all.share)} (x ${pct(report.summary.within2px.x.share)}, y ${pct(report.summary.within2px.y.share)}, width ${pct(report.summary.within2px.width.share)}, height ${pct(report.summary.within2px.height.share)}); within 4px all ${pct(report.summary.within4px.all.share)}; relative compared ${relativeRows.length}; relative within 4px all ${pct(report.summary.relative.within4px.all.share)}; relative exclusions ${relativeExclusions.length}; root causes ${rootCauseRows.length}; inherited drift ${inheritedDriftRows.length}; backgrounds matching ${backgroundRows.length - backgroundMismatches.length}/${backgroundRows.length}; backgrounds not comparable ${backgroundNotComparableRows.length}; color scheme ${referenceColorScheme.scheme} (${referenceColorScheme.detail}); paired ${alignment.paired}/${alignment.modelElements}; tag mismatches ${alignment.tagMismatches.length}; low confidence ${alignment.lowConfidence.length}`,
    );
    for (const row of topRootCauses.slice(0, 10)) {
      console.log(
        `root ${row.tag} ${row.nodeId}: local max ${row.localMaxAbsDelta.toFixed(2)}px deltas=${JSON.stringify(row.deltas)} text=${JSON.stringify(row.textSnippet)}`,
      );
    }
    for (const row of worst.slice(0, 10)) {
      console.log(
        `worst ${row.tag} ${row.nodeId}: max ${row.maxAbsDelta.toFixed(2)}px deltas=${JSON.stringify(row.deltas)}`,
      );
    }
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}

main();
