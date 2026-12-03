#!/usr/bin/env node
// Compare resolved expanded-model style values with a Chrome computed-style dump.
// Usage:
//   node scripts/audit-chrome-oracle.mts --model expanded.json --component COMPONENT \
//     --chrome chrome.json [--out report.json] [--alignment identity|order] [--fail-on-wrong]
// The default `identity` alignment pairs elements by stable evidence (tag, id,
// classes, attributes, text, depth, and static-document xpath) and reports pairing
// quality. `--alignment order` keeps the historical document-order pairing for
// comparison. Rows with outcome `missing` name audited properties for which Chrome
// has a non-default computed value while the expanded model has no active declaration.
import { readFileSync, writeFileSync } from "node:fs";
import {
  alignElements,
  bodySubtreeElements,
  chromeAlignmentElements,
  chromeParentMap,
  collectModelElements,
  modelAlignmentElements,
} from "./oracle-alignment.mts";
import {
  declarationCovers,
  isDefaultComputedValue,
  missingAuditProperties,
} from "./oracle-missing.mts";

type Json = Record<string, any>;

type Args = {
  model?: string;
  component?: string;
  chrome?: string;
  out?: string;
  failOnWrong: boolean;
  alignment?: "identity" | "order";
};

function args(argv: string[]): Args {
  const out: Args = { failOnWrong: false };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--fail-on-wrong") out.failOnWrong = true;
    else if (arg === "--alignment") out.alignment = argv[++i] as "identity" | "order";
    else if (arg.startsWith("--")) {
      const key = arg.slice(2) as "model" | "component" | "chrome" | "out";
      out[key] = argv[++i];
    }
  }
  return out;
}

function readJson(path: string): Json {
  return JSON.parse(readFileSync(path, "utf8"));
}

function pxLength(value: Json, rootFontSize: number): number | null {
  if (value.kind !== "length") return null;
  if (value.unit === "px" || value.unit === "pt" || value.unit === "dp") return value.value;
  if (value.unit === "rem") return value.value * rootFontSize;
  return null;
}

function rgbDistance(a: number[], b: number[]): number {
  return Math.max(
    Math.abs(a[0] - b[0]),
    Math.abs(a[1] - b[1]),
    Math.abs(a[2] - b[2]),
    Math.abs((a[3] ?? 1) - (b[3] ?? 1)) * 255,
  );
}

function hexColor(text: string): number[] | null {
  const hex = text.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{3,8}$/.test(hex)) return null;
  const full = hex.length <= 4 ? [...hex].map((c) => c + c).join("") : hex;
  if (full.length !== 6 && full.length !== 8) return null;
  const channels = [0, 2, 4].map((at) => parseInt(full.slice(at, at + 2), 16));
  channels.push(full.length === 8 ? parseInt(full.slice(6, 8), 16) : 255);
  return channels.map((v) => v / 255);
}

function rgbColor(text: string): number[] | null {
  const match = /^rgba?\(([^)]*)\)$/i.exec(text.trim());
  if (!match) return null;
  const parts = match[1].split(/[\s,/]+/).filter(Boolean);
  if (parts.length < 3) return null;
  const channel = (part: string, scale: number) => {
    const value = part.endsWith("%") ? (parseFloat(part) * scale) / 100 : parseFloat(part);
    return Number.isFinite(value) ? value / scale : null;
  };
  const rgb = parts.slice(0, 3).map((part) => channel(part, 255));
  if (rgb.some((v) => v === null)) return null;
  return [...(rgb as number[]), parts[3] === undefined ? 1 : parseFloat(parts[3])];
}

function oklchColor(text: string): number[] | null {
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

function oklabColor(text: string): number[] | null {
  const match = /^oklab\(\s*([\d.]+)\s+(-?[\d.]+)\s+(-?[\d.]+)(?:\s*\/\s*([\d.%]+))?\s*\)$/i.exec(
    text.trim(),
  );
  if (!match) return null;
  const lightness = parseFloat(match[1]);
  const a = parseFloat(match[2]);
  const b = parseFloat(match[3]);
  const alpha =
    match[4] === undefined
      ? 1
      : match[4].endsWith("%")
        ? parseFloat(match[4]) / 100
        : parseFloat(match[4]);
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

function cssColorChannels(text: string): number[] | null {
  const match = /^color\(srgb\s+([\d.]+)\s+([\d.]+)\s+([\d.]+)(?:\s*\/\s*([\d.%]+))?\)$/i.exec(
    text.trim(),
  );
  if (!match) return null;
  return [
    parseFloat(match[1]),
    parseFloat(match[2]),
    parseFloat(match[3]),
    match[4] === undefined
      ? 1
      : match[4].endsWith("%")
        ? parseFloat(match[4]) / 100
        : parseFloat(match[4]),
  ];
}

function colorChannels(text: string): number[] | null {
  return (
    hexColor(text) ??
    rgbColor(text) ??
    cssColorChannels(text) ??
    oklchColor(text) ??
    oklabColor(text)
  );
}

function valueText(value: Json, rootFontSize: number): string | null {
  if (value.kind === "keyword") return value.value;
  if (value.kind === "color") return value.value;
  if (value.kind === "number") return String(value.value);
  if (value.kind === "length") {
    const px = pxLength(value, rootFontSize);
    return px === null ? null : `${px}px`;
  }
  return null;
}

const propertyMap: Record<string, string> = {
  background: "backgroundColor",
  direction: "flexDirection",
  paddingStart: "paddingLeft",
  paddingEnd: "paddingRight",
  marginStart: "marginLeft",
  marginEnd: "marginRight",
};
const usedValueOnly = new Set([
  "display",
  "width",
  "height",
  "minWidth",
  "minHeight",
  "maxWidth",
  "maxHeight",
  "top",
  "right",
  "bottom",
  "left",
  "marginTop",
  "marginBottom",
  "marginStart",
  "marginEnd",
  "flexBasis",
  "dotRadius",
  "tileWidth",
  "tileHeight",
]);
const inherited = new Set([
  "color",
  "fontFamily",
  "fontSize",
  "fontWeight",
  "fontStyle",
  "lineHeight",
  "letterSpacing",
  "textAlign",
  "textTransform",
  "whiteSpace",
]);

function conditionApplies(
  when: Json | undefined,
  scheme: string | undefined,
  width: number | undefined,
  rootFontSize: number,
): boolean {
  if (!when) return true;
  if (when.interaction || when.expr || when.equals) return false;
  if (when.colorScheme && when.colorScheme !== scheme) return false;
  const bound = (length: Json | undefined) => {
    if (!length) return null;
    if (length.unit === "px") return length.value;
    if (length.unit === "rem" || length.unit === "em") return length.value * rootFontSize;
    return null;
  };
  const min = bound(when.minWidth);
  const max = bound(when.maxWidth);
  if (when.minWidth && min === null) return false;
  if (when.maxWidth && max === null) return false;
  if (min !== null && width !== undefined && width < min) return false;
  if (max !== null && width !== undefined && width > max) return false;
  return true;
}

function effectiveStyles(
  element: Json,
  scheme: string | undefined,
  width: number | undefined,
  rootFontSize: number,
): Map<string, Json> {
  const out = new Map<string, Json>();
  for (const declaration of element.style ?? []) {
    if (!conditionApplies(declaration.when, scheme, width, rootFontSize)) continue;
    out.set(declaration.property, declaration);
  }
  return out;
}

function comparableValue(
  declaration: Json,
  element: Json,
  styles: Map<string, Json>,
  rootFontSize: number,
): { value: string | null; unresolved: boolean; comparable: boolean; note?: string } {
  const value = declaration.value;
  if (value.kind === "unresolved") return { value: null, unresolved: true, comparable: false };
  if (usedValueOnly.has(declaration.property))
    return { value: null, unresolved: false, comparable: false, note: "used value" };
  if (value.kind === "length" && value.unit === "percent")
    return { value: null, unresolved: false, comparable: false, note: "percent" };
  if (
    value.kind === "keyword" &&
    value.value === "inherit" &&
    inherited.has(declaration.property)
  ) {
    let parent = element.__parent;
    while (parent) {
      const inheritedDeclaration = (parent.style ?? [])
        .filter((item: Json) => item.property === declaration.property)
        .at(-1);
      if (
        inheritedDeclaration &&
        inheritedDeclaration.value.kind !== "unresolved" &&
        !(
          inheritedDeclaration.value.kind === "keyword" &&
          inheritedDeclaration.value.value === "inherit"
        )
      ) {
        return {
          value: valueText(inheritedDeclaration.value, rootFontSize),
          unresolved: false,
          comparable: true,
          note: "inherit through parent",
        };
      }
      parent = parent.__parent;
    }
    return {
      value: null,
      unresolved: false,
      comparable: false,
      note: "inherit without a proven parent value",
    };
  }
  if (declaration.property === "lineHeight" && value.kind === "number") {
    const font = styles.get("fontSize")?.value;
    const fontPx = font ? pxLength(font, rootFontSize) : null;
    if (fontPx !== null) {
      return { value: `${value.value * fontPx}px`, unresolved: false, comparable: true };
    }
    return {
      value: null,
      unresolved: false,
      comparable: false,
      note: "unitless line-height without font size",
    };
  }
  if (
    declaration.property.startsWith("border") &&
    declaration.property.endsWith("Radius") &&
    value.kind === "length" &&
    pxLength(value, rootFontSize) !== null &&
    (pxLength(value, rootFontSize) ?? 0) > 1000000
  ) {
    return {
      value: null,
      unresolved: false,
      comparable: false,
      note: "browser-clamped circular radius",
    };
  }
  return { value: valueText(value, rootFontSize), unresolved: false, comparable: true };
}

function splitTopLevel(text: string, separator: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < text.length; i += 1) {
    const c = text[i];
    if (c === "(") depth += 1;
    else if (c === ")") depth = Math.max(0, depth - 1);
    else if (c === separator && depth === 0) {
      out.push(text.slice(start, i).trim());
      start = i + 1;
    }
  }
  out.push(text.slice(start).trim());
  return out.filter(Boolean);
}

type ShadowLayer = {
  inset: boolean;
  lengths: number[];
  color: number[] | null;
};

function shadowLayer(text: string): ShadowLayer | null {
  const colorMatch = /(?:rgba?|oklab|oklch|color)\([^()]*\)|#[0-9a-fA-F]{3,8}\b/i.exec(text);
  const color = colorMatch ? colorChannels(colorMatch[0]) : null;
  const withoutColor = colorMatch ? text.replace(colorMatch[0], " ") : text;
  const lengths = [...withoutColor.matchAll(/(^|\s)(-?[\d.]+)px\b/g)].map((match) =>
    parseFloat(match[2]),
  );
  if (lengths.length < 2 || lengths.length > 4) return null;
  while (lengths.length < 4) lengths.push(0);
  return {
    inset: /\binset\b/i.test(withoutColor),
    lengths,
    color,
  };
}

function boxShadowComparable(expected: string, actual: string): boolean | null {
  if (!/\dpx\b/.test(expected) || !/\dpx\b/.test(actual)) return null;
  const expectedLayers = splitTopLevel(expected, ",").map(shadowLayer);
  const actualLayers = splitTopLevel(actual, ",").map(shadowLayer);
  if (
    expectedLayers.some((layer) => layer === null) ||
    actualLayers.some((layer) => layer === null)
  )
    return null;
  if (expectedLayers.length !== actualLayers.length) return false;
  return expectedLayers.every((expectedLayer, index) => {
    const actualLayer = actualLayers[index];
    if (!expectedLayer || !actualLayer) return false;
    if (expectedLayer.inset !== actualLayer.inset) return false;
    if (expectedLayer.lengths.length !== actualLayer.lengths.length) return false;
    if (
      expectedLayer.lengths.some(
        (length, lengthIndex) => Math.abs(length - actualLayer.lengths[lengthIndex]) > 0.51,
      )
    )
      return false;
    if (expectedLayer.color && actualLayer.color)
      return rgbDistance(expectedLayer.color, actualLayer.color) <= 2.5;
    return (expectedLayer.color === null) === (actualLayer.color === null);
  });
}

function chromeComparable(expected: string | null, actual: string | undefined): boolean | null {
  if (expected === null || actual === undefined) return null;
  const expectedColor = colorChannels(expected);
  const actualColor = colorChannels(actual);
  if (expectedColor && actualColor) return rgbDistance(expectedColor, actualColor) <= 2.5;
  const shadow = boxShadowComparable(expected, actual);
  if (shadow !== null) return shadow;
  const number = /^(-?[\d.]+)px$/.exec(expected);
  if (number && /^(-?[\d.]+)px$/.test(actual)) {
    return Math.abs(parseFloat(number[1]) - parseFloat(actual)) <= 0.51;
  }
  const keyword = (value: string) =>
    value
      .replace(/[\s"']/g, "")
      .replace(/-([a-z])/g, (_, letter: string) => letter.toUpperCase())
      .replace(/^flow/, "")
      .toLowerCase();
  return keyword(expected) === keyword(actual);
}

function main(): void {
  const options = args(process.argv.slice(2));
  if (!options.model || !options.component || !options.chrome) {
    console.error(
      "usage: node scripts/audit-chrome-oracle.mts --model expanded.json --component COMPONENT --chrome chrome.json [--out report.json] [--alignment identity|order] [--fail-on-wrong]",
    );
    process.exit(2);
  }
  const model = readJson(options.model);
  const chrome = readJson(options.chrome);
  const component = (model.components ?? []).find((item: Json) => item.id === options.component);
  if (!component) throw new Error(`component not found: ${options.component}`);
  const rootFontSize =
    model.documentStyle?.rootFontSize?.unit === "px" ? model.documentStyle.rootFontSize.value : 16;
  const scheme = model.documentStyle?.colorScheme;
  const modelWithParents: Json[] = [];
  collectModelElements(component.root).forEach((element, index) => {
    element.__modelIndex = index;
    modelWithParents.push(element);
  });
  const alignmentMode = options.alignment ?? "identity";
  // The compatibility mode intentionally reproduces the historical audit input:
  // body itself was excluded and pairing started at its first rendered descendant.
  const chromeElements = bodySubtreeElements(chrome, alignmentMode === "identity").filter(
    (element: Json) => element.rendered === true,
  );
  const modelAlignment = modelAlignmentElements(modelWithParents);
  const chromeAlignment = chromeAlignmentElements(chromeElements);
  const alignment = alignElements(modelAlignment, chromeAlignment, alignmentMode);
  const chromeParents = chromeParentMap(chrome);
  const rows: Json[] = [];
  const counts = { match: 0, wrong: 0, unresolved: 0, notComparable: 0, missing: 0 };
  for (const pair of alignment.pairs) {
    const index = pair.modelIndex;
    const element = modelWithParents[pair.modelIndex];
    const dom = chromeElements[pair.chromeIndex];
    if (!pair.tagMatch) continue;
    const styles = effectiveStyles(element, scheme, chrome.viewport?.width, rootFontSize);
    const activeProperties = new Set<string>(styles.keys());
    for (const missingProperty of missingAuditProperties) {
      if (declarationCovers(activeProperties, missingProperty)) continue;
      const chromeValue = dom.computed?.[missingProperty.cssProperty];
      if (typeof chromeValue !== "string" || chromeValue === "") continue;
      const parent = chromeParents.get(Number(dom.index));
      const inheritedParentValue = parent?.computed?.[missingProperty.cssProperty];
      if (
        isDefaultComputedValue(
          missingProperty,
          chromeValue,
          inheritedParentValue,
          dom.computed?.color,
        )
      )
        continue;
      counts.missing += 1;
      rows.push({
        elementIndex: index,
        nodeId: element.id,
        tag: element.tag,
        property: missingProperty.modelProperty,
        cssProperty: missingProperty.cssProperty,
        chrome: chromeValue,
        outcome: "missing",
        inheritedParentValue,
        initial:
          missingProperty.initial ??
          (missingProperty.currentColorInitial ? "currentColor" : undefined),
        alignmentConfidence: pair.confidence,
      });
    }
    for (const declaration of element.style ?? []) {
      if (styles.get(declaration.property) !== declaration) continue;
      const audited = comparableValue(declaration, element, styles, rootFontSize);
      const cssProperty = propertyMap[declaration.property] ?? declaration.property;
      const chromeValue = dom.computed?.[cssProperty];
      const row: Json = {
        elementIndex: index,
        nodeId: element.id,
        tag: element.tag,
        property: declaration.property,
        cssProperty,
        dui: declaration.value,
        chrome: chromeValue,
        alignmentConfidence: pair.confidence,
      };
      if (audited.unresolved) {
        counts.unresolved += 1;
        rows.push({ ...row, outcome: "unresolved", reason: declaration.value.reason });
      } else if (!audited.comparable || audited.value === null) {
        counts.notComparable += 1;
        rows.push({
          ...row,
          outcome: "not-comparable",
          reason: audited.note ?? "unsupported model value",
        });
      } else {
        const matched = chromeComparable(audited.value, chromeValue);
        if (matched === true) {
          counts.match += 1;
          rows.push({ ...row, outcome: "match", comparedValue: audited.value });
        } else if (matched === false) {
          counts.wrong += 1;
          rows.push({ ...row, outcome: "wrong", comparedValue: audited.value });
        } else {
          counts.notComparable += 1;
          rows.push({ ...row, outcome: "not-comparable", reason: "unsupported comparison" });
        }
      }
    }
  }
  const report = {
    model: options.model,
    chrome: options.chrome,
    component: options.component,
    counts,
    alignment: {
      ...alignment,
      tagMismatches: alignment.tagMismatches.map((pair) => ({
        modelIndex: pair.modelIndex,
        chromeIndex: pair.chromeIndex,
        model: modelWithParents[pair.modelIndex]?.tag,
        chrome: chromeElements[pair.chromeIndex]?.tag,
        confidence: pair.confidence,
      })),
      lowConfidence: alignment.lowConfidence.map((pair) => ({
        modelIndex: pair.modelIndex,
        chromeIndex: pair.chromeIndex,
        model: modelWithParents[pair.modelIndex]?.tag,
        chrome: chromeElements[pair.chromeIndex]?.tag,
        confidence: pair.confidence,
        score: pair.score,
      })),
    },
    wrong: rows.filter((row) => row.outcome === "wrong"),
    missingRows: rows.filter((row) => row.outcome === "missing"),
    rows,
  };
  const output = JSON.stringify(report, null, 2);
  if (options.out) writeFileSync(options.out, `${output}\n`);
  console.log(
    `match ${counts.match}; wrong ${counts.wrong}; unresolved ${counts.unresolved}; not-comparable ${counts.notComparable}; missing ${counts.missing}; paired ${alignment.paired}/${modelWithParents.length}; unpaired model ${alignment.unpairedModel}, chrome ${alignment.unpairedChrome}; tag mismatches ${alignment.tagMismatches.length}; low confidence ${alignment.lowConfidence.length}; mean confidence ${alignment.meanConfidence.toFixed(2)}`,
  );
  for (const row of report.wrong.slice(0, 80)) {
    console.log(
      `wrong ${row.tag}[${row.elementIndex}] ${row.property}: dui=${JSON.stringify(row.comparedValue ?? row.dui)} chrome=${JSON.stringify(row.chrome)}`,
    );
  }
  for (const row of report.missingRows.slice(0, 40)) {
    console.log(
      `missing ${row.tag}[${row.elementIndex}] ${row.property}: chrome=${JSON.stringify(row.chrome)}`,
    );
  }
  if (alignment.tagMismatches.length > 0)
    console.log(`tag mismatches: ${alignment.tagMismatches.length}`);
  if (options.failOnWrong && counts.wrong > 0) process.exit(1);
}

main();
