import {
  FONT_RELATIVE_INHERITED_PROPERTIES,
  INHERITED_PROPERTIES,
  isFontRelativeValue,
  Json,
  LENGTH_PROPERTIES,
  RenderScope,
  StyleValues,
  UnresolvedIssue,
} from "./values.js";
import { conditionActive } from "./expressions.js";
import { POSITION_INSET_PROPERTIES } from "./diagnostics.js";

export const LOCAL_EVALUATION_UNKNOWN_REASON =
  "CSS value after custom-property substitution requires unsupported evaluation";

// The renderer itself runs in the reference browser. A declaration can be a proven cascade
// winner while dui's local evaluator lacks part of the CSS Values grammar (for example a
// mixed-unit calc). When the browser accepts that exact substituted longhand text as a width,
// using it here is not a guess: the browser evaluates the same grammar it uses for the oracle.
// The declaration remains in the unresolved evidence; this only prevents the visual fallback
// from inventing a different size. Values whose cascade winner is unproven never reach this path.
export function browserSupportedLengthText(text: unknown): string | undefined {
  if (typeof text !== "string") return undefined;
  const trimmed = text.trim();
  if (!trimmed || trimmed.length > 1000 || /[:;{}<>]/.test(trimmed)) return undefined;
  return CSS.supports("width", trimmed) ? trimmed : undefined;
}

export function cssCustomPropertyText(
  text: unknown,
  customProperties: Set<string>,
): string | undefined {
  if (typeof text !== "string" || !text.includes("var(") || text.length > 1000) return undefined;
  if (/[:;{}<>]/.test(text)) return undefined;
  const references = [...text.matchAll(/var\(\s*(--[-A-Za-z0-9_]+)/g)].map((match) => match[1]);
  if (!references.length || references.some((name) => !customProperties.has(name)))
    return undefined;
  return text;
}

export function splitCssComponents(text: string): string[] {
  const parts: string[] = [];
  let start = 0;
  let depth = 0;
  let quote = "";
  for (let index = 0; index < text.length; index += 1) {
    const character = text[index];
    if (quote) {
      if (character === "\\") index += 1;
      else if (character === quote) quote = "";
      continue;
    }
    if (character === '"' || character === "'") {
      quote = character;
    } else if (character === "(" || character === "[") {
      depth += 1;
    } else if (character === ")" || character === "]") {
      depth = Math.max(0, depth - 1);
    } else if (/\s/.test(character) && depth === 0) {
      if (index > start) parts.push(text.slice(start, index));
      while (index + 1 < text.length && /\s/.test(text[index + 1])) index += 1;
      start = index + 1;
    }
  }
  if (text.length > start) parts.push(text.slice(start));
  return parts;
}

export function sourceCssPropertyName(text: unknown): string | undefined {
  if (typeof text !== "string") return undefined;
  return /^\s*(--[-A-Za-z0-9_]+|[-A-Za-z]+)\s*:/.exec(text)?.[1];
}

export function sourceCssValueText(text: unknown): string | undefined {
  if (typeof text !== "string") return undefined;
  const match = /^\s*(?:--[-A-Za-z0-9_]+|[-A-Za-z]+)\s*:\s*([\s\S]*?)\s*;?\s*$/.exec(text);
  const value = match?.[1];
  return value && !value.includes(";") ? value : undefined;
}

export function shorthandCssTextForProperty(
  property: string,
  text: string,
  sourceText: unknown,
): string {
  const source = sourceCssPropertyName(sourceText);
  const parts = splitCssComponents(text);
  if (!source || parts.length < 2) return text;
  const second = parts[1] ?? parts[0];
  if (source === "margin-inline" || source === "padding-inline" || source === "inset-inline") {
    if (property.endsWith("Start") || property === "left") return parts[0];
    if (property.endsWith("End") || property === "right") return second;
  }
  if (source === "margin-block" || source === "padding-block" || source === "inset-block") {
    if (property === "marginTop" || property === "paddingTop" || property === "top")
      return parts[0];
    if (property === "marginBottom" || property === "paddingBottom" || property === "bottom")
      return second;
  }
  if (source === "overflow") {
    if (property === "overflowX") return parts[0];
    if (property === "overflowY") return second;
  }
  if (source === "gap" || source === "grid-gap") {
    if (property === "rowGap") return parts[0];
    if (property === "columnGap") return second;
  }
  return text;
}

/** Whether a value counts from the element it is on: a length in font units, a script level
 * that is a step from the parent's, or the size that goes with one. Written on the child in
 * place of `inherit` it would count again. */
function countsAgain(property: string, value: Json | undefined): boolean {
  if (value?.kind === "keyword")
    return property === "mathDepth" || (property === "fontSize" && value.value === "math");
  return FONT_RELATIVE_INHERITED_PROPERTIES.has(property) && isFontRelativeValue(value);
}

export function resolveStyleValue(
  value: Json,
  property: string,
  parentValues: StyleValues,
  tokens: Map<string, Json>,
  depth = 0,
  customProperties: Set<string> = new Set(),
  sourceText?: unknown,
): { value?: Json; unresolved?: Json } {
  if (value.kind === "unresolved") {
    let text = cssCustomPropertyText(value.text, customProperties);
    if (!text && typeof value.text === "string" && !sourceCssPropertyName(value.text)) {
      text = cssCustomPropertyText(sourceCssValueText(sourceText), customProperties);
    }
    if (!text && value.reason === LOCAL_EVALUATION_UNKNOWN_REASON) {
      text = browserSupportedLengthText(
        shorthandCssTextForProperty(property, String(value.text ?? ""), sourceText),
      );
    }
    if (text && LENGTH_PROPERTIES.has(property))
      return {
        value: {
          kind: "cssText",
          value: shorthandCssTextForProperty(property, text, sourceText),
        },
        unresolved: value,
      };
    return { unresolved: value };
  }
  if (depth > 8)
    return {
      unresolved: {
        kind: "unresolved",
        text: property,
        reason: "token recursion",
      },
    };
  if (value.kind === "token") {
    const resolved = value.resolved ?? tokens.get(value.token)?.value;
    if (!resolved)
      return {
        unresolved: {
          kind: "unresolved",
          text: value.token,
          reason: "missing token",
        },
      };
    return resolveStyleValue(
      resolved,
      property,
      parentValues,
      tokens,
      depth + 1,
      customProperties,
      sourceText,
    );
  }
  if (value.kind === "keyword" && value.value === "inherit") {
    const inherited = parentValues[property];
    if (inherited) {
      if (countsAgain(property, inherited)) {
        return { value };
      }
      return { value: inherited };
    }
    return {
      value,
      unresolved: {
        ...value,
        reason: "no proven inherited value; using the parent's used fallback",
      },
    };
  }
  return { value };
}

export const MODELED_LIST_MARKER_PROPERTIES = new Set([
  "listStyleType",
  "listStylePosition",
  "listStyleImage",
]);

export function computeStyleValues(
  node: Json,
  element: HTMLElement,
  parentValues: StyleValues,
  scope: RenderScope,
  tokens: Map<string, Json>,
  customProperties: Set<string>,
  layoutReadUnknown: boolean,
): {
  values: StyleValues;
  unresolved: UnresolvedIssue[];
  positioningUnknown: Map<string, UnresolvedIssue>;
} {
  const values: StyleValues = {};
  for (const property of INHERITED_PROPERTIES) {
    const inherited = parentValues[property];
    if (!inherited) continue;
    if (countsAgain(property, inherited)) {
      continue;
    }
    values[property] = inherited;
  }
  const unresolved: UnresolvedIssue[] = [];
  const positioningUnknown = new Map<string, UnresolvedIssue>();
  for (const declaration of node.style ?? []) {
    if (MODELED_LIST_MARKER_PROPERTIES.has(String(declaration.property))) continue;
    // The browser gives a control its border and background itself, and draws the native look
    // only while no other style sheet does.
    if (
      declaration.from?.syntax === "userAgent" &&
      ["INPUT", "BUTTON", "PROGRESS"].includes(element.tagName) &&
      /^(border|background)/.test(String(declaration.property))
    )
      continue;
    if (!conditionActive(declaration.when, element, scope)) continue;
    const resolved = resolveStyleValue(
      declaration.value,
      declaration.property,
      parentValues,
      tokens,
      0,
      customProperties,
      declaration.from?.text,
    );
    let issue: UnresolvedIssue | undefined;
    if (resolved.unresolved) {
      issue = {
        property: String(declaration.property),
        text: String(resolved.unresolved.text ?? declaration.property),
        reason: String(resolved.unresolved.reason ?? "unresolved"),
      };
      unresolved.push(issue);
      // A settled, tainted screen may carry a preview of the explicit grid.
      // Keep the unresolved issue and never treat other refinements as paint.
      if (
        layoutReadUnknown &&
        declaration.property === "gridTemplateColumns" &&
        node.props?.["data-dui-layout-read"]?.value === "unknown" &&
        resolved.unresolved.refinement?.kind === "tracks"
      ) {
        values.gridTemplateColumns = resolved.unresolved.refinement;
      }
      if (!resolved.value && INHERITED_PROPERTIES.has(declaration.property))
        delete values[declaration.property];
    }
    if (resolved.value) values[declaration.property] = resolved.value;
    if (
      declaration.property === "position" ||
      POSITION_INSET_PROPERTIES.has(String(declaration.property))
    ) {
      const exactDespiteIssue =
        resolved.value?.kind === "cssText" &&
        resolved.unresolved?.reason === LOCAL_EVALUATION_UNKNOWN_REASON;
      if (resolved.value && (!issue || exactDespiteIssue)) {
        positioningUnknown.delete(String(declaration.property));
      } else if (issue) {
        positioningUnknown.set(String(declaration.property), issue);
      }
    }
  }
  for (const entry of node.unresolvedStyle ?? []) {
    unresolved.push({
      text: String(entry.text ?? "unmapped style"),
      reason: String(entry.reason ?? "unresolved style"),
    });
  }
  return { values, unresolved, positioningUnknown };
}
