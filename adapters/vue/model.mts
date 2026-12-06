// Extract a schema-v1 source model from Vue SFC syntax. Application code is never executed.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, statSync } from "node:fs";
import { createRequire } from "node:module";
import { basename, dirname, extname, join, resolve } from "node:path";

const [root] = process.argv.slice(2);
const configPath = join(root, "dui.json");
const profile = existsSync(configPath) ? JSON.parse(readFileSync(configPath, "utf8")) : {};
const app = resolve(root, profile.appRoot ?? ".");
const require = createRequire(join(app, "package.json"));

type Any = any;
type Location = { file: string; line: number; column: number; start: number; end: number };
type RouteFact = { name: string; path: string; file?: string };
type Binding = {
  name: string;
  kind: "component" | "value" | "unknown";
  file?: string;
  module?: string;
  exportName?: string;
  value?: unknown;
  columns?: TableColumn[];
};
type TableColumn = {
  id: string;
  accessorKey?: string;
  header: string;
  labels?: Record<string, string>;
  actionName?: string;
};
type Ctx = {
  componentId: string;
  bindings: Map<string, Binding>;
  constants: Map<string, unknown>;
  propNames: Set<string>;
  propObjects: Set<string>;
  loops: { name: string; list: string }[];
  slots: Map<string, Any>;
  diagnostics: Any[];
  usesChildren: boolean;
};

const diagnostics: Any[] = [];
const files = new Map<
  string,
  { path: string; language: string; sha256: string; imports: string[] }
>();
const components = new Map<string, Any>();
const componentBuilders = new Map<string, Promise<Any> | Any>();
const itemSchemas = new Map<string, Any>();

function sha256(text: string) {
  return createHash("sha256").update(text).digest("hex");
}
function addFile(path: string, language = "vue", imports: string[] = []) {
  const full = join(app, path);
  if (!existsSync(full)) return;
  const text = readFileSync(full, "utf8");
  const existing = files.get(path);
  const importsSorted = [...new Set(imports)].sort();
  if (existing) {
    existing.imports = [...new Set([...existing.imports, ...importsSorted])].sort();
    return;
  }
  files.set(path, { path, language, sha256: sha256(text), imports: importsSorted });
}
function lineColumn(text: string, offset: number) {
  const before = text.slice(0, offset);
  const lines = before.split(/\r?\n/);
  return { line: lines.length, column: [...lines.at(-1)!].length + 1 };
}
function loc(file: string, text: string, start: number, end = start): Location {
  const safeStart = Math.max(0, Math.min(start, text.length));
  const safeEnd = Math.max(safeStart, Math.min(end, text.length));
  const at = lineColumn(text, safeStart);
  return { file, line: at.line, column: at.column, start: safeStart, end: safeEnd };
}
function normalizePath(path: string) {
  return path.startsWith("/") ? path : `/${path}`;
}
function isConcrete(path: string) {
  return !path.includes("[") && !path.includes(":") && !path.includes("*");
}
function routeFileForName(name: string): string | undefined {
  if (name === "/") return "src/pages/index.vue";
  const clean = name.replace(/\/+$/, "");
  const parts = clean.split("/").filter(Boolean);
  if (!parts.length) return undefined;
  const last = parts.at(-1)!;
  const directory = parts.slice(0, -1).join("/");
  const base = directory ? `src/pages/${directory}` : "src/pages";
  if (name.endsWith("/")) return `${base}/${last}/index.vue`;
  return `${base}/${last}.vue`;
}
function vueRoutes(): RouteFact[] {
  const typeFile = ["src/types/route-map.d.ts", "src/route-map.d.ts", "route-map.d.ts"].find(
    (candidate) => existsSync(join(app, candidate)),
  );
  const facts: RouteFact[] = [];
  if (typeFile) {
    addFile(typeFile, "typescript");
    const source = readFileSync(join(app, typeFile), "utf8");
    const named = source.match(/export\s+interface\s+RouteNamedMap\s*\{([\s\S]*?)\n\s*\}/);
    const body = named?.[1] ?? "";
    const routePattern =
      /["'](\/[^"']*)["']:\s*RouteRecordInfo<\s*["']\/[^"']*["'],\s*["'](\/[^"']*)["']/gs;
    for (const match of body.matchAll(routePattern))
      facts.push({ name: match[1], path: normalizePath(match[1]) });
    const filesToRoutes = new Map<string, string[]>();
    const filePattern = /'((?:src\/)?pages\/[^']+\.vue)':\s*\{\s*routes:\s*([\s\S]*?)\n\s*views:/g;
    for (const match of source.matchAll(filePattern)) {
      filesToRoutes.set(
        match[1],
        [...match[2].matchAll(/'(\/[^']*)'/g)].map((name) => name[1]),
      );
    }
    for (const fact of facts) {
      for (const [page, names] of filesToRoutes) {
        if (names.includes(fact.name) && (!fact.file || routeFileForName(fact.name) === page))
          fact.file = page;
      }
      fact.file ??= routeFileForName(fact.name);
    }
  }
  return facts.filter(
    (fact) => isConcrete(fact.path) && fact.file && existsSync(join(app, fact.file)),
  );
}

function loadVueCompiler() {
  const candidates = ["@vue/compiler-sfc", "@vitejs/plugin-vue"];
  for (const candidate of candidates) {
    try {
      const base = require.resolve(candidate);
      const baseRequire = createRequire(base);
      const sfcPath =
        candidate === "@vue/compiler-sfc" ? base : baseRequire.resolve("@vue/compiler-sfc");
      const sfcRequire = createRequire(sfcPath);
      const sfc = sfcRequire(sfcPath);
      const domPath = sfcRequire.resolve("@vue/compiler-dom");
      const dom = sfcRequire(domPath);
      return { sfc, dom };
    } catch {
      // Try the next resolution path.
    }
  }
  try {
    const vuePackage = require.resolve("vue/package.json");
    const nested = createRequire(vuePackage);
    const sfcPath = nested.resolve("@vue/compiler-sfc");
    const sfcRequire = createRequire(sfcPath);
    return { sfc: sfcRequire(sfcPath), dom: sfcRequire(sfcRequire.resolve("@vue/compiler-dom")) };
  } catch {
    return undefined;
  }
}
function loadTypescript(): Any {
  try {
    return require("typescript");
  } catch {
    return undefined;
  }
}
const vueCompiler = loadVueCompiler();
const ts = loadTypescript();

function scriptAndTemplate(file: string) {
  const full = join(app, file);
  const text = readFileSync(full, "utf8");
  if (vueCompiler) {
    try {
      const parsed = vueCompiler.sfc.parse(text, { filename: file });
      const descriptor = parsed.descriptor;
      const template = descriptor.template;
      const script = descriptor.scriptSetup ?? descriptor.script;
      return {
        text,
        template: template?.content ?? "",
        templateOffset: template?.loc?.start?.offset ?? text.indexOf(template?.content ?? ""),
        templateAst: template?.ast,
        script: script?.content ?? "",
        scriptOffset: script?.loc?.start?.offset ?? 0,
      };
    } catch (error) {
      diagnostics.push({ code: "vue-sfc-parse", message: `${file}: ${String(error)}` });
    }
  }
  const templateMatch = text.match(/<template[^>]*>([\s\S]*?)<\/template>/i);
  const scriptMatch = text.match(/<script[^>]*>([\s\S]*?)<\/script>/i);
  return {
    text,
    template: templateMatch?.[1] ?? "",
    templateOffset: templateMatch ? text.indexOf(templateMatch[1]) : 0,
    templateAst: undefined,
    script: scriptMatch?.[1] ?? "",
    scriptOffset: scriptMatch ? text.indexOf(scriptMatch[1]) : 0,
  };
}

function resolveFile(spec: string, fromFile: string): string | undefined {
  if (!spec.startsWith(".") && spec !== "@" && !spec.startsWith("@/")) return undefined;
  const base = spec.startsWith("@/") ? join("src", spec.slice(2)) : join(dirname(fromFile), spec);
  const normalized = base.replaceAll("\\", "/");
  const candidates = [
    normalized,
    `${normalized}.vue`,
    `${normalized}.ts`,
    `${normalized}.tsx`,
    `${normalized}.js`,
    `${normalized}/index.ts`,
    `${normalized}/index.vue`,
  ];
  return candidates.find((candidate) => {
    const full = join(app, candidate);
    return existsSync(full) && statSync(full).isFile();
  });
}
function sourceFile(file: string, text: string) {
  return ts?.createSourceFile(file, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
}
function staticValue(
  node: Any,
  env: Map<string, unknown>,
  depth = 0,
): { known: boolean; value?: unknown } {
  if (!ts || !node || depth > 12) return { known: false };
  const K = ts.SyntaxKind;
  if (node.kind === K.StringLiteral || node.kind === K.NoSubstitutionTemplateLiteral)
    return { known: true, value: node.text };
  if (node.kind === K.NumericLiteral) return { known: true, value: Number(node.text) };
  if (node.kind === K.TrueKeyword) return { known: true, value: true };
  if (node.kind === K.FalseKeyword) return { known: true, value: false };
  if (node.kind === K.NullKeyword) return { known: true, value: null };
  if (
    node.kind === K.ParenthesizedExpression ||
    node.kind === K.AsExpression ||
    node.kind === K.SatisfiesExpression
  )
    return staticValue(node.expression, env, depth + 1);
  if (node.kind === K.ArrayLiteralExpression) {
    const value: unknown[] = [];
    for (const element of node.elements) {
      const item = staticValue(element, env, depth + 1);
      if (!item.known) return { known: false };
      value.push(item.value);
    }
    return { known: true, value };
  }
  if (node.kind === K.ObjectLiteralExpression) {
    const value: Record<string, unknown> = {};
    for (const prop of node.properties) {
      if (prop.kind !== K.PropertyAssignment) return { known: false };
      const key = prop.name?.text ?? prop.name?.escapedText;
      if (!key) return { known: false };
      const item = staticValue(prop.initializer, env, depth + 1);
      if (!item.known) return { known: false };
      value[key] = item.value;
    }
    return { known: true, value };
  }
  if (node.kind === K.NewExpression && node.expression?.getText?.() === "Date") {
    const arg = node.arguments?.[0];
    const literal = arg && staticValue(arg, env, depth + 1);
    if (literal?.known) return { known: true, value: literal.value };
  }
  if (
    node.kind === K.CallExpression &&
    ["ref", "shallowRef", "reactive", "computed", "readonly"].includes(
      node.expression?.getText?.() ?? "",
    ) &&
    node.arguments?.length === 1
  )
    return staticValue(node.arguments[0], env, depth + 1);
  if (node.kind === K.Identifier && env.has(node.text))
    return { known: true, value: env.get(node.text) };
  return { known: false };
}
function localConstants(script: string) {
  const env = new Map<string, unknown>();
  if (!ts || !script.trim()) return env;
  const sf = sourceFile("script.ts", script);
  if (!sf) return env;
  for (let pass = 0; pass < 3; pass += 1) {
    for (const statement of sf.statements) {
      if (statement.kind !== ts.SyntaxKind.VariableStatement) continue;
      for (const declaration of statement.declarationList.declarations) {
        if (declaration.name.kind !== ts.SyntaxKind.Identifier || !declaration.initializer)
          continue;
        if (env.has(declaration.name.text)) continue;
        const value = staticValue(declaration.initializer, env);
        if (value.known) env.set(declaration.name.text, value.value);
      }
    }
  }
  return env;
}
function exportedConstant(file: string, exportName: string, seen = new Set<string>()): unknown {
  if (!ts || seen.has(`${file}#${exportName}`) || !existsSync(join(app, file))) return undefined;
  seen.add(`${file}#${exportName}`);
  const text = readFileSync(join(app, file), "utf8");
  const sf = sourceFile(file, text);
  if (!sf) return undefined;
  const env = new Map<string, unknown>();
  for (const statement of sf.statements) {
    if (statement.kind !== ts.SyntaxKind.VariableStatement) continue;
    const exported = statement.modifiers?.some((m: Any) => m.kind === ts.SyntaxKind.ExportKeyword);
    for (const declaration of statement.declarationList.declarations) {
      if (declaration.name.kind !== ts.SyntaxKind.Identifier || !declaration.initializer) continue;
      const name = declaration.name.text;
      const value = staticValue(declaration.initializer, env);
      if (value.known) env.set(name, value.value);
      if (exported && name === exportName && value.known) return value.value;
    }
  }
  if (env.has(exportName)) return env.get(exportName);
  return undefined;
}
// Resolve only the two fields read by the lookup. Other fields can reference
// imported components that have no statically evaluable value.
function lookupLabels(file: string, sf: Any, cell: Any, accessor: string) {
  const body = cell?.body;
  if (!ts || !body?.statements) return;
  for (const statement of body.statements) {
    const local = statement.declarationList?.declarations?.[0];
    const find = local?.initializer;
    if (find?.expression?.name?.text !== "find") continue;
    const predicate = find.arguments?.[0];
    const equality = predicate?.body;
    const field = equality?.left;
    const get = equality?.right;
    if (
      equality?.operatorToken?.kind !== ts.SyntaxKind.EqualsEqualsEqualsToken ||
      field?.expression?.text !== predicate.parameters[0]?.name?.text ||
      get?.expression?.name?.text !== "getValue" ||
      get.arguments?.[0]?.text !== accessor
    )
      continue;
    const rendered = new Set<string>();
    function scan(node: Any) {
      if (ts.isCallExpression(node) && node.expression.text === "h") {
        const child = node.arguments[2];
        const value = child?.body ?? child;
        if (value?.expression?.text === local.name.text && value.name?.text)
          rendered.add(value.name.text);
      }
      ts.forEachChild(node, scan);
    }
    scan(body);
    if (rendered.size !== 1) continue;
    const [label] = rendered;
    for (const imp of sf.statements) {
      const binding = imp.importClause?.namedBindings?.elements?.find(
        (b: Any) => b.name.text === find.expression.expression.text,
      );
      if (!binding) continue;
      const target = resolveFile(imp.moduleSpecifier.text, file);
      if (!target) continue;
      const data = sourceFile(target, readFileSync(join(app, target), "utf8"));
      for (const stmt of data.statements) {
        const decl = stmt.declarationList?.declarations?.find(
          (d: Any) => d.name.text === (binding.propertyName ?? binding.name).text,
        );
        let init = decl?.initializer;
        while (
          init &&
          (ts.isSatisfiesExpression(init) ||
            ts.isAsExpression(init) ||
            ts.isParenthesizedExpression(init))
        )
          init = init.expression;
        if (!init || !ts.isArrayLiteralExpression(init)) continue;
        const labels = Object.create(null);
        for (const row of init.elements) {
          const prop = (key: string) =>
            row.properties?.find((p: Any) => p.name?.text === key)?.initializer;
          const key = prop(field.name.text),
            value = prop(label);
          if (!key || !value || !ts.isStringLiteral(key) || !ts.isStringLiteral(value)) return;
          labels[key.text] ??= value.text;
        }
        return labels;
      }
    }
  }
}

function actionButtonName(file: string, sf: Any, cell: Any) {
  const render = cell?.body;
  if (render?.expression?.text !== "h") return;
  const component = render.arguments?.[0]?.text;
  const imp = sf.statements.find((s: Any) => component && s.importClause?.name?.text === component);
  const target = imp && resolveFile(imp.moduleSpecifier.text, file);
  if (!target?.endsWith(".vue")) return;
  const ast = scriptAndTemplate(target).templateAst;
  const names: string[] = [];
  function visit(node: Any) {
    if (node.tag?.toLowerCase() === "button") {
      const label = node.props.find((p: Any) => p.type === 6 && p.name === "aria-label")?.value
        ?.content;
      const hidden = node.children.find((c: Any) =>
        c.props?.some(
          (p: Any) => p.name === "class" && p.value?.content.split(/\s+/).includes("sr-only"),
        ),
      );
      const text =
        hidden?.children.length === 1 &&
        hidden.children[0].type === 2 &&
        hidden.children[0].content.trim();
      if (label || text) names.push(label || text);
    }
    node.children?.forEach(visit);
  }
  if (ast) visit(ast);
  return names.length === 1 ? names[0] : undefined;
}
function columnDefinitions(file: string, exportName: string): TableColumn[] {
  if (!ts || !existsSync(join(app, file))) return [];
  const text = readFileSync(join(app, file), "utf8");
  const sf = sourceFile(file, text);
  if (!sf) return [];
  let array: Any;
  const visit = (node: Any) => {
    if (array) return;
    if (
      node.kind === ts.SyntaxKind.VariableDeclaration &&
      node.name?.text === exportName &&
      node.initializer
    ) {
      let init = node.initializer;
      while (
        init.kind === ts.SyntaxKind.AsExpression ||
        init.kind === ts.SyntaxKind.SatisfiesExpression ||
        init.kind === ts.SyntaxKind.ParenthesizedExpression
      )
        init = init.expression;
      if (init.kind === ts.SyntaxKind.ArrayLiteralExpression) array = init;
    }
    ts.forEachChild(node, visit);
  };
  visit(sf);
  if (!array) return [];
  const columns: TableColumn[] = [];
  for (const element of array.elements) {
    if (
      element.kind === ts.SyntaxKind.CallExpression &&
      element.getText(sf).includes("createSelectColumn")
    ) {
      columns.push({ id: "select", header: "" });
      continue;
    }
    if (element.kind !== ts.SyntaxKind.ObjectLiteralExpression) continue;
    const objectText = element.getText(sf);
    let id = "";
    let accessorKey: string | undefined;
    let header = "";
    for (const prop of element.properties) {
      if (prop.kind !== ts.SyntaxKind.PropertyAssignment) continue;
      const key = prop.name?.text;
      if (
        (key === "accessorKey" || key === "id") &&
        prop.initializer.kind === ts.SyntaxKind.StringLiteral
      ) {
        if (key === "accessorKey") accessorKey = prop.initializer.text;
        else id = prop.initializer.text;
      }
      if (key === "header" && prop.initializer.kind === ts.SyntaxKind.StringLiteral)
        header = prop.initializer.text;
    }
    const title = objectText.match(/title:\s*['"]([^'"]+)['"]/)?.[1];
    if (title) header = title;
    id ||= accessorKey ?? "";
    if (!id) continue;
    const cell = element.properties.find((p: Any) => p.name?.text === "cell")?.initializer;
    columns.push({
      id,
      accessorKey,
      header: header || id,
      labels: accessorKey && lookupLabels(file, sf, cell, accessorKey),
      actionName: !accessorKey ? actionButtonName(file, sf, cell) : undefined,
    });
  }
  return columns;
}
function tablePageSize(componentFile: string | undefined): number | undefined {
  if (!componentFile || !existsSync(join(app, componentFile))) return undefined;
  const text = readFileSync(join(app, componentFile), "utf8");
  const match = text.match(/pageSize:\s*([A-Za-z_$][\w$]*|\d+)/);
  if (!match) return undefined;
  if (/^\d+$/.test(match[1])) return Number(match[1]);
  const importPattern = new RegExp(
    `import\\s*\\{[^}]*\\b${match[1]}\\b[^}]*\\}\\s*from\\s*['"]([^'"]+)['"]`,
  );
  const spec = text.match(importPattern)?.[1];
  const target = spec && resolveFile(spec, componentFile);
  const value = target ? exportedConstant(target, match[1]) : undefined;
  return typeof value === "number" && Number.isFinite(value) && value > 0 ? value : undefined;
}
function paginatedRows(
  expr: Any,
  ctx: Ctx,
  pageSize: number | undefined,
  serverPagination: boolean,
) {
  if (serverPagination || !pageSize || expr?.kind !== "slot")
    return { expr, total: undefined, pageSize: undefined };
  const slot = ctx.slots.get(expr.slot);
  const rows = slot?.initial?.kind === "literal" ? slot.initial.value : undefined;
  if (!Array.isArray(rows)) return { expr, total: undefined, pageSize: undefined };
  return {
    expr: literalExpr(rows.slice(0, pageSize)),
    total: rows.length,
    pageSize,
  };
}

function parseReexport(
  file: string,
  exportName: string,
): { file?: string; module?: string; exportName: string } | undefined {
  if (!existsSync(join(app, file)) || extname(file) === ".vue") return undefined;
  const text = readFileSync(join(app, file), "utf8");
  const pattern = new RegExp(
    `export\\s*\\{[^}]*\\bdefault\\s+as\\s+${exportName}\\b[^}]*\\}\\s*from\\s*['"]([^'"]+)['"]`,
  );
  const target = text.match(pattern)?.[1];
  if (!target) {
    const named = text.match(
      new RegExp(`export\\s*\\{[^}]*\\b${exportName}\\b[^}]*\\}\\s*from\\s*['"]([^'"]+)['"]`),
    )?.[1];
    if (!named) return undefined;
    const resolved = resolveFile(named, file);
    return resolved || !named.startsWith(".")
      ? { file: resolved, module: resolved ? undefined : named, exportName }
      : undefined;
  }
  const resolved = resolveFile(target, file);
  return resolved || !target.startsWith(".")
    ? { file: resolved, module: resolved ? undefined : target, exportName: "default" }
    : undefined;
}
function componentName(file: string) {
  const base = basename(file, extname(file));
  if (base === "index") return componentName(dirname(file));
  return (
    base
      .split(/[-_]/)
      .filter(Boolean)
      .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
      .join("") || "Component"
  );
}
function componentId(file: string) {
  return `${file}#${componentName(file)}`;
}
function literalExpr(value: unknown) {
  return { kind: "literal", value };
}
function unknownType(text?: string) {
  return text ? { kind: "unknown", text } : { kind: "unknown" };
}
function byteCompare(a: string, b: string) {
  return a < b ? -1 : a > b ? 1 : 0;
}
function definePropsObjectNames(script: string): Set<string> {
  const names = new Set<string>();
  if (!ts || !script.trim()) return names;
  const sf = sourceFile("script.ts", script);
  const isDefineProps = (node: Any): boolean => {
    if (!node) return false;
    if (node.kind === ts.SyntaxKind.CallExpression) {
      if (node.expression?.kind === ts.SyntaxKind.Identifier && node.expression.text === "defineProps")
        return true;
      if (node.expression?.kind === ts.SyntaxKind.Identifier && node.expression.text === "withDefaults")
        return node.arguments?.some(isDefineProps);
    }
    return false;
  };
  const visit = (node: Any) => {
    if (
      node.kind === ts.SyntaxKind.VariableDeclaration &&
      node.name?.kind === ts.SyntaxKind.Identifier &&
      isDefineProps(node.initializer)
    )
      names.add(node.name.text);
    ts.forEachChild(node, visit);
  };
  if (sf) visit(sf);
  return names;
}
function propSlot(ctx: Ctx, name: string, type = unknownType()) {
  const id = `${ctx.componentId}.${name}`;
  if (!ctx.slots.has(id)) {
    ctx.slots.set(id, {
      id,
      name,
      kind: ctx.constants.has(name) ? "local" : "prop",
      type,
      ...(ctx.constants.has(name) ? { initial: literalExpr(ctx.constants.get(name)) } : {}),
      origin: "syntax",
      location: locationFallback(ctx),
    });
  }
  return id;
}
function locationFallback(ctx: Ctx): Location {
  const [file] = ctx.componentId.split("#");
  const full = join(app, file);
  const text = existsSync(full) ? readFileSync(full, "utf8") : "";
  return loc(file, text, 0, Math.min(1, text.length));
}
function exprFromText(text: string, ctx: Ctx, itemList?: string): Any {
  const clean = text.trim();
  if (!clean) return { kind: "opaque", text };
  if (!ts) return { kind: "opaque", text: clean };
  const sf = sourceFile("expr.ts", `(${clean});`);
  const expr = sf?.statements?.[0]?.expression?.expression;
  if (!expr) return { kind: "opaque", text: clean };
  return exprFromTs(expr, ctx, itemList, clean);
}
function pathFor(node: Any): string[] | undefined {
  const path: string[] = [];
  let cur = node;
  while (cur) {
    if (cur.kind === ts.SyntaxKind.Identifier) {
      path.unshift(cur.text);
      return path;
    }
    if (cur.kind === ts.SyntaxKind.PropertyAccessExpression) {
      path.unshift(cur.name.text);
      cur = cur.expression;
      continue;
    }
    if (cur.kind === ts.SyntaxKind.ElementAccessExpression) {
      const arg = cur.argumentExpression;
      if (arg?.kind !== ts.SyntaxKind.StringLiteral && arg?.kind !== ts.SyntaxKind.NumericLiteral)
        return undefined;
      path.unshift(String(arg.text));
      cur = cur.expression;
      continue;
    }
    return undefined;
  }
  return undefined;
}
function exprFromTs(node: Any, ctx: Ctx, itemList: string | undefined, original: string): Any {
  const K = ts.SyntaxKind;
  if (node.kind === K.StringLiteral || node.kind === K.NoSubstitutionTemplateLiteral)
    return literalExpr(node.text);
  if (node.kind === K.NumericLiteral) return literalExpr(Number(node.text));
  if (node.kind === K.TrueKeyword) return literalExpr(true);
  if (node.kind === K.FalseKeyword) return literalExpr(false);
  if (node.kind === K.NullKeyword) return literalExpr(null);
  if (node.kind === K.PrefixUnaryExpression && node.operator === K.ExclamationToken)
    return {
      kind: "unary",
      operator: "!",
      value: exprFromTs(node.operand, ctx, itemList, original),
    };
  if (
    node.kind === K.BinaryExpression &&
    ["+", "&&", "||", "??", "===", "!==", ">", ">=", "<", "<="].includes(node.operatorToken.getText())
  )
    return {
      kind: "binary",
      operator: node.operatorToken.getText(),
      left: exprFromTs(node.left, ctx, itemList, original),
      right: exprFromTs(node.right, ctx, itemList, original),
    };
  if (node.kind === K.ConditionalExpression) return { kind: "opaque", text: original };
  if (node.kind === K.ObjectLiteralExpression) {
    const properties: Record<string, Any> = {};
    for (const prop of node.properties) {
      if (prop.kind === K.ShorthandPropertyAssignment) {
        const key = prop.name?.text;
        if (!key) return { kind: "opaque", text: original };
        properties[key] = exprFromTs(prop.name, ctx, itemList, original);
        continue;
      }
      if (prop.kind !== K.PropertyAssignment) return { kind: "opaque", text: original };
      const key = prop.name?.text;
      if (!key) return { kind: "opaque", text: original };
      properties[key] = exprFromTs(prop.initializer, ctx, itemList, original);
    }
    return { kind: "object", properties };
  }
  const path = pathFor(node);
  if (path?.length) {
    const rootName = path[0];
    const loop = ctx.loops.find((entry) => entry.name === rootName);
    if (loop) return { kind: "item", list: loop.list, path: path.slice(1) };
    if (ctx.propObjects.has(rootName) && path.length > 1) {
      const slot = propSlot(ctx, path[1]);
      return { kind: "slot", slot, path: path.slice(2) };
    }
    const slot = propSlot(ctx, rootName);
    return { kind: "slot", slot, path: path.slice(1) };
  }
  if (itemList && node.kind === K.Identifier) return { kind: "item", list: itemList, path: [] };
  return { kind: "opaque", text: original };
}
function classHelperRules(): Any[] {
  try {
    const pack = JSON.parse(process.env.DUI_CLASS_HELPER_RULES_JSON ?? "{}");
    return (pack.classHelperRules ?? []).map((rule: Any) => ({
      ...rule,
      minimum: String(rule.versions?.minimum ?? "0.0.0").split(".").map(Number),
      maximumMajor: Number(rule.versions?.maximumMajor ?? 0),
    }));
  } catch {
    return [];
  }
}
const registryClassHelperRules = classHelperRules();
function installedVersion(packageName: string): string | undefined {
  let directory = resolve(app);
  while (true) {
    const metadata = join(directory, "node_modules", packageName, "package.json");
    if (existsSync(metadata)) {
      try {
        return JSON.parse(readFileSync(metadata, "utf8")).version;
      } catch {
        return undefined;
      }
    }
    const parent = dirname(directory);
    if (parent === directory) return undefined;
    directory = parent;
  }
}
function semverParts(version: string): number[] | undefined {
  const match = version.match(/^(\d+)\.(\d+)\.(\d+)(?:[-+].*)?$/);
  return match ? [Number(match[1]), Number(match[2]), Number(match[3])] : undefined;
}
function versionInRange(version: string, minimum: number[], maximumMajor: number) {
  const parts = semverParts(version);
  if (!parts || parts[0] >= maximumMajor) return false;
  for (let index = 0; index < 3; index += 1) {
    if (parts[index] < minimum[index]) return false;
    if (parts[index] > minimum[index]) return true;
  }
  return true;
}
function staticClassText(value: unknown): string | undefined {
  const parts: string[] = [];
  const append = (entry: unknown): boolean => {
    if (typeof entry === "string" || typeof entry === "number") {
      parts.push(String(entry));
      return true;
    }
    if (Array.isArray(entry)) return entry.every(append);
    if (entry && typeof entry === "object") {
      for (const [key, enabled] of Object.entries(entry)) {
        if (enabled) parts.push(key);
      }
      return true;
    }
    return entry == null || typeof entry === "boolean";
  };
  return append(value) ? parts.filter(Boolean).join(" ") : undefined;
}
function scalarChoice(value: unknown): string | undefined {
  return ["string", "number", "boolean"].includes(typeof value) ? String(value) : undefined;
}
function cvaConfig(file: string, exportName: string, registryRule: Any): Any | undefined {
  if (!ts || !existsSync(join(app, file))) return undefined;
  const text = readFileSync(join(app, file), "utf8");
  const sf = sourceFile(file, text);
  if (!sf) return undefined;
  let declaration: Any;
  const visit = (node: Any) => {
    if (declaration) return;
    if (
      node.kind === ts.SyntaxKind.VariableDeclaration &&
      node.name?.kind === ts.SyntaxKind.Identifier &&
      node.name.text === exportName &&
      node.initializer
    )
      declaration = node;
    ts.forEachChild(node, visit);
  };
  visit(sf);
  let init = declaration?.initializer;
  while (
    init &&
    (init.kind === ts.SyntaxKind.AsExpression ||
      init.kind === ts.SyntaxKind.SatisfiesExpression ||
      init.kind === ts.SyntaxKind.ParenthesizedExpression)
  )
    init = init.expression;
  if (!init || init.kind !== ts.SyntaxKind.CallExpression) return undefined;
  const callee = init.expression;
  if (callee?.kind !== ts.SyntaxKind.Identifier) return undefined;
  const cvaImport = sf.statements.find((statement: Any) => {
    if (
      statement.kind !== ts.SyntaxKind.ImportDeclaration ||
      statement.moduleSpecifier?.text !== registryRule.module
    )
      return false;
    return statement.importClause?.namedBindings?.elements?.some(
      (element: Any) =>
        element.name.text === callee.text &&
        (element.propertyName?.text ?? element.name.text) === registryRule.symbol,
    );
  });
  if (!cvaImport) return undefined;
  const [baseNode, configNode] = init.arguments ?? [];
  const baseValue = baseNode ? staticValue(baseNode, new Map()) : { known: true, value: undefined };
  if (!baseValue.known) return undefined;
  const base = baseNode ? staticClassText(baseValue.value) : undefined;
  if (baseNode && base === undefined) return undefined;
  const configValue = configNode ? staticValue(configNode, new Map()) : { known: true, value: {} };
  if (!configValue.known || !configValue.value || typeof configValue.value !== "object")
    return undefined;
  const input = configValue.value as Record<string, unknown>;
  const variants: Record<string, Record<string, string>> = {};
  const defaultVariants: Record<string, string> = {};
  const compoundVariants: Any[] = [];
  if (input.variants !== undefined) {
    if (!input.variants || typeof input.variants !== "object" || Array.isArray(input.variants))
      return undefined;
    for (const [group, choices] of Object.entries(input.variants as Record<string, unknown>)) {
      if (!choices || typeof choices !== "object" || Array.isArray(choices)) return undefined;
      variants[group] = {};
      for (const [choice, value] of Object.entries(choices as Record<string, unknown>)) {
        const textValue = staticClassText(value);
        if (textValue === undefined) return undefined;
        variants[group][choice] = textValue;
      }
    }
  }
  if (input.defaultVariants !== undefined) {
    if (
      !input.defaultVariants ||
      typeof input.defaultVariants !== "object" ||
      Array.isArray(input.defaultVariants)
    )
      return undefined;
    for (const [group, value] of Object.entries(input.defaultVariants as Record<string, unknown>)) {
      const choice = scalarChoice(value);
      if (choice === undefined) return undefined;
      defaultVariants[group] = choice;
    }
  }
  if (input.compoundVariants !== undefined) {
    if (!Array.isArray(input.compoundVariants)) return undefined;
    for (const entry of input.compoundVariants) {
      if (!entry || typeof entry !== "object" || Array.isArray(entry)) return undefined;
      const when: Record<string, string[]> = {};
      const classes: string[] = [];
      for (const [key, value] of Object.entries(entry as Record<string, unknown>)) {
        if (key === "class" || key === "className") {
          const textValue = staticClassText(value);
          if (textValue === undefined) return undefined;
          classes.push(textValue);
        } else {
          const values = Array.isArray(value) ? value.map(scalarChoice) : [scalarChoice(value)];
          if (values.some((item) => item === undefined)) return undefined;
          when[key] = values as string[];
        }
      }
      compoundVariants.push({ variants: when, classes });
    }
  }
  return {
    kind: "cva",
    ...(base !== undefined ? { base } : {}),
    variants,
    defaultVariants,
    compoundVariants,
  };
}
function registryClassFor(binding: Binding | undefined): Any | undefined {
  if (!binding?.module || !binding.exportName) return undefined;
  const rule = registryClassHelperRules.find(
    (entry) => entry.module === binding.module && entry.symbol === binding.exportName,
  );
  if (!rule) return undefined;
  const version = installedVersion(rule.package);
  if (!version || !versionInRange(version, rule.minimum, rule.maximumMajor)) return undefined;
  return {
    rule: rule.id,
    package: `${rule.package}@${version}`,
    helper: rule.helper,
  };
}
function classExprFromText(text: string, ctx: Ctx): Any {
  const clean = text.trim();
  if (!clean) return { kind: "opaque", text };
  if (!ts) return { kind: "opaque", text: clean };
  const sf = sourceFile("expr.ts", `(${clean});`);
  const expr = sf?.statements?.[0]?.expression?.expression;
  if (!expr) return { kind: "opaque", text: clean };
  return classExprFromTs(expr, ctx, clean);
}
function classExprFromTs(node: Any, ctx: Ctx, original: string): Any {
  const K = ts.SyntaxKind;
  while (
    node.kind === K.ParenthesizedExpression ||
    node.kind === K.AsExpression ||
    node.kind === K.SatisfiesExpression ||
    node.kind === K.NonNullExpression
  ) {
    node = node.expression;
  }
  if (node.kind === K.CallExpression && node.expression?.kind === K.Identifier) {
    const registry = registryClassFor(ctx.bindings.get(node.expression.text));
    if (registry) {
      return {
        kind: "registryClass",
        registryClass: {
          ...registry,
          arguments: node.arguments.map((argument: Any) => classExprFromTs(argument, ctx, original)),
        },
      };
    }
    const binding = ctx.bindings.get(node.expression.text);
    const cvaRule = registryClassHelperRules.find((entry) => entry.helper === "cva");
    const config =
      cvaRule && binding?.file && binding.exportName
        ? cvaConfig(binding.file, binding.exportName, cvaRule)
        : undefined;
    const version = config ? installedVersion(cvaRule.package) : undefined;
    if (config && version && versionInRange(version, cvaRule.minimum, cvaRule.maximumMajor)) {
      return {
        kind: "registryClass",
        registryClass: {
          rule: cvaRule.id,
          package: `${cvaRule.package}@${version}`,
          helper: cvaRule.helper,
          arguments: node.arguments.map((argument: Any) =>
            exprFromTs(argument, ctx, undefined, original),
          ),
          config,
        },
      };
    }
  }
  if (node.kind === K.ArrayLiteralExpression) {
    return {
      kind: "array",
      items: node.elements.map((item: Any) => classExprFromTs(item, ctx, original)),
    };
  }
  if (node.kind === K.ObjectLiteralExpression) {
    const items: Any[] = [];
    for (const prop of node.properties) {
      if (prop.kind !== K.PropertyAssignment || prop.name?.kind === K.ComputedPropertyName)
        return { kind: "opaque", text: original };
      const key = prop.name?.text;
      if (!key) return { kind: "opaque", text: original };
      items.push({
        kind: "conditional",
        condition: exprFromTs(prop.initializer, ctx, undefined, original),
        consequent: literalExpr(key),
        alternate: literalExpr(""),
      });
    }
    return items.length === 1 ? items[0] : { kind: "array", items };
  }
  return exprFromTs(node, ctx, undefined, original);
}
function length(value: number, unit = "px") {
  return { kind: "length", value, unit };
}
function keyword(value: string) {
  return { kind: "keyword", value };
}
function isComponentTag(tag: string) {
  return /^[A-Z]/.test(tag) || tag.includes("-");
}
function pascal(tag: string) {
  return tag
    .split("-")
    .map((part) => part.charAt(0).toUpperCase() + part.slice(1))
    .join("");
}
function parseVueTemplate(template: string, compiler: Any) {
  if (!template.trim()) return { children: [] };
  if (compiler) {
    try {
      return compiler.parse(template, { comments: false });
    } catch (error) {
      diagnostics.push({ code: "vue-template-parse", message: String(error) });
    }
  }
  return { children: [] };
}
function directive(node: Any, name: string) {
  return (node.props ?? []).find((prop: Any) => prop.type === 7 && prop.name === name);
}
function sourceLocation(file: string, fullText: string, offset: number, node: Any) {
  const start = offset + (node?.loc?.start?.offset ?? 0);
  const end = offset + (node?.loc?.end?.offset ?? start);
  return loc(file, fullText, start, end);
}
function tableModel(
  props: Record<string, Any>,
  ctx: Ctx,
  location: Location,
  makeId: () => string,
) {
  const dataExpr = props.data ?? { kind: "opaque", text: "data" };
  const columnsBinding = props.__columnsBinding as Binding | undefined;
  const columns = columnsBinding?.columns ?? [];
  const visible = columns;
  const tableFile = props.__tableFile as string | undefined;
  const serverPagination = Boolean(props.serverPagination);
  const page = paginatedRows(dataExpr, ctx, tablePageSize(tableFile), serverPagination);
  const rowExpr = page.expr;
  const listId = makeId();
  const cellContent = (column: TableColumn, header: boolean): Any[] => {
    if (!header && column.actionName) {
      return [
        {
          id: makeId(),
          kind: "element",
          tag: "button",
          props: { "aria-label": literalExpr(column.actionName) },
          style: [],
          unresolvedStyle: [],
          children: [],
          location,
        },
      ];
    }
    if (column.accessorKey) {
      const item = { kind: "item", list: listId, path: [column.accessorKey] };
      return [
        {
          id: makeId(),
          kind: "text",
          parts: header
            ? [literalExpr(column.header)]
            : [
                column.labels
                  ? { kind: "index", object: literalExpr(column.labels), key: item }
                  : item,
              ],
          location,
        },
      ];
    }
    if (column.id === "select") {
      return [
        {
          id: makeId(),
          kind: "element",
          tag: "input",
          props: { type: literalExpr("checkbox") },
          style: [],
          unresolvedStyle: [],
          children: [],
          location,
        },
      ];
    }
    return [];
  };
  const ths = visible.map((column) => ({
    id: makeId(),
    kind: "element",
    tag: "th",
    props: {},
    style: [],
    unresolvedStyle: [],
    children: cellContent(column, true),
    location,
  }));
  const tds = visible.map((column) => ({
    id: makeId(),
    kind: "element",
    tag: "td",
    props: {},
    style: [],
    unresolvedStyle: [],
    children: cellContent(column, false),
    location,
  }));
  const rowTemplate = {
    id: makeId(),
    kind: "element",
    tag: "tr",
    props: {},
    style: [],
    unresolvedStyle: [],
    children: tds,
    location,
  };
  const tableNode = {
    id: makeId(),
    kind: "element",
    tag: "table",
    props: {},
    style: [],
    unresolvedStyle: [],
    children: [
      {
        id: makeId(),
        kind: "element",
        tag: "thead",
        props: {},
        style: [],
        unresolvedStyle: [],
        children: [
          {
            id: makeId(),
            kind: "element",
            tag: "tr",
            props: {},
            style: [],
            unresolvedStyle: [],
            children: ths,
            location,
          },
        ],
        location,
      },
      {
        id: makeId(),
        kind: "element",
        tag: "tbody",
        props: {},
        style: [],
        unresolvedStyle: [],
        children: [
          {
            id: listId,
            kind: "list",
            source: rowExpr,
            item: "row",
            itemType: unknownType("table row"),
            children: [rowTemplate],
            location,
          },
        ],
        location,
      },
    ],
    location,
  };
  const paginationChildren: Any[] = [];
  if (page.pageSize && page.total !== undefined) {
    const pages = Math.max(1, Math.ceil(page.total / page.pageSize));
    paginationChildren.push({
      id: makeId(),
      kind: "element",
      tag: "nav",
      props: {},
      style: [],
      unresolvedStyle: [],
      children: [
        {
          id: makeId(),
          kind: "text",
          parts: [literalExpr(`Rows per page ${page.pageSize} · Page 1 of ${pages}`)],
          location,
        },
      ],
      location,
    });
  }
  return {
    id: makeId(),
    kind: "fragment",
    children: [tableNode, ...paginationChildren],
    location,
  };
}
async function buildComponent(file: string): Promise<Any> {
  const id = componentId(file);
  const existing = components.get(id);
  if (existing) return existing;
  if (componentBuilders.has(id)) return componentBuilders.get(id);
  const promise = (async () => {
    const parsed = scriptAndTemplate(file);
    const component: Any = {
      id,
      name: componentName(file),
      location: loc(file, parsed.text, 0, Math.min(parsed.text.length, 1)),
      slots: [],
      root: {
        id: `${id}@0`,
        kind: "placeholder",
        reason: "empty template",
        location: loc(file, parsed.text, 0, Math.min(parsed.text.length, 1)),
      },
    };
    components.set(id, component);
    addFile(file, "vue");
    const constants = localConstants(parsed.script);
    const bindings = new Map<string, Binding>();
    const imports: string[] = [];
    if (ts && parsed.script.trim()) {
      const sf = sourceFile(file + ".script.ts", parsed.script);
      for (const statement of sf?.statements ?? []) {
        if (statement.kind !== ts.SyntaxKind.ImportDeclaration) continue;
        const spec = statement.moduleSpecifier?.text ?? "";
        const target = resolveFile(spec, file);
        if (target) {
          imports.push(target);
          if (!target.endsWith(".vue")) addFile(target, "typescript");
        }
        const clause = statement.importClause;
        const add = (local: string, exportName: string) => {
          let resolvedTarget = target;
          let resolvedExport = exportName;
          let resolvedModule = target ? undefined : spec;
          if (target && extname(target) !== ".vue") {
            const reexport = parseReexport(target, exportName);
            if (reexport) {
              resolvedTarget = reexport.file;
              resolvedExport = reexport.exportName;
              resolvedModule = reexport.module;
            }
          }
          const isVue = resolvedTarget?.endsWith(".vue");
          const value =
            resolvedTarget && !isVue ? exportedConstant(resolvedTarget, resolvedExport) : undefined;
          const columns =
            resolvedTarget && !isVue ? columnDefinitions(resolvedTarget, resolvedExport) : [];
          bindings.set(local, {
            name: local,
            kind: isVue ? "component" : value !== undefined || columns.length ? "value" : "unknown",
            file: resolvedTarget,
            module: resolvedModule,
            exportName: resolvedExport,
            value,
            columns,
          });
          if (value !== undefined) constants.set(local, value);
        };
        if (clause?.name?.text) add(clause.name.text, "default");
        const named = clause?.namedBindings;
        if (named?.elements) {
          for (const element of named.elements)
            add(element.name.text, element.propertyName?.text ?? element.name.text);
        }
      }
    }
    addFile(file, "vue", imports);
    const ctx: Ctx = {
      componentId: id,
      bindings,
      constants,
      propNames: new Set(),
      propObjects: definePropsObjectNames(parsed.script),
      loops: [],
      slots: new Map(),
      diagnostics,
      usesChildren: false,
    };
    let count = 0;
    const makeId = () => `${id}@${(count += 1)}`;
    const convertChildren = (
      children: Any[],
      inheritedLoops: { name: string; list: string }[],
    ): Any[] => {
      const output: Any[] = [];
      for (let index = 0; index < children.length; index += 1) {
        const child = children[index];
        const ifDir = child.type === 1 ? directive(child, "if") : undefined;
        if (ifDir) {
          const branchAt = (at: number): { node: Any; next: number } => {
            const current = children[at];
            const currentIf = directive(current, "if") ?? directive(current, "else-if");
            const on = exprFromText(currentIf?.exp?.content ?? "", ctx);
            const arms: Any[] = [
              { when: { truthy: true }, children: convertElement(current, inheritedLoops) },
            ];
            const following = children[at + 1];
            if (following?.type === 1 && directive(following, "else-if")) {
              const nested = branchAt(at + 1);
              arms.push({ when: "otherwise", children: [nested.node] });
              return {
                node: {
                  id: makeId(),
                  kind: "branch",
                  on,
                  arms,
                  location: sourceLocation(file, parsed.text, parsed.templateOffset, current),
                },
                next: nested.next,
              };
            }
            if (following?.type === 1 && directive(following, "else")) {
              arms.push({
                when: "otherwise",
                children: convertElement(following, inheritedLoops),
              });
              return {
                node: {
                  id: makeId(),
                  kind: "branch",
                  on,
                  arms,
                  location: sourceLocation(file, parsed.text, parsed.templateOffset, current),
                },
                next: at + 2,
              };
            }
            return {
              node: {
                id: makeId(),
                kind: "branch",
                on,
                arms,
                location: sourceLocation(file, parsed.text, parsed.templateOffset, current),
              },
              next: at + 1,
            };
          };
          const branch = branchAt(index);
          index = branch.next - 1;
          output.push(branch.node);
          continue;
        }
        output.push(...convertNode(child, inheritedLoops));
      }
      return output;
    };
    const convertNode = (node: Any, inheritedLoops: { name: string; list: string }[]): Any[] => {
      if (node.type === 2) {
        if (!node.content?.trim()) return [];
        return [
          {
            id: makeId(),
            kind: "text",
            parts: [literalExpr(node.content.trim().replace(/\s+/g, " "))],
            location: sourceLocation(file, parsed.text, parsed.templateOffset, node),
          },
        ];
      }
      if (node.type === 5) {
        const expression = node.content?.content ?? "";
        return [
          {
            id: makeId(),
            kind: "text",
            parts: [exprFromText(expression, ctx)],
            location: sourceLocation(file, parsed.text, parsed.templateOffset, node),
          },
        ];
      }
      if (node.type !== 1) return [];
      if (node.tag === "template") {
        const slotProp = (node.props ?? []).find(
          (prop: Any) => prop.type === 7 && prop.name === "slot",
        );
        if (slotProp) return [];
        return convertChildren(node.children ?? [], inheritedLoops);
      }
      if (directive(node, "else") || directive(node, "else-if")) return [];
      return convertElement(node, inheritedLoops);
    };
    const convertElement = (node: Any, inheritedLoops: { name: string; list: string }[]): Any[] => {
      const previousLoops = ctx.loops;
      const location = sourceLocation(file, parsed.text, parsed.templateOffset, node);
      const forDir = directive(node, "for");
      let loops = inheritedLoops;
      let listWrap: ((nodes: Any[]) => Any[]) | undefined;
      if (forDir) {
        const result = forDir.forParseResult;
        const rawFor = forDir.exp?.content ?? "";
        const parsedFor = rawFor.match(
          /^\s*(?:\(([^,)]+)(?:,[^)]+)?\)|([A-Za-z_$][\w$]*))\s+(?:in|of)\s+([\s\S]+)$/,
        );
        const sourceText = result?.source?.content ?? parsedFor?.[3] ?? "";
        const itemName =
          result?.value?.content?.replace(/[()]/g, "").split(/[,\s]/).filter(Boolean)[0] ??
          parsedFor?.[1]?.trim() ??
          parsedFor?.[2] ??
          "item";
        const source = exprFromText(sourceText, ctx);
        const listId = makeId();
        loops = [...loops, { name: itemName, list: listId }];
        listWrap = (nodes) => [
          {
            id: listId,
            kind: "list",
            source,
            item: itemName,
            itemType: unknownType("v-for item"),
            children: nodes,
            location,
          },
        ];
      }
      ctx.loops = loops;
      const rawTag = node.tag ?? "div";
      if (rawTag === "slot") {
        ctx.usesChildren = true;
        const slotId = propSlot(ctx, "children", { kind: "node" });
        return [
          {
            id: makeId(),
            kind: "outlet",
            slot: slotId,
            location,
          },
        ];
      }
      if (rawTag === "RouterView" || rawTag === "router-view") {
        ctx.usesChildren = true;
        const slotId = propSlot(ctx, "children", { kind: "node" });
        return [
          {
            id: makeId(),
            kind: "outlet",
            slot: slotId,
            location,
          },
        ];
      }
      const props: Record<string, Any> = {};
      const styleParts: Any[] = [];
      const unresolvedStyle: Any[] = [];
      const classItems: Any[] = [];
      let columnsBinding: Binding | undefined;
      for (const prop of node.props ?? []) {
        if (prop.type === 6) {
          if (prop.name === "class") {
            const text = prop.value?.content ?? "";
            if (text.trim()) classItems.push(literalExpr(text));
          } else if (!/^data-|^aria-|^role$/.test(prop.name)) {
            props[prop.name] = literalExpr(prop.value?.content ?? "");
          }
          continue;
        }
        if (prop.type !== 7) continue;
        if (prop.name === "bind") {
          const name = prop.arg?.content;
          if (!name || name === "key" || name === "style") continue;
          const expression = prop.exp?.content ?? "";
          if (name === "class") {
            if (expression.trim()) classItems.push(classExprFromText(expression, ctx));
            continue;
          }
          props[name] = exprFromText(expression, ctx);
          if (name === "columns") {
            const rootName = expression.trim().split(/[.([]/, 1)[0];
            columnsBinding = bindings.get(rootName);
          }
        } else if (prop.name === "model") {
          props.modelValue = exprFromText(prop.exp?.content ?? "", ctx);
        }
      }
      if (classItems.length === 1) props.class = classItems[0];
      else if (classItems.length > 1) props.class = { kind: "array", items: classItems };
      const children = convertChildren(node.children ?? [], loops);
      let result: Any[];
      const binding = bindings.get(rawTag) ?? bindings.get(pascal(rawTag));
      if ((rawTag === "DataTable" || binding?.file?.endsWith("data-table.vue")) && props.data) {
        props.__columnsBinding = columnsBinding;
        props.__tableFile = binding?.file;
        result = [tableModel(props, ctx, location, makeId)];
      } else if (isComponentTag(rawTag)) {
        if (binding?.kind === "component" && binding.file) {
          const targetId = componentId(binding.file);
          result = [
            {
              id: makeId(),
              kind: "instance",
              component: targetId,
              props,
              children,
              location,
            },
          ];
          buildLater(binding.file);
        } else {
          result = [
            {
              id: makeId(),
              kind: "element",
              tag: rawTag,
              module: binding?.file ? undefined : "vue-component",
              props,
              style: styleParts,
              unresolvedStyle,
              children,
              location,
            },
          ];
        }
      } else {
        result = [
          {
            id: makeId(),
            kind: "element",
            tag: rawTag,
            props,
            style: styleParts,
            unresolvedStyle,
            children,
            location,
          },
        ];
      }
      ctx.loops = previousLoops;
      return listWrap ? listWrap(result) : result;
    };
    const buildLater = (childFile: string) => {
      if (
        !components.has(componentId(childFile)) &&
        !componentBuilders.has(componentId(childFile))
      ) {
        queueMicrotask(() => {
          void buildComponent(childFile);
        });
      }
    };
    for (const binding of bindings.values()) {
      if (binding.kind === "component" && binding.file) buildLater(binding.file);
    }
    const ast = parsed.templateAst ?? parseVueTemplate(parsed.template, vueCompiler?.dom);
    const children = convertChildren(ast.children ?? [], []);
    component.root = {
      id: `${id}@0`,
      kind: "fragment",
      children,
      location: component.location,
    };
    if (ctx.usesChildren) propSlot(ctx, "children", { kind: "node" });
    // Vue's fallthrough attributes mean a component may receive attrs not declared as props.
    const restId = `${id}....attrs`;
    if (!ctx.slots.has(restId)) {
      ctx.slots.set(restId, {
        id: restId,
        name: "...attrs",
        kind: "prop",
        type: unknownType("fallthrough attributes"),
        optional: true,
        origin: "syntax",
        location: component.location,
      });
    }
    component.slots = [...ctx.slots.values()].sort((a: Any, b: Any) => byteCompare(a.id, b.id));
    return component;
  })();
  componentBuilders.set(id, promise);
  return promise;
}
function instanceNode(
  id: string,
  component: string,
  children: Any[],
  location: Location,
  suffix: string,
): Any {
  return {
    id: `${id}@${suffix}`,
    kind: "instance",
    component,
    props: {},
    children,
    location,
  };
}
function routeChain(route: RouteFact): string[] {
  const file = route.file!;
  const chain: string[] = [];
  const customBlockLayout = (candidate: string): string | false | undefined => {
    if (!existsSync(join(app, candidate))) return undefined;
    const text = readFileSync(join(app, candidate), "utf8");
    const value = text.match(/layout:\s*([\w-]+)/)?.[1];
    return value === "false" ? false : (value as string | false | undefined);
  };
  const parts = file.replace(/^src\/pages\//, "").split("/");
  const topLevel = parts.length > 1 ? `src/pages/${parts[0]}.vue` : file;
  const layoutSource = existsSync(join(app, topLevel)) ? topLevel : file;
  const declared = customBlockLayout(layoutSource);
  if (declared && declared !== "false") chain.push(`src/layouts/${declared}.vue`);
  else if (declared !== false) chain.push("src/layouts/default.vue");
  for (let index = 1; index < parts.length; index += 1) {
    const candidate = `src/pages/${parts.slice(0, index).join("/")}.vue`;
    if (candidate !== file && existsSync(join(app, candidate))) chain.push(candidate);
  }
  chain.push(file);
  return chain.filter((candidate) => existsSync(join(app, candidate)));
}
async function main() {
  const routes = vueRoutes();
  for (const route of routes) {
    for (const file of routeChain(route)) await buildComponent(file);
  }
  // Await breadth-first dependencies discovered while components were built.
  for (let round = 0; round < 24; round += 1) {
    const pending = [...componentBuilders.values()];
    await Promise.all(pending);
    const missing = [...files.keys()].filter(
      (file) => file.endsWith(".vue") && !components.has(componentId(file)),
    );
    if (!missing.length) break;
    for (const file of missing) await buildComponent(file);
  }
  const modelComponents = [...components.values()];
  const screens: Any[] = [];
  for (const route of routes.sort((a, b) => byteCompare(a.path, b.path))) {
    const chain = routeChain(route).filter((file) => components.has(componentId(file)));
    if (!chain.length) continue;
    const location = components.get(componentId(chain.at(-1)!))!.location;
    const routeComponentId = `vue-router:${route.path}#route`;
    let child = instanceNode(
      routeComponentId,
      componentId(chain.at(-1)!),
      [],
      location,
      String(chain.length - 1),
    );
    for (let index = chain.length - 2; index >= 0; index -= 1) {
      child = instanceNode(
        routeComponentId,
        componentId(chain[index]),
        [child],
        location,
        String(index),
      );
    }
    modelComponents.push({
      id: routeComponentId,
      name: `${route.path} route`,
      location,
      slots: [],
      root: child,
    });
    screens.push({
      id: `route:${route.path}`,
      name: route.path === "/" ? "Home" : route.path.split("/").filter(Boolean).at(-1),
      route: route.path,
      component: routeComponentId,
      origin: "syntax",
      location,
    });
  }
  if (!vueCompiler) {
    diagnostics.push({
      code: "vue-compiler-unavailable",
      message: "@vue/compiler-sfc and @vue/compiler-dom could not be resolved from the project",
    });
  }
  const model = {
    schemaVersion: 1,
    extractor: { name: "dui-vue", version: "0.2.0" },
    files: [...files.values()].sort((a, b) => byteCompare(a.path, b.path)),
    screens: screens.sort((a, b) => byteCompare(a.id, b.id)),
    components: modelComponents.sort((a, b) => byteCompare(a.id, b.id)),
    itemSchemas: [...itemSchemas.values()].sort((a, b) => byteCompare(a.id, b.id)),
    diagnostics,
  };
  console.log(JSON.stringify(model));
}
await main();
