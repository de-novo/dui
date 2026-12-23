import { Json, RenderedElement, RenderScope, StyleValues } from "./values.js";
import {
  addPlaceholderDiagnostics,
  evaluateExpr,
  expressionProblem,
  placeholderLabel,
} from "./expressions.js";
import { VECTOR_PAINT_CSS_PROPERTIES, vectorPaintEvidence } from "./vector-paint.js";
import { domAttributeName, propExpressionProblems } from "./elements.js";

export function remoteCopyUrls(model: Json): Set<string> {
  const urls = new Set<string>();
  for (const entry of model.executedDocument?.remoteResources ?? []) {
    if (typeof entry?.url !== "string" || typeof entry?.asset !== "string") continue;
    try {
      const url = new URL(entry.url);
      url.hash = "";
      urls.add(url.href);
    } catch {
      // malformed provenance is ignored here; validation reports it
    }
  }
  return urls;
}

export function recordedRemoteImageUrl(node: Json, scope: RenderScope): string | undefined {
  const source = evaluateExpr(node.props?.src as Json, scope);
  if (typeof source !== "string" || !source) return undefined;
  try {
    const url = new URL(source, window.location.href);
    url.hash = "";
    return scope.remoteResourceUrls?.has(url.href) ? url.href : undefined;
  } catch {
    return undefined;
  }
}

export function applyProps(element: HTMLElement, node: Json, scope: RenderScope): void {
  for (const [name, expression] of Object.entries(node.props ?? {})) {
    if (
      // The bitmap size of a drawn canvas comes from its drawing; setting it again clears it.
      (node.tag === "canvas" &&
        /^(width|height|data-dui-canvas-frame)$/i.test(name) &&
        (node.drawing || node.props?.["data-dui-canvas-status"]?.value === "recorded")) ||
      name.startsWith("on") ||
      name === "assetSrc" ||
      name === "intrinsicWidth" ||
      name === "intrinsicHeight" ||
      ((name === "src" || name === "srcset") && (node.tag === "img" || node.role === "image"))
    )
      continue;
    if (expressionProblem(expression as Json)) continue;
    const value = evaluateExpr(expression as Json, scope);
    if (value === undefined || value === null) continue;
    const attributeName = domAttributeName(element, name);
    // Vector paint presentation attributes are author-level specificity-zero cascade
    // inputs, not paint facts. When the model carries evidence for the attribute's
    // property, the raw attribute must not survive here: it could paint a cascade loser
    // or an unproven value the model deliberately left unresolved. Without evidence the
    // attribute is the only paint fact and copies as before.
    if (
      element instanceof SVGElement &&
      VECTOR_PAINT_CSS_PROPERTIES.has(attributeName.toLowerCase()) &&
      vectorPaintEvidence(node, attributeName.toLowerCase())
    )
      continue;
    if (
      attributeName.toLowerCase() === "autofocus" ||
      /^data-dui-(before|after)$/i.test(attributeName) ||
      /^data-dui-scroll-(?:(?:max-)?(?:left|top)|status)$/i.test(attributeName)
    )
      continue;
    if (typeof value === "boolean") {
      if (value) element.setAttribute(attributeName, "");
      if (name === "disabled" && "disabled" in element)
        (element as HTMLButtonElement).disabled = value;
    } else if (typeof value === "string" || typeof value === "number") {
      element.setAttribute(attributeName, String(value));
      if (name === "value" && "value" in element)
        (element as HTMLInputElement).value = String(value);
    }
  }
  if (element instanceof HTMLImageElement) {
    const asset = evaluateExpr(node.props?.assetSrc as Json, scope);
    if (typeof asset === "string" && asset && scope.input.assetBaseUrl) {
      const url = new URL(asset, scope.input.assetBaseUrl).href;
      // `imageResolution` (image pixels per layout unit) is the density descriptor Chrome
      // sizes an image by: `srcset="a.png 2x"` gives it half the natural size. A `src` would
      // be another, 1x candidate, so the image then has only the `srcset`.
      const resolution = (node.style as Json[] | undefined)
        ?.filter((declaration) => declaration.property === "imageResolution")
        .at(-1)?.value;
      if (resolution?.kind === "number" && resolution.value > 0)
        element.srcset = `${url} ${resolution.value}x`;
      else element.src = url;
    } else {
      const remote = recordedRemoteImageUrl(node, scope);
      if (remote) element.src = remote;
    }
    // `intrinsicWidth` / `intrinsicHeight` describe the bytes, not the author's markup. They
    // are never written as `width` / `height` attributes: those are presentational size hints
    // (HTML "dimension attributes"), so an image the stylesheet stretches to `width: 100%`
    // would keep its natural pixel height instead of its aspect ratio. Loaded bytes give the
    // browser the same natural size; an image without bytes uses them for its placeholder.
    if (!element.getAttribute("alt")) element.alt = "";
  }
  if (element instanceof HTMLAnchorElement && !element.getAttribute("href")) element.href = "#";
}

export function positiveLengthValue(value: unknown): number | undefined {
  const number =
    typeof value === "number" ? value : typeof value === "string" ? Number(value) : NaN;
  return Number.isFinite(number) && number > 0 ? number : undefined;
}

export function imageFallbackDimensions(
  node: Json,
  scope: RenderScope,
): { width: number; height: number } | undefined {
  const intrinsicWidth = positiveLengthValue(
    evaluateExpr(node.props?.intrinsicWidth as Json, scope),
  );
  const intrinsicHeight = positiveLengthValue(
    evaluateExpr(node.props?.intrinsicHeight as Json, scope),
  );
  const attributeWidth = positiveLengthValue(evaluateExpr(node.props?.width as Json, scope));
  const attributeHeight = positiveLengthValue(evaluateExpr(node.props?.height as Json, scope));
  if (attributeWidth && attributeHeight) return { width: attributeWidth, height: attributeHeight };
  if (!intrinsicWidth || !intrinsicHeight) return undefined;
  if (attributeWidth)
    return {
      width: attributeWidth,
      height: (attributeWidth * intrinsicHeight) / intrinsicWidth,
    };
  if (attributeHeight)
    return {
      width: (attributeHeight * intrinsicWidth) / intrinsicHeight,
      height: attributeHeight,
    };
  return { width: intrinsicWidth, height: intrinsicHeight };
}

export const CANVAS_UNRENDERABLE_REASON = "canvas drawing not rasterized";

// An executed `<canvas>` whose drawing dui does not rasterize carries
// `data-dui-canvas-status="unrenderable"`. It is drawn as a labelled placeholder of the
// canvas's own box: cascade styles first, then the size proven by dui-layout, then the
// HTML width/height attributes (default 300x150). Pixels are never guessed.
export function unrenderableCanvasReason(node: Json, scope: RenderScope): string | undefined {
  if (node.tag !== "canvas") return undefined;
  if (evaluateExpr(node.props?.["data-dui-canvas-status"] as Json, scope) !== "unrenderable")
    return undefined;
  const reason = evaluateExpr(node.props?.["data-dui-canvas-reason"] as Json, scope);
  return typeof reason === "string" && reason ? reason : CANVAS_UNRENDERABLE_REASON;
}

export function canvasFallbackDimensions(
  node: Json,
  scope: RenderScope,
): { width: number; height: number } {
  const laidOutWidth = positiveLengthValue(
    evaluateExpr(node.props?.["data-dui-canvas-width"] as Json, scope),
  );
  const laidOutHeight = positiveLengthValue(
    evaluateExpr(node.props?.["data-dui-canvas-height"] as Json, scope),
  );
  if (laidOutWidth && laidOutHeight) return { width: laidOutWidth, height: laidOutHeight };
  const attributeWidth = nonNegativeIntegerAttribute(
    evaluateExpr(node.props?.width as Json, scope),
  );
  const attributeHeight = nonNegativeIntegerAttribute(
    evaluateExpr(node.props?.height as Json, scope),
  );
  return { width: attributeWidth ?? 300, height: attributeHeight ?? 150 };
}

export function nonNegativeIntegerAttribute(value: unknown): number | undefined {
  const number =
    typeof value === "number" ? value : typeof value === "string" ? Number(value.trim()) : NaN;
  return Number.isInteger(number) && number >= 0 ? number : undefined;
}

export function applyImageFallbackDimensions(entry: RenderedElement, values: StyleValues): void {
  const { element, node } = entry;
  if (!element.classList.contains("dui-placeholder")) return;
  // A missing asset can still have a known zero axis. Only remove the diagnostic's
  // own minimum and decoration. Unknown replaced sizes can also serialize as 0px.
  if (node.tag === "img" || node.role === "image") {
    for (const axis of ["width", "height"] as const) {
      const size = values[axis];
      element.classList.toggle(
        `dui-zero-image-${axis}`,
        size?.kind === "length" && size.value === 0 && Number.parseFloat(element.style[axis]) === 0,
      );
    }
  }
  if (entry.imageFallbackWidth === undefined || entry.imageFallbackHeight === undefined) return;
  if (!entry.element.style.aspectRatio)
    entry.element.style.aspectRatio = `${entry.imageFallbackWidth} / ${entry.imageFallbackHeight}`;
  if (!entry.element.style.width && !entry.element.style.height) {
    entry.element.style.width = `${entry.imageFallbackWidth}px`;
    entry.element.style.height = `${entry.imageFallbackHeight}px`;
  }
}

export function copyImageLayoutToPlaceholder(
  image: HTMLImageElement,
  replacement: HTMLElement,
): void {
  for (const className of image.classList) replacement.classList.add(className);
  if (image.dataset.duiNode) replacement.dataset.duiNode = image.dataset.duiNode;
  if (image.dataset.duiUnresolved) replacement.dataset.duiUnresolved = image.dataset.duiUnresolved;
}

export function observedControlProp(
  node: Json,
  scope: RenderScope,
  name: string,
): string | undefined {
  const value = evaluateExpr(node.props?.[`data-dui-control-${name}`] as Json, scope);
  return typeof value === "string" ? value : undefined;
}

// An executed model carries the settled IDL state of form controls as `data-dui-control-*`
// facts (value, checkedness, indeterminate, selectedness). Chrome paints that live state, not
// the content attributes, so the renderer sets the same IDL properties. It runs after the
// children are appended: a textarea's child text and a select's options must exist first.
export function applyObservedControlState(
  element: HTMLElement,
  node: Json,
  scope: RenderScope,
): void {
  const value = observedControlProp(node, scope, "value");
  if (
    value !== undefined &&
    (element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement)
  )
    element.value = value;
  if (element instanceof HTMLInputElement) {
    const checked = observedControlProp(node, scope, "checked");
    if (checked !== undefined) element.checked = checked === "true";
    const indeterminate = observedControlProp(node, scope, "indeterminate");
    if (indeterminate !== undefined) element.indeterminate = indeterminate === "true";
  }
  if (element instanceof HTMLOptionElement) {
    const selected = observedControlProp(node, scope, "selected");
    if (selected !== undefined) element.selected = selected === "true";
  }
  if (element instanceof HTMLSelectElement && !element.multiple) {
    const index = Number(observedControlProp(node, scope, "selected-index"));
    if (Number.isInteger(index) && index >= -1 && index < element.options.length)
      element.selectedIndex = index;
  }
}

export function applyUnresolvedPropDiagnostics(element: HTMLElement, node: Json): void {
  for (const issue of propExpressionProblems(node))
    addPlaceholderDiagnostics(element, issue.reason);
}

export function applyUnresolvedSelectValue(element: HTMLElement, node: Json): void {
  if (!(element instanceof HTMLSelectElement)) return;
  const problem = expressionProblem(node.props?.value as Json | undefined);
  if (!problem) return;
  const option = document.createElement("option");
  option.value = "";
  option.textContent = placeholderLabel(problem.subject);
  option.title = problem.reason;
  option.setAttribute("aria-description", problem.reason);
  option.disabled = true;
  option.defaultSelected = true;
  option.selected = true;
  element.prepend(option);
}
