import { Json, keywordCss, RenderedElement, StyleValues, UnresolvedIssue } from "./values.js";

export function cssFontFamilyNames(raw: string): string[] {
  const parts: string[] = [];
  let current = "";
  let quote: string | undefined;
  let escaped = false;
  const push = () => {
    let part = current.trim();
    if (
      part.length >= 2 &&
      ((part.startsWith('"') && part.endsWith('"')) || (part.startsWith("'") && part.endsWith("'")))
    )
      part = part.slice(1, -1);
    part = part.replace(/\\(["'\\])/g, "$1").trim();
    if (part) parts.push(part.toLowerCase());
    current = "";
  };
  for (const character of raw) {
    if (escaped) {
      current += character;
      escaped = false;
      continue;
    }
    if (character === "\\") {
      current += character;
      escaped = true;
      continue;
    }
    if (quote) {
      current += character;
      if (character === quote) quote = undefined;
      continue;
    }
    if (character === '"' || character === "'") {
      quote = character;
      current += character;
    } else if (character === ",") push();
    else current += character;
  }
  push();
  return parts;
}

export function unprovenScreenFontFamilies(model: Json): Set<string> {
  const families = new Set<string>();
  for (const face of model.documentStyle?.fontFaces ?? []) {
    if (typeof face.family !== "string" || !face.family) continue;
    if (
      face.screenEvidence?.status === "applies" ||
      face.screenEvidence?.status === "does-not-apply"
    )
      continue;
    families.add(face.family.toLowerCase());
  }
  return families;
}

export function addUnprovenFontFamilyEvidence(
  values: StyleValues,
  unresolved: UnresolvedIssue[],
  unprovenFamilies: Set<string>,
): void {
  if (!unprovenFamilies.size || values.fontFamily?.kind !== "keyword") return;
  const used = cssFontFamilyNames(String(values.fontFamily.value)).filter((family) =>
    unprovenFamilies.has(family),
  );
  if (!used.length) return;
  const reason = `font face screen applicability is unknown for ${used.join(", ")}`;
  if (!unresolved.some((issue) => issue.property === "fontFamily" && issue.reason === reason))
    unresolved.push({
      property: "fontFamily",
      text: String(values.fontFamily.value),
      reason,
      fontEvidence: "unknown",
    });
}

export function unresolvedDataset(unresolved: UnresolvedIssue[]): string {
  return [...new Set(unresolved.map((issue) => issue.property ?? "unmappedStyle"))].join(" ");
}

export function setFontEvidenceDataset(element: HTMLElement, unresolved: UnresolvedIssue[]): void {
  if (unresolved.some((issue) => issue.fontEvidence === "unknown")) {
    element.dataset.duiFontEvidence = "unknown";
  } else {
    delete element.dataset.duiFontEvidence;
  }
}

export function transformPercentAxes(value: Json | undefined): {
  x: boolean;
  y: boolean;
} {
  const axes = { x: false, y: false };
  if (value?.kind !== "transforms") return axes;
  for (const operation of value.operations ?? []) {
    const translate = operation.translate;
    if (!translate) continue;
    axes.x ||= translate.x?.unit === "percent";
    axes.y ||= translate.y?.unit === "percent";
  }
  return axes;
}

export const HORIZONTAL_SIZE_UNCERTAINTIES = new Set([
  "width",
  "minWidth",
  "maxWidth",
  "left",
  "right",
  "insetInlineStart",
  "insetInlineEnd",
  "marginStart",
  "marginEnd",
  "marginLeft",
  "marginRight",
  "paddingStart",
  "paddingEnd",
  "paddingLeft",
  "paddingRight",
  "borderLeftWidth",
  "borderRightWidth",
  "flexBasis",
  "boxSizing",
]);
export const VERTICAL_SIZE_UNCERTAINTIES = new Set([
  "height",
  "minHeight",
  "maxHeight",
  "top",
  "bottom",
  "insetBlockStart",
  "insetBlockEnd",
  "marginTop",
  "marginBottom",
  "paddingTop",
  "paddingBottom",
  "borderTopWidth",
  "borderBottomWidth",
  "flexBasis",
  "boxSizing",
]);

// A percentage translate is paint evidence only after the element's used size is known.
// When a sizing input stayed unresolved, applying the transform would turn that uncertainty
// into a confident off-layout paint shift. Keep the box in flow and report the transform as
// unresolved instead of guessing either the size or the translation.
export function containUncertainPercentTransform(
  values: StyleValues,
  unresolved: UnresolvedIssue[],
): void {
  const axes = transformPercentAxes(values.transform);
  if (!axes.x && !axes.y) return;
  const uncertain = new Set(unresolved.map((issue) => issue.property));
  const horizontal =
    axes.x && [...HORIZONTAL_SIZE_UNCERTAINTIES].some((property) => uncertain.has(property));
  const vertical =
    axes.y && [...VERTICAL_SIZE_UNCERTAINTIES].some((property) => uncertain.has(property));
  if (!horizontal && !vertical) return;
  delete values.transform;
  unresolved.push({
    property: "transform",
    text: "percentage transform",
    reason: "percentage transform depends on an unresolved element size",
  });
}

export const POSITION_INSET_PROPERTIES = new Set(["top", "right", "bottom", "left"]);
export const POSITIONED_SCHEMES = new Set(["relative", "absolute", "fixed", "sticky"]);
export const POSITIONING_UNRESOLVED_PROPERTY = "positioning";
export const POSITIONING_CSS_PROPERTIES = [
  "position",
  "top",
  "right",
  "bottom",
  "left",
  "inset",
  "inset-inline",
  "inset-inline-start",
  "inset-inline-end",
  "inset-block",
  "inset-block-start",
  "inset-block-end",
];

export function positioningUncertainty(
  values: StyleValues,
  unknownInputs: Map<string, UnresolvedIssue>,
  inlineOverrides: {
    values: Map<string, string>;
    unknown: Map<string, UnresolvedIssue>;
  },
):
  | {
      inputs: string[];
      reason: string;
      approximation: "normal-flow" | "proven-scheme";
    }
  | undefined {
  const effectiveUnknown = new Map(unknownInputs);
  for (const property of inlineOverrides.values.keys()) effectiveUnknown.delete(property);
  for (const [property, issue] of inlineOverrides.unknown) effectiveUnknown.set(property, issue);
  const positionIssue = effectiveUnknown.get("position");
  const insetIssues = [...POSITION_INSET_PROPERTIES]
    .map((property) => effectiveUnknown.get(property))
    .filter((issue): issue is UnresolvedIssue => issue !== undefined);
  if (positionIssue) {
    const inputs = [
      "position",
      ...insetIssues.map((issue) => String(issue.property)).filter((property) => property),
    ];
    const insetDetail = insetIssues.length
      ? `; inset input${insetIssues.length === 1 ? "" : "s"} ${insetIssues
          .map((issue) => `${issue.property} (${issue.reason})`)
          .join(", ")} also unresolved`
      : "";
    return {
      inputs: [...new Set(inputs)],
      reason: `box position is unknown because position is unresolved (${positionIssue.reason})${insetDetail}; normal-flow layout is only an unverified approximation`,
      approximation: "normal-flow",
    };
  }
  if (!insetIssues.length) return undefined;
  // CSS Positioned Layout §3.1: the inset properties apply only to positioned elements.
  // For a proven static box an unresolved inset therefore changes nothing. For every other
  // scheme the insets participate in the positioning constraint system, so an unresolved one
  // makes the used position unknown even when the positioning scheme itself is proven.
  const scheme =
    inlineOverrides.values.get("position")?.trim().toLowerCase() ?? keywordCss(values.position);
  if (!scheme || scheme === "static") return undefined;
  const inputs = [...new Set(insetIssues.map((issue) => String(issue.property)))];
  const detail = insetIssues.map((issue) => `${issue.property} (${issue.reason})`).join(", ");
  if (!POSITIONED_SCHEMES.has(scheme)) {
    return {
      inputs,
      reason: `box position is unknown because position ${scheme} is not a proven positioning scheme and inset input${insetIssues.length === 1 ? "" : "s"} ${detail} are unresolved; normal-flow layout is only an unverified approximation`,
      approximation: "normal-flow",
    };
  }
  return {
    inputs,
    reason: `box position is unknown because position ${scheme} depends on unresolved inset input${insetIssues.length === 1 ? "" : "s"} ${detail}; the proven scheme is preserved and unresolved inset inputs are left unset; the painted position is only an unverified approximation`,
    approximation: "proven-scheme",
  };
}

// CSS Positioned Layout gives no fallback positioning scheme for an unknown position: static
// is merely the property's initial value, and auto is merely an inset's initial value. Never
// apply either as though it were proven. When the scheme itself is unknown, keep the box in
// normal flow only as a labelled, geometry-excluded approximation. When the scheme is proven
// but an inset is unknown, preserve that proven layout participation and remove only the
// unknown inset inputs; the resulting painted position is still only a labelled approximation.
export function neutralizeUncertainPosition(
  values: StyleValues,
  unresolved: UnresolvedIssue[],
  unknownInputs: Map<string, UnresolvedIssue>,
  inlineOverrides: {
    values: Map<string, string>;
    unknown: Map<string, UnresolvedIssue>;
  },
): void {
  const uncertainty = positioningUncertainty(values, unknownInputs, inlineOverrides);
  if (!uncertainty) return;
  if (uncertainty.approximation === "normal-flow") {
    delete values.position;
    for (const property of POSITION_INSET_PROPERTIES) delete values[property];
  } else {
    for (const property of uncertainty.inputs) delete values[property];
  }
  if (!unresolved.some((issue) => issue.property === POSITIONING_UNRESOLVED_PROPERTY)) {
    unresolved.push({
      property: POSITIONING_UNRESOLVED_PROPERTY,
      text: uncertainty.inputs.join(" "),
      reason: uncertainty.reason,
      positioningProperties: uncertainty.inputs,
      positioningApproximation: uncertainty.approximation,
    });
  }
}

export function uncertainPositioningIssue(
  unresolved: UnresolvedIssue[],
): UnresolvedIssue | undefined {
  return unresolved.find((issue) => issue.property === POSITIONING_UNRESOLVED_PROPERTY);
}

export function clearUncertainPositionStyles(
  element: HTMLElement,
  unresolved: UnresolvedIssue[],
): void {
  const issue = uncertainPositioningIssue(unresolved);
  if (!issue) return;
  if (issue.positioningApproximation !== "proven-scheme") {
    for (const property of POSITIONING_CSS_PROPERTIES) element.style.removeProperty(property);
    return;
  }
  // Keep the proven scheme and proven physical insets. Remove the unknown physical inputs,
  // plus shorthand/logical inset spellings because one of those spellings may have been the
  // source of the unresolved physical input in an inline style object.
  for (const property of issue.positioningProperties ?? []) element.style.removeProperty(property);
  for (const property of POSITIONING_CSS_PROPERTIES) {
    if (property !== "position" && !POSITION_INSET_PROPERTIES.has(property))
      element.style.removeProperty(property);
  }
}

export function setPositioningDataset(element: HTMLElement, unresolved: UnresolvedIssue[]): void {
  const issue = uncertainPositioningIssue(unresolved);
  if (!issue) {
    delete element.dataset.duiPositioning;
    delete element.dataset.duiPositioningReason;
    delete element.dataset.duiPositioningApproximation;
    delete element.dataset.duiPositioningProperties;
    return;
  }
  element.dataset.duiPositioning = "unverified";
  element.dataset.duiPositioningReason = issue.reason;
  element.dataset.duiPositioningApproximation = issue.positioningApproximation ?? "normal-flow";
  element.dataset.duiPositioningProperties = (issue.positioningProperties ?? []).join(" ");
}

export function updateUnresolvedLabel(
  label: HTMLElement,
  unresolved: UnresolvedIssue[],
  enabled: boolean,
): void {
  if (!enabled || !unresolved.length) {
    label.hidden = true;
    label.textContent = "";
    label.removeAttribute("title");
    label.removeAttribute("data-dui-unresolved");
    return;
  }
  label.hidden = false;
  const positioningIssue = uncertainPositioningIssue(unresolved);
  label.textContent = positioningIssue
    ? `!position unknown (${positioningIssue.positioningApproximation ?? "normal-flow"} approximation)`
    : `!${unresolved.length}`;
  label.dataset.duiUnresolved = unresolvedDataset(unresolved);
  label.title = unresolved
    .map((issue) => `${issue.property ?? "unmapped style"}: ${issue.text} - ${issue.reason}`)
    .join("\n");
}

export function clearPlaceholderBadgeReserves(root: ParentNode): void {
  for (const placeholder of root.querySelectorAll<HTMLElement>(".dui-placeholder")) {
    placeholder.style.setProperty("--dui-placeholder-badge-start", "0px");
    placeholder.style.setProperty("--dui-placeholder-badge-end", "0px");
  }
}

export function overlaps(left: DOMRect, right: DOMRect): boolean {
  return (
    left.left < right.right &&
    left.right > right.left &&
    left.top < right.bottom &&
    left.bottom > right.top
  );
}

export function reservePlaceholderTextFromBadges(
  rendered: RenderedElement[],
  root: ParentNode,
): void {
  clearPlaceholderBadgeReserves(root);
  const placeholders = [...root.querySelectorAll<HTMLElement>(".dui-placeholder")];
  if (!placeholders.length) return;
  for (const entry of rendered) {
    if (entry.label.hidden) continue;
    const badge = entry.label.getBoundingClientRect();
    if (!badge.width || !badge.height) continue;
    for (const placeholder of placeholders) {
      const rect = placeholder.getBoundingClientRect();
      if (!overlaps(badge, rect)) continue;
      const side = badge.left + badge.width / 2 < rect.left + rect.width / 2 ? "start" : "end";
      const property = `--dui-placeholder-badge-${side}`;
      const current = Number.parseFloat(placeholder.style.getPropertyValue(property)) || 0;
      placeholder.style.setProperty(property, `${Math.max(current, Math.ceil(badge.width) + 4)}px`);
    }
  }
}

export function markRegionPlaceholders(root: ParentNode): void {
  for (const placeholder of root.querySelectorAll<HTMLElement>(".dui-placeholder")) {
    const rect = placeholder.getBoundingClientRect();
    const parent = placeholder.parentElement?.getBoundingClientRect();
    const fillsWidth = parent !== undefined && parent.width > 0 && rect.width >= parent.width - 2;
    const region = rect.width >= 120 && rect.height >= 24 && (fillsWidth || rect.height >= 48);
    placeholder.classList.toggle("dui-placeholder-region", region);
  }
}

export function positionUnresolvedLabels(
  rendered: RenderedElement[],
  layer: HTMLElement,
  root: ParentNode,
): void {
  const layerRect = layer.getBoundingClientRect();
  const viewportLeft = window.scrollX;
  const viewportTop = window.scrollY;
  const viewportRight = viewportLeft + window.innerWidth;
  const viewportBottom = viewportTop + window.innerHeight;
  const gap = 2;
  for (const entry of rendered) {
    const label = entry.label;
    if (label.hidden) continue;
    const computedStyle = getComputedStyle(entry.element);
    if (
      computedStyle.display === "none" ||
      computedStyle.visibility === "hidden" ||
      computedStyle.visibility === "collapse"
    ) {
      label.hidden = true;
      continue;
    }
    const target = entry.element.getBoundingClientRect();
    const targetDocument = {
      left: target.left + window.scrollX,
      right: target.right + window.scrollX,
      top: target.top + window.scrollY,
      bottom: target.bottom + window.scrollY,
    };
    const badge = label.getBoundingClientRect();
    const width = badge.width || 12;
    const height = badge.height || 12;
    const candidates = [
      { x: targetDocument.right + gap, y: targetDocument.top },
      { x: targetDocument.left, y: targetDocument.top - height - gap },
      { x: targetDocument.left, y: targetDocument.bottom + gap },
      { x: targetDocument.right - width - gap, y: targetDocument.top + gap },
    ];
    let position = candidates.find(
      (candidate) =>
        candidate.x >= viewportLeft &&
        candidate.y >= viewportTop &&
        candidate.x + width <= viewportRight &&
        candidate.y + height <= viewportBottom,
    );
    if (!position) {
      const fallback = candidates[candidates.length - 1];
      position = {
        x: Math.min(
          Math.max(fallback.x, viewportLeft),
          Math.max(viewportLeft, viewportRight - width),
        ),
        y: Math.min(
          Math.max(fallback.y, viewportTop),
          Math.max(viewportTop, viewportBottom - height),
        ),
      };
    }
    label.style.left = `${position.x - (layerRect.left + window.scrollX)}px`;
    label.style.top = `${position.y - (layerRect.top + window.scrollY)}px`;
  }
  reservePlaceholderTextFromBadges(rendered, root);
}
