// Extract schema-v1 route content models from an Astro static build and correlate them
// with the project's file-based page sources. No application code, server or browser runs.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative, sep } from "node:path";

function cmp(a: string, b: string) { return a < b ? -1 : a > b ? 1 : 0; }
const [rootArg] = process.argv.slice(2);
if (!rootArg) throw Error("usage: astro-model PROJECT");
const root = rootArg;
const dist = join(root, "dist");
if (!statSync(dist, { throwIfNoEntry: false })?.isDirectory()) {
  throw Error("Astro static build is missing: dist/ (run the project's build first)");
}

type HtmlNode =
  | { type: "text"; text: string; start: number; end: number }
  | {
      type: "element";
      tag: string;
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
  nbsp: " ",
};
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
function parseAttrs(raw: string): Record<string, string | boolean> {
  const attrs: Record<string, string | boolean> = {};
  const pattern = /([^\s=\/>]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?/g;
  for (let match; (match = pattern.exec(raw)); ) {
    const value = match[2] ?? match[3] ?? match[4];
    attrs[match[1].toLowerCase()] = value === undefined ? true : decodeEntities(value);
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
      const text = decodeEntities(html.slice(pos, end)).replace(/\s+/g, " ");
      if (text.trim()) append({ type: "text", text: text.trim(), start: pos, end });
      pos = end;
      continue;
    }
    const close = /^<\/\s*([a-zA-Z][^\s>]*)\s*>/.exec(html.slice(pos));
    if (close) {
      const tag = close[1].toLowerCase();
      const end = pos + close[0].length;
      for (let i = stack.length - 1; i >= 0; i -= 1) {
        if (stack[i].tag === tag) {
          stack[i].node.end = end;
          stack.length = i;
          break;
        }
      }
      pos = end;
      continue;
    }
    const open = /^<\s*([a-zA-Z][^\s\/>]*)((?:"[^"]*"|'[^']*'|[^\s'">=]+|=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)|\s)*?)(\/?)>/.exec(
      html.slice(pos),
    );
    if (!open) {
      pos += 1;
      continue;
    }
    const tag = open[1].toLowerCase();
    const start = pos;
    const selfClose = open[3] === "/" || voidTags.has(tag);
    pos += open[0].length;
    const node: Extract<HtmlNode, { type: "element" }> = {
      type: "element",
      tag,
      attrs: parseAttrs(open[2] ?? ""),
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
      cmp(a.name,b.name),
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
function lineCol(text: string, start: number): { line: number; column: number } {
  const before = text.slice(0, start);
  const lines = before.split(/\r?\n/);
  return { line: lines.length, column: [...lines[lines.length - 1]].length + 1 };
}
function location(file: string, text: string, start: number, end: number) {
  const at = lineCol(text, start);
  return { file, line: at.line, column: at.column, start, end: Math.max(end, start + 1) };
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

const htmlFiles = walkFiles(dist, (name) => name.endsWith(".html"));
const pagesDir = join(root, "src/pages");
const pageFiles = statSync(pagesDir, { throwIfNoEntry: false })?.isDirectory()
  ? walkFiles(pagesDir, (name) => /\.(astro|md|mdx)$/i.test(name))
  : [];
const direct = new Map<string, string>();
const dynamicPages: { file: string; pattern: string }[] = [];
for (const file of pageFiles) {
  const relativeFile = rel(file);
  for (const route of directPageRoutes(file)) if (!direct.has(route)) direct.set(route, relativeFile);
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

const visualProps = new Set([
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
]);
const routeSet = new Set<string>();
const pageRows = htmlFiles
  .map((file) => ({ file, route: htmlRoute(file) }))
  .filter((row): row is { file: string; route: string } => Boolean(row.route))
  .sort((a, b) => cmp(a.route,b.route));
for (const row of pageRows) routeSet.add(row.route);

const files = new Map<string, { path: string; language: string; sha256: string; imports: string[] }>();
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
function convertChildren(nodes: HtmlNode[], component: string, htmlRel: string, htmlText: string, links: { node: string; href: string; loc: unknown }[], prefix: string) {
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
    if (invisibleTags.has(node.tag) || node.tag === "svg") return undefined;
    const props: Record<string, unknown> = {};
    for (const [key, value] of Object.entries(node.attrs)) {
      if (!visualProps.has(key)) continue;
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

for (const row of pageRows) {
  const htmlRel = rel(row.file);
  const sourceRel = sourceFor(row.route, row.file);
  noteFile(htmlRel);
  noteFile(sourceRel);
  const htmlText = readFileSync(row.file, "utf8");
  const parsed = parseHtml(htmlText);
  const body = parsed.find(
    (node): node is Extract<HtmlNode, { type: "element" }> => node.type === "element" && node.tag === "body",
  );
  const component = `astro:${row.route}`;
  const links: { node: string; href: string; loc: unknown }[] = [];
  const children = convertChildren(body?.children ?? parsed, component, htmlRel, htmlText, links, `${component}@0`);
  const pageLoc = { file: sourceRel, line: 1, column: 1, start: 0, end: 1 };
  components.push({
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
  });
  screens.push({
    id: component,
    name: row.route,
    route: row.route,
    component,
    origin: "syntax",
    location: pageLoc,
  });
  const targets: string[] = [];
  for (const link of links) {
    const target = normalizeRoute(link.href);
    if (!target) continue;
    targets.push(target);
    edges.push({
      id: `edge:${++edgeSeq}`,
      from: link.node,
      kind: "link",
      to: routeSet.has(target) ? { kind: "screen", screen: `astro:${target}` } : { kind: "route", route: target },
      origin: "syntax",
      location: link.loc,
    });
  }
  routes.push({ route: row.route, html: htmlRel, source: sourceRel, links: [...new Set(targets)].sort() });
}

components.sort((a, b) => cmp(String((a as { id: string }).id),String((b as { id: string }).id)));
screens.sort((a, b) => cmp(String((a as { id: string }).id),String((b as { id: string }).id)));
edges.sort((a, b) => cmp(String((a as { id: string }).id),String((b as { id: string }).id)));
const model = {
  schemaVersion: 1,
  extractor: { name: "dui-astro-static", version: "0.2.0" },
  files: [...files.values()].sort((a, b) => cmp(a.path,b.path)),
  screens,
  components,
  edges,
  diagnostics: [
    {
      code: "astro-static-materialized-html",
      message:
        "Route content is read from the static build output and correlated with Astro page sources; dynamic client behavior, unsupported elements and utility styles remain placeholders or unresolved.",
    },
  ],
};
console.log(JSON.stringify({ model, routes }));
