// Extract provable declarative navigation links and explicitly unresolved dynamic or
// script-only navigation declarations from framework route component sources.
import { existsSync, statSync } from "node:fs";
import { dirname, relative, resolve } from "node:path";

export interface SourceLocation {
  file: string;
  line: number;
  column: number;
  start: number;
  end: number;
}

export type EdgeTarget =
  | { kind: "screen"; screen: string }
  | { kind: "route"; route: string }
  | { kind: "opaque"; expr: { kind: "opaque"; text: string } };

export interface ModelEdge {
  id: string;
  from: string;
  kind: "link" | "navigate";
  to: EdgeTarget;
  origin: "syntax";
  location: SourceLocation;
}

export interface RedirectEntry {
  from: string;
  to: { kind: "route"; route: string } | { kind: "unresolved"; reason: string };
}

export interface NavigationContext {
  appRoot: string;
  screenByRoute: Map<string, string>;
  redirectByFrom: Map<string, RedirectEntry>;
  registerFile: (path: string, language: string) => string | undefined;
  readText: (path: string) => string;
}

interface ParsedAttr {
  name: string;
  start: number;
  end: number;
  kind: "quoted" | "unquoted" | "braced" | "shorthand" | "spread" | "boolean";
  value: string;
  raw: string;
}

interface ParsedTag {
  name: string;
  attrs: ParsedAttr[];
  start: number;
  end: number;
}

interface ScriptBlock {
  body: string;
  start: number;
}

interface RawNavigation {
  kind: "link" | "navigate";
  target: EdgeTarget;
  file: string;
  text: string;
  start: number;
  end: number;
}

export function normalizeRoutePath(raw: string): string {
  let out = raw.startsWith("/") ? raw : `/${raw}`;
  while (out.includes("//")) out = out.replaceAll("//", "/");
  while (out.length > 1 && out.endsWith("/")) out = out.slice(0, -1);
  return out || "/";
}

export function sourceLocation(
  file: string,
  text: string,
  startChar = 0,
  endChar = startChar,
): SourceLocation {
  const start = Math.max(0, Math.min(startChar, text.length));
  const end = Math.max(start, Math.min(endChar, text.length));
  const before = text.slice(0, start);
  const lines = before.split(/\r?\n/);
  const lastLine = lines.at(-1) ?? "";
  return {
    file,
    line: lines.length,
    column: [...lastLine].length + 1,
    start: Buffer.byteLength(before, "utf8"),
    end: Buffer.byteLength(text.slice(0, end), "utf8"),
  };
}

function opaqueTarget(text: string): EdgeTarget {
  const compact = text.trim().replace(/\s+/g, " ");
  return { kind: "opaque", expr: { kind: "opaque", text: compact || "dynamic navigation" } };
}

function resolveRedirectScreen(
  route: string,
  redirectByFrom: Map<string, RedirectEntry>,
  screenByRoute: Map<string, string>,
): string | undefined {
  let current = normalizeRoutePath(route);
  const visited = new Set<string>([current]);
  for (;;) {
    const edge = redirectByFrom.get(current);
    if (!edge || edge.to.kind !== "route") return undefined;
    const next = normalizeRoutePath(edge.to.route);
    if (visited.has(next)) return undefined;
    visited.add(next);
    const screen = screenByRoute.get(next);
    if (screen) return screen;
    if (!redirectByFrom.has(next)) return undefined;
    current = next;
  }
}

function resolveInternalRoute(
  rawPath: string,
  ctx: Pick<NavigationContext, "screenByRoute" | "redirectByFrom">,
): EdgeTarget {
  if (/[?#]/.test(rawPath)) {
    const exact = ctx.screenByRoute.get(rawPath);
    if (exact) return { kind: "screen", screen: exact };
    return { kind: "route", route: rawPath };
  }
  const normalized = normalizeRoutePath(rawPath);
  const direct = ctx.screenByRoute.get(normalized);
  if (direct) return { kind: "screen", screen: direct };
  const redirected = resolveRedirectScreen(normalized, ctx.redirectByFrom, ctx.screenByRoute);
  if (redirected) return { kind: "screen", screen: redirected };
  return { kind: "route", route: normalized };
}

function classifyStaticHref(
  value: string,
  rawAttr: string,
  ctx: Pick<NavigationContext, "screenByRoute" | "redirectByFrom">,
): EdgeTarget | undefined {
  const trimmed = value.trim();
  if (!trimmed || trimmed.startsWith("#")) return undefined;
  if (/^javascript:/i.test(trimmed)) return opaqueTarget(rawAttr);
  if (/^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(trimmed) || trimmed.startsWith("//")) return undefined;
  if (!trimmed.startsWith("/")) return opaqueTarget(rawAttr);
  return resolveInternalRoute(trimmed, ctx);
}

function decodeSimpleStringLiteral(expr: string): string | undefined {
  const trimmed = expr.trim();
  if (trimmed.length < 2) return undefined;
  const quote = trimmed[0];
  if (quote !== "'" && quote !== '"' && quote !== "`") return undefined;
  if (trimmed.at(-1) !== quote) return undefined;
  let out = "";
  for (let i = 1; i < trimmed.length - 1; i += 1) {
    const ch = trimmed[i]!;
    if (quote === "`" && ch === "$" && trimmed[i + 1] === "{") return undefined;
    if (ch === "\\") {
      if (i + 1 >= trimmed.length - 1) return undefined;
      const next = trimmed[i + 1]!;
      if (next === "n") out += "\n";
      else if (next === "r") out += "\r";
      else if (next === "t") out += "\t";
      else out += next;
      i += 1;
      continue;
    }
    if (ch === quote) return undefined;
    out += ch;
  }
  return out;
}

function parseStaticRouterLinkExpression(expr: string): string | undefined {
  const direct = decodeSimpleStringLiteral(expr);
  if (direct !== undefined) return direct;
  const trimmed = expr.trim();
  if (!trimmed.startsWith("[") || !trimmed.endsWith("]")) return undefined;
  const inner = trimmed.slice(1, -1).trim();
  if (!inner) return undefined;
  const items: string[] = [];
  let i = 0;
  while (i < inner.length) {
    while (i < inner.length && /[\s,]/.test(inner[i]!)) i += 1;
    if (i >= inner.length) break;
    const quote = inner[i];
    if (quote !== "'" && quote !== '"') return undefined;
    let j = i + 1;
    while (j < inner.length) {
      if (inner[j] === "\\") {
        j += 2;
        continue;
      }
      if (inner[j] === quote) break;
      j += 1;
    }
    if (j >= inner.length || inner[j] !== quote) return undefined;
    const decoded = decodeSimpleStringLiteral(inner.slice(i, j + 1));
    if (decoded === undefined) return undefined;
    items.push(decoded);
    i = j + 1;
    while (i < inner.length && /\s/.test(inner[i]!)) i += 1;
    if (i < inner.length && inner[i] !== ",") return undefined;
    if (inner[i] === ",") i += 1;
  }
  if (!items.length) return undefined;
  if (!items[0]!.startsWith("/")) return undefined;
  const joined = items
    .map((segment, index) => {
      if (index === 0) return segment.replace(/\/+$/, "") || "/";
      return segment.replace(/^\/+|\/+$/g, "");
    })
    .filter((segment, index) => index === 0 || segment.length > 0);
  if (joined.length === 1) return joined[0];
  return `${joined[0] === "/" ? "" : joined[0]}/${joined.slice(1).join("/")}`;
}

function skipBalancedBrace(text: string, openIndex: number): number {
  let depth = 0;
  let i = openIndex;
  while (i < text.length) {
    const ch = text[i]!;
    if (ch === "'" || ch === '"' || ch === "`") {
      const quote = ch;
      i += 1;
      while (i < text.length) {
        if (text[i] === "\\") {
          i += 2;
          continue;
        }
        if (quote === "`" && text[i] === "$" && text[i + 1] === "{") {
          i = skipBalancedBrace(text, i + 1);
          continue;
        }
        if (text[i] === quote) {
          i += 1;
          break;
        }
        i += 1;
      }
      continue;
    }
    if (ch === "/" && text[i + 1] === "/") {
      const nl = text.indexOf("\n", i + 2);
      i = nl < 0 ? text.length : nl + 1;
      continue;
    }
    if (ch === "/" && text[i + 1] === "*") {
      const end = text.indexOf("*/", i + 2);
      i = end < 0 ? text.length : end + 2;
      continue;
    }
    if (ch === "{") depth += 1;
    else if (ch === "}") {
      depth -= 1;
      if (depth === 0) return i + 1;
    }
    i += 1;
  }
  return text.length;
}

function scanTemplate(
  text: string,
  allowSvelteBraces: boolean,
): { tags: ParsedTag[]; scripts: ScriptBlock[] } {
  const tags: ParsedTag[] = [];
  const scripts: ScriptBlock[] = [];
  let i = 0;
  while (i < text.length) {
    // Skip Svelte expressions and block delimiters, then resume in the block markup.
    if (allowSvelteBraces) {
      while (i < text.length && text[i] !== "<" && text[i] !== "{") i += 1;
      if (text[i] === "{") {
        i = skipBalancedBrace(text, i);
        continue;
      }
    }
    const lt = text.indexOf("<", i);
    if (lt < 0) break;
    if (text.startsWith("<!--", lt)) {
      const end = text.indexOf("-->", lt + 4);
      i = end < 0 ? text.length : end + 3;
      continue;
    }
    const nextChar = text[lt + 1];
    if (!nextChar || !/[A-Za-z]/.test(nextChar)) {
      i = lt + 1;
      continue;
    }
    let j = lt + 1;
    while (j < text.length && /[A-Za-z0-9:_-]/.test(text[j]!)) j += 1;
    const tagName = text.slice(lt + 1, j);
    const lowerTag = tagName.toLowerCase();
    const attrs: ParsedAttr[] = [];

    while (j < text.length) {
      while (j < text.length && /\s/.test(text[j]!)) j += 1;
      if (j >= text.length) break;
      if (text[j] === ">") {
        j += 1;
        break;
      }
      if (text[j] === "/" && text[j + 1] === ">") {
        j += 2;
        break;
      }
      if (allowSvelteBraces && text[j] === "{") {
        const attrStart = j;
        const after = skipBalancedBrace(text, j);
        const raw = text.slice(attrStart, after);
        const inner = raw.slice(1, -1).trim();
        if (/^[A-Za-z_$][\w$]*$/.test(inner)) {
          attrs.push({
            name: inner,
            start: attrStart,
            end: after,
            kind: "shorthand",
            value: inner,
            raw,
          });
        }
        if (inner.startsWith("...")) {
          attrs.push({ name: "", start: attrStart, end: after, kind: "spread", value: inner, raw });
        }
        j = after;
        continue;
      }
      const attrStart = j;
      while (j < text.length && !/[\s=/>]/.test(text[j]!)) j += 1;
      const attrName = text.slice(attrStart, j);
      if (!attrName) {
        j += 1;
        continue;
      }
      while (j < text.length && /\s/.test(text[j]!)) j += 1;
      if (text[j] !== "=") {
        attrs.push({
          name: attrName,
          start: attrStart,
          end: j,
          kind: "boolean",
          value: "",
          raw: text.slice(attrStart, j),
        });
        continue;
      }
      j += 1;
      while (j < text.length && /\s/.test(text[j]!)) j += 1;
      if (j >= text.length) break;
      const valueChar = text[j]!;
      if (valueChar === '"' || valueChar === "'") {
        const quote = valueChar;
        const valStart = j + 1;
        j += 1;
        while (j < text.length && text[j] !== quote) j += 1;
        const valEnd = j;
        if (j < text.length && text[j] === quote) j += 1;
        attrs.push({
          name: attrName,
          start: attrStart,
          end: j,
          kind: "quoted",
          value: text.slice(valStart, valEnd),
          raw: text.slice(attrStart, j),
        });
      } else if (allowSvelteBraces && valueChar === "{") {
        const after = skipBalancedBrace(text, j);
        attrs.push({
          name: attrName,
          start: attrStart,
          end: after,
          kind: "braced",
          value: text.slice(j + 1, after - 1).trim(),
          raw: text.slice(attrStart, after),
        });
        j = after;
      } else {
        const valStart = j;
        while (j < text.length && !/[\s>]/.test(text[j]!)) j += 1;
        attrs.push({
          name: attrName,
          start: attrStart,
          end: j,
          kind: "unquoted",
          value: text.slice(valStart, j),
          raw: text.slice(attrStart, j),
        });
      }
    }

    const tagEnd = j;
    if (
      (!allowSvelteBraces || tagName === lowerTag) &&
      /^(script|style|textarea|title|iframe|xmp|noembed|noframes)$/.test(lowerTag)
    ) {
      const closeRe = new RegExp(`</${lowerTag}\\s*>`, "ig");
      closeRe.lastIndex = tagEnd;
      const closeMatch = closeRe.exec(text);
      const bodyEnd = closeMatch ? closeMatch.index : text.length;
      if (lowerTag === "script") {
        scripts.push({ body: text.slice(tagEnd, bodyEnd), start: tagEnd });
      }
      i = closeMatch ? closeMatch.index + closeMatch[0].length : text.length;
      continue;
    }
    tags.push({ name: tagName, attrs, start: lt, end: tagEnd });
    i = tagEnd;
  }
  return { tags, scripts };
}

function maskCodeCommentsAndStrings(code: string): string {
  const out = code.split("");
  let i = 0;
  while (i < code.length) {
    const ch = code[i]!;
    if (ch === "/" && code[i + 1] === "/") {
      out[i] = " ";
      out[i + 1] = " ";
      i += 2;
      while (i < code.length && code[i] !== "\n") {
        out[i] = " ";
        i += 1;
      }
      continue;
    }
    if (ch === "/" && code[i + 1] === "*") {
      out[i] = " ";
      out[i + 1] = " ";
      i += 2;
      while (i < code.length && !(code[i] === "*" && code[i + 1] === "/")) {
        if (code[i] !== "\n") out[i] = " ";
        i += 1;
      }
      if (i + 1 < code.length) {
        out[i] = " ";
        out[i + 1] = " ";
        i += 2;
      }
      continue;
    }
    if (ch === "'" || ch === '"' || ch === "`") {
      const quote = ch;
      out[i] = " ";
      i += 1;
      while (i < code.length) {
        if (code[i] === "\\") {
          if (code[i] !== "\n") out[i] = " ";
          if (i + 1 < code.length && code[i + 1] !== "\n") out[i + 1] = " ";
          i += 2;
          continue;
        }
        if (code[i] === quote) {
          out[i] = " ";
          i += 1;
          break;
        }
        if (code[i] !== "\n") out[i] = " ";
        i += 1;
      }
      continue;
    }
    i += 1;
  }
  return out.join("");
}

function findCallEnd(code: string, openParenIndex: number): number {
  let depth = 0;
  let i = openParenIndex;
  while (i < code.length) {
    const ch = code[i]!;
    if (ch === "'" || ch === '"' || ch === "`") {
      const quote = ch;
      i += 1;
      while (i < code.length) {
        if (code[i] === "\\") {
          i += 2;
          continue;
        }
        if (code[i] === quote) {
          i += 1;
          break;
        }
        i += 1;
      }
      continue;
    }
    if (ch === "(") depth += 1;
    else if (ch === ")") {
      depth -= 1;
      if (depth === 0) return i + 1;
    }
    i += 1;
  }
  return openParenIndex + 1;
}

function scanScriptNavigationCalls(
  code: string,
  baseOffset: number,
  file: string,
  fullText: string,
  patterns: RegExp[],
): RawNavigation[] {
  const masked = maskCodeCommentsAndStrings(code);
  const found: Array<{ start: number; end: number }> = [];
  for (const pattern of patterns) {
    pattern.lastIndex = 0;
    for (;;) {
      const match = pattern.exec(masked);
      if (!match) break;
      const start = match.index;
      const matched = match[0];
      let end = start + matched.length;
      if (matched.endsWith("(")) {
        end = findCallEnd(code, end - 1);
      } else {
        const lineEnd = code.indexOf("\n", end);
        const semi = code.indexOf(";", end);
        if (semi >= 0 && (lineEnd < 0 || semi < lineEnd)) end = semi;
        else if (lineEnd >= 0) end = lineEnd;
        else end = code.length;
      }
      found.push({ start, end });
    }
  }
  found.sort((a, b) => a.start - b.start || a.end - b.end);
  const deduped: Array<{ start: number; end: number }> = [];
  for (const item of found) {
    const prev = deduped.at(-1);
    if (prev && item.start >= prev.start && item.start < prev.end) continue;
    deduped.push(item);
  }
  return deduped.map((item) => ({
    kind: "navigate",
    target: opaqueTarget(code.slice(item.start, item.end)),
    file,
    text: fullText,
    start: baseOffset + item.start,
    end: baseOffset + item.end,
  }));
}

function svelteNavigationImports(script: string): { locals: string[]; namespaces: string[] } {
  const locals: string[] = [];
  const namespaces: string[] = [];
  const namedRe = /import\s*\{([^}]+)\}\s*from\s*["']\$app\/navigation["']/g;
  for (;;) {
    const match = namedRe.exec(script);
    if (!match) break;
    for (const part of match[1]!.split(",")) {
      const cleaned = part.trim().replace(/^type\s+/, "");
      if (!cleaned) continue;
      const alias = cleaned.match(/^goto\s+as\s+([A-Za-z_$][\w$]*)$/);
      if (alias) locals.push(alias[1]!);
      else if (cleaned === "goto") locals.push("goto");
    }
  }
  const nsRe = /import\s*\*\s*as\s+([A-Za-z_$][\w$]*)\s+from\s*["']\$app\/navigation["']/g;
  for (;;) {
    const match = nsRe.exec(script);
    if (!match) break;
    namespaces.push(match[1]!);
  }
  return { locals, namespaces };
}

function escapeRegExp(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function standardLocationPatterns(): RegExp[] {
  return [
    /(?:\bwindow\s*\.\s*)?\blocation\s*\.\s*(?:assign|replace)\s*\(/g,
    /(?:\bwindow\s*\.\s*)?\blocation\s*\.\s*href\s*=(?!=)/g,
    /(?:\bwindow\s*\.\s*)?\bhistory\s*\.\s*(?:pushState|replaceState)\s*\(/g,
  ];
}

export function extractSvelteComponentNavigation(
  componentId: string,
  file: string,
  ctx: NavigationContext,
): ModelEdge[] {
  const text = ctx.readText(file);
  if (!text) return [];
  const { tags, scripts } = scanTemplate(text, true);
  const rawNavs: RawNavigation[] = [];

  for (const tag of tags) {
    if (tag.name !== "a" && tag.name !== "area") continue;
    const hrefAttr = tag.attrs.find((attr) => attr.name.toLowerCase() === "href");
    if (!hrefAttr) continue;
    let target: EdgeTarget | undefined;
    const override = tag.attrs.find((attr) => attr.kind === "spread" && attr.start >= hrefAttr.end);
    if (override) {
      target = opaqueTarget(text.slice(hrefAttr.start, override.end));
    } else if (hrefAttr.kind === "shorthand") {
      target = opaqueTarget(hrefAttr.raw);
    } else if (hrefAttr.kind === "braced") {
      const staticLiteral = decodeSimpleStringLiteral(hrefAttr.value);
      target =
        staticLiteral !== undefined
          ? classifyStaticHref(staticLiteral, hrefAttr.raw, ctx)
          : opaqueTarget(hrefAttr.raw);
    } else if (hrefAttr.kind === "quoted" || hrefAttr.kind === "unquoted") {
      if (hrefAttr.value.includes("{") && hrefAttr.value.includes("}")) {
        target = opaqueTarget(hrefAttr.raw);
      } else {
        target = classifyStaticHref(hrefAttr.value, hrefAttr.raw, ctx);
      }
    }
    if (target) {
      rawNavs.push({
        kind: "link",
        target,
        file,
        text,
        start: hrefAttr.start,
        end: override?.end ?? hrefAttr.end,
      });
    }
  }

  for (const script of scripts) {
    const { locals, namespaces } = svelteNavigationImports(script.body);
    const patterns: RegExp[] = [...standardLocationPatterns()];
    for (const local of locals) {
      patterns.push(new RegExp(`(?<!\\.)\\b${escapeRegExp(local)}\\s*\\(`, "g"));
    }
    for (const ns of namespaces) {
      patterns.push(new RegExp(`\\b${escapeRegExp(ns)}\\s*\\.\\s*goto\\s*\\(`, "g"));
    }
    rawNavs.push(...scanScriptNavigationCalls(script.body, script.start, file, text, patterns));
  }

  return materializeEdges(componentId, rawNavs);
}

interface AngularDecoratorTemplate {
  script?: ScriptBlock;
  templateUrl?: string;
  inlineTemplate?: { text: string; start: number };
}

function findAngularDecoratorTemplates(
  source: string,
  exportName?: string,
): AngularDecoratorTemplate {
  const masked = maskCodeCommentsAndStrings(source);
  const decoratorRe = /@Component\s*\(\s*\{/g;
  const requested = exportName ?? "default";
  const aliases = new Set<string>();
  for (const list of masked.matchAll(/\bexport\s*\{([^}]*)\}(?!\s*from\b)/g)) {
    for (const item of list[1]!.split(",")) {
      const binding = /^\s*([\w$]+)(?:\s+as\s+([\w$]+))?\s*$/.exec(item);
      if (binding && (binding[2] ?? binding[1]) === requested) aliases.add(binding[1]!);
    }
  }
  let chosen: { objStart: number; objEnd: number; bodyStart: number } | undefined;
  for (const match of masked.matchAll(decoratorRe)) {
    const objStart = match.index + match[0].length - 1;
    const objEnd = skipBalancedBrace(source, objStart);
    // Require the decorated declaration itself. A later export may belong to another class.
    const cls =
      /^\s*,?\s*\)\s*(export\s+)?(default\s+)?(?:abstract\s+)?class\b(?:\s+([\w$]+))?\s*(?:extends\s+[\w$.]+\s*)?(?:implements\s+[\w$.,\s]+)?\{/.exec(
        masked.slice(objEnd),
      );
    if (!cls) continue;
    const direct = cls[1] && (cls[2] ? "default" : cls[3]);
    if (direct !== requested && !aliases.has(cls[3] ?? "")) continue;
    if (chosen) return {};
    chosen = { objStart, objEnd, bodyStart: objEnd + cls[0].length - 1 };
  }
  if (!chosen) return {};

  const objSlice = source.slice(chosen.objStart + 1, chosen.objEnd - 1);
  const baseOffset = chosen.objStart + 1;
  const maskedObj = maskCodeCommentsAndStrings(objSlice);
  const start = chosen.bodyStart;
  const out: AngularDecoratorTemplate = {
    script: { start, body: source.slice(start, skipBalancedBrace(source, start)) },
  };

  // Split only at direct member boundaries. Masking preserves source offsets.
  let depth = 0;
  let memberStart = 0;
  for (let i = 0; i <= maskedObj.length; i += 1) {
    const ch = maskedObj[i];
    if (ch === "(" || ch === "[" || ch === "{") depth += 1;
    if (ch === ")" || ch === "]" || ch === "}") depth -= 1;
    if (i !== maskedObj.length && (ch !== "," || depth !== 0)) continue;
    const offset = memberStart;
    memberStart = i + 1;
    const member = objSlice.slice(offset, i);
    const key = /^\s*(?:([\w$]+)|"([\w$]+)"|'([\w$]+)')\s*:\s*/.exec(member);
    if (!key) {
      if (!member.trim() || /^\s*(?!template(?:Url)?\s*$)[\w$]+\s*$/.test(member)) continue;
      // A spread or computed key can replace either earlier value.
      delete out.templateUrl;
      delete out.inlineTemplate;
      continue;
    }
    const name = key[1] ?? key[2] ?? key[3];
    if (name !== "template" && name !== "templateUrl") continue;
    if (name === "template") delete out.inlineTemplate;
    else delete out.templateUrl;
    const literal = readStringLiteralAt(member, key[0].length);
    if (!literal || member.slice(literal.end).trim()) continue;
    const decoded = decodeSimpleStringLiteral(literal.raw);
    if (decoded === undefined) continue;
    if (name === "templateUrl") out.templateUrl = decoded;
    else
      out.inlineTemplate = {
        text: literal.raw.slice(1, -1),
        start: baseOffset + offset + literal.start + 1,
      };
  }

  return out;
}

function readStringLiteralAt(
  source: string,
  pos: number,
): { start: number; end: number; raw: string } | undefined {
  const quote = source[pos];
  if (quote !== "'" && quote !== '"' && quote !== "`") return undefined;
  let i = pos + 1;
  while (i < source.length) {
    if (source[i] === "\\") {
      i += 2;
      continue;
    }
    if (quote === "`" && source[i] === "$" && source[i + 1] === "{") {
      return undefined;
    }
    if (source[i] === quote) {
      return { start: pos, end: i + 1, raw: source.slice(pos, i + 1) };
    }
    i += 1;
  }
  return undefined;
}

function scanAngularTemplateMarkup(
  templateText: string,
  baseOffset: number,
  file: string,
  fullText: string,
  ctx: Pick<NavigationContext, "screenByRoute" | "redirectByFrom">,
): RawNavigation[] {
  const { tags } = scanTemplate(templateText, false);
  const rawNavs: RawNavigation[] = [];

  for (const tag of tags) {
    const lowerTag = tag.name.toLowerCase();
    const routerLinkAttr = tag.attrs.find((attr) => {
      const lower = attr.name.toLowerCase();
      return lower === "routerlink" || lower === "[routerlink]" || lower === "bind-routerlink";
    });
    if (routerLinkAttr) {
      const lowerName = routerLinkAttr.name.toLowerCase();
      let target: EdgeTarget | undefined;
      if (lowerName === "routerlink") {
        if (routerLinkAttr.value.includes("{{") && routerLinkAttr.value.includes("}}")) {
          target = opaqueTarget(routerLinkAttr.raw);
        } else {
          target = classifyStaticHref(routerLinkAttr.value, routerLinkAttr.raw, ctx);
        }
      } else {
        const parsed = parseStaticRouterLinkExpression(routerLinkAttr.value);
        target =
          parsed !== undefined
            ? classifyStaticHref(parsed, routerLinkAttr.raw, ctx)
            : opaqueTarget(routerLinkAttr.raw);
      }
      if (target) {
        rawNavs.push({
          kind: "link",
          target,
          file,
          text: fullText,
          start: baseOffset + routerLinkAttr.start,
          end: baseOffset + routerLinkAttr.end,
        });
      }
      continue;
    }

    if (lowerTag !== "a" && lowerTag !== "area") continue;
    const hrefAttr = tag.attrs.find((attr) => {
      const lower = attr.name.toLowerCase();
      return (
        lower === "href" || lower === "[href]" || lower === "[attr.href]" || lower === "bind-href"
      );
    });
    if (!hrefAttr) continue;
    const lowerName = hrefAttr.name.toLowerCase();
    let target: EdgeTarget | undefined;
    if (lowerName === "href") {
      if (hrefAttr.value.includes("{{") && hrefAttr.value.includes("}}")) {
        target = opaqueTarget(hrefAttr.raw);
      } else {
        target = classifyStaticHref(hrefAttr.value, hrefAttr.raw, ctx);
      }
    } else {
      const staticLiteral = decodeSimpleStringLiteral(hrefAttr.value);
      target =
        staticLiteral !== undefined
          ? classifyStaticHref(staticLiteral, hrefAttr.raw, ctx)
          : opaqueTarget(hrefAttr.raw);
    }
    if (target) {
      rawNavs.push({
        kind: "link",
        target,
        file,
        text: fullText,
        start: baseOffset + hrefAttr.start,
        end: baseOffset + hrefAttr.end,
      });
    }
  }

  return rawNavs;
}

export function extractAngularComponentNavigation(
  componentId: string,
  file: string,
  exportName: string | undefined,
  ctx: NavigationContext,
): ModelEdge[] {
  const source = ctx.readText(file);
  if (!source) return [];
  const rawNavs: RawNavigation[] = [];
  const tpl = findAngularDecoratorTemplates(source, exportName);

  if (tpl.templateUrl) {
    const candidate = resolve(ctx.appRoot, dirname(file), tpl.templateUrl);
    const relHtml = relative(ctx.appRoot, candidate).replaceAll("\\", "/");
    if (
      relHtml &&
      !relHtml.startsWith("..") &&
      !relHtml.includes("/../") &&
      existsSync(candidate) &&
      statSync(candidate).isFile()
    ) {
      const registered = ctx.registerFile(relHtml, "html");
      if (registered) {
        const htmlText = ctx.readText(registered);
        rawNavs.push(...scanAngularTemplateMarkup(htmlText, 0, registered, htmlText, ctx));
      }
    }
  }

  if (tpl.inlineTemplate) {
    rawNavs.push(
      ...scanAngularTemplateMarkup(
        tpl.inlineTemplate.text,
        tpl.inlineTemplate.start,
        file,
        source,
        ctx,
      ),
    );
  }

  const angularScriptPatterns: RegExp[] = [
    ...standardLocationPatterns(),
    /(?:\bthis\s*\.\s*)?(?:[A-Za-z_$][\w$]*)?[Rr]outer\s*\.\s*(?:navigate|navigateByUrl)\s*\(/g,
  ];
  if (tpl.script) {
    rawNavs.push(
      ...scanScriptNavigationCalls(
        tpl.script.body,
        tpl.script.start,
        file,
        source,
        angularScriptPatterns,
      ),
    );
  }

  return materializeEdges(componentId, rawNavs);
}

function materializeEdges(componentId: string, rawNavs: RawNavigation[]): ModelEdge[] {
  const from = `${componentId}@0`;
  let linkCount = 0;
  let navCount = 0;
  return rawNavs.map((entry) => {
    const id =
      entry.kind === "link"
        ? `${from}:link.${(linkCount += 1)}`
        : `${from}:navigate.${(navCount += 1)}`;
    return {
      id,
      from,
      kind: entry.kind,
      to: entry.target,
      origin: "syntax",
      location: sourceLocation(entry.file, entry.text, entry.start, entry.end),
    };
  });
}
