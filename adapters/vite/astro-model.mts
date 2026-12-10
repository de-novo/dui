// Extract schema-v1 route content models from an Astro static build and correlate them
// with the project's file-based page sources. No application code, server or browser runs.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync, statSync, writeSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { createInterface } from "node:readline";

function cmp(a: string, b: string) {
  return a < b ? -1 : a > b ? 1 : 0;
}
let root = "";
let dist = "";

type HtmlNamespace = "html" | "svg" | "mathml";

type HtmlNode =
  | { type: "text"; text: string; start: number; end: number }
  | {
      type: "element";
      tag: string;
      namespace: HtmlNamespace;
      attrs: Record<string, string | boolean>;
      children: HtmlNode[];
      start: number;
      end: number;
    };

const voidTags = new Set(
  "area base br col embed hr img input link meta param source track wbr".split(" "),
);
const rawTextTags = new Set(["script", "style", "template"]);
const invisibleTags = new Set(["script", "style", "template", "head", "noscript"]);
const entities: Record<string, string> = {
  amp: "&",
  lt: "<",
  gt: ">",
  quot: '"',
  apos: "'",
  nbsp: "\u00a0",
};

// HTML Standard §13.2.6.1 adjustment tables. Attribute names are tokenized in
// lowercase; elements in a foreign namespace use these canonical names instead.
const svgAttributeAdjustments = new Map<string, string>([
  ["attributename", "attributeName"],
  ["attributetype", "attributeType"],
  ["basefrequency", "baseFrequency"],
  ["baseprofile", "baseProfile"],
  ["calcmode", "calcMode"],
  ["clippathunits", "clipPathUnits"],
  ["diffuseconstant", "diffuseConstant"],
  ["edgemode", "edgeMode"],
  ["filterunits", "filterUnits"],
  ["glyphref", "glyphRef"],
  ["gradienttransform", "gradientTransform"],
  ["gradientunits", "gradientUnits"],
  ["kernelmatrix", "kernelMatrix"],
  ["kernelunitlength", "kernelUnitLength"],
  ["keypoints", "keyPoints"],
  ["keysplines", "keySplines"],
  ["keytimes", "keyTimes"],
  ["lengthadjust", "lengthAdjust"],
  ["limitingconeangle", "limitingConeAngle"],
  ["markerheight", "markerHeight"],
  ["markerunits", "markerUnits"],
  ["markerwidth", "markerWidth"],
  ["maskcontentunits", "maskContentUnits"],
  ["maskunits", "maskUnits"],
  ["numoctaves", "numOctaves"],
  ["pathlength", "pathLength"],
  ["patterncontentunits", "patternContentUnits"],
  ["patterntransform", "patternTransform"],
  ["patternunits", "patternUnits"],
  ["pointsatx", "pointsAtX"],
  ["pointsaty", "pointsAtY"],
  ["pointsatz", "pointsAtZ"],
  ["preservealpha", "preserveAlpha"],
  ["preserveaspectratio", "preserveAspectRatio"],
  ["primitiveunits", "primitiveUnits"],
  ["refx", "refX"],
  ["refy", "refY"],
  ["repeatcount", "repeatCount"],
  ["repeatdur", "repeatDur"],
  ["requiredextensions", "requiredExtensions"],
  ["requiredfeatures", "requiredFeatures"],
  ["specularconstant", "specularConstant"],
  ["specularexponent", "specularExponent"],
  ["spreadmethod", "spreadMethod"],
  ["startoffset", "startOffset"],
  ["stddeviation", "stdDeviation"],
  ["stitchtiles", "stitchTiles"],
  ["surfacescale", "surfaceScale"],
  ["systemlanguage", "systemLanguage"],
  ["tablevalues", "tableValues"],
  ["targetx", "targetX"],
  ["targety", "targetY"],
  ["textlength", "textLength"],
  ["viewbox", "viewBox"],
  ["viewtarget", "viewTarget"],
  ["xchannelselector", "xChannelSelector"],
  ["ychannelselector", "yChannelSelector"],
  ["zoomandpan", "zoomAndPan"],
]);
const svgTagAdjustments = new Map<string, string>([
  ["altglyph", "altGlyph"],
  ["altglyphdef", "altGlyphDef"],
  ["altglyphitem", "altGlyphItem"],
  ["animatecolor", "animateColor"],
  ["animatemotion", "animateMotion"],
  ["animatetransform", "animateTransform"],
  ["clippath", "clipPath"],
  ["feblend", "feBlend"],
  ["fecolormatrix", "feColorMatrix"],
  ["fecomponenttransfer", "feComponentTransfer"],
  ["fecomposite", "feComposite"],
  ["feconvolvematrix", "feConvolveMatrix"],
  ["fediffuselighting", "feDiffuseLighting"],
  ["fedisplacementmap", "feDisplacementMap"],
  ["fedistantlight", "feDistantLight"],
  ["fedropshadow", "feDropShadow"],
  ["feflood", "feFlood"],
  ["fefunca", "feFuncA"],
  ["fefuncb", "feFuncB"],
  ["fefuncg", "feFuncG"],
  ["fefuncr", "feFuncR"],
  ["fegaussianblur", "feGaussianBlur"],
  ["feimage", "feImage"],
  ["femerge", "feMerge"],
  ["femergenode", "feMergeNode"],
  ["femorphology", "feMorphology"],
  ["feoffset", "feOffset"],
  ["fepointlight", "fePointLight"],
  ["fespecularlighting", "feSpecularLighting"],
  ["fespotlight", "feSpotLight"],
  ["fetile", "feTile"],
  ["feturbulence", "feTurbulence"],
  ["foreignobject", "foreignObject"],
  ["glyphref", "glyphRef"],
  ["lineargradient", "linearGradient"],
  ["radialgradient", "radialGradient"],
  ["textpath", "textPath"],
]);
function decodeEntities(text: string): string {
  return text.replace(/&(#x?[0-9a-fA-F]+|[a-zA-Z][a-zA-Z0-9]*);/g, (all, body) => {
    if (body[0] === "#") {
      const hex = body[1]?.toLowerCase() === "x";
      const code = Number.parseInt(body.slice(hex ? 2 : 1), hex ? 16 : 10);
      return Number.isFinite(code) ? String.fromCodePoint(code) : all;
    }
    return entities[body] ?? all;
  });
}
function parseAttrs(raw: string, namespace: HtmlNamespace): Record<string, string | boolean> {
  const attrs: Record<string, string | boolean> = {};
  const pattern = /([^\s=/>]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?/g;
  for (let match; (match = pattern.exec(raw));) {
    const value = match[2] ?? match[3] ?? match[4];
    let name = match[1].toLowerCase();
    if (namespace === "svg") {
      name = svgAttributeAdjustments.get(name) ?? name;
    } else if (namespace === "mathml" && name === "definitionurl") {
      // HTML Standard §13.2.6.1, "adjust MathML attributes".
      name = "definitionURL";
    }
    attrs[name] = value === undefined ? true : decodeEntities(value);
  }
  return attrs;
}
function parseHtml(html: string): HtmlNode[] {
  const root: HtmlNode[] = [];
  const stack: { tag: string; node: Extract<HtmlNode, { type: "element" }> }[] = [];
  const append = (node: HtmlNode) => {
    if (stack.length) stack[stack.length - 1].node.children.push(node);
    else root.push(node);
  };
  let pos = 0;
  while (pos < html.length) {
    if (html.startsWith("<!--", pos)) {
      const end = html.indexOf("-->", pos + 4);
      pos = end < 0 ? html.length : end + 3;
      continue;
    }
    if (html.startsWith("<!", pos) || html.startsWith("<?", pos)) {
      const end = html.indexOf(">", pos + 2);
      pos = end < 0 ? html.length : end + 1;
      continue;
    }
    if (html[pos] !== "<") {
      const next = html.indexOf("<", pos);
      const end = next < 0 ? html.length : next;
      const text = decodeEntities(html.slice(pos, end));
      append({ type: "text", text, start: pos, end });
      pos = end;
      continue;
    }
    const close = /^<\/\s*([a-zA-Z][^\s>]*)\s*>/.exec(html.slice(pos));
    if (close) {
      const tag = close[1].toLowerCase();
      const end = pos + close[0].length;
      for (let i = stack.length - 1; i >= 0; i -= 1) {
        if (stack[i].tag.toLowerCase() === tag) {
          stack[i].node.end = end;
          stack.length = i;
          break;
        }
      }
      pos = end;
      continue;
    }
    const open =
      /^<\s*([a-zA-Z][^\s/>]*)((?:"[^"]*"|'[^']*'|[^\s'">=]+|=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)|\s)*?)(\/?)>/.exec(
        html.slice(pos),
      );
    if (!open) {
      pos += 1;
      continue;
    }
    let tag = open[1].toLowerCase();
    const start = pos;
    const parent = stack.length ? stack[stack.length - 1].node : undefined;
    const parentIsSvgIntegrationPoint =
      parent?.namespace === "svg" && ["foreignObject", "desc", "title"].includes(parent.tag);
    let namespace: HtmlNamespace = parentIsSvgIntegrationPoint
      ? "html"
      : (parent?.namespace ?? "html");
    if (namespace === "html") {
      if (tag === "svg") namespace = "svg";
      else if (tag === "math") namespace = "mathml";
    }
    if (namespace === "svg") {
      tag = svgTagAdjustments.get(tag) ?? tag;
    }
    const selfClose = open[3] === "/" || voidTags.has(tag);
    pos += open[0].length;
    const node: Extract<HtmlNode, { type: "element" }> = {
      type: "element",
      tag,
      namespace,
      attrs: parseAttrs(open[2] ?? "", namespace),
      children: [],
      start,
      end: pos,
    };
    append(node);
    if (!selfClose) {
      if (rawTextTags.has(tag)) {
        const closeNeedle = new RegExp(`<\\/\\s*${tag}\\s*>`, "i");
        const rest = html.slice(pos);
        const closeMatch = closeNeedle.exec(rest);
        pos = closeMatch ? pos + closeMatch.index + closeMatch[0].length : html.length;
        node.end = pos;
      } else {
        stack.push({ tag, node });
      }
    }
  }
  return root;
}

function walkFiles(dir: string, predicate: (name: string) => boolean): string[] {
  const out: string[] = [];
  const pending = [dir];
  while (pending.length) {
    const current = pending.pop()!;
    for (const entry of readdirSync(current, { withFileTypes: true }).sort((a, b) =>
      cmp(a.name, b.name),
    )) {
      if (entry.name.startsWith(".") || entry.name === "node_modules") continue;
      const path = join(current, entry.name);
      if (entry.isDirectory()) pending.push(path);
      else if (entry.isFile() && predicate(entry.name)) out.push(path);
    }
  }
  return out.sort();
}
function rel(path: string): string {
  return relative(root, path).split(sep).join("/");
}
function sha(path: string): string {
  return createHash("sha256").update(readFileSync(path)).digest("hex");
}
// Index each document once. Production builds often put an entire page on one
// line, so scanning the line prefix for every node makes extraction quadratic.
let indexedText: string | undefined;
let newlines: number[] = [];
let surrogateTails: number[] = [];
let utf8Offsets: number[] = [];
function preceding(offsets: number[], position: number): number {
  let lo = 0;
  let hi = offsets.length;
  while (lo < hi) {
    const mid = Math.floor((lo + hi) / 2);
    if (offsets[mid] < position) lo = mid + 1;
    else hi = mid;
  }
  return lo;
}
function lineCol(text: string, start: number): { line: number; column: number } {
  if (text !== indexedText) {
    indexedText = text;
    newlines = [];
    surrogateTails = [];
    utf8Offsets = Array.from({ length: text.length + 1 }, () => 0);
    let byte = 0;
    for (let i = 0; i < text.length; i++) {
      utf8Offsets[i] = byte;
      const code = text.charCodeAt(i);
      if (code === 10) newlines.push(i);
      if (code >= 0xd800 && code <= 0xdbff && i + 1 < text.length) {
        const trail = text.charCodeAt(i + 1);
        if (trail >= 0xdc00 && trail <= 0xdfff) {
          utf8Offsets[i + 1] = byte;
          surrogateTails.push(i + 1);
          byte += 4;
          i += 1;
          continue;
        }
      }
      byte += code < 0x80 ? 1 : code < 0x800 ? 2 : 3;
    }
    utf8Offsets[text.length] = byte;
  }
  const line = preceding(newlines, start);
  const begin = line === 0 ? 0 : newlines[line - 1] + 1;
  const pairs = preceding(surrogateTails, start) - preceding(surrogateTails, begin);
  return { line: line + 1, column: start - begin - pairs + 1 };
}
function location(file: string, text: string, start: number, end: number) {
  const at = lineCol(text, start);
  const byteStart = utf8Offsets[start] ?? utf8Offsets[utf8Offsets.length - 1] ?? 0;
  const byteEnd = utf8Offsets[end] ?? utf8Offsets[utf8Offsets.length - 1] ?? byteStart;
  return {
    file,
    line: at.line,
    column: at.column,
    start: byteStart,
    end: Math.max(byteEnd, byteStart + 1),
  };
}
function htmlRoute(file: string): string | undefined {
  const relativeFile = relative(dist, file).split(sep).join("/");
  if (relativeFile.startsWith("_/") || relativeFile.startsWith("_astro/")) return undefined;
  if (!relativeFile.endsWith(".html")) return undefined;
  const without = relativeFile.slice(0, -".html".length);
  if (without === "index") return "/";
  const route = without.endsWith("/index") ? without.slice(0, -"/index".length) : without;
  return "/" + route.replace(/^\/+|\/+$/g, "");
}
function normalizeRoute(raw: string): string | undefined {
  if (!raw.startsWith("/") || raw.startsWith("//")) return undefined;
  const path = raw.split(/[?#]/, 1)[0];
  if (!path || path.includes("..") || path.includes("\\")) return undefined;
  const clean = path.replace(/\/+$/g, "") || "/";
  return clean;
}

function pagePattern(file: string): string {
  const pages = join(root, "src/pages") + sep;
  const noExt = file.replace(/\.(astro|md|mdx|ts|js)$/i, "");
  const inPages = noExt.startsWith(pages) ? noExt.slice(pages.length) : noExt;
  const parts = inPages.split(sep).filter(Boolean);
  if (parts.at(-1) === "index") parts.pop();
  return "/" + parts.join("/");
}
function directPageRoutes(file: string): string[] {
  const pattern = pagePattern(file);
  return pattern.includes("[") ? [] : [pattern === "/" ? "/" : pattern.replace(/\/+$/g, "")];
}
function dynamicScore(pattern: string, route: string): number | undefined {
  const pat = pattern.split("/").filter(Boolean);
  const got = route.split("/").filter(Boolean);
  let i = 0;
  let score = 0;
  for (const part of pat) {
    if (part.startsWith("[...") || (part.startsWith("[") && part.endsWith("]"))) {
      const rest = part.startsWith("[...");
      if (rest) return score + Math.max(0, got.length - i);
      if (i >= got.length) return undefined;
      i += 1;
      score += 1;
      continue;
    }
    if (part !== got[i]) return undefined;
    i += 1;
    score += 4;
  }
  return i === got.length ? score : undefined;
}

function extractProject(
  projectRoot: string,
  stateInput: string | { version: 1 } | undefined,
  options: { reuse?: boolean; changed?: string[] } = {},
) {
  root = projectRoot;
  dist = join(root, "dist");
  if (!statSync(dist, { throwIfNoEntry: false })?.isDirectory()) {
    throw Error("Astro static build is missing: dist/ (run the project's build first)");
  }
  const htmlFiles = walkFiles(dist, (name) => name.endsWith(".html"));
  const pagesDir = join(root, "src/pages");
  const pageFiles = statSync(pagesDir, { throwIfNoEntry: false })?.isDirectory()
    ? walkFiles(pagesDir, (name) => /\.(astro|md|mdx)$/i.test(name))
    : [];
  const direct = new Map<string, string>();
  const dynamicPages: { file: string; pattern: string }[] = [];
  for (const file of pageFiles) {
    const relativeFile = rel(file);
    for (const route of directPageRoutes(file))
      if (!direct.has(route)) direct.set(route, relativeFile);
    const pattern = pagePattern(file);
    if (pattern.includes("[")) dynamicPages.push({ file: relativeFile, pattern });
  }
  function sourceFor(route: string, htmlFile: string): string {
    if (direct.has(route)) return direct.get(route)!;
    let best: { file: string; score: number } | undefined;
    for (const page of dynamicPages) {
      const score = dynamicScore(page.pattern, route);
      if (score !== undefined && (!best || score > best.score)) best = { file: page.file, score };
    }
    return best?.file ?? rel(htmlFile);
  }

  type SourceSnapshot = { sha256: string; texts: string[] };
  type CurrentSource = SourceSnapshot & { text: string };
  type RouteReuse = { route: string; html: string; source: string; edgeCount: number };
  type SourceState = {
    version: 1;
    build: Record<string, string>;
    files: Record<string, SourceSnapshot>;
    reuse?: { clean: boolean; routes: RouteReuse[] };
  };
  type TextPatch = {
    file: string;
    before: string;
    after: string;
    routes: string[] | null;
  };
  type ReconciliationGap = {
    file: string;
    routes: string[] | null;
    reason: string;
  };

  function readSourceState(file: string | undefined): SourceState | undefined {
    if (!file || !existsSync(file)) return undefined;
    try {
      const parsed = JSON.parse(readFileSync(file, "utf8")) as SourceState;
      if (
        parsed?.version !== 1 ||
        typeof parsed.build !== "object" ||
        typeof parsed.files !== "object"
      )
        return undefined;
      if (parsed.reuse && !Array.isArray(parsed.reuse.routes)) delete parsed.reuse;
      return parsed;
    } catch {
      return undefined;
    }
  }
  function scanAstroSources(): Record<string, CurrentSource> {
    const src = join(root, "src");
    const out: Record<string, CurrentSource> = {};
    if (!statSync(src, { throwIfNoEntry: false })?.isDirectory()) return out;
    for (const file of walkFiles(src, (name) => /\.(astro|md|mdx)$/i.test(name))) {
      const bytes = readFileSync(file);
      const text = bytes.toString("utf8");
      out[rel(file)] = {
        sha256: createHash("sha256").update(bytes).digest("hex"),
        text,
        texts: templateStaticTexts(text),
      };
    }
    return out;
  }
  function snapshotSources(files: Record<string, CurrentSource>): Record<string, SourceSnapshot> {
    return Object.fromEntries(
      Object.entries(files).map(([path, file]) => [
        path,
        { sha256: file.sha256, texts: file.texts },
      ]),
    );
  }
  function sameStringRecord(a: Record<string, string>, b: Record<string, string>): boolean {
    const aKeys = Object.keys(a).sort();
    const bKeys = Object.keys(b).sort();
    return (
      aKeys.length === bKeys.length &&
      aKeys.every((key, index) => key === bKeys[index] && a[key] === b[key])
    );
  }
  function frontmatterEnd(source: string): number {
    if (!source.startsWith("---")) return 0;
    const marks = [...source.matchAll(/^---[ \t]*$/gm)];
    if (marks.length < 2 || marks[0].index !== 0) return 0;
    let end = marks[1].index! + marks[1][0].length;
    if (source.startsWith("\r\n", end)) end += 2;
    else if (source.startsWith("\n", end)) end += 1;
    return end;
  }
  function scanQuotedEnd(source: string, start: number, quote: string): number {
    for (let index = start + 1; index < source.length; index += 1) {
      if (source[index] === "\\") index += 1;
      else if (source[index] === quote) return index;
    }
    return source.length - 1;
  }
  function scanTagEnd(source: string, start: number): number {
    let braceDepth = 0;
    for (let index = start + 1; index < source.length; index += 1) {
      const char = source[index];
      if (char === '"' || char === "'" || char === "`") {
        index = scanQuotedEnd(source, index, char);
        continue;
      }
      if (char === "{") braceDepth += 1;
      else if (char === "}") braceDepth = Math.max(0, braceDepth - 1);
      else if (char === ">" && braceDepth === 0) return index;
    }
    return source.length - 1;
  }
  function scanExpressionEnd(source: string, start: number): number {
    let depth = 0;
    for (let index = start; index < source.length; index += 1) {
      const char = source[index];
      if (char === '"' || char === "'" || char === "`") {
        index = scanQuotedEnd(source, index, char);
        continue;
      }
      if (char === "{") depth += 1;
      else if (char === "}") {
        depth -= 1;
        if (depth === 0) return index;
      }
    }
    return source.length - 1;
  }
  function tagAttributeTexts(tagSource: string): string[] {
    if (/^<\s*\//.test(tagSource) || /^<\s*!/.test(tagSource)) return [];
    const out: string[] = [];
    const pattern = /[^\s=/>]+\s*=\s*(?:"([^"]*)"|'([^']*)')/g;
    for (let match; (match = pattern.exec(tagSource));) {
      const value = normalizeTemplateText(match[1] ?? match[2] ?? "");
      if (value) out.push(value);
    }
    return out;
  }
  function templateTextNodes(source: string): { text: string; start: number; end: number }[] {
    const nodes: { text: string; start: number; end: number }[] = [];
    let pos = frontmatterEnd(source);
    let textStart = pos;
    const flush = (end: number) => {
      if (end > textStart)
        nodes.push({ text: source.slice(textStart, end), start: textStart, end });
    };
    while (pos < source.length) {
      if (source.startsWith("<!--", pos)) {
        flush(pos);
        const end = source.indexOf("-->", pos + 4);
        pos = end < 0 ? source.length : end + 3;
        textStart = pos;
        continue;
      }
      if (source[pos] === "<") {
        flush(pos);
        pos = scanTagEnd(source, pos) + 1;
        textStart = pos;
        continue;
      }
      if (source[pos] === "{") {
        flush(pos);
        pos = scanExpressionEnd(source, pos) + 1;
        textStart = pos;
        continue;
      }
      pos += 1;
    }
    flush(source.length);
    return nodes;
  }
  function templateStaticTexts(source: string): string[] {
    const texts = templateTextNodes(source)
      .map((node) => normalizeTemplateText(node.text))
      .filter(Boolean);
    const attrs: string[] = [];
    let pos = frontmatterEnd(source);
    while (pos < source.length) {
      if (source.startsWith("<!--", pos)) {
        const end = source.indexOf("-->", pos + 4);
        pos = end < 0 ? source.length : end + 3;
        continue;
      }
      const open = source.indexOf("<", pos);
      if (open < 0) break;
      const end = scanTagEnd(source, open);
      attrs.push(...tagAttributeTexts(source.slice(open, end + 1)));
      pos = end + 1;
    }
    return [...texts, ...attrs];
  }
  function normalizeTemplateText(text: string): string {
    return decodeEntities(text).replace(/\s+/g, " ").trim();
  }
  function pagePatternFromRel(relativeFile: string): string {
    const noExt = relativeFile.replace(/\.(astro|md|mdx|ts|js)$/i, "");
    const inPages = noExt.replace(/^src\/pages\/?/, "");
    const parts = inPages.split("/").filter(Boolean);
    if (parts.at(-1) === "index") parts.pop();
    return "/" + parts.join("/");
  }
  function affectedRoutesForSource(file: string, allRoutes: string[]): string[] | null {
    if (!file.startsWith("src/pages/")) return null;
    const pattern = pagePatternFromRel(file);
    if (!pattern.includes("[")) return [pattern === "/" ? "/" : pattern.replace(/\/+$/g, "")];
    const matched = allRoutes.filter((route) => dynamicScore(pattern, route) !== undefined);
    return matched.length ? matched : allRoutes;
  }
  function escapeHtmlText(text: string): string {
    return text
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&#x27;");
  }
  function countOccurrences(text: string, needle: string): number {
    if (!needle) return 0;
    return text.split(needle).length - 1;
  }
  function replaceOnce(text: string, needle: string, value: string): string {
    const index = text.indexOf(needle);
    return index < 0 ? text : text.slice(0, index) + value + text.slice(index + needle.length);
  }
  function staticTextPatch(
    file: string,
    baseline: SourceSnapshot,
    current: CurrentSource,
    allRoutes: string[],
  ): TextPatch | ReconciliationGap | undefined {
    if (baseline.sha256 === current.sha256) return undefined;
    const routes = affectedRoutesForSource(file, allRoutes);
    if (!file.endsWith(".astro")) {
      return {
        file,
        routes,
        reason:
          "Markdown content invalidation requires exact static text correlation and is not yet exact for this edit",
      };
    }
    if (baseline.texts.length !== current.texts.length) {
      return {
        file,
        routes,
        reason: "the edit changes the static Astro template text structure",
      };
    }
    const changed = baseline.texts.flatMap((text, index) =>
      text === current.texts[index] ? [] : [index],
    );
    if (changed.length === 0) {
      return {
        file,
        routes,
        reason:
          "the edit changes frontmatter, expressions or attributes rather than static template text",
      };
    }
    if (changed.length !== 1) {
      return {
        file,
        routes,
        reason: "the edit changes multiple static Astro template text nodes",
      };
    }
    const index = changed[0];
    const before = baseline.texts[index];
    const after = current.texts[index];
    if (!before || before === after) return undefined;
    return { file, before, after, routes };
  }

  const routeSet = new Set<string>();
  const pageRows = htmlFiles
    .map((file) => ({ file, route: htmlRoute(file) }))
    .filter((row): row is { file: string; route: string } => Boolean(row.route))
    .sort((a, b) => cmp(a.route, b.route));
  for (const row of pageRows) routeSet.add(row.route);

  const allRoutes = [...routeSet].sort();
  const buildFingerprint = Object.fromEntries(htmlFiles.map((file) => [rel(file), sha(file)]));
  const priorState =
    stateInput && typeof stateInput === "object"
      ? (stateInput as SourceState)
      : readSourceState(typeof stateInput === "string" ? stateInput : undefined);
  let scannedSources: Record<string, CurrentSource> | undefined;
  const fastResult = options.reuse ? tryFastReuse() : undefined;
  if (fastResult) return fastResult;
  const currentSources = scannedSources ?? scanAstroSources();
  const baselineSources =
    priorState && sameStringRecord(priorState.build, buildFingerprint)
      ? priorState.files
      : snapshotSources(currentSources);
  const sourceState: SourceState = { version: 1, build: buildFingerprint, files: baselineSources };
  const textPatches: TextPatch[] = [];
  const reconciliationGaps: ReconciliationGap[] = [];
  for (const [file, current] of Object.entries(currentSources)) {
    const baseline = baselineSources[file];
    if (!baseline) {
      if (file.startsWith("src/pages/")) {
        reconciliationGaps.push({
          file,
          routes: affectedRoutesForSource(file, allRoutes),
          reason: "the Astro source was added after the static build baseline",
        });
      }
      continue;
    }
    const patch = staticTextPatch(file, baseline, current, allRoutes);
    if (!patch) continue;
    if ("before" in patch) textPatches.push(patch);
    else reconciliationGaps.push(patch);
  }
  for (const file of Object.keys(baselineSources)) {
    if (!currentSources[file] && file.startsWith("src/pages/")) {
      reconciliationGaps.push({
        file,
        routes: affectedRoutesForSource(file, allRoutes),
        reason: "the Astro page source was removed after the static build baseline",
      });
    }
  }
  const patchedHtml = new Map<string, string>();
  const staleRoutes = new Set<string>();
  for (const row of pageRows) {
    let htmlText = readFileSync(row.file, "utf8");
    for (const patch of textPatches) {
      if (patch.routes && !patch.routes.includes(row.route)) continue;
      const variants = [...new Set([patch.before, escapeHtmlText(patch.before)])];
      let chosen: string | undefined;
      let count = 0;
      for (const variant of variants) {
        const variantCount = countOccurrences(htmlText, variant);
        if (variantCount > count) {
          chosen = variant;
          count = variantCount;
        }
      }
      if (chosen && count === 1) {
        htmlText = replaceOnce(htmlText, chosen, escapeHtmlText(patch.after));
      } else {
        staleRoutes.add(row.route);
        reconciliationGaps.push({
          file: patch.file,
          routes: [row.route],
          reason:
            count === 0
              ? "the baseline rendered text was not present in the unchanged static build output"
              : "the baseline rendered text is ambiguous in the unchanged static build output",
        });
      }
    }
    patchedHtml.set(rel(row.file), htmlText);
  }
  for (const gap of reconciliationGaps) {
    for (const route of gap.routes ?? allRoutes) staleRoutes.add(route);
  }

  const files = new Map<
    string,
    { path: string; language: string; sha256: string; imports: string[] }
  >();
  const noteFile = (path: string) => {
    if (files.has(path)) return;
    const ext = path.split(".").pop()?.toLowerCase() ?? "";
    files.set(path, {
      path,
      language: ext === "html" || ext === "md" || ext === "mdx" ? "html" : "typescript",
      sha256: sha(join(root, path)),
      imports: [],
    });
  };

  const components: unknown[] = [];
  const screens: unknown[] = [];
  const edges: unknown[] = [];
  const routes: unknown[] = [];
  let edgeSeq = 0;
  function visibleBodyChildren(nodes: HtmlNode[]): HtmlNode[] {
    const findBody = (items: HtmlNode[]): Extract<HtmlNode, { type: "element" }> | undefined => {
      for (const node of items) {
        if (node.type !== "element") continue;
        if (node.tag === "body") return node;
        const nested = findBody(node.children);
        if (nested) return nested;
      }
      return undefined;
    };
    const body = findBody(nodes);
    if (body) return body.children;
    const out: HtmlNode[] = [];
    const collect = (items: HtmlNode[]) => {
      for (const node of items) {
        if (node.type !== "element") {
          out.push(node);
          continue;
        }
        if (node.tag === "html") collect(node.children);
        else if (!invisibleTags.has(node.tag)) out.push(node);
      }
    };
    collect(nodes);
    return out;
  }
  function convertChildren(
    nodes: HtmlNode[],
    component: string,
    htmlRel: string,
    htmlText: string,
    links: { node: string; href: string; loc: unknown }[],
    prefix: string,
  ) {
    const out: unknown[] = [];
    let seq = 0;
    const convert = (node: HtmlNode, path: string): unknown | undefined => {
      if (node.type === "text") {
        return {
          id: path,
          kind: "text",
          parts: [{ kind: "literal", value: node.text }],
          location: location(htmlRel, htmlText, node.start, node.end),
        };
      }
      if (invisibleTags.has(node.tag)) return undefined;
      const props: Record<string, unknown> = {};
      for (const [key, value] of Object.entries(node.attrs)) {
        props[key] = { kind: "literal", value };
      }
      const children: unknown[] = [];
      let index = 0;
      for (const child of node.children) {
        const converted = convert(child, `${path}.${index++}`);
        if (converted) children.push(converted);
      }
      const loc = location(htmlRel, htmlText, node.start, node.end);
      if (node.tag === "a" && typeof node.attrs.href === "string") {
        links.push({ node: path, href: node.attrs.href, loc });
      }
      return {
        id: path,
        kind: "element",
        tag: node.tag,
        ...(Object.keys(props).length ? { props } : {}),
        ...(children.length ? { children } : {}),
        location: loc,
      };
    };
    for (const node of nodes) {
      const converted = convert(node, `${prefix}.${seq++}`);
      if (converted) out.push(converted);
    }
    return out;
  }

  function modelPaths(rows: RouteReuse[]): string[] {
    return [...new Set(rows.flatMap((row) => [row.html, row.source]))].sort(cmp);
  }
  function readCurrentSource(file: string): CurrentSource | undefined {
    const absolute = join(root, file);
    if (!statSync(absolute, { throwIfNoEntry: false })?.isFile()) return undefined;
    const bytes = readFileSync(absolute);
    const text = bytes.toString("utf8");
    return {
      sha256: createHash("sha256").update(bytes).digest("hex"),
      text,
      texts: templateStaticTexts(text),
    };
  }
  function fileLanguage(path: string): string {
    const ext = path.split(".").pop()?.toLowerCase() ?? "";
    return ext === "html" || ext === "md" || ext === "mdx" ? "html" : "typescript";
  }
  function applyUniqueText(htmlText: string, patch: TextPatch): string | undefined {
    const variants = [...new Set([patch.before, escapeHtmlText(patch.before)])];
    let chosen: string | undefined;
    let count = 0;
    for (const variant of variants) {
      const variantCount = countOccurrences(htmlText, variant);
      if (variantCount > count) {
        chosen = variant;
        count = variantCount;
      }
    }
    if (!chosen || count !== 1) return undefined;
    return replaceOnce(htmlText, chosen, escapeHtmlText(patch.after));
  }
  function classifyReuse():
    | { mode: "full" }
    | { mode: "empty" }
    | { mode: "page"; file: string; current: CurrentSource } {
    if (options.changed) {
      const modelChanges = options.changed.filter((file) => /\.(astro|md|mdx)$/i.test(file));
      if (modelChanges.length > 1) return { mode: "full" };
      if (modelChanges.length === 0) return { mode: "empty" };
      const file = modelChanges[0];
      if (!file.startsWith("src/pages/") || !file.endsWith(".astro") || file.includes("[")) {
        return { mode: "full" };
      }
      const baseline = priorState?.files[file];
      if (!baseline) return { mode: "full" };
      const current = readCurrentSource(file);
      if (!current) return { mode: "full" };
      if (current.sha256 === baseline.sha256) return { mode: "empty" };
      return { mode: "page", file, current };
    }
    const sources = scanAstroSources();
    scannedSources = sources;
    const dirty: string[] = [];
    for (const [file, current] of Object.entries(sources)) {
      const baseline = priorState?.files[file];
      if (!baseline || baseline.sha256 !== current.sha256) dirty.push(file);
    }
    for (const file of Object.keys(priorState?.files ?? {})) {
      if (!sources[file]) dirty.push(file);
    }
    if (dirty.length === 0) return { mode: "empty" };
    if (dirty.length !== 1) return { mode: "full" };
    const file = dirty[0];
    const current = sources[file];
    if (
      !file.startsWith("src/pages/") ||
      !file.endsWith(".astro") ||
      file.includes("[") ||
      !current ||
      !priorState?.files[file]
    ) {
      return { mode: "full" };
    }
    return { mode: "page", file, current };
  }
  function tryFastReuse(): Record<string, unknown> | undefined {
    if (!priorState || !sameStringRecord(priorState.build, buildFingerprint)) return undefined;
    const reuse = priorState.reuse;
    if (!reuse?.clean || reuse.routes.length !== pageRows.length) return undefined;
    for (let index = 0; index < pageRows.length; index += 1) {
      const row = pageRows[index];
      const kept = reuse.routes[index];
      if (
        !kept ||
        kept.route !== row.route ||
        kept.html !== rel(row.file) ||
        kept.source !== sourceFor(row.route, row.file) ||
        !Number.isInteger(kept.edgeCount) ||
        kept.edgeCount < 0
      ) {
        return undefined;
      }
    }
    const decision = classifyReuse();
    if (decision.mode === "full") return undefined;
    if (decision.mode === "empty") {
      return {
        mode: "incremental",
        empty: true,
        parsedFiles: [],
        reusedFiles: modelPaths(reuse.routes),
        sourceState: priorState,
      };
    }
    const baseline = priorState.files[decision.file];
    const patch = staticTextPatch(decision.file, baseline, decision.current, allRoutes);
    if (!patch || !("before" in patch) || !patch.routes || patch.routes.length !== 1)
      return undefined;
    const route = patch.routes[0];
    const kept = reuse.routes.find((item) => item.route === route);
    const row = pageRows.find((item) => item.route === route);
    if (!kept || !row || kept.source !== decision.file || kept.html !== rel(row.file))
      return undefined;
    const htmlBytes = readFileSync(row.file);
    const htmlSha = createHash("sha256").update(htmlBytes).digest("hex");
    if (priorState.build[kept.html] !== htmlSha) return undefined;
    const patched = applyUniqueText(htmlBytes.toString("utf8"), patch);
    if (patched === undefined) return undefined;
    let edgeStart = 0;
    for (const item of reuse.routes) {
      if (item.route === route) break;
      edgeStart += item.edgeCount;
    }
    const built = materializeRoute(row, patched, edgeStart, false);
    if (built.edgeCount !== kept.edgeCount || built.sourceRel !== kept.source) return undefined;
    const parsedFiles = [...new Set([built.htmlRel, built.sourceRel])].sort(cmp);
    return {
      mode: "incremental",
      empty: false,
      route,
      component: built.component,
      screen: built.screen,
      edges: built.edges,
      files: [
        {
          path: built.sourceRel,
          language: fileLanguage(built.sourceRel),
          sha256: built.sourceRel === built.htmlRel ? htmlSha : decision.current.sha256,
          imports: [],
        },
      ],
      parsedFiles,
      reusedFiles: modelPaths(reuse.routes).filter((path) => !new Set(parsedFiles).has(path)),
      sourceState: priorState,
    };
  }
  function materializeRoute(
    row: { file: string; route: string },
    htmlText: string,
    edgeStart: number,
    stale: boolean,
  ) {
    const htmlRel = rel(row.file);
    const sourceRel = sourceFor(row.route, row.file);
    const parsed = parseHtml(htmlText);
    const component = `astro:${row.route}`;
    const links: { node: string; href: string; loc: unknown }[] = [];
    const documentChildren = visibleBodyChildren(parsed);
    const pageLoc = { file: sourceRel, line: 1, column: 1, start: 0, end: 1 };
    const children = stale
      ? [
          {
            id: `${component}@stale`,
            kind: "element",
            tag: "main",
            children: [
              {
                id: `${component}@stale.0`,
                kind: "text",
                parts: [
                  {
                    kind: "literal",
                    value:
                      "Astro source changed; exact static invalidation is unavailable for this edit. The stale static-build content is intentionally hidden.",
                  },
                ],
                location: pageLoc,
              },
            ],
            location: pageLoc,
          },
        ]
      : convertChildren(documentChildren, component, htmlRel, htmlText, links, `${component}@0`);
    const targets: string[] = [];
    const routeEdges: unknown[] = [];
    let edgeCount = 0;
    for (const link of links) {
      const target = normalizeRoute(link.href);
      if (!target) continue;
      targets.push(target);
      edgeCount += 1;
      routeEdges.push({
        id: `edge:${edgeStart + edgeCount}`,
        from: link.node,
        kind: "link",
        to: routeSet.has(target)
          ? { kind: "screen", screen: `route:${target}` }
          : { kind: "route", route: target },
        origin: "syntax",
        location: link.loc,
      });
    }
    return {
      htmlRel,
      sourceRel,
      edges: routeEdges,
      edgeCount,
      component: {
        id: component,
        name: row.route === "/" ? "index" : row.route.split("/").filter(Boolean).at(-1),
        location: pageLoc,
        slots: [],
        root: {
          id: `${component}#root`,
          kind: "fragment",
          children,
          location: location(htmlRel, htmlText, 0, Math.min(1, htmlText.length)),
        },
      },
      screen: {
        id: `route:${row.route}`,
        name: row.route,
        route: row.route,
        component,
        origin: "syntax",
        location: pageLoc,
      },
      route: {
        route: row.route,
        html: htmlRel,
        source: sourceRel,
        links: [...new Set(targets)].sort(),
      },
    };
  }
  const edgeCounts: number[] = [];
  for (const row of pageRows) {
    const htmlRel = rel(row.file);
    const built = materializeRoute(
      row,
      patchedHtml.get(htmlRel) ?? readFileSync(row.file, "utf8"),
      edgeSeq,
      staleRoutes.has(row.route),
    );
    noteFile(built.htmlRel);
    noteFile(built.sourceRel);
    components.push(built.component);
    screens.push(built.screen);
    edges.push(...built.edges);
    routes.push(built.route);
    edgeCounts.push(built.edgeCount);
    edgeSeq += built.edgeCount;
  }

  components.sort((a, b) =>
    cmp(String((a as { id: string }).id), String((b as { id: string }).id)),
  );
  screens.sort((a, b) => cmp(String((a as { id: string }).id), String((b as { id: string }).id)));
  edges.sort((a, b) => cmp(String((a as { id: string }).id), String((b as { id: string }).id)));
  const model = {
    schemaVersion: 1,
    extractor: { name: "dui-astro-static", version: "0.2.0" },
    files: [...files.values()].sort((a, b) => cmp(a.path, b.path)),
    screens,
    components,
    edges,
    diagnostics: [
      {
        code: "astro-static-materialized-html",
        message:
          "Route content is read from the static build output and correlated with Astro page sources; dynamic client behavior, unsupported elements and utility styles remain placeholders or unresolved.",
      },
      ...reconciliationGaps.slice(0, 20).map((gap) => ({
        code: "astro-source-invalidation-unresolved",
        message: `${gap.file}: ${gap.reason}`,
      })),
    ],
  };
  sourceState.reuse = {
    clean: reconciliationGaps.length === 0 && staleRoutes.size === 0,
    routes: (routes as { route: string; html: string; source: string }[]).map((route, index) => ({
      route: route.route,
      html: route.html,
      source: route.source,
      edgeCount: edgeCounts[index] ?? 0,
    })),
  };
  return {
    mode: "full",
    model,
    routes,
    sourceState,
    parsedFiles: [...files.keys()].sort(cmp),
    reusedFiles: [],
  };
}

function emit(value: unknown) {
  writeSync(1, `${JSON.stringify(value)}\n`);
}

if (process.argv[2] === "--worker") {
  const lines = createInterface({ input: process.stdin });
  lines.on("line", (line) => {
    if (!line.trim()) return;
    try {
      const request = JSON.parse(line) as {
        project?: string;
        state?: { version: 1 };
        reuse?: boolean;
        changed?: string[];
      };
      if (!request.project) throw Error("astro worker request is missing project");
      emit(
        extractProject(request.project, request.state, {
          reuse: Boolean(request.reuse),
          changed: Array.isArray(request.changed) ? request.changed : undefined,
        }),
      );
    } catch (error) {
      emit({ mode: "error", error: error instanceof Error ? error.message : String(error) });
    }
  });
} else {
  const args = process.argv.slice(2);
  let reuse = false;
  let changed: string[] | undefined;
  const positional: string[] = [];
  for (let index = 0; index < args.length; index += 1) {
    const arg = args[index];
    if (arg === "--reuse") {
      reuse = true;
    } else if (arg === "--changed" || arg.startsWith("--changed=")) {
      const inline = arg.startsWith("--changed=") ? arg.slice("--changed=".length) : undefined;
      const value =
        inline ?? (args[index + 1] && !args[index + 1].startsWith("--") ? args[++index] : "");
      changed = value ? value.split(",").filter(Boolean) : [];
    } else {
      positional.push(arg);
    }
  }
  if (!positional[0]) {
    throw Error("usage: astro-model PROJECT [SOURCE-STATE] [--reuse] [--changed paths]");
  }
  emit(extractProject(positional[0], positional[1], { reuse, changed }));
}
