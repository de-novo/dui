import { isObject, Json, RenderInput, RenderScope } from "./values.js";
import { conditionActive } from "./expressions.js";
import { resolveStyleValue } from "./style-values.js";

export function transparentColor(css: string | undefined): boolean {
  if (!css) return true;
  const compact = css.trim().toLowerCase().replaceAll(" ", "");
  if (compact === "transparent") return true;
  if (/^#[0-9a-f]{4}$/.test(compact)) return compact.endsWith("0");
  if (/^#[0-9a-f]{8}$/.test(compact)) return compact.endsWith("00");
  return /^rgba\(0,0,0,0(?:\.0+)?\)$/.test(compact);
}

export function documentBackground(
  declarations: Json[] | undefined,
  element: HTMLElement,
  scope: RenderScope,
  tokens: Map<string, Json>,
): string | undefined {
  let background: Json | undefined;
  for (const declaration of declarations ?? []) {
    if (declaration.property !== "background") continue;
    if (!conditionActive(declaration.when, element, scope)) continue;
    const resolved = resolveStyleValue(declaration.value, "background", {}, tokens);
    if (resolved.value?.kind === "color") background = resolved.value;
  }
  return background ? String(background.value) : undefined;
}

export function propagateCanvasBackground(
  model: Json,
  rootElement: Element | null,
  scope: RenderScope,
  tokens: Map<string, Json>,
): void {
  const htmlStyle = model.documentStyle?.root?.style as Json[] | undefined;
  const bodyStyle = model.documentStyle?.body?.style as Json[] | undefined;
  const htmlBackground = documentBackground(htmlStyle, document.documentElement, scope, tokens);
  const bodyBackground = documentBackground(bodyStyle, document.body, scope, tokens);
  const componentBackground =
    rootElement instanceof HTMLElement ? getComputedStyle(rootElement).backgroundColor : undefined;
  const htmlCanvas = transparentColor(htmlBackground) ? undefined : htmlBackground;
  const bodyCanvas = transparentColor(bodyBackground) ? undefined : bodyBackground;
  const componentCanvas = transparentColor(componentBackground) ? undefined : componentBackground;
  if (htmlCanvas) {
    document.documentElement.style.backgroundColor = htmlCanvas;
    document.body.style.backgroundColor = "";
    return;
  }
  document.documentElement.style.backgroundColor = "transparent";
  document.body.style.backgroundColor = bodyCanvas ?? componentCanvas ?? "";
}

export function expandedRootFontSize(model: Json): number | undefined {
  const length = model.documentStyle?.rootFontSize;
  if (length?.unit !== "px") return undefined;
  const value = Number(length.value);
  return Number.isFinite(value) && value > 0 ? value : undefined;
}

export function archivedFontSources(face: Json, input: Required<RenderInput>): string[] {
  if (!input.assetBaseUrl) return [];
  const urls: string[] = [];
  for (const source of face.sources ?? []) {
    const asset = typeof source?.asset === "string" ? source.asset : "";
    if (!asset) continue;
    const url = new URL(asset, input.assetBaseUrl).href;
    const format =
      typeof source.format === "string" && source.format ? ` format("${source.format}")` : "";
    urls.push(`url("${url}")${format}`);
  }
  return urls;
}

export function installDocumentFontFaces(model: Json, input: Required<RenderInput>): Promise<void> {
  // A font-face declaration is not by itself proof that its sheet applies to this medium.
  // Only faces execution proved screen-applicable may be installed; unknown and absent
  // evidence stays unused rather than being force-loaded.
  const loads: Promise<unknown>[] = [];
  for (const face of model.documentStyle?.fontFaces ?? []) {
    if (face.screenEvidence?.status !== "applies") continue;
    const family = typeof face.family === "string" ? face.family : "";
    const source = archivedFontSources(face, input).join(", ");
    if (!family || !source) continue;
    try {
      const font = new FontFace(family, source, {
        display: typeof face.display === "string" ? face.display : undefined,
        stretch: typeof face.stretch === "string" ? face.stretch : undefined,
        style: typeof face.style === "string" ? face.style : undefined,
        unicodeRange: typeof face.unicodeRange === "string" ? face.unicodeRange : undefined,
        weight: typeof face.weight === "string" ? face.weight : undefined,
      });
      document.fonts.add(font);
      loads.push(font.load().catch(() => undefined));
    } catch {
      // Invalid archived font evidence must not make the rest of the model unrenderable.
    }
  }
  if (!loads.length) return Promise.resolve();
  return Promise.all(loads).then(() => undefined);
}

// An executed model records the URL of the document the executor ran. Its same-origin
// resources exist only where a renderer serves that origin from the recorded build output;
// anywhere else they stay unresolved instead of being looked up by a guessed path.
export function executedDocumentUrl(model: Json): URL | { problem: string } | undefined {
  const record = model.executedDocument;
  if (record === undefined || record === null) return undefined;
  if (!isObject(record)) return { problem: "executed document record is malformed" };
  try {
    return new URL(String(record.url));
  } catch {
    return { problem: "executed document URL is not a valid URL" };
  }
}

export function markResourceUnresolved(
  element: HTMLElement,
  href: string,
  reason: string,
  showMarker: boolean,
): void {
  element.dataset.duiResource = "unresolved";
  element.dataset.duiResourceReason = `${href}: ${reason}`;
  setDocumentFallbackMarker(`resource ${href}`, `resource ${href}: ${reason}`, true, showMarker);
}

export function expandedColorScheme(model: Json): "light" | "dark" | undefined {
  const scheme = model.documentStyle?.colorScheme;
  return scheme === "light" || scheme === "dark" ? scheme : undefined;
}

export function setDocumentFallbackMarker(
  property: string,
  message: string,
  active: boolean,
  showMarker: boolean,
): void {
  const root = document.documentElement;
  const parts = (root.dataset.duiUnresolved ?? "")
    .split(" | ")
    .filter((part) => part && !part.startsWith(`${property}:`));
  if (active) parts.push(message);
  if (parts.length) root.dataset.duiUnresolved = parts.join(" | ");
  else delete root.dataset.duiUnresolved;
  root.classList.toggle("dui-unresolved", showMarker && parts.length > 0);
}

export function applyDocumentColorScheme(model: Json, input: Required<RenderInput>): void {
  const explicit = input.colorScheme === "light" || input.colorScheme === "dark";
  const proven = expandedColorScheme(model);
  input.colorScheme = explicit ? input.colorScheme : (proven ?? "light");
  const dark = input.colorScheme === "dark";
  const rootStyle = document.documentElement.style;
  rootStyle.setProperty("--dui-placeholder-ink", dark ? "#d4d4d4" : "#525252");
  rootStyle.setProperty("--dui-placeholder-border", dark ? "#707070" : "#737373");
  rootStyle.setProperty("--dui-placeholder-fill", dark ? "#242424" : "#f5f5f5");
  rootStyle.setProperty(
    "--dui-placeholder-hatch",
    dark ? "rgba(255,255,255,.055)" : "rgba(0,0,0,.045)",
  );
  setDocumentFallbackMarker(
    "colorScheme",
    "colorScheme: document color scheme is unproven; using the visible light fallback",
    !explicit && proven === undefined,
    input.unresolvedLabels,
  );
}

export function applyDocumentRootFontSize(model: Json, input: Required<RenderInput>): void {
  const proven = expandedRootFontSize(model);
  input.rootFontSize = proven ?? 16;
  document.documentElement.style.fontSize = `${input.rootFontSize}px`;
  setDocumentFallbackMarker(
    "rootFontSize",
    "rootFontSize: document root font size is unproven; using the visible 16px fallback",
    proven === undefined,
    input.unresolvedLabels,
  );
}

/**
 * `rlh` is the line height of the root element (CSS Values 4 §6.1.2). The root of the model is
 * that element, but the page has its own around it, so the page's one gets the same line
 * height and, for `normal`, the same font. The canvas and the scrollbars of the page follow
 * the color scheme of the root element as well (CSS Color Adjust 1 §2.2).
 */
export function carryRootStyle(modelRoot: Element): void {
  const page = document.documentElement.style;
  // Reads `rlh` in the root's own style against the initial value, as CSS does.
  page.lineHeight = "";
  page.fontFamily = "";
  page.colorScheme = "";
  const { lineHeight, fontFamily, colorScheme } = getComputedStyle(modelRoot);
  page.lineHeight = lineHeight;
  page.fontFamily = fontFamily;
  if (colorScheme !== "normal") page.colorScheme = colorScheme;
}

export function htmlStyleForInheritance(model: Json): Json[] {
  return (model.documentStyle?.root?.style as Json[] | undefined) ?? [];
}

export function bodyStyleForInheritance(model: Json): Json[] {
  return (model.documentStyle?.body?.style as Json[] | undefined) ?? [];
}
